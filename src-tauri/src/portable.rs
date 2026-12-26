//! Portable modus: staat er een map "flashr-data" naast Flashr.exe, dan bewaart Flashr
//! alles daarin (bibliotheek, instellingen, logboek, WebView-gegevens). Zo past alles op een stick.
//! De losse portable exe maakt die map zelf. Lukt dat niet (alleen-lezen), dan de gewone map op de pc.

use std::path::{Path, PathBuf};

/// Losse testversie (gebouwd met FLASHR_TRIAL): eigen gegevens en geen updates, zodat de gewone Flashr ernaast ongemoeid blijft.
pub const TRIAL: bool = option_env!("FLASHR_TRIAL").is_some();
/// Map van het programma in AppData, gelijk aan de identifier waarmee gebouwd is.
#[cfg(windows)]
const APP_DIR: &str = if TRIAL { "com.compassbytes.flashr.trial" } else { "com.compassbytes.flashr" };

fn beside_exe() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.join(if TRIAL { "flashr-trial-data" } else { "flashr-data" }))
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
        let own = |k: &str| std::env::var_os(k).map(|p| PathBuf::from(p).join(APP_DIR));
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
        return;
    }
    #[cfg(windows)]
    if let Some(profile) = session::other_profile() {
        let d = profile.join(r"AppData\Local").join(APP_DIR);
        // SAFETY: zie hierboven.
        if std::fs::create_dir_all(&d).is_ok() { unsafe { std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", d) }; }
    }
}

/// Op een pc van het werk start Flashr vaak met een apart beheeraccount. WebView2 draait zijn schermen dan toch
/// als de ingelogde gebruiker, en die mag niet in de map van de beheerder: de schermgegevens gaan naar zijn eigen map.
/// Zie https://github.com/MicrosoftEdge/WebView2Feedback/issues/932
#[cfg(windows)]
mod session {
    use std::ffi::{c_void, OsString};
    use std::os::windows::ffi::OsStringExt;
    use std::path::PathBuf;

    #[repr(C)]
    struct Process { session: u32, pid: u32, name: *mut u16, sid: *mut c_void }

    #[link(name = "wtsapi32")]
    unsafe extern "system" {
        fn WTSEnumerateProcessesW(server: *mut c_void, reserved: u32, version: u32, list: *mut *mut Process, count: *mut u32) -> i32;
        fn WTSFreeMemory(p: *mut c_void);
    }
    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn EqualSid(a: *mut c_void, b: *mut c_void) -> i32;
        fn ConvertSidToStringSidW(sid: *mut c_void, text: *mut *mut u16) -> i32;
        fn RegGetValueW(root: isize, key: *const u16, name: *const u16, flags: u32, kind: *mut u32, data: *mut u16, size: *mut u32) -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LocalFree(p: *mut c_void) -> *mut c_void;
    }

    /// SAFETY: p wijst naar tekst die met een nul eindigt.
    unsafe fn text(p: *const u16) -> OsString {
        let n = (0..).take_while(|&i| unsafe { *p.add(i) } != 0).count();
        OsString::from_wide(unsafe { std::slice::from_raw_parts(p, n) })
    }

    /// Profielmap van de ingelogde gebruiker (eigenaar van het bureaublad), als dat een ander account is dan het onze.
    pub fn other_profile() -> Option<PathBuf> {
        let (mut list, mut count) = (std::ptr::null_mut(), 0);
        // SAFETY: Windows vult list met count regels; die blijven geldig tot WTSFreeMemory.
        unsafe {
            if WTSEnumerateProcessesW(std::ptr::null_mut(), 0, 1, &mut list, &mut count) == 0 || list.is_null() { return None; }
            let found = owner(std::slice::from_raw_parts(list, count as usize));
            WTSFreeMemory(list as *mut c_void);
            found
        }
    }

    unsafe fn owner(all: &[Process]) -> Option<PathBuf> {
        let me = all.iter().find(|p| p.pid == std::process::id() && !p.sid.is_null())?;
        let shell = ["explorer.exe", "sihost.exe"].iter().find_map(|n| {
            all.iter().find(|p| p.session == me.session && !p.sid.is_null() && !p.name.is_null() && unsafe { text(p.name) }.eq_ignore_ascii_case(n))
        })?;
        if unsafe { EqualSid(me.sid, shell.sid) } != 0 { return None; }
        let mut sid = std::ptr::null_mut();
        if unsafe { ConvertSidToStringSidW(shell.sid, &mut sid) } == 0 { return None; }
        let key = format!(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList\{}", unsafe { text(sid) }.to_string_lossy());
        unsafe { LocalFree(sid as *mut c_void) };
        let w = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
        let mut path = [0u16; 1024];
        let mut size = std::mem::size_of_val(&path) as u32;
        const HKLM: isize = 0x8000_0002u32 as i32 as isize;
        const TEXT: u32 = 0x2; // RRF_RT_REG_SZ: %SystemDrive% wordt ingevuld
        if unsafe { RegGetValueW(HKLM, w(&key).as_ptr(), w("ProfileImagePath").as_ptr(), TEXT, std::ptr::null_mut(), path.as_mut_ptr(), &mut size) } != 0 { return None; }
        Some(PathBuf::from(unsafe { text(path.as_ptr()) })).filter(|p| p.is_dir())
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
