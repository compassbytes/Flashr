//! Portable modus: staat er een map "flashr-data" naast Flashr.exe, dan bewaart Flashr
//! alles daarin (bibliotheek, instellingen, logboek, WebView-gegevens). Zo past alles op een stick.
//! De losse portable exe maakt die map zelf. Lukt dat niet (alleen-lezen), dan de gewone map op de pc.

use std::path::{Path, PathBuf};

fn beside_exe() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.join("flashr-data"))
}

pub fn dir() -> Option<PathBuf> {
    beside_exe().filter(|d| d.is_dir())
}

/// Motor en tijdelijke downloads. Staat Flashr op een USB-stick, dan op de pc zelf:
/// de stick is te klein en te traag voor systemen van vele GB's.
pub fn cache_dir() -> Option<PathBuf> {
    dir().filter(|d| !on_removable(d)).map(|d| d.join("cache"))
}

#[cfg(windows)]
fn on_removable(p: &Path) -> bool {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetDriveTypeW(root: *const u16) -> u32;
    }
    const REMOVABLE: u32 = 2;
    let Some(root) = p.ancestors().last() else { return false };
    let w: Vec<u16> = root.as_os_str().encode_wide().chain(Some(0)).collect();
    // SAFETY: w is een geldige tekst met een nul aan het eind.
    unsafe { GetDriveTypeW(w.as_ptr()) == REMOVABLE }
}
#[cfg(not(windows))]
fn on_removable(_: &Path) -> bool { false }

/// Eerste start van de portable exe: map maken. Komt hij uit een update van een oudere portable
/// (de oude exe staat er nog naast), dan gaan instellingen, logboek en offline map mee.
#[cfg(all(windows, not(debug_assertions)))]
fn create() {
    let Ok(exe) = std::env::current_exe() else { return };
    let Some(d) = beside_exe() else { return };
    if d.exists() || crate::update::installed_windows() || std::fs::create_dir(&d).is_err() { return; }
    if crate::update::old_path(&exe).exists() {
        let own = |k: &str| std::env::var_os(k).map(|p| PathBuf::from(p).join("com.compassbytes.flashr"));
        if let (Some(roaming), Some(local)) = (own("APPDATA"), own("LOCALAPPDATA")) { bring_over(&roaming, &local, &d); }
    }
}

/// Kopieert de gegevens van de pc; het origineel blijft staan. De offline map zelf (vele GB's)
/// blijft waar hij is, de instellingen wijzen ernaar.
#[cfg_attr(not(all(windows, not(debug_assertions))), allow(dead_code))]
fn bring_over(roaming: &Path, local: &Path, to: &Path) {
    for e in std::fs::read_dir(roaming).into_iter().flatten().flatten() {
        if e.path().is_file() { let _ = std::fs::copy(e.path(), to.join(e.file_name())); }
    }
    let store = Path::new("EBWebView").join("Default").join("Local Storage").join("leveldb");
    let dest = to.join("webview").join(&store);
    let _ = std::fs::create_dir_all(&dest);
    for e in std::fs::read_dir(local.join(&store)).into_iter().flatten().flatten() {
        let _ = std::fs::copy(e.path(), dest.join(e.file_name()));
    }
    let library = roaming.join("library");
    if std::fs::read_dir(&library).map(|mut d| d.next().is_some()).unwrap_or(false) {
        let file = to.join("settings.json");
        let mut s = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
            .filter(|v| v.is_object()).unwrap_or_else(|| serde_json::json!({}));
        if s["libraryDir"].is_null() {
            s["libraryDir"] = serde_json::json!(library);
            let _ = std::fs::write(&file, s.to_string());
        }
    }
}

/// Moet vóór het maken van het venster draaien.
pub fn init() {
    #[cfg(all(windows, not(debug_assertions)))]
    create();
    if let Some(d) = dir() {
        // WebView2 bewaart dan ook localStorage (logboek, taal) in de portable map.
        // SAFETY: draait als eerste in main, voordat er andere threads zijn.
        unsafe { std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", d.join("webview")) };
    }
}

#[tauri::command]
pub fn is_portable() -> bool {
    dir().is_some()
}

#[cfg(test)]
mod tests {
    #[test]
    fn brings_settings_history_and_library_along() {
        let root = std::env::temp_dir().join(format!("flashr-portable-{}", std::process::id()));
        let (roaming, local, to) = (root.join("r"), root.join("l"), root.join("t"));
        let store = "EBWebView/Default/Local Storage/leveldb";
        for d in [roaming.join("library"), local.join(store), to.clone()] { std::fs::create_dir_all(d).unwrap(); }
        std::fs::write(roaming.join("settings.json"), r#"{"autoUpdate":false}"#).unwrap();
        std::fs::write(roaming.join("library/a.iso"), "x").unwrap();
        std::fs::write(local.join(store).join("1.ldb"), "log").unwrap();
        super::bring_over(&roaming, &local, &to);
        let s: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(to.join("settings.json")).unwrap()).unwrap();
        assert_eq!(s["autoUpdate"], false);
        assert_eq!(s["libraryDir"], serde_json::json!(roaming.join("library")));
        assert_eq!(std::fs::read_to_string(to.join("webview").join(store).join("1.ldb")).unwrap(), "log");
        assert!(roaming.join("library/a.iso").exists() && !to.join("library").exists());
        std::fs::remove_dir_all(root).unwrap();
    }
}
