//! De boot-motor (Ventoy, GPLv3). Flashr downloadt de officiële release, controleert de checksum en zet
//! de ongewijzigde opstartbestanden daaruit zelf op de stick (stick/). Er wordt niets van uitgevoerd.
//! De gebruiker ziet hier niets van.

use crate::catalog::Engine;
use crate::stick::Order;
use std::path::{Path, PathBuf};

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

fn download(engine: &Engine) -> &crate::catalog::Download {
    if cfg!(windows) { &engine.windows } else { &engine.linux }
}

/// Haalt de motor op (of gebruikt de cache) en geeft het archief terug. De checksum wordt bij het
/// inrichten nog eens gecontroleerd, want de cache is schrijfbaar voor de gewone gebruiker.
pub async fn ensure(engine: &Engine, cache: &Path, on_progress: impl FnMut(u64, u64)) -> Result<PathBuf, String> {
    let dl = download(engine);
    let archive = cache.join("engine").join(&dl.file);
    crate::util::download_verified(&dl.url, &dl.sha256, &archive, on_progress).await?;
    Ok(archive)
}

fn order(archive: &Path, disk_id: &str, o: &InstallOptions) -> Order {
    // Een schone stick met Secure Boot krijgt een startdeel (zie secure.rs). Partitie 1 is dan NTFS: Ubuntu leest bij het
    // opstarten geen exFAT.
    let start = o.secure_boot && !o.keep_data && !o.update;
    Order {
        start,
        disk: disk_id.into(),
        archive: archive.to_string_lossy().into(),
        sha: download(&crate::catalog::load().engine).sha256.clone(),
        op: if o.update { "update" } else if o.keep_data { "keep" } else { "fresh" }.into(),
        gpt: o.gpt,
        // Bijwerken zet Secure Boot-ondersteuning altijd aan, net als het installatieprogramma van Ventoy
        secure_boot: o.secure_boot || o.update,
        fs: if start && o.filesystem != "fat32" { "ntfs".into() } else { o.filesystem.clone() },
        reserve_mb: if o.keep_data || o.update { 0 } else { o.reserve_mb },
        label: "Flashr".into(),
        serial: None,
    }
}

/// Zet de motor op de stick. Dit WIST de stick (behalve met keep_data of update).
#[cfg(windows)]
pub async fn install(archive: &Path, disk_id: &str, opts: &InstallOptions, on_percent: impl FnMut(f64)) -> Result<(), String> {
    crate::stick::windows::run(order(archive, disk_id, opts), on_percent).await
}

/// Linux: Flashr start zichzelf als root via pkexec (vraagt om het beheerderswachtwoord).
#[cfg(target_os = "linux")]
pub async fn install(archive: &Path, disk_id: &str, opts: &InstallOptions, mut on_percent: impl FnMut(f64)) -> Result<(), String> {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
    if !disk_id.starts_with("/dev/") || disk_id.contains(|c: char| c.is_whitespace() || c == '\'') {
        return Err("Unknown disk.".into());
    }
    crate::disks::unmount_all(disk_id).await?;
    let exe = match std::env::var_os("APPIMAGE") { Some(a) => PathBuf::from(a), None => std::env::current_exe().map_err(|e| e.to_string())? };
    let mut child = tokio::process::Command::new("pkexec")
        .arg(&exe).arg("--stick")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("Could not ask for administrator rights (pkexec): {e}"))?;
    let task = serde_json::to_string(&order(archive, disk_id, opts)).map_err(|e| e.to_string())?;
    let mut stdin = child.stdin.take().ok_or("internal")?;
    let _ = stdin.write_all(format!("{task}\n").as_bytes()).await;
    let mut lines = tokio::io::BufReader::new(child.stdout.take().ok_or("internal")?).lines();
    let mut done = Err("The stick could not be prepared (no result received).".to_string());
    while let Ok(Some(l)) = lines.next_line().await {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&l) else { continue };
        if let Some(p) = v["p"].as_f64() { on_percent(p * 0.9); }
        if let Some(e) = v["error"].as_str() { done = Err(e.to_string()); }
        if v["ok"] == true { done = Ok(()); }
    }
    let st = child.wait().await.map_err(|e| e.to_string())?;
    if matches!(st.code(), Some(126) | Some(127)) { return Err("Administrator rights were not given, so the stick was not changed.".into()); }
    done?;
    // Nieuwe partitie weer koppelen zodat Flashr er bestanden op kan zetten.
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
