//! Hulpfuncties: downloaden met SHA-256-controle, processen zonder venster.

use futures_util::StreamExt;
use sha2::{Digest, Sha256};
use crate::job::{self, Job, Patience, Pieces};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;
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

/// Waar `n` bestanden komen. Het eerste is wat de gebruiker koos (vervangen vroeg het venster al), de rest ernaast, nooit over een bestaand bestand heen.
pub fn save_paths(chosen: &Path, ext: &str, n: usize) -> Vec<PathBuf> {
    let has = chosen.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext));
    let stem = if has { chosen.file_stem() } else { chosen.file_name() }.unwrap_or_default().to_string_lossy().to_string();
    let free = |v: &[PathBuf]| (1..).map(|i| chosen.with_file_name(if i == 1 { format!("{stem}.{ext}") } else { format!("{stem}-{i}.{ext}") })).find(|p| !p.exists() && !v.contains(p)).unwrap();
    let mut v = vec![if has { chosen.to_path_buf() } else { free(&[]) }];
    while v.len() < n { v.push(free(&v)); }
    v
}

/// Vrije ruimte op de schijf waar deze map staat (map hoeft nog niet te bestaan).
pub async fn free_bytes(dir: &Path) -> Option<u64> {
    let mut d = dir.to_path_buf();
    while !d.exists() { d = d.parent()?.to_path_buf(); }
    #[cfg(windows)]
    {
        return tokio::task::spawn_blocking(move || crate::stick::windows::free(&d.to_string_lossy()).map(|f| f.0)).await.ok()?;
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
    let job = job::current();
    loop {
        job.check()?;
        let n = f.read(&mut buf).await.map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(hex::encode(h.finalize()))
}

/// Moet de hele taak stoppen bij deze fout (gestopt, schijf vol)? Anders ligt het aan dit ene bestand en gaat de rest door.
pub fn stops_all(e: &str) -> bool { e == job::STOPPED || e.starts_with("Not enough space") || e.starts_with("Write failed") }

/// Ligt het aan de verbinding of een storing bij de server? Dan is later nog eens proberen zinvol.
pub fn is_net(e: &str) -> bool {
    ["Connection lost", "Download stalled", "Download ended", "Could not reach"].iter().any(|p| e.starts_with(p))
        || (e.starts_with("Download failed") && !e.contains("HTTP status client error"))
}
/// Melding tijdens het wachten op de verbinding (de app vertaalt deze).
pub const WAITING: &str = "Connection lost · waiting for the internet";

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
    if !it.parts.is_empty() { return download_parts(it, dest, on_progress, on_note).await; }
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
        let job = job::current();
        tokio::task::spawn_blocking(move || unpack(&from, &to, &job)).await.map_err(|e| e.to_string())??;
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

/// Haalt alle delen op (elk met eigen controlegetal) en maakt er één bestand van, dat zelf ook moet kloppen.
async fn download_parts(it: &crate::catalog::Item, dest: &Path, mut on_progress: impl FnMut(u64, u64), mut on_note: impl FnMut(String)) -> Result<(), String> {
    let part = dest.with_file_name(format!("{}.part", it.file));
    let total: u64 = it.parts.iter().map(|p| p.size).sum::<u64>().max(1);
    let list: Vec<_> = it.parts.iter().enumerate().map(|(n, p)| (p.clone(), dest.with_file_name(format!("{}.{n}.cab", it.file)))).collect();
    let res = async {
        let mut before = 0;
        for (p, to) in &list {
            // sizeBytes telt ook de uitgepakte drivers mee, dus de voortgang naar verhouding
            fetch(&p.url, &p.sha256, to, true, |d, _| on_progress(((before + d) as f64 / total as f64 * it.size_bytes as f64) as u64, it.size_bytes), &mut on_note).await?;
            before += p.size;
        }
        on_note(format!("{} · checking (SHA-256)", it.name));
        crate::drivers::pack(&list, &part)?;
        if !sha256_file(&part).await?.eq_ignore_ascii_case(&it.sha256) { return Err(format!("Verification failed for {}: the file is not what the catalog expects.", it.file)); }
        let _ = std::fs::remove_file(dest);
        std::fs::rename(&part, dest).map_err(|e| e.to_string())
    }.await;
    // Weggevallen verbinding of gestopt: wat al binnen is, blijft staan voor de volgende poging
    let keep = res.as_ref().is_err_and(|e| is_net(e));
    let _ = std::fs::remove_file(&part);
    if !keep { for (_, f) in &list { for x in [f, &sidecar(f), &f.with_extension("part")] { let _ = std::fs::remove_file(x); } } }
    res
}

/// Pakt de ISO (of het img-bestand) uit een .zip of .bz2; stopt als de gebruiker annuleert.
fn unpack(from: &Path, to: &Path, job: &Job) -> Result<(), String> {
    use std::io::{Read, Write};
    let file = std::fs::File::open(from).map_err(|e| e.to_string())?;
    let copy = |src: &mut dyn Read| -> Result<(), String> {
        let mut out = std::fs::File::create(to).map_err(|e| e.to_string())?;
        let mut buf = vec![0u8; 1 << 20];
        loop {
            job.check()?;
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
    let job = job::current();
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
    let mut patience = Patience::default();
    let mut refused = 0;
    let probe = loop {
        let e = match send(&job, client.get(url).header(reqwest::header::RANGE, "bytes=0-0")).await? {
            Ok(r) => { patience.reset(&job); break r }
            Err(e) => e,
        };
        if !is_net(&e) { refused += 1; if refused >= 3 { return Err(e); } }
        if is_net(&e) { on_note(WAITING.into()); }
        patience.wait(&job, e).await?;
        on_note(String::new());
    };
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
            Some(total) if total >= PARALLEL_MIN => download_parallel(&job, &client, [&ranged_url, url], total, &part, &mut on_progress, &mut on_note).await,
            _ => download_single(&job, &client, url, first.take(), &part, &mut on_progress, &mut on_note).await,
        };
        // Een half bestand waar deze taak nog mee verder kan, blijft staan
        if let Err((e, kept)) = res { if !kept { let _ = tokio::fs::remove_file(&part).await; } return Err(e); }
        if !hash && sha256.is_empty() { break String::new(); }
        on_note(format!("{name} · checking (SHA-256)"));
        let got = match sha256_file(&part).await { Ok(h) => h, Err(e) => { let _ = tokio::fs::remove_file(&part).await; return Err(e); } };
        // Lege checksum alleen bij Microsoft-downloads (https vanaf microsoft.com, zie windl.rs)
        if sha256.is_empty() || got.eq_ignore_ascii_case(sha256) { break got; }
        let _ = tokio::fs::remove_file(&part).await;
        if tries >= 3 {
            return Err(format!(
                "Verification failed for {}: the file does not match the official checksum, also after downloading it again 3 times.",
                dest.file_name().unwrap_or_default().to_string_lossy()
            ));
        }
        job.check()?;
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

/// Verzoek versturen; de knop Annuleren werkt ook als de server niets terugzegt.
/// Buitenste fout = geannuleerd, binnenste = geen of een verkeerd antwoord.
async fn send(job: &Job, req: reqwest::RequestBuilder) -> Result<Result<reqwest::Response, String>, String> {
    let fut = tokio::time::timeout(Duration::from_secs(45), req.send());
    tokio::pin!(fut);
    loop {
        tokio::select! {
            r = &mut fut => return Ok(match r {
                Ok(r) => r.and_then(|r| r.error_for_status()).map_err(|e| format!("Download failed: {e}")),
                Err(_) => Err("Download failed: timeout, the server did not answer.".into()),
            }),
            _ = tokio::time::sleep(Duration::from_millis(300)) => job.check()?,
        }
    }
}

/// Het volgende stukje data. None = klaar; binnenste fout = verbinding weg of 30 seconden stil.
async fn next_chunk<S, B, E>(job: &Job, stream: &mut S) -> Result<Option<Result<B, String>>, String>
where S: futures_util::Stream<Item = Result<B, E>> + Unpin, E: std::fmt::Display {
    for _ in 0..100 {
        job.check()?;
        match tokio::time::timeout(Duration::from_millis(300), stream.next()).await {
            Ok(None) => return Ok(None),
            Ok(Some(r)) => return Ok(Some(r.map_err(|e| format!("Connection lost: {e}")))),
            Err(_) => {}
        }
    }
    Ok(Some(Err("Download stalled: no data for 30 seconds. Check the internet connection and try again.".into())))
}

/// Eén deel ophalen en meteen op zijn plek in het bestand schrijven. Valt de verbinding weg, dan wacht hij
/// tot die terug is en gaat verder waar hij was. `urls` = het adres na doorverwijzen en het oorspronkelijke adres.
async fn fetch_piece(job: &Job, client: &reqwest::Client, urls: &[String; 2], idx: usize, pieces: &Pieces, w: &mut tokio::io::BufWriter<tokio::fs::File>, got: &AtomicU64) -> Result<(), String> {
    use tokio::io::AsyncSeekExt;
    let begin = idx as u64 * PIECE;
    let to = (begin + PIECE).min(pieces.total) - 1;
    let want = to - begin + 1;
    let mut n = pieces.done[idx].load(Ordering::Relaxed);
    let mut patience = Patience::default();
    let mut refused = 0usize;
    while n < want {
        let from = begin + n;
        // Geweigerd: het doorverwezen adres kan verlopen zijn, dus dan om en om het oorspronkelijke
        let err = match send(job, client.get(&urls[refused % 2]).header(reqwest::header::RANGE, format!("bytes={from}-{to}"))).await? {
            Ok(r) if r.status() != reqwest::StatusCode::PARTIAL_CONTENT => { refused += 1; "Download was interrupted and the server cannot resume it. Try again.".into() }
            Err(e) => { if !is_net(&e) { refused += 1; } e }
            Ok(r) => {
                w.seek(std::io::SeekFrom::Start(from)).await.map_err(|e| format!("Write failed: {e}"))?;
                let mut stream = r.bytes_stream();
                let mut err = String::from("Download ended too early: the file is incomplete. Try again.");
                while let Some(c) = next_chunk(job, &mut stream).await? {
                    let c = match c { Ok(c) => c, Err(e) => { err = e; break } };
                    if n + c.len() as u64 > want { return Err("Download size does not match: the file is incomplete. Try again.".into()); }
                    w.write_all(&c).await.map_err(|e| format!("Write failed: {e}"))?;
                    n += c.len() as u64;
                    got.fetch_add(c.len() as u64, Ordering::Relaxed);
                    patience.reset(job);
                }
                // Wat binnen is staat vast; een volgende poging begint daarna
                w.flush().await.map_err(|e| format!("Write failed: {e}"))?;
                pieces.done[idx].store(n, Ordering::Relaxed);
                if n == want { return Ok(()); }
                err
            }
        };
        if refused >= 6 { return Err(err); }
        patience.wait(job, err).await?;
    }
    Ok(())
}

/// Bij een fout: of het halve bestand bewaard is om later mee verder te gaan.
type Half = (String, bool);

/// Downloadt in delen over meerdere verbindingen tegelijk; elk deel gaat direct naar zijn plek in het bestand.
async fn download_parallel(job: &Arc<Job>, client: &reqwest::Client, urls: [&str; 2], total: u64, part: &Path, on_progress: &mut impl FnMut(u64, u64), on_note: &mut impl FnMut(String)) -> Result<(), Half> {
    use std::sync::atomic::{AtomicBool, AtomicUsize};
    let count = total.div_ceil(PIECE) as usize;
    let pieces = match job.take_part(part, total) {
        Some(p) => p,
        None => {
            let f = std::fs::File::create(part).map_err(|e| (e.to_string(), false))?;
            f.set_len(total).map_err(|e| (format!("Not enough space on this PC? {e}"), false))?;
            Arc::new(Pieces { total, done: (0..count).map(|_| AtomicU64::new(0)).collect() })
        }
    };
    let next = Arc::new(AtomicUsize::new(0));
    let got = Arc::new(AtomicU64::new(pieces.done.iter().map(|d| d.load(Ordering::Relaxed)).sum()));
    let stop = Arc::new(AtomicBool::new(false));
    let urls = Arc::new(urls.map(String::from));
    let mut workers = tokio::task::JoinSet::new();
    for _ in 0..CONNS.min(count) {
        let (job, client, urls, next, got, stop, part, pieces) = (job.clone(), client.clone(), urls.clone(), next.clone(), got.clone(), stop.clone(), part.to_path_buf(), pieces.clone());
        workers.spawn(async move {
            let f = tokio::fs::OpenOptions::new().write(true).open(&part).await.map_err(|e| e.to_string())?;
            let mut w = tokio::io::BufWriter::with_capacity(WBUF, f);
            loop {
                if stop.load(Ordering::Relaxed) { return Ok(()); }
                let idx = next.fetch_add(1, Ordering::Relaxed);
                if idx >= count { return Ok(()); }
                fetch_piece(&job, &client, &urls, idx, &pieces, &mut w, &got).await.inspect_err(|_| stop.store(true, Ordering::Relaxed))?;
            }
        });
    }
    let mut tick = tokio::time::interval(TICK);
    let mut err: Option<String> = None;
    let (mut seen, mut moved, mut noted) = (0, std::time::Instant::now(), false);
    loop {
        tokio::select! {
            r = workers.join_next() => match r {
                None => break,
                Some(Ok(Ok(()))) => {}
                Some(Ok(Err(e))) => { err.get_or_insert(e); }
                Some(Err(e)) => { err.get_or_insert(e.to_string()); stop.store(true, Ordering::Relaxed); }
            },
            _ = tick.tick() => {
                let g = got.load(Ordering::Relaxed);
                if g != seen { seen = g; moved = std::time::Instant::now(); if noted { noted = false; on_note(String::new()); } }
                else if !noted && job.waiting() && moved.elapsed() > Duration::from_secs(2) { noted = true; on_note(WAITING.into()); }
                on_progress(g.min(total), total);
            },
        }
    }
    job.check().map_err(|e| (e, false))?;
    if let Some(e) = err { let keep = is_net(&e) && job.keep_part(part, pieces); return Err((e, keep)); }
    if got.load(Ordering::Relaxed) != total { return Err(("Download size does not match: the file is incomplete. Try again.".into(), false)); }
    on_progress(total, total);
    Ok(())
}

/// Downloadt over één verbinding (server kan geen delen leveren, of een klein bestand), met hervatten via Range.
/// Een afgebroken bestand mag nooit als "klaar" gelden (beschadigde ISO = stick die niet start).
async fn download_single(job: &Job, client: &reqwest::Client, url: &str, first: Option<reqwest::Response>, part: &Path, on_progress: &mut impl FnMut(u64, u64), on_note: &mut impl FnMut(String)) -> Result<(), Half> {
    single(job, client, url, first, part, on_progress, on_note).await.map_err(|e| (e, false))
}

async fn single(job: &Job, client: &reqwest::Client, url: &str, mut first: Option<reqwest::Response>, part: &Path, on_progress: &mut impl FnMut(u64, u64), on_note: &mut impl FnMut(String)) -> Result<(), String> {
    use tokio::io::AsyncSeekExt;
    let f = tokio::fs::File::create(part).await.map_err(|e| e.to_string())?;
    let mut w = tokio::io::BufWriter::with_capacity(WBUF, f);
    let mut done: u64 = 0;
    let mut total: u64 = 0;
    let mut last = std::time::Instant::now();
    let mut patience = Patience::default();
    // Hoe vaak de server weigerde of weer vooraan wilde beginnen
    let mut refused = 0;
    loop {
        let resp = match first.take() {
            Some(r) => Ok(r),
            None => {
                let mut req = client.get(url);
                if done > 0 { req = req.header(reqwest::header::RANGE, format!("bytes={done}-")); }
                send(job, req).await?
            }
        };
        let err = match resp {
            Err(e) => { if !is_net(&e) { refused += 1; } e }
            Ok(resp) => {
                if done > 0 && resp.status() != reqwest::StatusCode::PARTIAL_CONTENT {
                    // Verdergaan kan hier niet: opnieuw vanaf het begin
                    refused += 1;
                    w.seek(std::io::SeekFrom::Start(0)).await.map_err(|e| format!("Write failed: {e}"))?;
                    w.get_mut().set_len(0).await.map_err(|e| format!("Write failed: {e}"))?;
                    done = 0;
                }
                if done == 0 { total = resp.content_length().unwrap_or(0); }
                let mut stream = resp.bytes_stream();
                let mut broken: Option<String> = None;
                while let Some(c) = next_chunk(job, &mut stream).await? {
                    let c = match c { Ok(c) => c, Err(e) => { broken = Some(e); break } };
                    w.write_all(&c).await.map_err(|e| format!("Write failed: {e}"))?;
                    done += c.len() as u64;
                    patience.reset(job);
                    if last.elapsed() >= TICK { last = std::time::Instant::now(); on_progress(done, total); }
                }
                if broken.is_none() && (total == 0 || done >= total) { break; }
                broken.unwrap_or_else(|| "Download ended too early: the file is incomplete. Try again.".into())
            }
        };
        if refused >= 4 { return Err(err); }
        if is_net(&err) { on_note(WAITING.into()); }
        patience.wait(job, err).await?;
        on_note(String::new());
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
    let job = job::current();
    loop {
        if let Err(e) = job.check() { drop(w); let _ = tokio::fs::remove_file(dest).await; return Err(e); }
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
    fn files_go_where_chosen() {
        let d = std::env::temp_dir().join(format!("flashr-save-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for f in ["a.csv", "a-2.csv", "b.csv"] { std::fs::write(d.join(f), "x").unwrap(); }
        let names = |c: &str, n| super::save_paths(&d.join(c), "csv", n).iter().map(|p| p.strip_prefix(&d).unwrap().to_string_lossy().to_string()).collect::<Vec<_>>();
        assert_eq!(names("a.csv", 1), ["a.csv"]);
        assert_eq!(names("a.csv", 3), ["a.csv", "a-3.csv", "a-4.csv"]);
        assert_eq!(names("new.CSV", 1), ["new.CSV"]);
        assert_eq!(names("b", 1), ["b-2.csv"], "zonder .csv vroeg het venster niet of b.csv weg mag");
        std::fs::remove_dir_all(&d).unwrap();
    }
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
            super::unpack(&d.join(f), &d.join("out"), &Default::default()).unwrap();
            assert!(std::fs::read(d.join("out")).unwrap() == want, "{f}");
        }
        std::fs::remove_dir_all(&d).unwrap();
    }
}
