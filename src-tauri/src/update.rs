//! Updates bij het opstarten: nieuwe catalogus en nieuwe Flashr-versie.
//! Alles via https vanaf flashr.compassbytes.com (terugval compassbytes.com/flashr); de app-download wordt gecontroleerd met de SHA-256 uit version.json.
//! Geen internet of trage server: Flashr start gewoon door (korte time-outs).
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter};

pub const VERSION_URL: &str = "https://flashr.compassbytes.com/version.json";
/// Oude plek, alleen als terugval.
pub const VERSION_URL_OLD: &str = "https://compassbytes.com/flashr/version.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
    #[serde(default)]
    pub notes: String,
    pub url: String,
    pub sha256: String,
    pub file: String,
    /// Portable versie: niet zelf installeren, maar de downloadpagina openen.
    #[serde(default)]
    pub portable: bool,
    #[serde(default)]
    pub page: String,
    /// Update-notities per taal (2-3 korte regels), uit version.json "notesI18n"; EN is de terugval.
    #[serde(default)]
    pub notes_i18n: std::collections::HashMap<String, Vec<String>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupResult { pub catalog: &'static str, pub update: Option<UpdateInfo> }

/// Hoe Flashr op Linux geïnstalleerd is: AppImage, .deb (Ubuntu/Mint/Debian) of .rpm (Fedora/openSUSE).
#[allow(dead_code)]
fn linux_kind() -> &'static str {
    if std::env::var_os("APPIMAGE").is_some() { return "appimage"; }
    let deb = std::process::Command::new("dpkg").args(["-s", "flashr"]).output().map(|o| o.status.success()).unwrap_or(false);
    if deb { "deb" } else { "linux" }
}

/// Windows: geïnstalleerd via de installer (uninstall.exe staat naast Flashr). Anders = portable exe.
/// (Vroeger keek dit naar een map "flashr-data"; de losse portable exe heeft die niet, en kreeg dan de installer.)
fn installed_windows() -> bool {
    std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("uninstall.exe").exists())).unwrap_or(false)
}

/// Pad van het eigen programma (zonder " (deleted)" na een upgrade op Linux).
fn own_exe() -> Option<std::path::PathBuf> {
    let e = std::env::current_exe().ok()?;
    let s = e.to_string_lossy();
    Some(std::path::PathBuf::from(s.strip_suffix(" (deleted)").unwrap_or(&s).to_string()))
}

/// Oude kopie van een vervangen portable exe opruimen (bij het opstarten).
pub fn cleanup_old() {
    // De oude versie kan nog heel even draaien: een paar keer proberen
    let Some(old) = own_exe().map(|e| old_path(&e)) else { return };
    if !old.exists() { return; }
    std::thread::spawn(move || for _ in 0..15 {
        if std::fs::remove_file(&old).is_ok() || !old.exists() { break; }
        std::thread::sleep(std::time::Duration::from_secs(2));
    });
}
fn old_path(e: &std::path::Path) -> std::path::PathBuf { let mut o = e.as_os_str().to_os_string(); o.push(".old"); o.into() }

/// Portable (exe of AppImage): nieuwe versie op de plek van de oude zetten en opnieuw starten.
fn replace_self(app: &AppHandle, new: &std::path::Path) -> Result<String, String> {
    let target = if cfg!(windows) { own_exe() } else { std::env::var_os("APPIMAGE").map(std::path::PathBuf::from) }
        .ok_or("Could not find Flashr itself.")?;
    let old = old_path(&target);
    let _ = std::fs::remove_file(&old);
    // Een draaiend programma mag hernoemd worden (ook op Windows), daarna komt de nieuwe op zijn plek
    std::fs::rename(&target, &old).map_err(|e| format!("Could not replace Flashr ({e}). Is the folder read-only?"))?;
    if let Err(e) = std::fs::copy(new, &target) {
        let _ = std::fs::rename(&old, &target);
        return Err(format!("Could not replace Flashr ({e})."));
    }
    #[cfg(unix)]
    { use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o755)); }
    let _ = std::fs::remove_file(new);
    restart(app, &target)
}

/// Nieuwe versie starten en deze afsluiten.
fn restart(app: &AppHandle, exe: &std::path::Path) -> Result<String, String> {
    std::process::Command::new(exe).spawn().map_err(|e| format!("The update is installed, but Flashr could not restart ({e}). Open it again yourself."))?;
    let h = app.clone();
    tauri::async_runtime::spawn(async move { tokio::time::sleep(std::time::Duration::from_millis(300)).await; h.exit(0); });
    Ok("restarting".into())
}

/// Update loopt (opstartscherm wacht hierop).
pub static UPDATING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

static PENDING: Mutex<Option<UpdateInfo>> = Mutex::new(None);

fn newer(a: &str, b: &str) -> bool {
    let p = |s: &str| s.split(['.', '-']).map(|x| x.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
    p(a) > p(b)
}

async fn check_app() -> Option<UpdateInfo> {
    let client = reqwest::Client::builder().timeout(std::time::Duration::from_secs(5)).build().ok()?;
    let mut v = serde_json::Value::Null;
    for u in [VERSION_URL, VERSION_URL_OLD] {
        if let Some(j) = async { client.get(u).send().await.ok()?.error_for_status().ok()?.text().await.ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) }.await {
            if j["version"].is_string() { v = j; break; }
        }
    }
    let version = v["version"].as_str()?.to_string();
    if !newer(&version, env!("CARGO_PKG_VERSION")) { return None; }
    let key = if cfg!(windows) { if installed_windows() { "windows" } else { "portable" } } else { linux_kind() };
    let d = &v[key];
    let url = d["url"].as_str()?.to_string();
    let sha256 = d["sha256"].as_str()?.to_lowercase();
    let file = d["file"].as_str()?.to_string();
    let ok = url.starts_with("https://") && sha256.len() == 64 && sha256.chars().all(|c| c.is_ascii_hexdigit())
        && !file.contains(['/', '\\']) && !file.contains("..");
    if !ok { return None; }
    Some(UpdateInfo {
        version, notes: v["notes"].as_str().unwrap_or_default().to_string(), url, sha256, file,
        notes_i18n: v["notesI18n"].as_object().map(|o| o.iter().filter_map(|(k, l)| {
            let lines: Vec<String> = l.as_array()?.iter().filter_map(|x| x.as_str()).take(3).map(|x| x.chars().take(160).collect()).collect();
            (!lines.is_empty() && k.len() <= 5).then(|| (k.clone(), lines))
        }).collect()).unwrap_or_default(),
        portable: key == "portable" || key == "appimage", page: v["page"].as_str().unwrap_or("https://flashr.compassbytes.com").to_string(),
    })
}

/// Opstartscherm: alleen controleren als de gebruiker dat niet heeft uitgezet.
pub async fn startup(app: &AppHandle) -> StartupResult {
    if !crate::builder::auto_update(app) {
        // Geen verbinding maken, wel de laatst opgehaalde catalogus gebruiken
        if let Ok(d) = crate::builder::data_dir(app) { crate::catalog::set_cache(&d); }
        return StartupResult { catalog: "off", update: None };
    }
    check(app).await
}

/// Catalogus en app tegelijk controleren, maximaal ~6 seconden. Ook voor "Nu controleren" in Over Flashr.
pub async fn check(app: &AppHandle) -> StartupResult {
    let data = crate::builder::data_dir(app).ok();
    let cat = async { match data { Some(d) => crate::catalog::refresh_now(d).await, None => "offline" } };
    let work = async { tokio::join!(cat, check_app()) };
    let (catalog, update) = tokio::time::timeout(std::time::Duration::from_secs(6), work).await.unwrap_or(("offline", None));
    *PENDING.lock().unwrap() = update.clone();
    StartupResult { catalog, update }
}

pub fn pending() -> Option<UpdateInfo> { PENDING.lock().unwrap().clone() }

/// Nieuwe versie downloaden, controleren en installeren.
/// Windows: installer starten en Flashr sluiten. Linux: rpm installeren met beheerdersrechten.
pub async fn install(app: AppHandle) -> Result<String, String> {
    let info = pending().ok_or("No update available.")?;
    // Nooit twee keer tegelijk (opstartscherm en knop)
    static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if BUSY.swap(true, std::sync::atomic::Ordering::SeqCst) { return Err("The update is already being installed.".into()); }
    struct Free; impl Drop for Free { fn drop(&mut self) { BUSY.store(false, std::sync::atomic::Ordering::SeqCst); } }
    let _free = Free;
    UPDATING.store(true, std::sync::atomic::Ordering::SeqCst);
    struct Done; impl Drop for Done { fn drop(&mut self) { UPDATING.store(false, std::sync::atomic::Ordering::SeqCst); } }
    let _done = Done;
    crate::util::STOP.store(false, std::sync::atomic::Ordering::Relaxed);
    let dest = crate::builder::cache_dir(&app)?.join("updates").join(&info.file);
    let mut last = std::time::Instant::now();
    let a2 = app.clone();
    crate::util::download_verified_noted(&info.url, &info.sha256, &dest, |d, t| {
        if t > 0 && last.elapsed().as_millis() > 300 {
            last = std::time::Instant::now();
            let _ = app.emit("app-update", d as f64 / t as f64);
        }
    }, move |n| { let _ = a2.emit("app-update-note", n); }).await?;
    if info.portable { return replace_self(&app, &dest); }
    #[cfg(windows)]
    {
        // Zonder wizard: alleen een voortgangsvenster (/P), als update (/UPDATE), daarna Flashr weer starten (/R).
        // Flashr sluit meteen, zodat de installer het programma kan vervangen.
        std::process::Command::new(&dest).args(["/P", "/UPDATE", "/R"]).spawn().map_err(|e| format!("Could not start the installer: {e}"))?;
        let h = app.clone();
        tauri::async_runtime::spawn(async move { tokio::time::sleep(std::time::Duration::from_millis(200)).await; h.exit(0); });
        Ok("installer".into())
    }
    #[cfg(target_os = "linux")]
    {
        let p = dest.to_string_lossy().to_string();
        let st = tokio::process::Command::new("pkexec")
            // Veiligheid: in root-context kopiëren naar een eigen map van root en daar opnieuw de SHA-256
            // controleren, zodat het bestand tussen controle en installatie niet verwisseld kan worden.
            .args(["sh", "-c", "t=$(mktemp -d) || exit 1; trap 'rm -rf \"$t\"' EXIT; f=\"$t/$3\"; cp -- \"$1\" \"$f\" || exit 1; \
                   echo \"$2  $f\" | sha256sum -c --quiet - || exit 3; \
                   case \"$f\" in *.deb) apt-get install -y \"$f\" || dpkg -i \"$f\";; *) if command -v dnf >/dev/null; then dnf install -y \"$f\"; elif command -v zypper >/dev/null; then zypper --non-interactive install --allow-unsigned-rpm \"$f\"; else rpm -U --force \"$f\"; fi;; esac",
                   "sh", &p, &info.sha256, &info.file])
            .output().await.map_err(|e| format!("Could not ask for administrator rights (pkexec): {e}"))?;
        // Laatste regels van dnf/apt meegeven, zodat een mislukte update altijd een duidelijke reden heeft
        let why: String = String::from_utf8_lossy(&st.stderr).lines().filter(|l| !l.trim().is_empty()).rev().take(3).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join(" · ");
        let st = st.status;
        match st.code() {
            Some(0) => match own_exe() { Some(e) => restart(&app, &e).or(Ok("restart".into())), None => Ok("restart".into()) },
            Some(126) | Some(127) => Err("Administrator rights were not given.".into()),
            Some(3) => Err("The update did not pass the checksum and was not installed.".into()),
            _ => Err(if why.is_empty() { "The update could not be installed.".into() } else { format!("The update could not be installed: {why}") }),
        }
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    { Err("Not available on this system yet.".into()) }
}
