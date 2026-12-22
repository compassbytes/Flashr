//! Slimme herkenning van eigen ISO/IMG-bestanden: leest alleen de kop van het bestand
//! (volumenaam, El Torito-bootrecord, MBR/GPT) en raadt naam en versie. Niets wordt uitgevoerd.

use serde::Serialize;
use std::io::{Read, Seek, SeekFrom};

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ImageInfo {
    pub kind: String,          // "iso" | "img" | "unknown"
    pub label: Option<String>, // volumenaam uit het bestand
    pub name: Option<String>,  // herkend systeem, bijv. "Ubuntu"
    pub version: Option<String>,
    pub bios: bool,
    pub uefi: bool,
    pub bootable: bool,
    pub size_bytes: u64,
}

fn read_at(f: &mut std::fs::File, off: u64, len: usize) -> Option<Vec<u8>> {
    let mut b = vec![0u8; len];
    f.seek(SeekFrom::Start(off)).ok()?;
    f.read_exact(&mut b).ok()?;
    Some(b)
}

/// Bekende systemen: (zoekwoord in naam/volume, nette naam). Volgorde = specifiek eerst.
const KNOWN: &[(&str, &str)] = &[
    ("kubuntu", "Kubuntu"), ("xubuntu", "Xubuntu"), ("lubuntu", "Lubuntu"), ("ubuntu-mate", "Ubuntu MATE"), ("ubuntu", "Ubuntu"),
    ("linuxmint", "Linux Mint"), ("linux mint", "Linux Mint"), ("mint", "Linux Mint"), ("pop-os", "Pop!_OS"), ("pop_os", "Pop!_OS"),
    ("zorin", "Zorin OS"), ("elementary", "elementary OS"), ("fedora", "Fedora"), ("debian", "Debian"), ("kali", "Kali Linux"),
    ("manjaro", "Manjaro"), ("endeavour", "EndeavourOS"), ("cachyos", "CachyOS"), ("archlinux", "Arch Linux"), ("arch", "Arch Linux"),
    ("opensuse", "openSUSE"), ("tumbleweed", "openSUSE Tumbleweed"), ("bazzite", "Bazzite"), ("nixos", "NixOS"), ("alpine", "Alpine Linux"),
    ("rocky", "Rocky Linux"), ("alma", "AlmaLinux"), ("centos", "CentOS"), ("rhel", "Red Hat Enterprise Linux"), ("proxmox", "Proxmox"),
    ("truenas", "TrueNAS"), ("zimaos", "ZimaOS"), ("unraid", "Unraid"), ("openmediavault", "openmediavault"), ("pfsense", "pfSense"), ("opnsense", "OPNsense"),
    ("tails", "Tails"), ("parrot", "Parrot OS"), ("qubes", "Qubes OS"), ("mx-", "MX Linux"), ("antix", "antiX"), ("linuxlite", "Linux Lite"), ("linux-lite", "Linux Lite"),
    ("memtest", "Memtest86+"), ("gparted", "GParted Live"), ("clonezilla", "Clonezilla"), ("rescuezilla", "Rescuezilla"), ("systemrescue", "SystemRescue"),
    ("freebsd", "FreeBSD"), ("hiren", "Hiren's BootCD PE"), ("win11", "Windows 11"), ("windows 11", "Windows 11"), ("win10", "Windows 10"), ("windows 10", "Windows 10"),
    ("ccsa", "Windows"), ("cccoma", "Windows"), ("cpba", "Windows"), ("ssscoma", "Windows Server"), ("sss_x64", "Windows Server"),
];

fn guess(file: &str, label: &str) -> (Option<String>, Option<String>) {
    let hay = format!("{} {}", file.to_lowercase(), label.to_lowercase());
    let name = KNOWN.iter().find(|(k, _)| hay.contains(k)).map(|(_, n)| n.to_string());
    // Versie: eerste getal met een punt in de bestandsnaam (24.04.1, 13.2, 2026.3), anders in de volumenaam
    let ver = |s: &str| -> Option<String> {
        let c: Vec<char> = s.chars().collect();
        let mut i = 0;
        while i < c.len() {
            if c[i].is_ascii_digit() && (i == 0 || !c[i - 1].is_ascii_alphanumeric() || c[i - 1] == 'v' || c[i - 1] == '-') {
                let st = i;
                while i < c.len() && (c[i].is_ascii_digit() || c[i] == '.') { i += 1; }
                let v: String = c[st..i].iter().collect::<String>().trim_end_matches('.').to_string();
                if v.contains('.') && v.len() <= 12 { return Some(v); }
            }
            i += 1;
        }
        None
    };
    let mut version = ver(file).or_else(|| ver(label));
    // Fedora/Windows: los versienummer ("Fedora-Workstation-Live-43", "Win11_24H2")
    if version.is_none() {
        let l = file.to_lowercase();
        if let Some(p) = l.find("live-").or(l.find("dvd-x86_64-")) {
            let rest: String = l[p..].chars().skip_while(|c| !c.is_ascii_digit()).take_while(|c| c.is_ascii_digit()).collect();
            if !rest.is_empty() { version = Some(rest); }
        }
        if let Some(p) = l.find(|c: char| c.is_ascii_digit()).filter(|_| l.contains("h2") || l.contains("h1")) {
            let r: String = l[p..].chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
            if r.len() == 4 { version = Some(r.to_uppercase()); }
        }
    }
    (name, version)
}

pub fn inspect(path: &str) -> Result<ImageInfo, String> {
    let mut f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let size = f.metadata().map(|m| m.len()).unwrap_or(0);
    let file = std::path::Path::new(path).file_name().unwrap_or_default().to_string_lossy().to_string();
    let mut info = ImageInfo { size_bytes: size, kind: "unknown".into(), ..Default::default() };
    let mbr = read_at(&mut f, 0, 1024);
    let has_mbr = mbr.as_ref().map(|b| b[510] == 0x55 && b[511] == 0xAA).unwrap_or(false);
    let has_gpt = mbr.as_ref().map(|b| &b[512..520] == b"EFI PART").unwrap_or(false);
    // ISO 9660: primaire volumebeschrijving op sector 16
    if let Some(pvd) = read_at(&mut f, 16 * 2048, 2048).filter(|b| &b[1..6] == b"CD001") {
        info.kind = "iso".into();
        let l = String::from_utf8_lossy(&pvd[40..72]).trim().to_string();
        if !l.is_empty() { info.label = Some(l); }
        // Volgende beschrijvingen doorlopen op zoek naar het El Torito-bootrecord
        for s in 17..32u64 {
            let Some(d) = read_at(&mut f, s * 2048, 2048) else { break };
            if &d[1..6] != b"CD001" || d[0] == 255 { break; }
            if d[0] == 0 && d[7..30].starts_with(b"EL TORITO SPECIFICATION") {
                let cat = u32::from_le_bytes([d[0x47], d[0x48], d[0x49], d[0x4a]]) as u64;
                if let Some(c) = read_at(&mut f, cat * 2048, 2048) {
                    // Validatie-item: platform 0 = BIOS, 0xEF = UEFI; daarna sectiekoppen met platform
                    if c[0] == 1 {
                        if c[1] == 0 { info.bios = c[32] == 0x88; } else if c[1] == 0xEF { info.uefi = true; }
                        let mut o = 64;
                        while o + 32 <= c.len() {
                            let h = c[o];
                            if h != 0x90 && h != 0x91 { break; }
                            let n = u16::from_le_bytes([c[o + 2], c[o + 3]]) as usize;
                            if c[o + 1] == 0xEF && n > 0 { info.uefi = true; }
                            if c[o + 1] == 0 && n > 0 { info.bios = true; }
                            o += 32 * (n + 1);
                            if h == 0x91 { break; }
                        }
                    }
                }
            }
        }
        // Hybride ISO's (de meeste Linux-ISO's) zijn ook via MBR/GPT op te starten
        if has_gpt { info.uefi = true; }
        if has_mbr && !info.bios { info.bios = info.bios || mbr.as_ref().map(|b| b[0] != 0).unwrap_or(false); }
    } else if has_mbr || has_gpt {
        info.kind = "img".into();
        info.uefi = has_gpt || mbr.as_ref().map(|b| (0..4).any(|i| b[446 + i * 16 + 4] == 0xEF)).unwrap_or(false);
        info.bios = has_mbr && mbr.as_ref().map(|b| b[0] != 0).unwrap_or(false);
    }
    info.bootable = info.bios || info.uefi;
    let (name, version) = guess(&file, info.label.as_deref().unwrap_or(""));
    info.name = name;
    info.version = version;
    Ok(info)
}

#[cfg(test)]
mod tests {
    use super::guess;
    #[test]
    fn names() {
        assert_eq!(guess("ubuntu-24.04.1-desktop-amd64.iso", ""), (Some("Ubuntu".into()), Some("24.04.1".into())));
        assert_eq!(guess("Fedora-Workstation-Live-43-1.6.x86_64.iso", "").0, Some("Fedora".into()));
        assert_eq!(guess("Win11_24H2_Dutch_x64.iso", "CCCOMA_X64FRE_NL-NL_DV9").0, Some("Windows 11".into()));
        assert_eq!(guess("linuxmint-22.3-cinnamon-64bit.iso", "").1, Some("22.3".into()));
    }
}

/// Checksum van een bestand berekenen (md5, sha256 of sha512) met voortgang, om met de officiële waarde te vergelijken.
pub fn hash_file(app: &tauri::AppHandle, path: &str, algo: &str) -> Result<String, String> {
    use sha2::Digest;
    use tauri::Emitter;
    let mut f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let total = f.metadata().map(|m| m.len()).unwrap_or(0).max(1);
    let mut buf = vec![0u8; 4 << 20];
    let mut done = 0u64;
    let mut last = std::time::Instant::now();
    crate::builder::CHECK_CANCEL.store(false, std::sync::atomic::Ordering::Relaxed);
    macro_rules! run { ($h:expr) => {{
        let mut h = $h;
        loop {
            if crate::builder::CHECK_CANCEL.load(std::sync::atomic::Ordering::Relaxed) { return Err("cancelled".into()); }
            let n = f.read(&mut buf).map_err(|e| e.to_string())?;
            if n == 0 { break; }
            h.update(&buf[..n]);
            done += n as u64;
            if last.elapsed().as_millis() > 200 { last = std::time::Instant::now(); let _ = app.emit("hash-progress", done as f64 / total as f64); }
        }
        hex::encode(h.finalize())
    }}}
    Ok(match algo {
        "md5" => run!(md5::Md5::new()),
        "sha512" => run!(sha2::Sha512::new()),
        _ => run!(sha2::Sha256::new()),
    })
}
