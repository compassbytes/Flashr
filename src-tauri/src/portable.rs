//! Portable modus: staat er een map "flashr-data" naast Flashr.exe, dan bewaart Flashr
//! alles daarin (bibliotheek, instellingen, logboek, WebView-gegevens). Zo past alles op een stick.

use std::path::PathBuf;

pub fn dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let d = exe.parent()?.join("flashr-data");
    d.is_dir().then_some(d)
}

/// Moet vóór het maken van het venster draaien.
pub fn init() {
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
