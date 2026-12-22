//! De boot-motor (Ventoy, GPLv3). Flashr downloadt de officiële release,
//! controleert de checksum en stuurt hem aan via de commandline.
//! De gebruiker ziet hier niets van.

use crate::catalog::Engine;
use std::path::{Path, PathBuf};

#[cfg_attr(not(windows), allow(dead_code))]
pub struct InstallOptions {
    pub gpt: bool,
    pub secure_boot: bool,
    /// "exfat" (standaard), "ntfs" of "fat32"
    pub filesystem: String,
    /// Ruimte in MB die aan het eind van de stick vrij blijft (0 = niets)
    pub reserve_mb: u32,
    /// Installeren zonder bestaande bestanden te wissen
    pub keep_data: bool,
    /// Alleen de motor bijwerken (Ventoy-update); bestanden blijven staan
    pub update: bool,
}

/// Haalt de motor op (of gebruikt de cache) en geeft de map met het installatieprogramma terug.
pub async fn ensure(engine: &Engine, cache: &Path, on_progress: impl FnMut(u64, u64)) -> Result<PathBuf, String> {
    #[cfg(windows)]
    let dl = &engine.windows;
    #[cfg(not(windows))]
    let dl = &engine.linux;

    let dir = cache.join("engine");
    let archive = dir.join(&dl.file);
    crate::util::download_verified(&dl.url, &dl.sha256, &archive, on_progress).await?;
    // Veiligheid: de cache is schrijfbaar voor de gewone gebruiker, de motor draait als beheerder.
    // Daarom nooit een eerder uitgepakte map gebruiken: elke keer opnieuw controleren en uitpakken
    // op een plek die alleen de beheerder kan wijzigen (Windows), of in root-context (Linux, zie install).
    #[cfg(windows)]
    {
        let (archive2, sha, version) = (archive.clone(), dl.sha256.clone(), engine.version.clone());
        return tokio::task::spawn_blocking(move || extract_private(&archive2, &sha, &version)).await.map_err(|e| e.to_string())?;
    }
    #[cfg(not(windows))]
    {
        let _ = &engine.version;
        Ok(archive)
    }
}

/// Windows: archief in het geheugen controleren en uitpakken in een nieuwe map onder %SystemRoot%\Temp
/// (gewone gebruikers kunnen daar andermans bestanden niet wijzigen).
#[cfg(windows)]
fn extract_private(archive: &Path, sha: &str, version: &str) -> Result<PathBuf, String> {
    use sha2::{Digest, Sha256};
    let bytes = std::fs::read(archive).map_err(|e| e.to_string())?;
    if !hex::encode(Sha256::digest(&bytes)).eq_ignore_ascii_case(sha) {
        let _ = std::fs::remove_file(archive);
        return Err("The Flashr engine did not pass the checksum. Try again.".into());
    }
    let base = std::env::var("SystemRoot").map(|r| PathBuf::from(r).join("Temp")).unwrap_or_else(|_| std::env::temp_dir());
    // Oude uitgepakte motoren opruimen
    if let Ok(rd) = std::fs::read_dir(&base) {
        for e in rd.flatten() {
            // Alleen oude mappen (ouder dan een dag): een andere stick kan nu tegelijk bezig zijn
            let old = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|d| d.as_secs() > 86_400);
            if old && e.file_name().to_string_lossy().starts_with("flashr-engine-") { let _ = std::fs::remove_dir_all(e.path()); }
        }
    }
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let into = base.join(format!("flashr-engine-{}-{stamp}", std::process::id()));
    std::fs::create_dir(&into).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
    z.extract(&into).map_err(|e| format!("Unpacking failed: {e}"))?;
    let target = into.join(format!("ventoy-{version}"));
    if !target.join("Ventoy2Disk.exe").exists() { return Err("The Flashr engine could not be unpacked.".into()); }
    Ok(target)
}

/// Zet de motor op de stick. Dit WIST de stick.
#[cfg(windows)]
pub async fn install(dir: &Path, disk_id: &str, opts: &InstallOptions, mut on_percent: impl FnMut(f64)) -> Result<(), String> {
    use std::time::Duration;
    let exe = dir.join("Ventoy2Disk.exe");
    if !exe.exists() {
        return Err("The engine installer is missing.".into());
    }
    for f in ["cli_done.txt", "cli_percent.txt", "cli_log.txt"] {
        let _ = std::fs::remove_file(dir.join(f));
    }
    let mut args = vec!["VTOYCLI".to_string(), if opts.update { "/U" } else { "/I" }.into(), format!("/PhyDrive:{disk_id}")];
    if opts.gpt && !opts.update {
        args.push("/GPT".into());
    }
    if !opts.secure_boot && !opts.update {
        args.push("/NOSB".into());
    }
    if !opts.update { match opts.filesystem.as_str() {
        "ntfs" => args.push("/FS:NTFS".into()),
        "fat32" => args.push("/FS:FAT32".into()),
        _ => args.push("/FS:EXFAT".into()),
    } }
    if opts.reserve_mb > 0 && !opts.keep_data && !opts.update {
        args.push(format!("/R:{}", opts.reserve_mb));
    }
    if opts.keep_data && !opts.update {
        args.push("/NonDest".into());
    }
    let mut child = tokio::process::Command::new(&exe)
        .args(&args)
        .current_dir(dir)
        .creation_flags(crate::util::CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("Could not start (is Flashr running as administrator?): {e}"))?;

    loop {
        if let Ok(p) = std::fs::read_to_string(dir.join("cli_percent.txt")) {
            if let Ok(v) = p.trim().parse::<f64>() {
                on_percent(v / 100.0);
            }
        }
        if let Ok(Some(_)) = child.try_wait() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(400)).await;
    }
    // Het resultaat staat in cli_done.txt: 0 = gelukt, 1 = mislukt.
    for _ in 0..20 {
        if let Ok(done) = std::fs::read_to_string(dir.join("cli_done.txt")) {
            if done.trim() == "0" {
                on_percent(1.0);
                return Ok(());
            }
            let log = std::fs::read_to_string(dir.join("cli_log.txt")).unwrap_or_default();
            let tail: Vec<&str> = log.lines().rev().take(6).collect();
            return Err(format!(
                "The stick could not be prepared.\n{}",
                tail.into_iter().rev().collect::<Vec<_>>().join("\n")
            ));
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    Err("The stick could not be prepared (no result received).".into())
}

/// Linux: Ventoy2Disk.sh via pkexec (vraagt om het beheerderswachtwoord).
#[cfg(target_os = "linux")]
pub async fn install(dir: &Path, disk_id: &str, opts: &InstallOptions, mut on_percent: impl FnMut(f64)) -> Result<(), String> {
    use tokio::io::AsyncWriteExt;
    if !disk_id.starts_with("/dev/") || disk_id.contains(|c: char| c.is_whitespace() || c == '\'') {
        return Err("Unknown disk.".into());
    }
    // 1. `dir` is hier het gecontroleerde archief. Het wordt in root-context opnieuw gecontroleerd
    //    en uitgepakt in een eigen tijdelijke map van root, zodat niemand het tussendoor kan wijzigen.
    let sha = crate::catalog::load().engine.linux.sha256;
    if !(sha.len() == 64 && sha.chars().all(|c| c.is_ascii_hexdigit())) { return Err("No engine checksum known.".into()); }
    // 2. Partities van de stick loskoppelen; Ventoy weigert een gekoppelde stick.
    crate::disks::unmount_all(disk_id).await?;
    // 3. Ventoy2Disk.sh in zijn eigen map draaien, als root via pkexec.
    let mut flags = vec![if opts.update { "-u" } else if opts.keep_data { "-i" } else { "-I" }.to_string()];
    if opts.keep_data { flags.push("-n".into()); }
    if opts.update {} else if opts.reserve_mb > 0 { flags.push("-r".into()); flags.push(opts.reserve_mb.to_string()); }
    if opts.gpt && !opts.update { flags.push("-g".into()); }
    if !opts.update { flags.push(if opts.secure_boot { "-s" } else { "-S" }.into()); }
    // In Bestanden heet de stick "Flashr" in plaats van "Ventoy"
    if !opts.keep_data && !opts.update { flags.push("-L".into()); flags.push("Flashr".into()); }
    let script = format!(
        "t=$(mktemp -d) || exit 1; trap 'rm -rf \"$t\"' EXIT; cp -- \"$1\" \"$t/engine.tar.gz\" || exit 1; \
         echo \"$2  $t/engine.tar.gz\" | sha256sum -c --quiet - || exit 3; tar -xzf \"$t/engine.tar.gz\" -C \"$t\" || exit 1; \
         cd \"$t\"/ventoy-* || exit 1; chmod -R u+x .; bash ./Ventoy2Disk.sh {} \"$3\"",
        flags.join(" ")
    );
    let archive = dir.to_string_lossy().to_string();
    on_percent(0.1);
    let mut child = tokio::process::Command::new("pkexec")
        .args(["bash", "-c", &script, "flashr", &archive, &sha, disk_id])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("Could not ask for administrator rights (pkexec): {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(b"y\ny\ny\n").await;
    }
    let out = child.wait_with_output().await.map_err(|e| e.to_string())?;
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    let clean: String = {
        let mut o = String::new(); let mut esc = false;
        for c in text.chars() { if c == '\x1b' { esc = true; } else if esc { if c.is_ascii_alphabetic() { esc = false; } } else { o.push(c); } }
        o
    };
    let tail: Vec<&str> = clean.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let tail = tail[tail.len().saturating_sub(8)..].join("\n");
    match out.status.code() {
        Some(126) | Some(127) => return Err("Administrator rights were not given, so the stick was not changed.".into()),
        Some(3) => return Err("The Flashr engine did not pass the checksum, so the stick was not changed. Try again.".into()),
        Some(0) => {}
        _ => return Err(format!("The stick could not be prepared.\n{tail}")),
    }
    if clean.to_lowercase().contains("fail") && !clean.to_lowercase().contains("success") {
        return Err(format!("The stick could not be prepared.\n{tail}"));
    }
    on_percent(0.9);
    // 4. Nieuwe partitie weer koppelen zodat Flashr er bestanden op kan zetten.
    for _ in 0..15 {
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        if let Some(part) = crate::disks::data_partition(disk_id).await {
            let o = tokio::process::Command::new("udisksctl").args(["mount", "--no-user-interaction", "-b", &part]).output().await;
            if o.map(|o| o.status.success() || String::from_utf8_lossy(&o.stderr).contains("AlreadyMounted")).unwrap_or(false) { break; }
        }
    }
    on_percent(1.0);
    Ok(())
}

#[cfg(not(any(windows, target_os = "linux")))]
pub async fn install(_: &Path, _: &str, _: &InstallOptions, _: impl FnMut(f64)) -> Result<(), String> {
    Err("This operating system is not supported yet.".into())
}
