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
    /// "home" of "pro"; leeg = Windows vraagt het zelf (of leest het uit de pc).
    pub edition: String,
    /// Netwerkvraag overslaan (alleen samen met een lokaal account).
    pub skip_wifi: bool,
    /// Tips, reclame en webresultaten in Start en Zoeken uit.
    pub no_ads: bool,
    /// Voorgeïnstalleerde extra apps weglaten.
    pub fewer_apps: bool,
    pub show_ext: bool,
    pub dark: bool,
    pub taskbar_left: bool,
    pub classic_menu: bool,
    pub no_fast_start: bool,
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

/// Algemene installatiesleutels van Microsoft: kiezen alleen de editie en activeren niets.
const EDITIONS: [(&str, &str); 2] = [("home", "YTMG3-N6DKC-DKB77-7M9GH-8HVX7"), ("pro", "VK7JG-NPHTM-C97JM-9MPGT-3V66T")];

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

pub(crate) fn language(file: &str) -> Option<&'static str> {
    let (p, low) = (plain(file), file.to_lowercase());
    // Nieuwe namen hebben een taalcode: Windows11_Client_x64_en-us_26300.9457.iso
    LANGS.iter().find(|(n, _)| p.contains(n)).or_else(|| LANGS.iter().find(|(_, l)| low.split(['_', ' ', '.']).any(|x| x == l.to_lowercase()))).map(|(_, l)| *l)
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
    if !s.edition.is_empty() && !EDITIONS.iter().any(|e| e.0 == s.edition) { return Err("Unknown edition.".into()); }
    Ok(())
}

fn component(name: &str, body: &str) -> String {
    format!("    <component name=\"{name}\" processorArchitecture=\"amd64\" publicKeyToken=\"31bf3856ad364e35\" language=\"neutral\" versionScope=\"nonSxS\">\n{body}    </component>\n")
}

fn reg(key: &str, name: &str, value: u8) -> String { format!("reg add \"{key}\" /v {name} /t REG_DWORD /d {value} /f") }

/// Opdrachten voor de hele pc, tijdens de installatie. Windows staat hier hooguit 259 tekens per opdracht toe.
fn machine_commands(s: &Settings) -> Vec<String> {
    let mut c = vec![];
    if s.no_ads { c.push(reg("HKLM\\Software\\Policies\\Microsoft\\Windows\\CloudContent", "DisableWindowsConsumerFeatures", 1)); }
    if s.no_fast_start { c.push(reg("HKLM\\System\\CurrentControlSet\\Control\\Session Manager\\Power", "HiberbootEnabled", 0)); }
    if s.fewer_apps {
        c.push("powershell.exe -NoProfile -NonInteractive -Command \"Get-AppxProvisionedPackage -Online | ? DisplayName -match 'BingNews|BingWeather|Solitaire|Clipchamp|OfficeHub|FeedbackHub|MicrosoftTeams|MSTeams' | Remove-AppxProvisionedPackage -Online\"".into());
    }
    c
}

/// Opdrachten voor de eerste gebruiker, bij de eerste aanmelding.
fn user_commands(s: &Settings) -> Vec<String> {
    const CV: &str = "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion";
    let mut c = vec![];
    if !s.user.is_empty() {
        c.push(format!("net user \"{}\" /logonpasswordchg:yes", s.user));
        c.push("net accounts /maxpwage:unlimited".into());
    }
    if s.no_ads {
        c.push(reg(&format!("{CV}\\ContentDeliveryManager"), "SystemPaneSuggestionsEnabled", 0));
        c.push(reg(&format!("{CV}\\Search"), "BingSearchEnabled", 0));
    }
    if s.show_ext { c.push(reg(&format!("{CV}\\Explorer\\Advanced"), "HideFileExt", 0)); }
    if s.taskbar_left { c.push(reg(&format!("{CV}\\Explorer\\Advanced"), "TaskbarAl", 0)); }
    if s.dark { for n in ["AppsUseLightTheme", "SystemUsesLightTheme"] { c.push(reg(&format!("{CV}\\Themes\\Personalize"), n, 0)); } }
    if s.classic_menu { c.push("reg add \"HKCU\\Software\\Classes\\CLSID\\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\\InprocServer32\" /ve /t REG_SZ /d \"\" /f".into()); }
    c
}

/// Zoekt de stick en start daar de hulp van Flashr-Deployer.
fn helper(step: &str) -> String {
    let dir = crate::deploy::DIR.replace('/', "\\");
    format!("cmd /c for %d in (C D E F G H I J K L M N O P Q R S T U V W X Y Z) do if exist %d:\\{dir}\\deploy.ini start /wait %d:\\{dir}\\flashr-deployer.exe {step}")
}

/// Antwoordbestand voor één ISO. De namen zijn vooraf gecontroleerd, dus hoeven niet ge-escaped te worden.
pub fn xml(s: &Settings, lang: Option<&str>, programs: bool) -> String {
    let mut x = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<unattend xmlns=\"urn:schemas-microsoft-com:unattend\" xmlns:wcm=\"http://schemas.microsoft.com/WMIConfig/2002/State\">\n");
    // Zonder (leeg) sleutelveld stopt Setup. Geen schijfindeling: die keuze blijft op het scherm staan.
    let key = EDITIONS.iter().find(|e| e.0 == s.edition).map(|e| format!("<Key>{}</Key>", e.1)).unwrap_or("<Key />".into());
    x += "  <settings pass=\"windowsPE\">\n";
    x += &component("Microsoft-Windows-Setup", &format!("      <UserData>\n        <ProductKey>\n          {key}\n        </ProductKey>\n        <AcceptEula>true</AcceptEula>\n      </UserData>\n"));
    x += "  </settings>\n";
    let mut machine = machine_commands(s);
    // De hulp van Flashr-Deployer zet zichzelf klaar; ontbreekt de stick hier nog, dan volgt een tweede kans bij de eerste aanmelding
    if programs { machine.push(helper("prepare")); }
    if !s.pc.is_empty() || !machine.is_empty() {
        x += "  <settings pass=\"specialize\">\n";
        if !s.pc.is_empty() { x += &component("Microsoft-Windows-Shell-Setup", &format!("      <ComputerName>{}</ComputerName>\n", s.pc)); }
        if !machine.is_empty() {
            let run: String = machine.iter().enumerate().map(|(i, c)| format!("        <RunSynchronousCommand wcm:action=\"add\">\n          <Order>{}</Order>\n          <Path>{c}</Path>\n        </RunSynchronousCommand>\n", i + 1)).collect();
            x += &component("Microsoft-Windows-Deployment", &format!("      <RunSynchronous>\n{run}      </RunSynchronous>\n"));
        }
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
        if !s.user.is_empty() && s.skip_wifi { shell += "        <HideWirelessSetupInOOBE>true</HideWirelessSetupInOOBE>\n"; }
        if s.privacy { shell += "        <ProtectYourPC>3</ProtectYourPC>\n"; }
        shell += "      </OOBE>\n";
    }
    if let Some((_, _, tz)) = region { if !tz.is_empty() { shell += &format!("      <TimeZone>{tz}</TimeZone>\n"); } }
    if !s.user.is_empty() {
        // Leeg wachtwoord; Windows laat bij de eerste aanmelding een eigen wachtwoord kiezen.
        let u = &s.user;
        shell += &format!("      <UserAccounts>\n        <LocalAccounts>\n          <LocalAccount wcm:action=\"add\">\n            <Name>{u}</Name>\n            <DisplayName>{u}</DisplayName>\n            <Group>Administrators</Group>\n            <Password>\n              <Value></Value>\n              <PlainText>true</PlainText>\n            </Password>\n          </LocalAccount>\n        </LocalAccounts>\n      </UserAccounts>\n");
    }
    let mut first = user_commands(s);
    if programs { first.push(helper("late")); }
    if !first.is_empty() {
        shell += "      <FirstLogonCommands>\n";
        for (i, c) in first.iter().enumerate() {
            shell += &format!("        <SynchronousCommand wcm:action=\"add\">\n          <Order>{}</Order>\n          <CommandLine>{c}</CommandLine>\n        </SynchronousCommand>\n", i + 1);
        }
        shell += "      </FirstLogonCommands>\n";
    }
    if !shell.is_empty() { oobe += &component("Microsoft-Windows-Shell-Setup", &shell); }
    if s.no_encryption { oobe += &component("Microsoft-Windows-SecureStartup-FilterDriver", "      <PreventDeviceEncryption>true</PreventDeviceEncryption>\n"); }
    if !oobe.is_empty() { x += &format!("  <settings pass=\"oobeSystem\">\n{oobe}  </settings>\n"); }
    x + "</unattend>\n"
}

/// Antwoordbestand dat alleen een PowerShell-script meegeeft; alle vragen van Setup blijven. Het script start tijdens de installatie en staat dan
/// in $s. Het zit in het bestand zelf, want op dat moment heeft Windows vaak nog geen netwerk.
pub fn run_once(script: &str) -> String {
    use base64::Engine;
    let run = "powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command \"$x=[xml](gc $env:SystemRoot\\Panther\\unattend.xml -Raw);$s=[Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($x.unattend.Extensions.Flashr));iex $s\"";
    // Niets voor Setup zelf: met een leeg sleutelveld stopt Windows 10 ("cannot find the Microsoft Software License Terms")
    let start = component("Microsoft-Windows-Deployment", &format!("      <RunSynchronous>\n        <RunSynchronousCommand wcm:action=\"add\">\n          <Order>1</Order>\n          <Path>{run}</Path>\n        </RunSynchronousCommand>\n      </RunSynchronous>\n"));
    format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<unattend xmlns=\"urn:schemas-microsoft-com:unattend\" xmlns:wcm=\"http://schemas.microsoft.com/WMIConfig/2002/State\">\n  <settings pass=\"specialize\">\n{start}  </settings>\n  <Extensions xmlns=\"urn:flashr\"><Flashr>{}</Flashr></Extensions>\n</unattend>\n",
        base64::engine::general_purpose::STANDARD.encode(script))
}

/// Taal van een ISO, uit sources/lang.ini ("nl-nl = 3").
pub fn iso_lang(ini: &str) -> Option<String> {
    let l = ini.lines().skip_while(|l| !l.to_lowercase().contains("[available ui languages]")).nth(1)?.split('=').next()?.trim().to_string();
    (l.len() <= 12 && l.contains('-') && l.bytes().all(|b| b == b'-' || b.is_ascii_alphanumeric())).then_some(l)
}
/// Algemene sleutels van Microsoft per editie, zie EDITIONS: ze activeren niets, dat doet de licentie van de laptop zelf.
const KEYS: [(&str, &str); 5] = [("Core", "YTMG3-N6DKC-DKB77-7M9GH-8HVX7"), ("Professional", "VK7JG-NPHTM-C97JM-9MPGT-3V66T"), ("Education", "NW6C2-QMPVW-D7KKK-3GKT6-VCFB2"), ("Enterprise", "NPPR9-FWDCX-D2C8J-H872K-2YT43"), ("ProfessionalWorkstation", "NRG8B-VKK3Q-CXVCJ-9G2XF-6Q84J")];
/// Opnieuw inspoelen: alles wat Setup wil weten, ook welke schijf hij wist. Alleen gebruiken nadat die schijf herkend is.
/// Niets als de ISO de editie van deze laptop niet heeft: dan vraagt Setup het gewoon.
pub fn wipe(disk: u32, lang: &str, a: &crate::again::About, isos: &[String]) -> Option<String> {
    let has = |e: &str| isos.iter().position(|x| x == e);
    // Enterprise is meestal een Pro met een abonnement: dat komt na het aanmelden vanzelf terug
    let (i, key) = [a.edition.as_str(), if matches!(a.edition.as_str(), "Enterprise" | "Education" | "ProfessionalWorkstation") { "Professional" } else { "" }].iter()
        .find_map(|e| Some((has(e)? + 1, if e.ends_with("Eval") { "" } else { KEYS.iter().find(|k| k.0 == *e)?.1 })))?;
    // Een proefversie van Microsoft heeft geen sleutel
    let key = if key.is_empty() { String::new() } else { format!("        <ProductKey>\n          <Key>{key}</Key>\n          <WillShowUI>OnError</WillShowUI>\n        </ProductKey>\n") };
    let line = |k: &str, v: &str| if v.is_empty() { String::new() } else { format!("      <{k}>{v}</{k}>\n") };
    let keys = if a.keys.is_empty() { lang } else { &a.keys }; let here = if a.locale.is_empty() { lang } else { &a.locale };
    let intl = component("Microsoft-Windows-International-Core-WinPE", &format!("      <SetupUILanguage>\n        <UILanguage>{lang}</UILanguage>\n      </SetupUILanguage>\n{}{}{}{}", line("InputLocale", keys), line("SystemLocale", here), line("UILanguage", lang), line("UserLocale", here)));
    let part = |n: u32, kind: &str, size: &str| format!("            <CreatePartition wcm:action=\"add\">\n              <Order>{n}</Order>\n              <Type>{kind}</Type>\n              {size}\n            </CreatePartition>\n");
    let form = |n: u32, what: &str| format!("            <ModifyPartition wcm:action=\"add\">\n              <Order>{n}</Order>\n              <PartitionID>{n}</PartitionID>\n{what}            </ModifyPartition>\n");
    let disks = format!("      <DiskConfiguration>\n        <Disk wcm:action=\"add\">\n          <DiskID>{disk}</DiskID>\n          <WillWipeDisk>true</WillWipeDisk>\n          <CreatePartitions>\n{}{}{}          </CreatePartitions>\n          <ModifyPartitions>\n{}{}{}          </ModifyPartitions>\n        </Disk>\n      </DiskConfiguration>\n",
        part(1, "EFI", "<Size>300</Size>"), part(2, "MSR", "<Size>16</Size>"), part(3, "Primary", "<Extend>true</Extend>"),
        form(1, "              <Format>FAT32</Format>\n"), form(2, ""), form(3, "              <Format>NTFS</Format>\n"));
    let image = format!("      <ImageInstall>\n        <OSImage>\n          <InstallFrom>\n            <MetaData wcm:action=\"add\">\n              <Key>/IMAGE/INDEX</Key>\n              <Value>{i}</Value>\n            </MetaData>\n          </InstallFrom>\n          <InstallTo>\n            <DiskID>{disk}</DiskID>\n            <PartitionID>3</PartitionID>\n          </InstallTo>\n        </OSImage>\n      </ImageInstall>\n");
    let user = format!("      <UserData>\n{key}        <AcceptEula>true</AcceptEula>\n      </UserData>\n");
    Some(format!("  <settings pass=\"windowsPE\">\n{intl}{}  </settings>\n", component("Microsoft-Windows-Setup", &format!("{disks}{image}{user}"))))
}

/// Antwoordbestand voor een stick: start alleen dit script (een pad op de stick) in de Windows PE en daarna de pc opnieuw. Er staat niets in
/// over een schijf of versie, dus zonder dat script vraagt Setup gewoon alles.
pub fn only_run(lang: Option<&str>, script: &str) -> String {
    let lang = lang.map(|l| component("Microsoft-Windows-International-Core-WinPE", &format!("      <SetupUILanguage>\n        <UILanguage>{l}</UILanguage>\n      </SetupUILanguage>\n      <UILanguage>{l}</UILanguage>\n"))).unwrap_or_default();
    let run = format!("cmd /q /c (for %d in (C D E F G H I J K L M N O P Q R S T U V W Y Z) do if exist %d:\\{script} cmd /q /c %d:\\{script}) & wpeutil reboot");
    let run = component("Microsoft-Windows-Setup", &format!("      <RunSynchronous>\n        <RunSynchronousCommand wcm:action=\"add\">\n          <Order>1</Order>\n          <Path>{}</Path>\n        </RunSynchronousCommand>\n      </RunSynchronous>\n      <UserData>\n        <AcceptEula>true</AcceptEula>\n      </UserData>\n", run.replace('&', "&amp;")));
    format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<unattend xmlns=\"urn:schemas-microsoft-com:unattend\" xmlns:wcm=\"http://schemas.microsoft.com/WMIConfig/2002/State\">\n  <settings pass=\"windowsPE\">\n{lang}{run}  </settings>\n</unattend>\n")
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
    let programs = crate::deploy::on_stick(root);
    if s.is_empty() && !programs { return Ok(vec![]); }
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut out = vec![];
    for (i, iso) in isos(root).iter().enumerate() {
        let name = format!("flashr-{}.xml", i + 1);
        std::fs::write(dir.join(&name), xml(&s, language(iso), programs)).map_err(|e| e.to_string())?;
        out.push(serde_json::json!({ "image": format!("/Windows/{iso}"), "template": [format!("/{DIR}/{name}")], "autosel": 1, "timeout": 10 }));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full() -> Settings { Settings { user: "José".into(), pc: "Werkplek-1".into(), region: "nl-NL".into(), privacy: true, no_encryption: true, edition: "pro".into(), skip_wifi: true, no_ads: true, fewer_apps: true, show_ext: true, dark: true, taskbar_left: true, classic_menu: true, no_fast_start: true } }

    #[test]
    fn script_goes_along_in_the_answer_file() {
        let x = run_once("Say 'é' & <b>");
        let path = x.split("<Path>").nth(1).unwrap().split("</Path>").next().unwrap();
        assert!(path.len() <= 259 && !path.contains(['&', '<', '>']), "{}", path.len());
        assert!(x.contains("<Flashr>U2F5ICfDqScgJiA8Yj4=</Flashr>") && !x.contains("windowsPE"));
    }

    #[test]
    fn picks_only_supported_isos() {
        for n in ["Win11_25H2_Dutch_x64.iso", "Win10_22H2_English_x64v1.iso", "Windows 11.iso"] { assert!(supported(n), "{n}"); }
        for n in ["Win11_25H2_English_Arm64.iso", "Win10_22H2_Dutch_x32v1.iso", "Win8.1.iso", "Win7.iso", "Win11.img", "Windows Server 2025.iso"] { assert!(!supported(n), "{n}"); }
        assert_eq!(language("Win11_25H2_EnglishInternational_x64.iso"), Some("en-GB"));
        assert_eq!(language("Win11_25H2_Chinese_Simplified_x64.iso"), Some("zh-CN"));
        assert_eq!(language("Windows11_Client_x64_en-us_26300.9457.iso"), Some("en-US"));
        assert_eq!(language("Win11.iso"), None);
    }

    #[test]
    fn wipes_only_with_all_answers() {
        let isos: Vec<String> = ["Core", "CoreN", "Professional"].map(String::from).to_vec();
        let a = crate::again::About { edition: "Enterprise".into(), locale: "nl-NL".into(), keys: "0413:00020409".into(), ..Default::default() };
        let x = wipe(2, "en-US", &a, &isos).unwrap();
        assert!(x.matches("<DiskID>2</DiskID>").count() == 2 && x.contains("<Value>3</Value>") && x.contains("VK7JG") && x.contains("<InputLocale>0413:00020409<") && x.contains("<UserLocale>nl-NL<") && x.matches("<UILanguage>en-US<").count() == 2);
        assert!(wipe(0, "en-US", &crate::again::About { edition: "ServerStandard".into(), ..a.clone() }, &isos).is_none() && wipe(0, "en-US", &a, &[]).is_none());
        assert_eq!(iso_lang("[Available UI Languages]\r\nnl-nl = 3\r\n\r\n[Fallback Languages]\r\nnl-nl = en-us\r\n").as_deref(), Some("nl-nl"));
        assert!(iso_lang("").is_none() && iso_lang("[Available UI Languages]\n<x>-y = 3").is_none());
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
        let x = xml(&full(), Some("nl-NL"), true);
        // Windows weigert langere opdrachten in deze fase; & en < zouden het bestand breken
        assert!(helper("prepare").len() <= 259 && !helper("prepare").contains(['&', '<', '"']) && x.contains("flashr-deployer.exe prepare") && x.contains("flashr-deployer.exe late"));
        for c in machine_commands(&full()) { assert!(c.len() <= 259, "{}", c.len()); }
        for c in machine_commands(&full()).iter().chain(&user_commands(&full())) { assert!(!c.contains(['&', '<']) && c.is_ascii() == !c.contains("José")); }
        assert!(xml(&Settings { skip_wifi: true, privacy: true, ..Default::default() }, None, false).matches("HideWireless").count() == 0);
        assert!(!x.contains("DiskConfiguration") && !x.contains("InstallTo") && !x.contains("$$"));
        assert!(x.contains("<ComputerName>Werkplek-1<") && x.contains("<UILanguage>nl-NL<") && x.contains("<Name>José<"));
        if let Ok(d) = std::env::var("FLASHR_XML_OUT") {
            std::fs::write(format!("{d}/full.xml"), &x).unwrap();
            std::fs::write(format!("{d}/min.xml"), xml(&Settings { privacy: true, ..Default::default() }, None, false)).unwrap();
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
