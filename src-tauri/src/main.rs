// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Hulpproces van de FlashrNet-pagina (draait met beheerrechten, zonder venster)
    if std::env::args().nth(1).as_deref() == Some("--netserver") {
        std::process::exit(flashr_app_lib::netserver_main());
    }
    // Stick inrichten als beheerder (Linux, via pkexec)
    if std::env::args().nth(1).as_deref() == Some("--stick") {
        std::process::exit(flashr_app_lib::stick_main());
    }
    // De Flashr-Client op een laptop: dit programma in het klein, zie agent.rs
    let client = match std::env::args().nth(1).as_deref() {
        Some("--client-agent") => std::process::exit(flashr_app_lib::client_agent()),
        #[cfg(windows)]
        Some("--client-watch") => std::process::exit(flashr_app_lib::client_watch()),
        #[cfg(windows)]
        Some("--client-install") => std::process::exit(flashr_app_lib::client_install_quiet(&std::env::args().nth(2).unwrap_or_default())),
        #[cfg(windows)]
        Some("--client-remove") => std::process::exit(flashr_app_lib::client_remove()),
        Some("--client") => true,
        _ => false,
    };
    #[cfg(windows)]
    {
        webview2::ensure();
        if !client && flashr_app_lib::client_is_setup() {
            if let Err(e) = flashr_app_lib::client_install() { webview2::msg(&format!("The Flashr Client could not be installed.\n\n{e}"), 0x10); std::process::exit(1); }
            return flashr_app_lib::run_client();
        }
    }
    if client { return flashr_app_lib::run_client(); }
    flashr_app_lib::run()
}

/// Kale Windows 10 mist soms de WebView2-runtime. Dan halen we eenmalig de officiele
/// bootstrapper van Microsoft op, controleren de handtekening en installeren hem stil.
#[cfg(windows)]
mod webview2 {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    const NO_WINDOW: u32 = 0x0800_0000;
    const GUID: &str = "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
    const URL: &str = "https://go.microsoft.com/fwlink/p/?LinkId=2124703";

    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(h: isize, text: *const u16, cap: *const u16, t: u32) -> i32;
    }
    pub fn msg(text: &str, icon: u32) {
        let w = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
        unsafe { MessageBoxW(0, w(text).as_ptr(), w("Flashr").as_ptr(), icon) };
    }

    fn installed() -> bool {
        let keys = [
            format!(r"HKLM\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{GUID}"),
            format!(r"HKLM\SOFTWARE\Microsoft\EdgeUpdate\Clients\{GUID}"),
            format!(r"HKCU\Software\Microsoft\EdgeUpdate\Clients\{GUID}"),
        ];
        keys.iter().any(|k| {
            Command::new("reg").args(["query", k, "/v", "pv"]).creation_flags(NO_WINDOW).output()
                .map(|o| o.status.success() && {
                    let s = String::from_utf8_lossy(&o.stdout);
                    s.contains("pv") && !s.contains("0.0.0.0")
                })
                .unwrap_or(false)
        })
    }

    fn fetch(path: &std::path::Path) -> Result<(), String> {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
        rt.block_on(async {
            let r = reqwest::get(URL).await.map_err(|e| e.to_string())?;
            if !r.status().is_success() { return Err(format!("HTTP {}", r.status())); }
            let b = r.bytes().await.map_err(|e| e.to_string())?;
            std::fs::write(path, &b).map_err(|e| e.to_string())
        })
    }

    fn signed_by_microsoft(path: &std::path::Path) -> bool {
        let ps = format!(
            "$s=Get-AuthenticodeSignature -LiteralPath '{}'; if($s.Status -eq 'Valid' -and $s.SignerCertificate.Subject -like '*O=Microsoft Corporation*'){{'ok'}}",
            path.display()
        );
        Command::new("powershell").args(["-NoProfile", "-NonInteractive", "-Command", &ps]).creation_flags(NO_WINDOW).output()
            .map(|o| String::from_utf8_lossy(&o.stdout).trim() == "ok").unwrap_or(false)
    }

    #[repr(C)]
    struct OsInfo { size: u32, major: u32, minor: u32, build: u32, platform: u32, sp: [u16; 128] }
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn RtlGetVersion(info: *mut OsInfo) -> i32;
    }

    pub fn ensure() {
        // Windows 7/8 krijgen geen WebView2 en geen opslag-cmdlets meer: netjes melden.
        let mut v = OsInfo { size: std::mem::size_of::<OsInfo>() as u32, major: 0, minor: 0, build: 0, platform: 0, sp: [0; 128] };
        if unsafe { RtlGetVersion(&mut v) } == 0 && v.major < 10 {
            msg("Flashr needs Windows 10 or 11.\n\nWindows 7 and 8 are no longer supported by Microsoft's WebView2, which Flashr uses for its screens.", 0x10);
            std::process::exit(1);
        }
        if installed() { return; }
        msg("Flashr needs the Microsoft WebView2 Runtime, which is missing on this PC.\n\nClick OK and Flashr will install it once (about 1 minute, internet required).", 0x40);
        let path = std::env::temp_dir().join("FlashrWebView2Setup.exe");
        let res = fetch(&path).and_then(|_| {
            if !signed_by_microsoft(&path) { return Err("download not signed by Microsoft".into()); }
            let st = Command::new(&path).args(["/silent", "/install"]).status().map_err(|e| e.to_string())?;
            if st.success() || installed() { Ok(()) } else { Err(format!("installer exit {st}")) }
        });
        let _ = std::fs::remove_file(&path);
        if let Err(e) = res {
            msg(&format!("WebView2 could not be installed ({e}).\n\nInstall it from developer.microsoft.com/microsoft-edge/webview2 and start Flashr again."), 0x10);
            std::process::exit(1);
        }
    }
}
