//! Windows op maat: antwoordbestanden voor Windows 10/11, gestart via de Ventoy-plugin "auto_install".
//! De ISO blijft ongewijzigd. De schijf kiezen blijft altijd aan de gebruiker, en er staat nooit een wachtwoord op de stick.
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Map op de stick met de antwoordbestanden en de gekozen instellingen.
pub const DIR: &str = "ventoy/windows";
const SETTINGS: &str = "settings.json";

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Lokaal account; leeg = Windows vraagt het zelf.
    pub user: String,
    /// Pc-naam; leeg = Windows verzint er een.
    pub pc: String,
    /// Regio uit REGIONS; leeg = Windows vraagt het zelf.
    pub region: String,
    /// Privacyvragen overslaan met alles uit.
    pub privacy: bool,
    /// Automatische apparaatversleuteling niet aanzetten.
    pub no_encryption: bool,
}

impl Settings {
    pub fn is_empty(&self) -> bool { *self == Settings::default() }
}

/// (regio, toetsenbord, tijdzone). Landen met meerdere tijdzones krijgen er geen.
const REGIONS: [(&str, &str, &str); 12] = [
    ("nl-NL", "0413:00020409", "W. Europe Standard Time"),
    ("nl-BE", "0813:00000813", "Romance Standard Time"),
    ("fr-BE", "080c:0000080c", "Romance Standard Time"),
    ("de-DE", "0407:00000407", "W. Europe Standard Time"),
    ("de-AT", "0c07:00000407", "W. Europe Standard Time"),
    ("de-CH", "0807:00000807", "W. Europe Standard Time"),
    ("fr-FR", "040c:0000040c", "Romance Standard Time"),
    ("es-ES", "0c0a:0000040a", "Romance Standard Time"),
    ("it-IT", "0410:00000410", "W. Europe Standard Time"),
    ("en-GB", "0809:00000809", "GMT Standard Time"),
    ("en-IE", "1809:00001809", "GMT Standard Time"),
    ("en-US", "0409:00000409", ""),
];

/// Taal in de bestandsnaam van Microsoft (Win11_25H2_Dutch_x64.iso). Langere namen eerst.
const LANGS: [(&str, &str); 38] = [
    ("englishinternational", "en-GB"), ("brazilianportuguese", "pt-BR"), ("chinesesimplified", "zh-CN"), ("chinesetraditional", "zh-TW"),
    ("frenchcanadian", "fr-CA"), ("spanishmexico", "es-MX"), ("serbianlatin", "sr-Latn-RS"),
    ("arabic", "ar-SA"), ("bulgarian", "bg-BG"), ("croatian", "hr-HR"), ("czech", "cs-CZ"), ("danish", "da-DK"), ("dutch", "nl-NL"),
    ("english", "en-US"), ("estonian", "et-EE"), ("finnish", "fi-FI"), ("french", "fr-FR"), ("german", "de-DE"), ("greek", "el-GR"),
    ("hebrew", "he-IL"), ("hungarian", "hu-HU"), ("italian", "it-IT"), ("japanese", "ja-JP"), ("korean", "ko-KR"), ("latvian", "lv-LV"),
    ("lithuanian", "lt-LT"), ("norwegian", "nb-NO"), ("polish", "pl-PL"), ("portuguese", "pt-PT"), ("romanian", "ro-RO"), ("russian", "ru-RU"),
    ("slovak", "sk-SK"), ("slovenian", "sl-SI"), ("spanish", "es-ES"), ("swedish", "sv-SE"), ("thai", "th-TH"), ("turkish", "tr-TR"), ("ukrainian", "uk-UA"),
];

fn plain(s: &str) -> String { s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect() }

/// Alleen gewone 64-bits ISO's van Windows 10 en 11.
fn supported(file: &str) -> bool {
    let low = file.to_lowercase();
    let p = plain(file);
    low.ends_with(".iso") && ["win10", "win11", "windows10", "windows11"].iter().any(|w| p.starts_with(w))
        && !["arm64", "x32", "x86", "32bit"].iter().any(|w| p.contains(w))
}

fn language(file: &str) -> Option<&'static str> {
    let p = plain(file);
    LANGS.iter().find(|(n, _)| p.contains(n)).map(|(_, l)| *l)
}

/// Foutcodes die de app vertaalt.
pub fn validate(s: &Settings) -> Result<(), String> {
    const TAKEN: [&str; 14] = ["administrator", "administrateur", "administrador", "guest", "gast", "defaultaccount", "wdagutilityaccount",
        "helpassistant", "krbtgt", "local", "none", "system", "defaultuser0", "public"];
    let u = &s.user;
    if !u.is_empty() {
        let bad = u.chars().any(|c| c.is_control() || "\"/\\[]:;|=,+*?<>@%&$^'`".contains(c));
        if bad || u.trim() != u || u.ends_with('.') || u.encode_utf16().count() > 20 || TAKEN.contains(&u.to_lowercase().as_str()) { return Err("WIN_USER".into()); }
    }
    let p = &s.pc;
    if !p.is_empty() {
        let bad = !p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') || p.starts_with('-') || p.ends_with('-') || p.chars().all(|c| c.is_ascii_digit());
        if bad || p.len() > 15 { return Err("WIN_PC".into()); }
        if p.eq_ignore_ascii_case(u) { return Err("WIN_SAME".into()); }
    }
    if !s.region.is_empty() && !REGIONS.iter().any(|r| r.0 == s.region) { return Err("Unknown region.".into()); }
    Ok(())
}

fn component(name: &str, body: &str) -> String {
    format!("    <component name=\"{name}\" processorArchitecture=\"amd64\" publicKeyToken=\"31bf3856ad364e35\" language=\"neutral\" versionScope=\"nonSxS\">\n{body}    </component>\n")
}

/// Antwoordbestand voor één ISO. De namen zijn vooraf gecontroleerd, dus hoeven niet ge-escaped te worden.
pub fn xml(s: &Settings, lang: Option<&str>) -> String {
    let mut x = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<unattend xmlns=\"urn:schemas-microsoft-com:unattend\" xmlns:wcm=\"http://schemas.microsoft.com/WMIConfig/2002/State\">\n");
    // Zonder (leeg) sleutelveld stopt Setup. Geen schijfindeling: die keuze blijft op het scherm staan.
    x += "  <settings pass=\"windowsPE\">\n";
    x += &component("Microsoft-Windows-Setup", "      <UserData>\n        <ProductKey>\n          <Key />\n        </ProductKey>\n        <AcceptEula>true</AcceptEula>\n      </UserData>\n");
    x += "  </settings>\n";
    if !s.pc.is_empty() {
        x += "  <settings pass=\"specialize\">\n";
        x += &component("Microsoft-Windows-Shell-Setup", &format!("      <ComputerName>{}</ComputerName>\n", s.pc));
        x += "  </settings>\n";
    }
    let mut oobe = String::new();
    let region = REGIONS.iter().find(|r| r.0 == s.region);
    if let Some((loc, kb, _)) = region {
        let ui = lang.map(|l| format!("      <UILanguage>{l}</UILanguage>\n")).unwrap_or_default();
        oobe += &component("Microsoft-Windows-International-Core",
            &format!("      <InputLocale>{kb}</InputLocale>\n      <SystemLocale>{loc}</SystemLocale>\n{ui}      <UserLocale>{loc}</UserLocale>\n"));
    }
    let mut shell = String::new();
    if s.privacy || !s.user.is_empty() {
        shell += "      <OOBE>\n        <HideEULAPage>true</HideEULAPage>\n";
        if !s.user.is_empty() { shell += "        <HideOnlineAccountScreens>true</HideOnlineAccountScreens>\n"; }
        if s.privacy { shell += "        <ProtectYourPC>3</ProtectYourPC>\n"; }
        shell += "      </OOBE>\n";
    }
    if let Some((_, _, tz)) = region { if !tz.is_empty() { shell += &format!("      <TimeZone>{tz}</TimeZone>\n"); } }
    if !s.user.is_empty() {
        // Leeg wachtwoord; Windows laat bij de eerste aanmelding een eigen wachtwoord kiezen.
        let u = &s.user;
        shell += &format!("      <UserAccounts>\n        <LocalAccounts>\n          <LocalAccount wcm:action=\"add\">\n            <Name>{u}</Name>\n            <DisplayName>{u}</DisplayName>\n            <Group>Administrators</Group>\n            <Password>\n              <Value></Value>\n              <PlainText>true</PlainText>\n            </Password>\n          </LocalAccount>\n        </LocalAccounts>\n      </UserAccounts>\n");
        shell += "      <FirstLogonCommands>\n";
        for (i, c) in [format!("net user \"{u}\" /logonpasswordchg:yes"), "net accounts /maxpwage:unlimited".to_string()].iter().enumerate() {
            shell += &format!("        <SynchronousCommand wcm:action=\"add\">\n          <Order>{}</Order>\n          <CommandLine>{c}</CommandLine>\n        </SynchronousCommand>\n", i + 1);
        }
        shell += "      </FirstLogonCommands>\n";
    }
    if !shell.is_empty() { oobe += &component("Microsoft-Windows-Shell-Setup", &shell); }
    if s.no_encryption { oobe += &component("Microsoft-Windows-SecureStartup-FilterDriver", "      <PreventDeviceEncryption>true</PreventDeviceEncryption>\n"); }
    if !oobe.is_empty() { x += &format!("  <settings pass=\"oobeSystem\">\n{oobe}  </settings>\n"); }
    x + "</unattend>\n"
}

pub fn load(root: &Path) -> Settings {
    std::fs::read_to_string(root.join(DIR).join(SETTINGS)).ok().and_then(|t| serde_json::from_str(&t).ok())
        .filter(|s| validate(s).is_ok()).unwrap_or_default()
}

/// Ondersteunde Windows-ISO's op de stick.
pub fn isos(root: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(root.join("Windows")).map(|d| d.flatten().filter(|e| e.path().is_file())
        .map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| supported(n)).collect()).unwrap_or_default();
    v.sort();
    v
}

pub fn save(root: &Path, s: &Settings) -> Result<(), String> {
    validate(s)?;
    let dir = root.join(DIR);
    if s.is_empty() {
        // Alleen eigen bestanden weghalen; de map zelf alleen als hij leeg is.
        clear_xml(&dir)?;
        let f = dir.join(SETTINGS);
        if f.exists() { std::fs::remove_file(&f).map_err(|e| e.to_string())?; }
        let _ = std::fs::remove_dir(&dir);
        return Ok(());
    }
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::fs::write(dir.join(SETTINGS), serde_json::to_string_pretty(s).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

fn clear_xml(dir: &Path) -> Result<(), String> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Ok(()) };
    for e in rd.flatten() {
        let n = e.file_name().to_string_lossy().to_string();
        if n.starts_with("flashr-") && n.ends_with(".xml") { std::fs::remove_file(e.path()).map_err(|e| e.to_string())?; }
    }
    Ok(())
}

/// Schrijft per Windows-ISO een antwoordbestand en geeft de regels voor ventoy.json.
/// In het bootmenu kan de gebruiker nog kiezen om zonder deze instellingen te starten.
pub fn config_entries(root: &Path) -> Result<Vec<serde_json::Value>, String> {
    let dir = root.join(DIR);
    clear_xml(&dir)?;
    let s = load(root);
    if s.is_empty() { return Ok(vec![]); }
    let mut out = vec![];
    for (i, iso) in isos(root).iter().enumerate() {
        let name = format!("flashr-{}.xml", i + 1);
        std::fs::write(dir.join(&name), xml(&s, language(iso))).map_err(|e| e.to_string())?;
        out.push(serde_json::json!({ "image": format!("/Windows/{iso}"), "template": [format!("/{DIR}/{name}")], "autosel": 1, "timeout": 10 }));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full() -> Settings { Settings { user: "José".into(), pc: "Werkplek-1".into(), region: "nl-NL".into(), privacy: true, no_encryption: true } }

    #[test]
    fn picks_only_supported_isos() {
        for n in ["Win11_25H2_Dutch_x64.iso", "Win10_22H2_English_x64v1.iso", "Windows 11.iso"] { assert!(supported(n), "{n}"); }
        for n in ["Win11_25H2_English_Arm64.iso", "Win10_22H2_Dutch_x32v1.iso", "Win8.1.iso", "Win7.iso", "Win11.img", "Windows Server 2025.iso"] { assert!(!supported(n), "{n}"); }
        assert_eq!(language("Win11_25H2_EnglishInternational_x64.iso"), Some("en-GB"));
        assert_eq!(language("Win11_25H2_Chinese_Simplified_x64.iso"), Some("zh-CN"));
        assert_eq!(language("Win11.iso"), None);
    }

    #[test]
    fn refuses_names_windows_refuses() {
        for u in ["Administrator", "a/b", "a&b", "$$X$$", "x ", "abcdefghijklmnopqrstu", "a."] { assert_eq!(validate(&Settings { user: u.into(), ..Default::default() }), Err("WIN_USER".into()), "{u}"); }
        for p in ["12345", "a b", "-pc", "abcdefghijklmnop", "é"] { assert_eq!(validate(&Settings { pc: p.into(), ..Default::default() }), Err("WIN_PC".into()), "{p}"); }
        assert_eq!(validate(&Settings { user: "Jan".into(), pc: "JAN".into(), ..Default::default() }), Err("WIN_SAME".into()));
        assert!(validate(&full()).is_ok());
    }

    #[test]
    fn never_touches_the_disk_choice() {
        let x = xml(&full(), Some("nl-NL"));
        assert!(!x.contains("DiskConfiguration") && !x.contains("InstallTo") && !x.contains("$$"));
        assert!(x.contains("<ComputerName>Werkplek-1<") && x.contains("<UILanguage>nl-NL<") && x.contains("<Name>José<"));
        if let Ok(d) = std::env::var("FLASHR_XML_OUT") {
            std::fs::write(format!("{d}/full.xml"), &x).unwrap();
            std::fs::write(format!("{d}/min.xml"), xml(&Settings { privacy: true, ..Default::default() }, None)).unwrap();
        }
    }

    #[test]
    fn follows_the_isos_on_the_stick() {
        let root = std::env::temp_dir().join(format!("flashr-unattend-{}", std::process::id()));
        std::fs::create_dir_all(root.join("Windows")).unwrap();
        std::fs::write(root.join("Windows/Win11_25H2_Dutch_x64.iso"), b"").unwrap();
        std::fs::write(root.join("Windows/Win10_22H2_German_x64v1.iso"), b"").unwrap();
        assert!(config_entries(&root).unwrap().is_empty());
        save(&root, &full()).unwrap();
        assert_eq!(load(&root), full());
        let e = config_entries(&root).unwrap();
        assert_eq!(e.len(), 2);
        for v in &e {
            let t = std::fs::read_to_string(root.join(v["template"][0].as_str().unwrap().trim_start_matches('/'))).unwrap();
            assert!(t.contains(if v["image"].as_str().unwrap().contains("German") { "<UILanguage>de-DE<" } else { "<UILanguage>nl-NL<" }));
        }
        std::fs::remove_file(root.join("Windows/Win10_22H2_German_x64v1.iso")).unwrap();
        assert_eq!(config_entries(&root).unwrap().len(), 1);
        assert!(!root.join(DIR).join("flashr-2.xml").exists());
        save(&root, &Settings::default()).unwrap();
        assert!(config_entries(&root).unwrap().is_empty() && !root.join(DIR).exists());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
