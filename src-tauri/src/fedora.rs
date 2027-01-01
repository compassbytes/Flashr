//! Flashr-Deployer voor Fedora: een antwoordbestand (kickstart) voor de Everything-ISO, via dezelfde Ventoy-plugin als bij Windows.
//! De ISO blijft ongewijzigd. Er staan nooit regels in over de schijf of de gebruiker: die vraagt de installer altijd zelf.
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tauri::AppHandle;

/// Map op de stick met het antwoordbestand en de gekozen instellingen.
const DIR: &str = "ventoy/linux";
const SETTINGS: &str = "settings.json";

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Pc-naam; leeg = Fedora verzint er een.
    pub pc: String,
    /// Regio uit REGIONS; leeg = de installer vraagt het zelf.
    pub region: String,
    /// "kde"; leeg = GNOME, de gewone Fedora Workstation.
    pub desktop: String,
    /// Apps als "rpm:naam" (Fedora zelf) of "fh:naam" (Flathub).
    pub apps: Vec<String>,
}

/// (regio, toetsenbord, tijdzone). Landen met meerdere tijdzones krijgen er geen.
const REGIONS: [(&str, &str, &str); 12] = [
    ("nl-NL", "us (intl)", "Europe/Amsterdam"), ("nl-BE", "be", "Europe/Brussels"), ("fr-BE", "be", "Europe/Brussels"),
    ("de-DE", "de", "Europe/Berlin"), ("de-AT", "at", "Europe/Vienna"), ("de-CH", "ch", "Europe/Zurich"),
    ("fr-FR", "fr", "Europe/Paris"), ("es-ES", "es", "Europe/Madrid"), ("it-IT", "it", "Europe/Rome"),
    ("en-GB", "gb", "Europe/London"), ("en-IE", "ie", "Europe/Dublin"), ("en-US", "us", ""),
];

/// Namen komen in het antwoordbestand en in een script terecht: alleen gewone tekens, en nooit een - of @ vooraan.
fn good_app(a: &str) -> bool {
    let Some((from, name)) = a.split_once(':') else { return false };
    ["rpm", "fh"].contains(&from) && name.len() <= 128 && name.starts_with(|c: char| c.is_ascii_alphanumeric()) && name.chars().all(|c| c.is_ascii_alphanumeric() || "._+-".contains(c))
}

/// Foutcodes die de app vertaalt.
fn validate(s: &Settings) -> Result<(), String> {
    let p = &s.pc;
    if !p.is_empty() && (p.len() > 63 || !p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') || p.starts_with('-') || p.ends_with('-') || p.chars().all(|c| c.is_ascii_digit())) { return Err("WIN_PC".into()); }
    if !s.region.is_empty() && !REGIONS.iter().any(|r| r.0 == s.region) { return Err("Unknown region.".into()); }
    if !["", "kde"].contains(&s.desktop.as_str()) { return Err("Unknown desktop.".into()); }
    if s.apps.len() > 1000 || !s.apps.iter().all(|a| good_app(a)) { return Err("Unknown app.".into()); }
    Ok(())
}

/// Versie uit de naam van de ISO: Fedora-Everything-netinst-x86_64-45-1.4.iso
fn release(file: &str) -> Option<u32> {
    let n = file.strip_prefix("Fedora-Everything-netinst-x86_64-")?;
    n.to_lowercase().ends_with(".iso").then(|| n.split(['-', '.']).next()?.parse().ok())?
}

/// Installeert de apps van Flathub zodra de nieuwe pc internet heeft, en ruimt zichzelf daarna op.
/// Niet tijdens de installatie zelf: dan draait het nieuwe systeem nog niet.
const SCRIPT: &str = r#"#!/bin/bash
list=/var/lib/flashr/apps
site=https://dl.flathub.org/repo/flathub.flatpakrepo
curl -fsSL -m 20 -o /dev/null "$site" || exit 1
flatpak remote-add --system --if-not-exists flathub "$site" || exit 1
flatpak remote-modify --system --enable flathub
left=()
while read -r app; do
  [ -n "$app" ] || continue
  flatpak install --system --noninteractive --or-update flathub "$app" </dev/null || left+=("$app")
done < "$list"
if [ ${#left[@]} -gt 0 ]; then
  printf '%s\n' "${left[@]}" > "$list"
  echo x >> /var/lib/flashr/tries
  [ "$(wc -l < /var/lib/flashr/tries)" -lt 4 ] && exit 1
  mv "$list" /var/lib/flashr/not-installed
else
  rm -f "$list"
fi
rm -f /var/lib/flashr/tries /etc/systemd/system/multi-user.target.wants/flashr-apps.service /etc/systemd/system/flashr-apps.service /usr/local/libexec/flashr-apps
"#;
const SERVICE: &str = "[Unit]
Description=Install the chosen apps from Flathub
Wants=network-online.target
After=network-online.target
ConditionPathExists=/var/lib/flashr/apps
StartLimitIntervalSec=0

[Service]
Type=oneshot
ExecStart=/usr/local/libexec/flashr-apps
Restart=on-failure
RestartSec=30

[Install]
WantedBy=multi-user.target
";

fn kickstart(s: &Settings, release: u32) -> String {
    let mirror = |repo: &str| format!("https://mirrors.fedoraproject.org/metalink?repo={repo}&arch=x86_64");
    let mut k = String::from("# Flashr-Deployer. The installer still asks for the disk and the user.\n");
    if let Some((loc, kb, tz)) = REGIONS.iter().find(|r| r.0 == s.region) {
        k += &format!("lang {}.UTF-8\nkeyboard --xlayouts='{kb}'\n", loc.replace('-', "_"));
        if !tz.is_empty() { k += &format!("timezone {tz} --utc\n"); }
    }
    if !s.pc.is_empty() { k += &format!("network --hostname={}\n", s.pc); }
    k += &format!("url --metalink=\"{}\"\nrepo --name=updates --metalink=\"{}\"\n", mirror(&format!("fedora-{release}")), mirror(&format!("updates-released-f{release}")));
    // Verdwijnt er ooit een app uit Fedora, dan gaat de rest gewoon door
    k += &format!("\n%packages --ignoremissing\n@^{}\n", if s.desktop == "kde" { "kde-desktop-environment" } else { "workstation-product-environment" });
    let from = |f: &str| s.apps.iter().filter_map(|a| a.strip_prefix(f)).collect::<Vec<_>>();
    for a in from("rpm:") { k += a; k.push('\n'); }
    let hub = from("fh:");
    if !hub.is_empty() { k += "flatpak\ncurl\n"; }
    k += "%end\n";
    if !hub.is_empty() {
        k += &format!("\n%post\nmkdir -p /var/lib/flashr /usr/local/libexec\ncat > /var/lib/flashr/apps <<'FLASHR'\n{}\nFLASHR\ncat > /usr/local/libexec/flashr-apps <<'FLASHR'\n{SCRIPT}FLASHR\nchmod 755 /usr/local/libexec/flashr-apps\ncat > /etc/systemd/system/flashr-apps.service <<'FLASHR'\n{SERVICE}FLASHR\nrestorecon -R /var/lib/flashr /usr/local/libexec /etc/systemd/system || :\nsystemctl enable flashr-apps.service\n%end\n", hub.join("\n"));
    }
    k
}

fn read(file: &Path) -> Option<Settings> {
    std::fs::read_to_string(file).ok().and_then(|t| serde_json::from_str(&t).ok()).filter(|s| validate(s).is_ok())
}
fn write(dir: &Path, name: &str, s: &Settings) -> Result<(), String> {
    validate(s)?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    std::fs::write(dir.join(name), serde_json::to_string_pretty(s).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

/// Everything-ISO's op de stick: uit de catalogus (/Linux) of zelf erop gezet (/eigen).
fn isos(root: &Path) -> Vec<(String, u32)> {
    let mut v: Vec<(String, u32)> = ["Linux", "eigen"].iter().flat_map(|d| std::fs::read_dir(root.join(d)).into_iter().flatten().flatten().filter(|e| e.path().is_file())
        .filter_map(|e| { let n = e.file_name().to_string_lossy().to_string(); Some((format!("/{d}/{n}"), release(&n)?)) }).collect::<Vec<_>>()).collect();
    v.sort();
    v
}

/// Alleen eigen bestanden weghalen; de map zelf alleen als hij leeg is.
fn clear(dir: &Path) -> Result<(), String> {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().to_string();
        if n.starts_with("flashr-") && n.ends_with(".ks") { std::fs::remove_file(e.path()).map_err(|e| e.to_string())?; }
    }
    Ok(())
}

/// Schrijft per Everything-ISO een antwoordbestand en geeft de regels voor ventoy.json.
/// In het bootmenu kan de gebruiker nog kiezen om zonder deze instellingen te starten.
pub fn config_entries(root: &Path) -> Result<Vec<serde_json::Value>, String> {
    let dir = root.join(DIR);
    clear(&dir)?;
    let Some(s) = read(&dir.join(SETTINGS)) else { return Ok(vec![]) };
    let mut out = vec![];
    for (i, (iso, rel)) in isos(root).iter().enumerate() {
        let name = format!("flashr-{}.ks", i + 1);
        std::fs::write(dir.join(&name), kickstart(&s, *rel)).map_err(|e| e.to_string())?;
        out.push(serde_json::json!({ "image": iso, "template": [format!("/{DIR}/{name}")], "autosel": 1, "timeout": 10 }));
    }
    Ok(out)
}

// ---------- Opdrachten van de app ----------

fn home(app: &AppHandle) -> Result<PathBuf, String> { Ok(crate::builder::data_dir(app)?.join("deploy")) }
const ON_PC: &str = "fedora.json";

#[tauri::command]
pub fn fedora_load(app: AppHandle) -> Result<Settings, String> { Ok(read(&home(&app)?.join(ON_PC)).unwrap_or_default()) }

#[tauri::command]
pub fn fedora_save(app: AppHandle, state: Settings) -> Result<(), String> { write(&home(&app)?, ON_PC, &state) }

/// `on`: "" = niets, "same" = zoals op deze pc, "old" = iets anders. `iso`: de Everything-ISO op deze stick.
#[derive(Serialize)]
pub struct Status { on: &'static str, iso: Option<String> }

#[tauri::command]
pub async fn fedora_status(app: AppHandle, disk_id: String) -> Result<Status, String> {
    let root = crate::builder::stick_root(&disk_id).await?;
    let here = read(&home(&app)?.join(ON_PC)).unwrap_or_default();
    let on = match read(&root.join(DIR).join(SETTINGS)) { None => "", Some(s) if s == here => "same", Some(_) => "old" };
    Ok(Status { on, iso: isos(&root).pop().map(|(p, _)| p.rsplit('/').next().unwrap_or_default().to_string()) })
}

/// Zet de keuze op de stick (`on`) of haalt hem eraf. De ISO zelf komt uit de catalogus.
#[tauri::command]
pub async fn fedora_put(app: AppHandle, disk_id: String, on: bool) -> Result<(), String> {
    let _busy = crate::builder::BusyGuard::take(&disk_id)?;
    crate::tools::ensure_usb(&disk_id).await?;
    let root = crate::builder::stick_root(&disk_id).await?;
    let dir = root.join(DIR);
    if on { write(&dir, SETTINGS, &read(&home(&app)?.join(ON_PC)).unwrap_or_default())?; }
    else { let f = dir.join(SETTINGS); if f.exists() { std::fs::remove_file(f).map_err(|e| e.to_string())?; } }
    crate::builder::write_config(&root, &crate::catalog::load())?;
    if !on { let _ = std::fs::remove_dir(&dir); }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full() -> Settings { Settings { pc: "Werkplek-1".into(), region: "nl-NL".into(), desktop: String::new(), apps: vec!["rpm:vlc".into(), "rpm:gcc-c++".into(), "fh:com.spotify.Client".into()] } }

    #[test]
    fn never_answers_for_disk_or_user() {
        let k = kickstart(&full(), 45);
        for word in ["clearpart", "autopart", "part ", "zerombr", "ignoredisk", "bootloader", "user ", "rootpw", "reboot", "text", "cmdline"] { assert!(!k.lines().any(|l| l.starts_with(word)), "{word}"); }
        assert!(k.contains("lang nl_NL.UTF-8\n") && k.contains("\nvlc\ngcc-c++\n") && k.contains("repo=fedora-45&") && k.contains("<<'FLASHR'\ncom.spotify.Client\nFLASHR"));
        assert!(!kickstart(&Settings::default(), 45).contains("%post"));
        if let Ok(d) = std::env::var("FLASHR_KS_OUT") {
            std::fs::write(format!("{d}/full.ks"), &k).unwrap();
            std::fs::write(format!("{d}/min.ks"), kickstart(&Settings { desktop: "kde".into(), ..Default::default() }, 45)).unwrap();
        }
    }

    #[test]
    fn refuses_names_that_could_do_more() {
        for a in ["vlc", "rpm:-vlc", "rpm:@core", "rpm:a b", "rpm:a\n%end", "fh:$(x)", "fh:", "web:x.nl", "rpm:%include"] { assert!(validate(&Settings { apps: vec![a.into()], ..Default::default() }).is_err(), "{a}"); }
        for p in ["a b", "-pc", "123", "pc\nrootpw x"] { assert!(validate(&Settings { pc: p.into(), ..Default::default() }).is_err(), "{p}"); }
        assert!(validate(&full()).is_ok());
        assert_eq!(release("Fedora-Everything-netinst-x86_64-45-1.4.iso"), Some(45));
        for f in ["Fedora-Workstation-Live-45-1.4.x86_64.iso", "Fedora-Everything-netinst-aarch64-45-1.4.iso", "Fedora-Everything-netinst-x86_64-45-1.4.iso.part"] { assert_eq!(release(f), None, "{f}"); }
    }

    #[test]
    fn follows_the_iso_on_the_stick() {
        let root = std::env::temp_dir().join(format!("flashr-fedora-{}", std::process::id()));
        std::fs::create_dir_all(root.join("Linux")).unwrap();
        let iso = root.join("Linux/Fedora-Everything-netinst-x86_64-45-1.4.iso"); std::fs::write(&iso, b"").unwrap();
        assert!(config_entries(&root).unwrap().is_empty());
        write(&root.join(DIR), SETTINGS, &full()).unwrap();
        let e = config_entries(&root).unwrap();
        assert_eq!(e.len(), 1);
        assert_eq!(e[0]["image"], "/Linux/Fedora-Everything-netinst-x86_64-45-1.4.iso");
        assert!(root.join(e[0]["template"][0].as_str().unwrap().trim_start_matches('/')).is_file());
        std::fs::remove_file(&iso).unwrap();
        assert!(config_entries(&root).unwrap().is_empty() && !root.join(DIR).join("flashr-1.ks").exists());
        std::fs::remove_dir_all(&root).unwrap();
    }

    /// Elke app in de lijst van de app moet hier ook door de controle komen.
    #[test]
    fn accepts_the_whole_list() {
        let ts = include_str!("../../src/linuxApps.ts");
        let ids: Vec<&str> = ts.lines().filter_map(|l| l.trim().strip_prefix("[\"")?.split('"').next()).filter(|i| i.contains(':')).collect();
        assert!(ids.len() > 400 && ids.iter().all(|i| good_app(i)));
    }
}
