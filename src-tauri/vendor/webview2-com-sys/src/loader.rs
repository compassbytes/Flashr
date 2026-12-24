//! Flashr: ingebakken WebView2Loader.dll. Bij de eerste aanroep schrijven we hem naar
//! %LOCALAPPDATA%\Flashr\webview2\, controleren we dat hij byte-voor-byte gelijk is aan
//! de ingebakken versie, en laden we hem met het volledige pad. Zo is de portable app één exe.

use std::ffi::c_void;
use std::sync::OnceLock;

#[cfg(target_arch = "x86_64")]
static DLL: &[u8] = include_bytes!("../x64/WebView2Loader.dll");

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryExW(name: *const u16, file: *mut c_void, flags: u32) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
}

static MODULE: OnceLock<usize> = OnceLock::new();

fn load() -> usize {
    // Portable (map flashr-data naast de exe): daar neerzetten, anders %LOCALAPPDATA%\Flashr
    let dir = match std::env::var_os("WEBVIEW2_USER_DATA_FOLDER").map(std::path::PathBuf::from).and_then(|p| p.parent().map(|q| q.to_path_buf()))
        // Niet in de map van een andere gebruiker: die zou de dll kunnen vervangen, en wij laden hem als beheerder
        .filter(|d| d.ends_with("flashr-data")) {
        Some(d) => d.join("webview2"),
        None => std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Flashr").join("webview2"),
    };
    let path = dir.join(format!("WebView2Loader-{}.dll", DLL.len()));
    let same = std::fs::read(&path).map(|b| b == DLL).unwrap_or(false);
    if !same {
        let _ = std::fs::create_dir_all(&dir);
        let tmp = dir.join(format!("WebView2Loader-{}.tmp", std::process::id()));
        if std::fs::write(&tmp, DLL).is_err() { return 0; }
        let _ = std::fs::remove_file(&path);
        if std::fs::rename(&tmp, &path).is_err() { let _ = std::fs::remove_file(&tmp); }
    }
    // Nogmaals controleren vlak voor het laden (niemand mag hem hebben vervangen)
    if std::fs::read(&path).map(|b| b != DLL).unwrap_or(true) { return 0; }
    use std::os::windows::ffi::OsStrExt;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    // LOAD_WITH_ALTERED_SEARCH_PATH (0x8): afhankelijkheden naast de dll zoeken, niet in de werkmap
    unsafe { LoadLibraryExW(wide.as_ptr(), std::ptr::null_mut(), 0x8) as usize }
}

/// Adres van een functie uit de loader, of None als hij niet te laden is.
pub fn proc(name: &str) -> Option<*mut c_void> {
    let m = *MODULE.get_or_init(load);
    if m == 0 { return None; }
    let p = unsafe { GetProcAddress(m as *mut c_void, name.as_ptr()) };
    if p.is_null() { None } else { Some(p) }
}
