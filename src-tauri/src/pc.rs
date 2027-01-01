//! "Deze pc": drivers en BIOS van de pc waar Flashr zelf op draait.
//! Windows: Windows Update. Linux: fwupd met de firmware van de makers (LVFS); drivers horen daar bij het systeem.
use serde::{Deserialize, Serialize};

/// PowerShell dat ook naar een nieuwe Windows meegaat (updates.ps1).
pub const COMMON: &str = include_str!("../netboot/winupdate.ps1");

#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Pc {
    pub maker: String, pub model: String, pub system: String, pub bios: String, pub bios_date: String,
    /// In procenten; leeg = geen batterij.
    pub battery: Option<u32>,
    pub plugged: bool,
    /// BitLocker staat aan en pauzeert vanzelf voor een BIOS-update.
    pub locked: bool,
}
#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
#[serde(default)]
pub struct Update { pub id: String, pub name: String, pub title: String, pub version: String, pub now: String, pub bios: bool }

/// Een id gaat mee in een opdracht: alleen gewone tekens.
fn good(id: &str) -> bool { !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-') }

#[cfg(windows)]
async fn ask<T: serde::de::DeserializeOwned>(mode: &str, id: &str, secs: u64) -> Result<T, String> {
    let script = format!("$mode='{mode}'; $id='{id}'\n{}", include_str!("../netboot/pc.ps1").replace("@COMMON@", COMMON));
    let out = crate::util::powershell_for(&script, secs).await.map_err(|e| ["GONE", "POWER"].iter().find(|k| e.contains(**k)).map(|k| k.to_string()).unwrap_or(e))?;
    serde_json::from_str(out.trim_start_matches('\u{feff}').trim()).map_err(|e| format!("Windows gave an answer Flashr does not understand: {e}"))
}

// ---------- Linux ----------

/// Updates uit `fwupdmgr get-updates --json`. De BIOS is wat via de start van de pc gaat; ook ander spul (ssd, dock) kan erbij staan.
#[cfg(any(target_os = "linux", test))]
fn parse(json: &str) -> Result<Vec<Update>, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| format!("fwupd gave an answer Flashr does not understand: {e}"))?;
    let t = |x: &serde_json::Value, k: &str| x[k].as_str().unwrap_or_default().to_string();
    Ok(v["Devices"].as_array().into_iter().flatten().filter_map(|d| {
        let r = d["Releases"].as_array()?.first()?;
        let u = Update { id: t(d, "DeviceId"), name: t(d, "Name"), title: t(r, "Summary"), version: t(r, "Version"), now: t(d, "Version"), bios: true };
        good(&u.id).then_some(u)
    }).collect())
}

#[cfg(target_os = "linux")]
mod lx {
    use super::*;
    fn read(p: impl AsRef<std::path::Path>) -> String { std::fs::read_to_string(p).unwrap_or_default().trim().to_string() }
    pub fn info() -> Pc {
        let d = |k: &str| read(format!("/sys/class/dmi/id/{k}"));
        let maker = d("sys_vendor");
        // Lenovo zet de gewone naam bij "version"
        let (mut maker, mut model) = if maker.eq_ignore_ascii_case("lenovo") { (maker, d("product_version")) } else { (maker, d("product_name")) };
        if model.is_empty() || ["System Product Name", "To be filled", "Default string"].iter().any(|x| model.contains(x)) { maker = d("board_vendor"); model = d("board_name"); }
        let system = read("/etc/os-release").lines().find_map(|l| l.strip_prefix("PRETTY_NAME=").map(|v| v.trim_matches('"').to_string())).unwrap_or_else(|| "Linux".into());
        let (mut battery, mut mains, mut on) = (None, false, false);
        for e in std::fs::read_dir("/sys/class/power_supply").into_iter().flatten().flatten() {
            let p = e.path();
            match read(p.join("type")).as_str() {
                // "Device" is de batterij van een muis of toetsenbord
                "Battery" if read(p.join("scope")) != "Device" => battery = battery.or(read(p.join("capacity")).parse().ok()),
                "Mains" | "USB" => { mains = true; on |= read(p.join("online")) == "1"; }
                _ => {}
            }
        }
        // mm/dd/jjjj
        let date = d("bios_date"); let p: Vec<_> = date.split('/').collect();
        let bios_date = if let [m, d, y] = p[..] { format!("{y}-{m}-{d}") } else { date.clone() };
        Pc { maker, model, system, bios: d("bios_version"), bios_date, battery, plugged: battery.is_none() || !mains || on, locked: false }
    }
    pub async fn fwupd(args: &[&str], secs: u64) -> Result<(i32, String), String> {
        let run = tokio::process::Command::new("fwupdmgr").args(args).env("LC_ALL", "C.UTF-8").stdin(std::process::Stdio::null()).kill_on_drop(true).output();
        let out = tokio::time::timeout(std::time::Duration::from_secs(secs), run).await.map_err(|_| "timeout".to_string())?
            .map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { "NO_FWUPD".to_string() } else { e.to_string() })?;
        let code = out.status.code().unwrap_or(1);
        // 2 = er was niets te doen
        if code == 0 || code == 2 { return Ok((code, String::from_utf8_lossy(&out.stdout).to_string())); }
        let t = format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        // Met --json staat ook een fout in JSON
        let m = serde_json::from_str::<serde_json::Value>(t.trim()).ok().and_then(|v| v["Error"]["Message"].as_str().map(str::to_string)).unwrap_or_else(|| t.trim().lines().last().unwrap_or_default().to_string());
        Err(m)
    }
}

#[tauri::command]
pub async fn pc_info() -> Result<Pc, String> {
    #[cfg(windows)]
    { ask("info", "", 60).await }
    #[cfg(target_os = "linux")]
    { Ok(lx::info()) }
    #[cfg(not(any(windows, target_os = "linux")))]
    { Err("ONLY_WINDOWS".into()) }
}

/// Zoekt alleen, verandert niets aan de pc.
#[tauri::command]
pub async fn pc_updates() -> Result<Vec<Update>, String> {
    #[cfg(windows)]
    { ask("find", "", 600).await }
    #[cfg(target_os = "linux")]
    {
        // De lijst van de makers kan oud zijn. Lukt dat niet (geen internet), dan zegt get-updates wat er is
        let _ = lx::fwupd(&["refresh", "--json"], 120).await;
        let (code, out) = lx::fwupd(&["get-updates", "--json"], 120).await.or_else(|e| if e.contains("No updat") || e.contains("no upgrades") { Ok((2, String::new())) } else { Err(e) })?;
        if code == 2 || out.trim().is_empty() { Ok(vec![]) } else { parse(&out) }
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    { Err("ONLY_WINDOWS".into()) }
}

#[derive(Serialize, Deserialize, Default)]
pub struct Done { pub restart: bool }

/// Installeert één update. Een BIOS-update staat daarna klaar voor de volgende herstart; Flashr herstart nooit zelf.
#[tauri::command]
pub async fn pc_install(id: String) -> Result<Done, String> {
    if !good(&id) { return Err("GONE".into()); }
    #[cfg(windows)]
    { ask("install", &id, 3600).await }
    #[cfg(target_os = "linux")]
    {
        let pc = lx::info();
        if !pc.plugged || pc.battery.is_some_and(|b| b < 30) { return Err("POWER".into()); }
        lx::fwupd(&["update", &id, "--assume-yes", "--no-reboot-check"], 3600).await.map(|_| Done { restart: true })
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    { Err("ONLY_WINDOWS".into()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_the_list_of_fwupd() {
        let l = parse(r#"{"Devices":[{"Name":"System Firmware","DeviceId":"a45df35ac0e948ee180fe216a5f703f32dda163f","Plugin":"uefi_capsule","Version":"1.18","Releases":[{"Version":"1.24","Summary":"ThinkPad BIOS"},{"Version":"1.20"}]},{"Name":"x","DeviceId":"$(rm)","Releases":[{"Version":"1"}]},{"Name":"y","DeviceId":"ab"}]}"#).unwrap();
        assert_eq!(l, vec![Update { id: "a45df35ac0e948ee180fe216a5f703f32dda163f".into(), name: "System Firmware".into(), title: "ThinkPad BIOS".into(), version: "1.24".into(), now: "1.18".into(), bios: true }]);
        assert!(parse("x").is_err() && parse("{}").unwrap().is_empty());
    }
    #[test]
    fn only_plain_ids() {
        assert!(good("0b1c9a2e-1234-4abc-9def-001122334455") && !good("") && !good("a' ; b") && !good("a b"));
    }
}
