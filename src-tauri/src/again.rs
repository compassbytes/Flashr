//! Opnieuw inspoelen: een laptop met de Flashr-Client wissen en er een nieuwe Windows op zetten.
//! Hier staat wat beide kanten delen, en wat de laptop aan Windows en zijn BIOS vraagt. Het wachten en stoppen staat in agent.rs, de server in netd.rs.
use serde::{Deserialize, Serialize};

/// Zoveel seconden kan de gebruiker het nog tegenhouden.
pub const WAIT: u64 = 300;

/// Wat de beheerder koos. `net`: nieuwe Windows vanaf FlashrNet, anders zet Windows zichzelf terug. `free`: het Autopilot-bestand gaat eruit.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Wipe { pub net: bool, pub free: bool }

/// Wat een laptop hiervoor over zichzelf vertelt.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct About {
    pub serial: String,
    /// Van welke organisatie hij is; leeg = van niemand.
    pub org: String,
    /// Er staat nog een Autopilot-bestand op.
    pub left: bool,
    pub macs: Vec<String>,
    /// Herkenning van de schijf met Windows (alleen GPT), zodat Setup nooit een andere wist.
    pub disk: String,
    pub edition: String, pub locale: String, pub keys: String,
    /// Waarom de rest leeg is.
    pub error: String,
}
impl About {
    /// Komt van een andere pc en gaat in een antwoordbestand en opdrachten: alles wat er niet precies zo uitziet als verwacht valt weg.
    pub fn clean(mut self) -> About {
        let text = |s: &str| s.chars().filter(|c| !c.is_control()).take(80).collect::<String>();
        self.serial = text(&self.serial); if ["o.e.m", "default", "system serial", "not ", "none", "n/a", "invalid"].iter().any(|b| self.serial.to_lowercase().contains(b)) || self.serial.chars().all(|c| "0-. ".contains(c)) { self.serial.clear(); } self.org = text(&self.org); self.error = self.error.chars().filter(|c| !c.is_control()).take(300).collect();
        self.macs.truncate(8); self.macs.iter_mut().for_each(|m| *m = m.to_lowercase()); self.macs.retain(|m| mac(m).is_some());
        if !(self.disk.len() == 36 && self.disk.split('-').map(str::len).eq([8, 4, 4, 4, 12]) && self.disk.bytes().all(|b| b == b'-' || b.is_ascii_hexdigit())) { self.disk.clear(); }
        if self.edition.len() > 40 || !self.edition.bytes().all(|b| b.is_ascii_alphanumeric()) { self.edition.clear(); }
        if !(2..=12).contains(&self.locale.len()) || !self.locale.bytes().all(|b| b == b'-' || b.is_ascii_alphanumeric()) { self.locale.clear(); }
        if !(self.keys.len() == 13 && self.keys.split(':').map(str::len).eq([4, 8]) && self.keys.bytes().all(|b| b == b':' || b.is_ascii_hexdigit())) { self.keys.clear(); }
        self
    }
}
fn mac(s: &str) -> Option<[u8; 6]> {
    let mut o = [0; 6]; let mut p = s.split(':');
    for b in &mut o { let x = p.next().filter(|x| x.len() == 2)?; *b = u8::from_str_radix(x, 16).ok()?; }
    (p.next().is_none() && o != [0; 6]).then_some(o)
}

// ---------- Eén keer opstarten vanaf het netwerk ----------

/// Kiest uit de opstartlijst van de BIOS (nummer, inhoud) de gewone netwerkstart (PXE, IPv4), liefst die van een kaart met een kabel erin.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn network_entry(list: &[(u16, Vec<u8>)], up: &[String]) -> Option<u16> {
    let up: Vec<_> = up.iter().filter_map(|m| mac(m)).collect();
    list.iter().filter_map(|(n, b)| Some((rate(b, &up)?, *n))).min().map(|(_, n)| n)
}
/// Hoe lager hoe beter; niets = geen netwerkstart.
fn rate(b: &[u8], up: &[[u8; 6]]) -> Option<u8> {
    let size = u16::from_le_bytes(b.get(4..6)?.try_into().ok()?) as usize;
    let name: Vec<u16> = b.get(6..)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect();
    let mut p = b.get(6 + name.len() * 2 + 2..)?; p = &p[..size.min(p.len())];
    let name = String::from_utf16_lossy(&name).to_uppercase();
    let (mut card, mut v4, mut brand) = (None, false, false);
    while p.len() >= 4 {
        let len = u16::from_le_bytes([p[2], p[3]]) as usize;
        if len < 4 || len > p.len() { break; }
        let d = &p[4..len];
        match (p[0], p[1]) {
            (0x7f, _) => break,
            (3, 0x0b) => card = d.get(..6).map(|m| up.iter().any(|u| u == m)),
            (3, 0x0c) => v4 = true,
            // IPv6, een webadres of wifi: dat doet FlashrNet niet
            (3, 0x0d | 0x18 | 0x1c) => return None,
            // Lenovo heeft één eigen regel voor "start van het netwerk", zonder kaart erin
            (3, 0x0a) => brand |= d.get(16..) == Some(&[0x78, 0xa8, 0x4a, 0xaf, 0x2b, 0x2a, 0xfc, 0x4e, 0xa7, 0x9c, 0xf5, 0xcc, 0x8f, 0x3d, 0x38, 0x03][..]),
            _ => {}
        }
        p = &p[len..];
    }
    if name.contains("IPV6") || name.contains("PXEV6") || name.contains("HTTP") { return None; }
    let said = ["PXE", "PCI LAN", "NETWORK BOOT"].iter().any(|k| name.contains(k));
    match (card, v4, brand || said) { (Some(true), true, _) => Some(0), (Some(true), false, true) => Some(1), (_, _, true) => Some(2), (Some(false), true, _) => Some(3), _ => None }
}

#[cfg(windows)]
mod win {
    use windows_sys::Win32::{Foundation::{CloseHandle, GetLastError, HANDLE, LUID}, System::{Threading::{GetCurrentProcess, OpenProcessToken}, WindowsProgramming::{GetFirmwareEnvironmentVariableW, SetFirmwareEnvironmentVariableW}},
        Security::{AdjustTokenPrivileges, LookupPrivilegeValueW, LUID_AND_ATTRIBUTES, SE_PRIVILEGE_ENABLED, TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY}};
    fn w(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
    const EFI: &str = "{8BE4DF61-93CA-11D2-AA0D-00E098032B8C}";
    /// De BIOS lezen en schrijven mag alleen met dit recht; het systeem heeft het, maar het staat uit.
    fn allow() -> Result<(), String> {
        unsafe {
            let (mut t, mut id): (HANDLE, LUID) = (std::ptr::null_mut(), std::mem::zeroed());
            if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut t) == 0 { return Err(format!("token {}", GetLastError())); }
            let ok = LookupPrivilegeValueW(std::ptr::null(), w("SeSystemEnvironmentPrivilege").as_ptr(), &mut id) != 0 && {
                let p = TOKEN_PRIVILEGES { PrivilegeCount: 1, Privileges: [LUID_AND_ATTRIBUTES { Luid: id, Attributes: SE_PRIVILEGE_ENABLED }] };
                AdjustTokenPrivileges(t, 0, &p, 0, std::ptr::null_mut(), std::ptr::null_mut()) != 0 && GetLastError() == 0
            };
            CloseHandle(t);
            if ok { Ok(()) } else { Err("NO_NET_BOOT".into()) }
        }
    }
    fn read(name: &str) -> Option<Vec<u8>> {
        let mut b = vec![0u8; 4096];
        let n = unsafe { GetFirmwareEnvironmentVariableW(w(name).as_ptr(), w(EFI).as_ptr(), b.as_mut_ptr().cast(), b.len() as u32) };
        b.truncate(n as usize); (n > 0).then_some(b)
    }
    pub fn find(up: &[String]) -> Result<u16, String> {
        allow()?;
        let all: Vec<_> = (0..0x100u16).filter_map(|n| Some((n, read(&format!("Boot{n:04X}"))?))).collect();
        super::network_entry(&all, up).ok_or_else(|| "NO_NET_BOOT".into())
    }
    pub fn next(n: u16) -> Result<(), String> {
        allow()?; let b = n.to_le_bytes();
        if unsafe { SetFirmwareEnvironmentVariableW(w("BootNext").as_ptr(), w(EFI).as_ptr(), b.as_ptr().cast(), 2) } == 0 { return Err("NO_NET_BOOT".into()); }
        if read("BootNext").as_deref() == Some(&b) { Ok(()) } else { Err("NO_NET_BOOT".into()) }
    }
}

// ---------- Wat de laptop doet ----------

#[cfg(windows)]
async fn ask<T: serde::de::DeserializeOwned>(mode: &str, secs: u64) -> Result<T, String> {
    const KNOWN: [&str; 4] = ["NO_CABLE", "NO_RECOVERY", "NO_RESET", "JSON_STAYS"];
    let script = format!("$mode='{mode}'\n{}", include_str!("../netboot/again.ps1").replace("@COMMON@", crate::pc::COMMON));
    let out = crate::util::powershell_for(&script, secs).await.map_err(|e| KNOWN.iter().find(|k| e.contains(**k)).map(|k| k.to_string()).unwrap_or(e))?;
    serde_json::from_str(out.trim_start_matches('\u{feff}').trim()).map_err(|e| format!("Windows gave an answer Flashr does not understand: {e}"))
}
/// Alleen om op Linux te proberen: geen echte stappen.
#[cfg(not(windows))]
async fn ask<T: serde::de::DeserializeOwned>(mode: &str, _: u64) -> Result<T, String> {
    let d = std::env::var("FLASHR_CLIENT_DIR").map_err(|_| "ONLY_WINDOWS".to_string())?;
    if mode != "look" { use std::io::Write; let _ = std::fs::OpenOptions::new().create(true).append(true).open(format!("{d}/again.log")).and_then(|mut f| writeln!(f, "{mode}")); }
    serde_json::from_str(&if mode == "look" { std::fs::read_to_string(format!("{d}/about.json")).unwrap_or_else(|_| "{}".into()) } else { "[]".into() }).map_err(|e| e.to_string())
}

pub async fn look() -> Result<About, String> { ask("look", 300).await }
/// Kan het op deze laptop? Verandert nog niets.
pub async fn check(w: Wipe) -> Result<(), String> {
    let _up: Vec<String> = ask(if w.net { "check-net" } else { "check-reset" }, 120).await?;
    #[cfg(windows)]
    if w.net { win::find(&_up)?; }
    Ok(())
}
/// Begint echt. Goed = de laptop start zo opnieuw op. `at` hoort met welke stap hij bezig is.
pub async fn go(w: Wipe, at: impl Fn(&str)) -> Result<(), String> {
    at("clean");
    if w.free { ask::<Vec<String>>("clean", 120).await?; }
    if !w.net { at("reset"); return ask::<Vec<String>>("reset", 1800).await.map(|_| ()); }
    // Komt hij toch weer in deze Windows terecht, dan vraagt BitLocker niet om de sleutel
    at("pause");
    ask::<Vec<String>>("pause", 120).await?;
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        at("network");
        win::next(win::find(&ask::<Vec<String>>("check-net", 120).await?)?)?;
        at("restart");
        let ok = std::process::Command::new("shutdown").args(["/r", "/f", "/t", "0"]).creation_flags(crate::util::CREATE_NO_WINDOW).status().is_ok_and(|s| s.success());
        if !ok { return Err("NO_RESTART".into()); }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn entry(name: &str, nodes: &[(u8, u8, &[u8])]) -> Vec<u8> {
        let mut p = vec![]; for (a, b, d) in nodes { p.extend([*a, *b]); p.extend((d.len() as u16 + 4).to_le_bytes()); p.extend(*d); } p.extend([0x7f, 0xff, 4, 0]);
        let mut o = vec![1, 0, 0, 0]; o.extend((p.len() as u16).to_le_bytes()); o.extend(name.encode_utf16().chain([0]).flat_map(u16::to_le_bytes)); o.extend(p); o
    }
    #[test]
    fn finds_the_network_in_the_bios() {
        let card = |b: u8| { let mut m = vec![0x52, 0x54, 0, 0, 0, b]; m.resize(33, 0); m }; let (a, b) = (card(1), card(2)); let up = ["52:54:00:00:00:02".to_string()];
        let disk = entry("Windows Boot Manager", &[(4, 1, &[0; 38])]);
        let (v4a, v4b) = (entry("UEFI PXEv4 (MAC:525400000001)", &[(3, 0x0b, &a), (3, 0x0c, &[0; 23])]), entry("Intel I219", &[(3, 0x0b, &b), (3, 0x0c, &[0; 23])]));
        let v6 = entry("UEFI PXEv6 (MAC:525400000002)", &[(3, 0x0b, &b), (3, 0x0d, &[0; 56])]); let http = entry("UEFI HTTPv4", &[(3, 0x0b, &b), (3, 0x0c, &[0; 23]), (3, 0x18, &[])]);
        assert_eq!(network_entry(&[(0, disk.clone()), (1, v6.clone()), (2, http), (3, v4a.clone()), (4, v4b)], &up), Some(4));
        assert_eq!(network_entry(&[(0, disk.clone()), (3, v4a)], &up), Some(3));
        let mut ven = hex::decode("d27838bc820f604d8316c068ee79d25b").unwrap(); ven.extend(hex::decode("78a84aaf2b2afc4ea79cf5cc8f3d3803").unwrap());
        assert_eq!(network_entry(&[(0x10, entry("USB HDD", &[(3, 0x0a, &[7; 32])])), (0x20, entry("PCI LAN", &[(3, 0x0a, &ven)]))], &up), Some(0x20));
        assert_eq!(network_entry(&[(0, disk), (1, v6), (2, vec![]), (3, vec![1; 7])], &up), None);
    }
    #[test]
    fn only_what_looks_right_stays() {
        let good = About { serial: "PF4XK1".into(), org: "Contoso".into(), left: true, macs: vec!["52:54:00:00:00:01".into()], disk: "0b1c9a2e-1234-4abc-9def-001122334455".into(), edition: "Professional".into(), locale: "nl-NL".into(), keys: "0413:00020409".into(), error: String::new() };
        assert_eq!(good.clone().clean(), good);
        let bad = About { disk: "\" & format c: & \"0000000000000000000".into(), edition: "Pro</x>".into(), locale: "nl NL".into(), keys: "0413:0002040<".into(), macs: vec!["x".into(), "00:00:00:00:00:00".into()], ..good }.clean();
        assert!(About { serial: "Default string".into(), ..Default::default() }.clean().serial.is_empty());
        assert!(bad.disk.is_empty() && bad.edition.is_empty() && bad.locale.is_empty() && bad.keys.is_empty() && bad.macs.is_empty());
    }
}
