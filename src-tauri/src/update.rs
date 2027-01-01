//! Updates bij het opstarten: nieuwe catalogus en nieuwe Flashr-versie.
//! Alles via https vanaf GitHub (nieuwste release en de catalogus in de repo); version.json is ondertekend met onze eigen sleutel,
//! en de app-download wordt gecontroleerd met de SHA-256 die daarin staat. Zonder kloppende handtekening wordt er niets geïnstalleerd.
//! Geen internet of trage server: Flashr start gewoon door (korte time-outs).
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter};

/// Hoort bij de nieuwste gepubliceerde release; concepten en pre-releases tellen niet mee.
pub const VERSION_URL: &str = "https://github.com/compassbytes/Flashr/releases/latest/download/version.json";
/// Ed25519-handtekening (128 hex-tekens) over de letterlijke inhoud van version.json.
const SIG_URL: &str = "https://github.com/compassbytes/Flashr/releases/latest/download/version.json.sig";
/// Openbare sleutels waarmee een release ondertekend mag zijn: één per regel, # is commentaar.
/// Een nieuwe sleutel eerst hier naast de oude zetten, pas een release later de oude weghalen.
const KEYS: &str = include_str!("../update-keys.txt");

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
pub struct StartupResult {
    pub catalog: &'static str,
    pub update: Option<UpdateInfo>,
    /// Is de versie echt nagekeken? Onwaar = geen antwoord gekregen, dus niet "alles is bijgewerkt" zeggen.
    pub checked: bool,
    /// Er is een nieuwere versie, maar de handtekening ontbreekt of klopt niet: het versienummer.
    pub blocked: Option<String>,
}

/// Waarom er geen antwoord op "is er een update?" is.
#[derive(Debug, PartialEq)]
enum NoUpdate {
    /// Geen (goed) antwoord gekregen, later opnieuw proberen.
    NoAnswer,
    /// Versie gevonden, maar niet door ons ondertekend.
    Blocked(String),
}

/// Hoe Flashr op Linux geïnstalleerd is: AppImage, .deb (Ubuntu/Mint/Debian) of .rpm (Fedora/openSUSE).
#[allow(dead_code)]
fn linux_kind() -> &'static str {
    if std::env::var_os("APPIMAGE").is_some() { return "appimage"; }
    let deb = std::process::Command::new("dpkg").args(["-s", "flashr"]).output().map(|o| o.status.success()).unwrap_or(false);
    if deb { "deb" } else { "linux" }
}

/// Windows: geïnstalleerd via de installer (uninstall.exe staat naast Flashr). Anders = portable exe.
/// (Niet naar een map "flashr-data" kijken: die kan ontbreken als de map alleen-lezen is.)
pub(crate) fn installed_windows() -> bool {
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
pub(crate) fn old_path(e: &std::path::Path) -> std::path::PathBuf { let mut o = e.as_os_str().to_os_string(); o.push(".old"); o.into() }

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
    // Start de nieuwe niet (bijvoorbeeld door Windows tegengehouden), dan komt de oude terug
    restart(app, &target).inspect_err(|_| {
        if std::fs::remove_file(&target).is_ok() { let _ = std::fs::rename(&old, &target); }
    })
}

/// Nieuwe versie starten en deze afsluiten.
fn restart(app: &AppHandle, exe: &std::path::Path) -> Result<String, String> {
    std::process::Command::new(exe).spawn().map_err(|e| format!("Flashr could not restart ({e}). Open it again yourself."))?;
    let h = app.clone();
    tauri::async_runtime::spawn(async move { tokio::time::sleep(std::time::Duration::from_millis(300)).await; h.exit(0); });
    Ok("restarting".into())
}

/// Smart App Control van Windows 11 houdt programma's zonder bekende uitgever tegen. Staat het aan, dan zou een nieuwe Flashr
/// na het bijwerken niet meer starten. Elke keer opnieuw gelezen: de gebruiker kan het tussendoor uitzetten.
pub fn smart_app_control() -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("reg").args(["query", r"HKLM\SYSTEM\CurrentControlSet\Control\CI\Policy", "/v", SAC_VALUE])
            .creation_flags(crate::util::CREATE_NO_WINDOW).output()
            .is_ok_and(|o| o.status.success() && sac_on(&String::from_utf8_lossy(&o.stdout)))
    }
    #[cfg(not(windows))]
    { false }
}
#[cfg(any(windows, test))]
const SAC_VALUE: &str = "VerifiedAndReputablePolicyState";
/// 0 = uit, 1 = aan, 2 = proefperiode (houdt niets tegen).
#[cfg(any(windows, test))]
fn sac_on(reg: &str) -> bool {
    reg.lines().any(|l| { let w: Vec<_> = l.split_whitespace().collect(); w.first() == Some(&SAC_VALUE) && w.last() == Some(&"0x1") })
}

/// Update loopt (opstartscherm wacht hierop).
pub static UPDATING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

static PENDING: Mutex<Option<UpdateInfo>> = Mutex::new(None);

fn newer(a: &str, b: &str) -> bool {
    let p = |s: &str| s.split(['.', '-']).map(|x| x.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
    p(a) > p(b)
}

/// Geen nieuwere versie = Ok(None). Een nieuwere versie telt alleen met een kloppende handtekening.
async fn check_app() -> Result<Option<UpdateInfo>, NoUpdate> {
    if crate::portable::TRIAL { return Ok(None); }
    let client = reqwest::Client::builder().user_agent(concat!("Flashr/", env!("CARGO_PKG_VERSION"))).timeout(std::time::Duration::from_secs(8)).build().map_err(|_| NoUpdate::NoAnswer)?;
    let text = fetch(&client, VERSION_URL).await?.ok_or(NoUpdate::NoAnswer)?;
    let Some(info) = parse_version(&text, env!("CARGO_PKG_VERSION")).map_err(|_| NoUpdate::NoAnswer)? else { return Ok(None) };
    let sig = fetch(&client, SIG_URL).await?.unwrap_or_default();
    if signed(&text, &sig, KEYS) { Ok(Some(info)) } else { Err(NoUpdate::Blocked(info.version)) }
}

/// Klein bestand ophalen; bij een haperende verbinding opnieuw proberen. None = het bestand bestaat niet (404).
async fn fetch(client: &reqwest::Client, url: &str) -> Result<Option<String>, NoUpdate> {
    for n in 0..3u64 {
        if n > 0 { tokio::time::sleep(std::time::Duration::from_millis(600 * n)).await; }
        let Ok(r) = client.get(url).header("Cache-Control", "no-cache").send().await else { continue };
        if r.status() == reqwest::StatusCode::NOT_FOUND { return Ok(None); }
        if !r.status().is_success() { continue; }
        if let Ok(t) = r.text().await { return Ok(Some(t)); }
    }
    Err(NoUpdate::NoAnswer)
}

/// Is deze tekst ondertekend met een van onze sleutels?
fn signed(text: &str, sig: &str, keys: &str) -> bool {
    let Ok(sig) = hex::decode(sig.trim()) else { return false };
    keys.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).any(|k| {
        hex::decode(k).is_ok_and(|k| ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, k).verify(text.as_bytes(), &sig).is_ok())
    })
}

fn parse_version(text: &str, own: &str) -> Result<Option<UpdateInfo>, ()> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|_| ())?;
    let version = v["version"].as_str().ok_or(())?.to_string();
    if !newer(&version, own) { return Ok(None); }
    let key = if cfg!(windows) { if installed_windows() { "windows" } else { "portable" } } else { linux_kind() };
    let d = &v[key];
    let url = d["url"].as_str().ok_or(())?.to_string();
    let sha256 = d["sha256"].as_str().ok_or(())?.to_lowercase();
    let file = d["file"].as_str().ok_or(())?.to_string();
    let ok = url.starts_with("https://") && sha256.len() == 64 && sha256.chars().all(|c| c.is_ascii_hexdigit())
        && !file.contains(['/', '\\']) && !file.contains("..");
    if !ok { return Err(()); }
    Ok(Some(UpdateInfo {
        version, notes: v["notes"].as_str().unwrap_or_default().to_string(), url, sha256, file,
        notes_i18n: v["notesI18n"].as_object().map(|o| o.iter().filter_map(|(k, l)| {
            let lines: Vec<String> = l.as_array()?.iter().filter_map(|x| x.as_str()).take(3).map(|x| x.chars().take(160).collect()).collect();
            (!lines.is_empty() && k.len() <= 5).then(|| (k.clone(), lines))
        }).collect()).unwrap_or_default(),
        portable: key == "portable" || key == "appimage", page: v["page"].as_str().unwrap_or("https://flashr.compassbytes.com").to_string(),
    }))
}

/// Opstartscherm: alleen controleren als de gebruiker dat niet heeft uitgezet.
pub async fn startup(app: &AppHandle) -> StartupResult {
    if !crate::builder::auto_update(app) {
        // Geen verbinding maken, wel de laatst opgehaalde catalogus gebruiken
        if let Ok(d) = crate::builder::data_dir(app) { crate::catalog::set_cache(&d); }
        return StartupResult { catalog: "off", update: None, checked: false, blocked: None };
    }
    check(app).await
}

/// Catalogus en app tegelijk controleren, bij het opstarten maximaal ~6 seconden.
pub async fn check(app: &AppHandle) -> StartupResult { check_within(app, 6).await }

/// "Nu controleren" in Over Flashr: iets meer geduld bij een trage verbinding.
pub async fn check_now(app: &AppHandle) -> StartupResult { check_within(app, 20).await }

async fn check_within(app: &AppHandle, secs: u64) -> StartupResult {
    let data = crate::builder::data_dir(app).ok();
    let limit = std::time::Duration::from_secs(secs);
    // Elk een eigen tijdslimiet: een trage catalogus mag de versiecontrole niet meenemen, en andersom
    let cat = async { match data { Some(d) => tokio::time::timeout(limit, crate::catalog::refresh_now(d)).await.unwrap_or("offline"), None => "offline" } };
    let ver = async { tokio::time::timeout(limit, check_app()).await.unwrap_or(Err(NoUpdate::NoAnswer)) };
    let (catalog, found) = tokio::join!(cat, ver);
    let checked = found.is_ok();
    let blocked = match &found { Err(NoUpdate::Blocked(v)) => Some(v.clone()), _ => None };
    // Zonder antwoord blijft een eerder gevonden (en dus goedgekeurde) update gewoon staan
    if let Ok(u) = &found { *PENDING.lock().unwrap() = u.clone(); }
    StartupResult { catalog, update: found.unwrap_or(None), checked, blocked }
}

/// Zolang Flashr open staat af en toe opnieuw kijken: snel als het niet lukte, anders elke twee uur.
/// Een versie wordt zo maar één keer gemeld.
pub fn watch(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut told: Option<String> = None;
        let mut wait = 30u64;
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(wait)).await;
            if !crate::builder::auto_update(&app) || UPDATING.load(std::sync::atomic::Ordering::Relaxed) { wait = 600; continue; }
            // Al gevonden bij het opstarten of via "Nu controleren": die melding is er dan al geweest
            if let Some(p) = pending() { told = Some(p.version); }
            match check_app().await {
                Ok(Some(u)) => {
                    if told.as_deref() != Some(u.version.as_str()) {
                        told = Some(u.version.clone());
                        *PENDING.lock().unwrap() = Some(u.clone());
                        let _ = app.emit("update-later", u);
                    }
                    wait = 7200;
                }
                Ok(None) | Err(NoUpdate::Blocked(_)) => wait = 7200,
                Err(NoUpdate::NoAnswer) => wait = (wait * 2).min(1800),
            }
        }
    });
}

/// De losse Windows-versie met hetzelfde nummer als deze Flashr, gecontroleerd met de handtekening: wordt de Client op laptops.
pub async fn windows_exe(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    const OWN: &str = env!("CARGO_PKG_VERSION");
    let none = |_| "no answer from GitHub".to_string();
    let client = reqwest::Client::builder().user_agent(concat!("Flashr/", env!("CARGO_PKG_VERSION"))).timeout(std::time::Duration::from_secs(20)).build().map_err(|e| e.to_string())?;
    let at = |f: &str| format!("https://github.com/compassbytes/Flashr/releases/download/v{OWN}/{f}");
    let text = fetch(&client, &at("version.json")).await.map_err(none)?.ok_or_else(|| format!("version {OWN} is not on GitHub"))?;
    let sig = fetch(&client, &at("version.json.sig")).await.map_err(none)?.unwrap_or_default();
    if !signed(&text, &sig, KEYS) { return Err("the signature of this version is not right".into()); }
    let (file, sha) = portable_of(&text, OWN).ok_or("this version has no file for Windows")?;
    let dest = crate::builder::cache_dir(app)?.join("client").join(&file);
    crate::util::download_verified_noted(&at(&file), &sha, &dest, |_, _| {}, |_| {}).await?;
    Ok(dest)
}
fn portable_of(text: &str, own: &str) -> Option<(String, String)> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    if v["version"] != own { return None; }
    let (file, sha) = (v["portable"]["file"].as_str()?, v["portable"]["sha256"].as_str()?.to_lowercase());
    let good = file.ends_with(".exe") && file.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)) && sha.len() == 64 && sha.chars().all(|c| c.is_ascii_hexdigit());
    good.then(|| (file.to_string(), sha))
}

pub fn pending() -> Option<UpdateInfo> { PENDING.lock().unwrap().clone() }

/// Nieuwe versie downloaden, controleren en installeren.
/// Windows: installer starten en Flashr sluiten. Linux: rpm installeren met beheerdersrechten.
pub async fn install(app: AppHandle) -> Result<String, String> {
    let info = pending().ok_or("No update available.")?;
    if smart_app_control() { return Err("SMART_APP_CONTROL".into()); }
    // Nooit twee keer tegelijk (opstartscherm en knop)
    static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if BUSY.swap(true, std::sync::atomic::Ordering::SeqCst) { return Err("The update is already being installed.".into()); }
    struct Free; impl Drop for Free { fn drop(&mut self) { BUSY.store(false, std::sync::atomic::Ordering::SeqCst); } }
    let _free = Free;
    UPDATING.store(true, std::sync::atomic::Ordering::SeqCst);
    struct Done; impl Drop for Done { fn drop(&mut self) { UPDATING.store(false, std::sync::atomic::Ordering::SeqCst); } }
    let _done = Done;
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

#[cfg(test)]
mod tests {
    use super::*;

    fn json(v: &str) -> String {
        let f = |n: &str| format!(r#"{{"url":"https://example.org/{n}","sha256":"{}","file":"{n}"}}"#, "a".repeat(64));
        format!(r#"{{"version":"{v}","windows":{0},"portable":{0},"linux":{0},"deb":{0},"appimage":{0}}}"#, f("x"))
    }

    #[test]
    fn client_only_from_the_own_version() {
        let t = |v: &str, f: &str| format!(r#"{{"version":"{v}","portable":{{"file":"{f}","sha256":"{}"}}}}"#, "A".repeat(64));
        assert_eq!(portable_of(&t("1.2.3", "Flashr-1.2.3-portable.exe"), "1.2.3").unwrap().1, "a".repeat(64));
        assert!(portable_of(&t("1.2.4", "x.exe"), "1.2.3").is_none() && portable_of(&t("1.2.3", "../x.exe"), "1.2.3").is_none());
    }
    #[test]
    fn finds_newer_version() {
        assert_eq!(parse_version(&json("0.2.4"), "0.2.3").unwrap().unwrap().version, "0.2.4");
        assert!(parse_version(&json("0.2.10"), "0.2.9").unwrap().is_some());
        assert!(parse_version(&json("0.2.3"), "0.2.3").unwrap().is_none());
    }

    #[test]
    fn smart_app_control_only_when_on() {
        let reg = |v: &str| format!("\r\nHKEY_LOCAL_MACHINE\\SYSTEM\\CurrentControlSet\\Control\\CI\\Policy\r\n    VerifiedAndReputablePolicyState    REG_DWORD    {v}\r\n\r\n");
        assert!(sac_on(&reg("0x1")));
        for v in ["0x0", "0x2", "0x10"] { assert!(!sac_on(&reg(v))); }
        assert!(!sac_on(""));
    }

    #[test]
    fn broken_answer_is_not_up_to_date() {
        assert!(parse_version("<html>", "0.2.3").is_err());
        assert!(parse_version(r#"{"version":"0.2.4"}"#, "0.2.3").is_err());
    }

    #[test]
    fn only_our_signature_counts() {
        use ring::signature::{Ed25519KeyPair, KeyPair};
        let (ours, other) = (Ed25519KeyPair::from_seed_unchecked(&[1; 32]).unwrap(), Ed25519KeyPair::from_seed_unchecked(&[2; 32]).unwrap());
        let keys = format!("# sleutel\n{}\n", hex::encode(ours.public_key()));
        let text = json("0.2.4");
        let sig = |k: &Ed25519KeyPair| hex::encode(k.sign(text.as_bytes()));
        assert!(signed(&text, &format!("{}\n", sig(&ours)), &keys));
        assert!(!signed(&text, &sig(&other), &keys), "andere sleutel");
        assert!(!signed(&text.replace("example", "examp1e"), &sig(&ours), &keys), "aangepast bestand");
        for bad in ["", "abc", "zz", &"0".repeat(128)] { assert!(!signed(&text, bad, &keys)); }
        assert!(!signed(&text, &sig(&ours), "# geen sleutel\n"));
        // Gemaakt met tools/sign_version.py en een proefsleutel.
        assert!(signed("{\"version\":\"9.9.9\"}\n", "3181b1d5085ec5d3026cab3222038e111cf410b99e4ff682907f186a319434cc58a2d27e2aedcb23223465afaba0ae0ee54526b8caddbb40fcc29df27f4d5b09", "4ebc2e6d328f6cd02d73fb6ec052c44084fe0f785c45322f71194b5164ffb62f"));
    }

    /// Zonder sleutel zou de app nooit meer een update aannemen.
    #[test]
    fn a_release_key_is_set() {
        let keys: Vec<_> = KEYS.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
        assert!(!keys.is_empty() && keys.iter().all(|k| hex::decode(k).is_ok_and(|k| k.len() == 32)));
    }
}
