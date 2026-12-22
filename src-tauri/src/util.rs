//! Hulpfuncties: downloaden met SHA-256-controle, processen zonder venster.

use futures_util::StreamExt;
use sha2::{Digest, Sha256};
use std::path::Path;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[cfg(windows)]
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[cfg(windows)]
pub async fn powershell(script: &str) -> Result<String, String> {
    powershell_for(script, 600).await
}

/// PowerShell met een tijdslimiet: sommige USB-sticks laten opslag-cmdlets eindeloos wachten.
#[cfg(windows)]
pub async fn powershell_for(script: &str, secs: u64) -> Result<String, String> {
    let fut = tokio::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .kill_on_drop(true)
        .output();
    let out = tokio::time::timeout(std::time::Duration::from_secs(secs), fut).await
        .map_err(|_| "timeout".to_string())?
        .map_err(|e| format!("Could not start PowerShell: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

/// Stopknop voor downloads en kopiëren (Annuleren in de app). Wordt bij elke nieuwe taak weer uitgezet.
pub static STOP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub const STOPPED: &str = "Stopped by you.";
pub fn stopped() -> bool { STOP.load(std::sync::atomic::Ordering::Relaxed) }
fn check_stop() -> Result<(), String> { if stopped() { Err(STOPPED.into()) } else { Ok(()) } }

/// Vrije ruimte op de schijf waar deze map staat (map hoeft nog niet te bestaan).
pub async fn free_bytes(dir: &Path) -> Option<u64> {
    let mut d = dir.to_path_buf();
    while !d.exists() { d = d.parent()?.to_path_buf(); }
    #[cfg(windows)]
    {
        let p = d.to_string_lossy().replace('\'', "''");
        let out = powershell(&format!("([System.IO.DriveInfo]::new('{p}')).AvailableFreeSpace")).await.ok()?;
        return out.trim().parse().ok();
    }
    #[cfg(not(windows))]
    {
        let o = tokio::process::Command::new("df").arg("-B1").arg("--output=avail").arg(&d).output().await.ok()?;
        String::from_utf8_lossy(&o.stdout).lines().nth(1)?.trim().parse().ok()
    }
}

/// Ruimtecheck vóór het downloaden: past `need` bytes (plus 1 GB marge) in deze map?
pub async fn ensure_room(dir: &Path, need: u64) -> Result<(), String> {
    if need == 0 { return Ok(()); }
    let Some(free) = free_bytes(dir).await else { return Ok(()) };
    let margin = 1u64 << 30;
    if need + margin > free {
        let g = |b: u64| format!("{:.1}", b as f64 / 1_073_741_824.0);
        return Err(format!("Not enough space on this PC in {}: {} GB needed, {} GB free ({} GB short). Free up space or choose another offline folder, then try again.",
            dir.display(), g(need + margin), g(free), g(need + margin - free)));
    }
    Ok(())
}

/// SHA-256 van een bestaand bestand.
pub async fn sha256_file(path: &Path) -> Result<String, String> {
    let mut f = tokio::fs::File::open(path).await.map_err(|e| e.to_string())?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 8 << 20];
    loop {
        check_stop()?;
        let n = f.read(&mut buf).await.map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex::encode(h.finalize()))
}

/// Ligt de fout alleen aan dit ene bestand (afgekeurd of niet meer te vinden)? Dan kan de rest gewoon door.
pub fn only_this_file(e: &str) -> bool { e.starts_with("Verification failed") || e.starts_with("Download failed: HTTP status client error") }

/// Downloadt `url` naar `dest`, controleert de SHA-256 tijdens het schrijven
/// en geeft voortgang door (geschreven bytes, totaal). Bestaat `dest` al met de
/// juiste hash, dan wordt niets gedownload.
pub async fn download_verified(
    url: &str,
    sha256: &str,
    dest: &Path,
    on_progress: impl FnMut(u64, u64),
) -> Result<(), String> {
    fetch(url, sha256, dest, true, on_progress, |_| {}).await
}

/// Zelfde, met meldingen voor de gebruiker (controle aan het einde, opnieuw downloaden).
pub async fn download_verified_noted(
    url: &str,
    sha256: &str,
    dest: &Path,
    on_progress: impl FnMut(u64, u64),
    on_note: impl FnMut(String),
) -> Result<(), String> {
    fetch(url, sha256, dest, true, on_progress, on_note).await
}

/// Een catalogusitem ophalen en controleren. Ingepakte downloads worden eerst als pakket gecontroleerd
/// en daarna uitgepakt; ook de uitgepakte ISO moet kloppen met de catalogus.
pub async fn download_item(it: &crate::catalog::Item, dest: &Path, on_progress: impl FnMut(u64, u64), mut on_note: impl FnMut(String)) -> Result<(), String> {
    let Some(pack_sha) = it.archive_sha256.as_deref() else {
        return fetch(&it.url, &it.sha256, dest, true, on_progress, on_note).await;
    };
    let ext = if it.url.to_lowercase().ends_with(".zip") { "zip" } else { "bz2" };
    let pack = dest.with_file_name(format!("{}.{ext}", it.file));
    let part = dest.with_file_name(format!("{}.part", it.file));
    let res = async {
        fetch(&it.url, pack_sha, &pack, true, on_progress, &mut on_note).await?;
        on_note(format!("{} · unpacking", it.name));
        let (from, to) = (pack.clone(), part.clone());
        tokio::task::spawn_blocking(move || unpack(&from, &to)).await.map_err(|e| e.to_string())??;
        on_note(format!("{} · checking (SHA-256)", it.name));
        let got = sha256_file(&part).await?;
        if !got.eq_ignore_ascii_case(&it.sha256) { return Err(format!("Verification failed for {}: the unpacked file is not what the catalog expects.", it.file)); }
        let _ = std::fs::remove_file(dest);
        std::fs::rename(&part, dest).map_err(|e| e.to_string())?;
        let _ = std::fs::write(sidecar(dest), got);
        Ok(())
    }.await;
    for f in [&pack, &part, &sidecar(&pack)] { let _ = std::fs::remove_file(f); }
    res
}

/// Pakt de ISO (of het img-bestand) uit een .zip of .bz2; stopt als de gebruiker annuleert.
fn unpack(from: &Path, to: &Path) -> Result<(), String> {
    use std::io::{Read, Write};
    let file = std::fs::File::open(from).map_err(|e| e.to_string())?;
    let copy = |src: &mut dyn Read| -> Result<(), String> {
        let mut out = std::fs::File::create(to).map_err(|e| e.to_string())?;
        let mut buf = vec![0u8; 1 << 20];
        loop {
            check_stop()?;
            let n = src.read(&mut buf).map_err(|e| format!("Unpacking failed: {e}"))?;
            if n == 0 { return out.flush().map_err(|e| e.to_string()); }
            out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        }
    };
    if from.extension().is_some_and(|e| e == "zip") {
        let mut z = zip::ZipArchive::new(file).map_err(|e| format!("Unpacking failed: {e}"))?;
        let name = z.file_names().filter_map(|n| n.ok()).map(|n| n.to_string()).find(|n| { let n = n.to_lowercase(); n.ends_with(".iso") || n.ends_with(".img") }).ok_or("Unpacking failed: no disk image in the download.")?;
        let mut f = z.by_name(&name).map_err(|e| format!("Unpacking failed: {e}"))?;
        copy(&mut f)
    } else {
        copy(&mut bzip2::read::MultiBzDecoder::new(std::io::BufReader::with_capacity(1 << 20, file)))
    }
}

async fn fetch(
    url: &str,
    sha256: &str,
    dest: &Path,
    hash: bool,
    mut on_progress: impl FnMut(u64, u64),
    mut on_note: impl FnMut(String),
) -> Result<(), String> {
    let name = dest.file_name().unwrap_or_default().to_string_lossy().to_string();
    if hash && !sha256.is_empty() && dest.exists() && sha256_file(dest).await.ok().as_deref() == Some(sha256) {
        let len = tokio::fs::metadata(dest).await.map(|m| m.len()).unwrap_or(0);
        on_progress(len, len);
        return Ok(());
    }
    if let Some(dir) = dest.parent() {
        tokio::fs::create_dir_all(dir).await.map_err(|e| e.to_string())?;
    }
    let part = dest.with_extension("part");
    let client = reqwest::Client::builder()
        .user_agent(concat!("Flashr/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(std::time::Duration::from_secs(30))
        .tcp_nodelay(true)
        // Geen Referer bij doorverwijzingen: SourceForge stuurt dan een HTML-pagina i.p.v. het bestand
        .referer(false)
        .pool_max_idle_per_host(CONNS)
        .build()
        .map_err(|e| e.to_string())?;
    // Eerst vragen of de server stukken (Range) kan leveren. Zo ja: in delen tegelijk ophalen.
    let probe = client.get(url).header(reqwest::header::RANGE, "bytes=0-0").send().await
        .and_then(|r| r.error_for_status()).map_err(|e| format!("Download failed: {e}"))?;
    let ranged_total = if probe.status() == reqwest::StatusCode::PARTIAL_CONTENT {
        probe.headers().get(reqwest::header::CONTENT_RANGE).and_then(|v| v.to_str().ok())
            .and_then(|v| v.rsplit('/').next()).and_then(|v| v.trim().parse::<u64>().ok())
    } else { None };
    let ranged_url = probe.url().to_string();
    let mut first = if ranged_total.is_none() && probe.status() == reqwest::StatusCode::OK { Some(probe) } else { drop(probe); None };
    // Volle snelheid downloaden, zonder tussentijdse controles; pas aan het einde één keer de SHA-256.
    // Klopt die niet, dan automatisch opnieuw downloaden (hooguit 3 keer).
    let mut tries = 0;
    let got = loop {
        tries += 1;
        let res = match ranged_total {
            Some(total) if total >= PARALLEL_MIN => download_parallel(&client, &ranged_url, total, &part, &mut on_progress).await,
            _ => download_single(&client, url, first.take(), &part, &mut on_progress).await,
        };
        if let Err(e) = res { let _ = tokio::fs::remove_file(&part).await; return Err(e); }
        if !hash && sha256.is_empty() { break String::new(); }
        on_note(format!("{name} · checking (SHA-256)"));
        let got = sha256_file(&part).await?;
        // Lege checksum alleen bij Microsoft-downloads (https vanaf microsoft.com, zie windl.rs)
        if sha256.is_empty() || got.eq_ignore_ascii_case(sha256) { break got; }
        let _ = tokio::fs::remove_file(&part).await;
        if tries >= 3 {
            return Err(format!(
                "Verification failed for {}: the file does not match the official checksum, also after downloading it again 3 times.",
                dest.file_name().unwrap_or_default().to_string_lossy()
            ));
        }
        check_stop()?;
        on_note(format!("{name} was not downloaded correctly · downloading again (attempt {} of 3)", tries + 1));
        on_progress(0, ranged_total.unwrap_or(0));
    };
    let _ = tokio::fs::remove_file(dest).await;
    tokio::fs::rename(&part, dest).await.map_err(|e| e.to_string())?;
    // Hash van wat binnenkwam bewaren: daarmee wordt de kopie op de stick teruggelezen en gecontroleerd
    if hash { let _ = tokio::fs::write(sidecar(dest), &got).await; }
    Ok(())
}

/// Aantal verbindingen tegelijk en grootte van één deel.
const CONNS: usize = 8;
const PIECE: u64 = 32 << 20;
/// Kleinere bestanden in één keer ophalen.
const PARALLEL_MIN: u64 = 32 << 20;
/// Voortgang hooguit zo vaak doorgeven (elke update gaat naar het scherm).
const TICK: std::time::Duration = std::time::Duration::from_millis(250);
/// Schrijfbuffer per verbinding: grote, gelijkmatige schrijfacties.
const WBUF: usize = 4 << 20;

/// Eén deel ophalen en meteen op zijn plek in het bestand schrijven, met tot 5 pogingen.
/// Geen wachten op andere delen: elke verbinding loopt continu door.
async fn fetch_piece(client: &reqwest::Client, url: &str, from: u64, to: u64, w: &mut tokio::io::BufWriter<tokio::fs::File>, got: &std::sync::atomic::AtomicU64) -> Result<(), String> {
    use std::sync::atomic::Ordering;
    use tokio::io::AsyncSeekExt;
    let want = to - from + 1;
    let mut last_err = String::new();
    for attempt in 0..5u64 {
        if attempt > 0 { tokio::time::sleep(std::time::Duration::from_secs(2 * attempt)).await; }
        let resp = match client.get(url).header(reqwest::header::RANGE, format!("bytes={from}-{to}")).send().await.and_then(|r| r.error_for_status()) {
            Ok(r) if r.status() == reqwest::StatusCode::PARTIAL_CONTENT => r,
            Ok(_) => return Err("Download was interrupted and the server cannot resume it. Try again.".into()),
            Err(e) => { last_err = format!("Download failed: {e}"); continue }
        };
        w.seek(std::io::SeekFrom::Start(from)).await.map_err(|e| format!("Write failed: {e}"))?;
        let mut n = 0u64;
        let mut stream = resp.bytes_stream();
        let mut ok = true;
        loop {
            match tokio::time::timeout(std::time::Duration::from_secs(60), stream.next()).await {
                Ok(Some(Ok(c))) => {
                    check_stop()?;
                    if n + c.len() as u64 > want { ok = false; last_err = "Download size does not match: the file is incomplete. Try again.".into(); break }
                    w.write_all(&c).await.map_err(|e| format!("Write failed: {e}"))?;
                    n += c.len() as u64;
                    got.fetch_add(c.len() as u64, Ordering::Relaxed);
                }
                Ok(None) => break,
                Ok(Some(Err(e))) => { ok = false; last_err = format!("Connection lost: {e}"); break }
                Err(_) => { ok = false; last_err = "Download stalled: no data for 60 seconds. Check the internet connection and try again.".into(); break }
            }
        }
        if ok && n == want { w.flush().await.map_err(|e| format!("Write failed: {e}"))?; return Ok(()); }
        got.fetch_sub(n, Ordering::Relaxed);
        if ok { last_err = "Download ended too early: the file is incomplete. Try again.".into(); }
    }
    Err(last_err)
}

/// Downloadt in delen over meerdere verbindingen tegelijk; elk deel gaat direct naar zijn plek in het bestand.
async fn download_parallel(client: &reqwest::Client, url: &str, total: u64, part: &Path, on_progress: &mut impl FnMut(u64, u64)) -> Result<(), String> {
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::Arc;
    {
        let f = std::fs::File::create(part).map_err(|e| e.to_string())?;
        f.set_len(total).map_err(|e| format!("Not enough space on this PC? {e}"))?;
    }
    let pieces = total.div_ceil(PIECE);
    let next = Arc::new(AtomicU64::new(0));
    let got = Arc::new(AtomicU64::new(0));
    let stop = Arc::new(AtomicBool::new(false));
    let mut workers = tokio::task::JoinSet::new();
    for _ in 0..CONNS.min(pieces as usize) {
        let (client, url, next, got, stop, part) = (client.clone(), url.to_string(), next.clone(), got.clone(), stop.clone(), part.to_path_buf());
        workers.spawn(async move {
            let f = tokio::fs::OpenOptions::new().write(true).open(&part).await.map_err(|e| e.to_string())?;
            let mut w = tokio::io::BufWriter::with_capacity(WBUF, f);
            loop {
                if stop.load(Ordering::Relaxed) { return Ok(()); }
                let idx = next.fetch_add(1, Ordering::Relaxed);
                if idx >= pieces { return Ok(()); }
                let from = idx * PIECE;
                let to = (from + PIECE).min(total) - 1;
                if let Err(e) = fetch_piece(&client, &url, from, to, &mut w, &got).await { stop.store(true, Ordering::Relaxed); return Err(e); }
            }
        });
    }
    let mut tick = tokio::time::interval(TICK);
    let mut err: Option<String> = None;
    loop {
        tokio::select! {
            r = workers.join_next() => match r {
                None => break,
                Some(Ok(Ok(()))) => {}
                Some(Ok(Err(e))) => { if err.is_none() { err = Some(e); } stop.store(true, Ordering::Relaxed); }
                Some(Err(e)) => { if err.is_none() { err = Some(e.to_string()); } stop.store(true, Ordering::Relaxed); }
            },
            _ = tick.tick() => { if stopped() { stop.store(true, Ordering::Relaxed); } on_progress(got.load(Ordering::Relaxed).min(total), total) },
        }
    }
    check_stop()?;
    if let Some(e) = err { return Err(e); }
    if got.load(Ordering::Relaxed) != total { return Err("Download size does not match: the file is incomplete. Try again.".into()); }
    on_progress(total, total);
    Ok(())
}

/// Downloadt over één verbinding (server kan geen delen leveren), met hervatten via Range.
async fn download_single(client: &reqwest::Client, url: &str, mut first: Option<reqwest::Response>, part: &Path, on_progress: &mut impl FnMut(u64, u64)) -> Result<(), String> {
    let f = tokio::fs::File::create(part).await.map_err(|e| e.to_string())?;
    let mut w = tokio::io::BufWriter::with_capacity(WBUF, f);
    let mut done: u64 = 0;
    let mut total: u64 = 0;
    let mut last = std::time::Instant::now();
    // Tot 4 pogingen: valt de verbinding weg of stopt de server te vroeg, dan verder met een Range-verzoek.
    // Een afgebroken bestand mag nooit als "klaar" gelden (beschadigde ISO = stick die niet start).
    let mut attempt = 0;
    loop {
        let resp = match first.take() {
            Some(r) => r,
            None => {
                let mut req = client.get(url);
                if done > 0 { req = req.header(reqwest::header::RANGE, format!("bytes={done}-")); }
                req.send().await.and_then(|r| r.error_for_status()).map_err(|e| format!("Download failed: {e}"))?
            }
        };
        if done > 0 && resp.status() != reqwest::StatusCode::PARTIAL_CONTENT {
            return Err("Download was interrupted and the server cannot resume it. Try again.".into());
        }
        if done == 0 { total = resp.content_length().unwrap_or(0); }
        let mut stream = resp.bytes_stream();
        let mut broken: Option<String> = None;
        loop {
            // Geen data meer binnen 90 seconden: verbinding hangt
            let next = match tokio::time::timeout(std::time::Duration::from_secs(90), stream.next()).await {
                Ok(n) => n,
                Err(_) => { broken = Some("Download stalled: no data for 90 seconds. Check the internet connection and try again.".into()); break }
            };
            let Some(chunk) = next else { break };
            let chunk = match chunk { Ok(c) => c, Err(e) => { broken = Some(format!("Connection lost: {e}")); break } };
            check_stop()?;
            w.write_all(&chunk).await.map_err(|e| format!("Write failed: {e}"))?;
            done += chunk.len() as u64;
            if last.elapsed() >= TICK { last = std::time::Instant::now(); on_progress(done, total); }
        }
        let short = total > 0 && done < total;
        if broken.is_none() && !short { break; }
        attempt += 1;
        if attempt > 3 {
            return Err(broken.unwrap_or_else(|| "Download ended too early: the file is incomplete. Try again.".into()));
        }
        tokio::time::sleep(std::time::Duration::from_secs(3 * attempt as u64)).await;
    }
    w.flush().await.map_err(|e| format!("Write failed: {e}"))?;
    if total > 0 && done != total { return Err("Download size does not match: the file is incomplete. Try again.".into()); }
    on_progress(done, total);
    Ok(())
}

/// Kopieert een bestand met voortgang.
/// Pad van het bestand met de SHA-256 van een download zonder officiële checksum.
pub fn sidecar(p: &Path) -> std::path::PathBuf {
    let mut s = p.as_os_str().to_os_string(); s.push(".flashr-sha256"); s.into()
}

/// Kopieert met voortgang en geeft de SHA-256 van de gelezen bron terug.
pub async fn copy_hashed(src: &Path, dest: &Path, mut on_progress: impl FnMut(u64, u64)) -> Result<String, String> {
    let total = tokio::fs::metadata(src).await.map_err(|e| e.to_string())?.len();
    let mut r = tokio::fs::File::open(src).await.map_err(|e| e.to_string())?;
    if let Some(dir) = dest.parent() {
        tokio::fs::create_dir_all(dir).await.map_err(|e| e.to_string())?;
    }
    let mut w = tokio::fs::File::create(dest).await.map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; 8 << 20];
    let mut h = Sha256::new();
    let mut done = 0u64;
    let mut last = std::time::Instant::now();
    loop {
        if let Err(e) = check_stop() { drop(w); let _ = tokio::fs::remove_file(dest).await; return Err(e); }
        let n = r.read(&mut buf).await.map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
        w.write_all(&buf[..n]).await.map_err(|e| format!("Write failed: {e}"))?;
        if (done >> 27) != ((done + n as u64) >> 27) { w.flush().await.map_err(|e| e.to_string())?; let _ = w.sync_data().await; }
        done += n as u64;
        if last.elapsed() >= TICK || done == total { last = std::time::Instant::now(); on_progress(done, total); }
    }
    w.flush().await.map_err(|e| e.to_string())?;
    if done != total { return Err("Copy incomplete: the stick took fewer bytes than the file has.".into()); }
    Ok(hex::encode(h.finalize()))
}


#[cfg(test)]
mod tests {
    use std::io::Write;
    #[test]
    fn unpacks_zip_and_bz2() {
        let d = std::env::temp_dir().join(format!("flashr-unpack-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let want: Vec<u8> = (0..3_000_000u32).map(|i| (i % 251) as u8).collect();
        let mut z = zip::ZipWriter::new(std::fs::File::create(d.join("a.zip")).unwrap());
        for (n, b) in [("readme.txt", &b"hi"[..]), ("x/mt86.iso", &want[..])] {
            z.start_file(n, zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated)).unwrap();
            z.write_all(b).unwrap();
        }
        z.finish().unwrap();
        let mut b = bzip2::write::BzEncoder::new(std::fs::File::create(d.join("a.bz2")).unwrap(), bzip2::Compression::fast());
        b.write_all(&want).unwrap();
        b.finish().unwrap();
        for f in ["a.zip", "a.bz2"] {
            super::unpack(&d.join(f), &d.join("out")).unwrap();
            assert!(std::fs::read(d.join("out")).unwrap() == want, "{f}");
        }
        std::fs::remove_dir_all(&d).unwrap();
    }
}
