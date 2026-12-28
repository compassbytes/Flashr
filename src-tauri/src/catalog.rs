//! De Flashr-catalogus: welke besturingssystemen en tools beschikbaar zijn,
//! met officiële downloadlink en SHA-256 per bestand.

use serde::{Deserialize, Serialize};

const CATALOG_JSON: &str = include_str!("../catalog.json");

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Download {
    pub url: String,
    pub sha256: String,
    pub file: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetServer {
    pub version: String,
    pub url: String,
    pub sha256: String,
    pub file: String,
}

/// Netwerkserver uit de catalogus; een oudere online catalogus zonder dit veld valt terug op de ingebouwde.
pub fn netserver() -> Option<NetServer> {
    let ok = |n: &NetServer| (n.url.starts_with("https://flashr.compassbytes.com/") || n.url.starts_with("https://compassbytes.com/")
        || n.url.starts_with("https://github.com/compassbytes/Flashr/releases/download/"))
        && n.sha256.len() == 64 && n.sha256.chars().all(|c| c.is_ascii_hexdigit());
    load().netserver.filter(ok).or_else(|| builtin().netserver.filter(ok))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Engine {
    pub name: String,
    pub version: String,
    pub license: String,
    pub windows: Download,
    pub linux: Download,
}

/// Eén driverpakket van Microsoft binnen het item "Drivers".
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Part { pub name: String, pub url: String, pub sha256: String, pub size: u64 }

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: String,
    pub name: String,
    pub version: String,
    /// "os" of "tool"
    pub category: String,
    pub group: String,
    pub summary: String,
    pub size_bytes: u64,
    pub url: String,
    /// Vaste checksum; leeg als `sha256_url` gebruikt wordt.
    #[serde(default)]
    pub sha256: String,
    /// Officieel checksum-bestand (SHA256SUMS/CHECKSUM) van de maker; Flashr leest de regel van dit bestand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256_url: Option<String>,
    /// Alleen bij een ingepakte download (.zip of .bz2): checksum van de maker voor het ingepakte bestand.
    /// `sha256` is dan die van de uitgepakte ISO.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub archive_sha256: Option<String>,
    /// Meer downloads die samen één bestand worden (Drivers). `sha256` is dan die van het geheel.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<Part>,
    /// Geen directe download (Windows): officiële pagina, of leeg als die er niet meer is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manual: Option<String>,
    /// Distro-familie (één tegel met keuzemenu) en de naam van deze versie daarbinnen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub family: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant: Option<String>,
    /// Map op de stick voor niet-opstartbare pakketten (bijv. "Drivers/Intel"). Leeg = flashr/.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    /// Subcategorie bij Hulptools (disks, backup, repair, wipe, net, test).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sub: Option<String>,
    /// false: niet door Microsoft ondertekend, start dus alleen met Secure Boot uit (tools/find_signed.py).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secure_boot: Option<bool>,
    pub file: String,
    pub license: String,
    pub homepage: String,
    #[serde(default)]
    pub color: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Catalog {
    pub version: u32,
    pub updated: String,
    pub engine: Engine,
    /// Netwerkserver-image (FlashrNet) voor in de root van de stick
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub netserver: Option<NetServer>,
    pub items: Vec<Item>,
    /// Items voor Flashr 0.2.5 en nieuwer. Apart, want oudere versies kunnen niet uitpakken
    /// en openen bij een item zonder vaste link het Windows-venster.
    #[serde(default, skip_serializing)]
    pub more_items: Vec<Item>,
    /// Driverpakketten, voor Flashr 0.2.28 en nieuwer (oudere versies kunnen ze niet samenvoegen).
    #[serde(default, skip_serializing)]
    pub drivers: Vec<Item>,
    /// Probleemkeuzes voor de pagina Repareren.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problems: Option<serde_json::Value>,
}

/// Online catalogus: het bestand in de repo zelf (tak main). Zo krijgt Flashr de nieuwste motor
/// en ISO-versies zonder app-update. Gaat er iets mis, dan blijft de ingebouwde versie gelden.
pub const REMOTE_URL: &str = "https://raw.githubusercontent.com/compassbytes/Flashr/main/src-tauri/catalog.json";
static CACHE: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

/// Zet de extra items bij de rest; wat niet klopt, telt niet mee.
fn merged(mut c: Catalog) -> Catalog {
    let more = std::mem::take(&mut c.more_items);
    let drivers = std::mem::take(&mut c.drivers);
    // Alleen rechtstreeks van Microsoft
    let from_ms = |p: &Part| is_sha(&p.sha256) && p.url.strip_prefix("https://").and_then(|u| u.split('/').next()).is_some_and(|h| h.ends_with(".windowsupdate.com"));
    c.items.extend(drivers.into_iter().filter(|i| !i.parts.is_empty() && i.fixed_sha() && !i.bootable() && i.parts.iter().all(from_ms)));
    c.items.extend(more.into_iter().filter(|i| {
        let sum = i.fixed_sha() || (i.archive_sha256.is_none() && i.sha256_url.is_some());
        (i.manual.is_some() || sum) && i.archive_sha256.as_deref().is_none_or(is_sha)
    }));
    c
}

fn builtin() -> Catalog {
    merged(serde_json::from_str(CATALOG_JSON).expect("catalog.json is ongeldig"))
}

/// Alleen een catalogus met https-links, geldige checksums en een motor van Ventoy's eigen GitHub.
fn valid(c: &Catalog) -> bool {
    let sha = |s: &str| s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit());
    let eng = |d: &Download| d.url.starts_with("https://github.com/ventoy/Ventoy/releases/download/") && sha(&d.sha256) && !d.file.contains(['/', '\\']);
    eng(&c.engine.windows) && eng(&c.engine.linux) && !c.items.is_empty()
        && c.items.iter().all(|i| i.url.starts_with("https://") && (i.manual.is_some() || sha(&i.sha256) || i.sha256_url.as_deref().is_some_and(|u| u.starts_with("https://"))) && !i.file.contains(['/', '\\']) && !i.file.contains(".."))
}

/// Vult de checksum in vanuit het officiële checksum-bestand als die niet vast in de catalogus staat.
/// Kent de vormen "HASH  bestand", "HASH *bestand" en "SHA256 (bestand) = HASH".
impl Item {
    /// Map voor dit item op de stick: alleen "Drivers/<Naam>" is toegestaan, anders flashr/.
    pub fn dir(&self) -> String {
        match &self.folder {
            Some(f) if f.starts_with("Drivers/") && f.len() > 8 && f[8..].chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') => f.clone(),
            // Bootbare bestanden per categorie in een eigen map: zo krijgt het bootmenu mappen.
            _ => match self.group.as_str() {
                "Windows" => "Windows",
                "Server & NAS" => "Server",
                "Tools" => "Tools",
                _ => "Linux",
            }.into(),
        }
    }
    /// Pad van (een versie van) dit bestand op de stick. Sticks van voor 0.1.32 hebben alles in /flashr.
    pub fn file_on(&self, root: &std::path::Path, file: &str) -> std::path::PathBuf {
        let p = root.join(self.dir()).join(file);
        let legacy = root.join(LEGACY_DIR).join(file);
        if !p.exists() && self.bootable() && legacy.exists() { legacy } else { p }
    }
    pub fn path_on(&self, root: &std::path::Path) -> std::path::PathBuf { self.file_on(root, &self.file) }
    /// Vast controlegetal in de catalogus (anders komt het van de lijst van de maker).
    pub fn fixed_sha(&self) -> bool { is_sha(&self.sha256) }
    pub fn bootable(&self) -> bool { !self.dir().starts_with("Drivers/") }
}

/// Oude plek van alle bootbestanden (tot en met 0.1.31).
pub const LEGACY_DIR: &str = "flashr";
/// Mappen met bootbare bestanden die Flashr beheert (ook de oude).
pub const BOOT_DIRS: [&str; 5] = ["Linux", "Server", "Tools", "Windows", LEGACY_DIR];
/// Map voor eigen bestanden: Windows-ISO's in /Windows, de rest in /eigen.
pub fn own_dir(name: &str) -> &'static str {
    let n = name.to_lowercase();
    if n.starts_with("win") && n.ends_with(".iso") { "Windows" } else { "eigen" }
}
/// Eigen bestanden op de stick (zonder de catalogusbestanden in /Windows), als volledige paden.
pub fn own_files(root: &std::path::Path, cat: &Catalog) -> Vec<std::path::PathBuf> {
    let mut out = vec![];
    for d in ["eigen", "Windows"] {
        if let Ok(rd) = std::fs::read_dir(root.join(d)) {
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().to_string();
                if e.path().is_file() && !name.ends_with(".part") && !cat.items.iter().any(|i| i.file == name) { out.push(e.path()); }
            }
        }
    }
    out
}

/// Opgehaalde checksumlijsten (per URL), gedeeld door alle sticks en taken in deze sessie.
static SHA_LISTS: std::sync::Mutex<Option<std::collections::HashMap<String, String>>> = std::sync::Mutex::new(None);
/// Begin van de foutmelding als de officiële checksumbron niet antwoordt (de app herkent dit).
pub const SOURCE_DOWN: &str = "Checksum source not reachable";

async fn fetch_list(url: &str, patient: bool) -> Result<String, String> {
    if let Some(t) = SHA_LISTS.lock().unwrap().as_ref().and_then(|m| m.get(url).cloned()) { return Ok(t); }
    let client = reqwest::Client::builder().referer(false).user_agent(concat!("Flashr/", env!("CARGO_PKG_VERSION")))
        .timeout(std::time::Duration::from_secs(20)).build().map_err(|e| e.to_string())?;
    let mut last = String::new();
    let job = crate::job::current();
    let start = std::time::Instant::now();
    // Oplopende wachttijd: mirrors weigeren soms even bij veel verkeer, en een korte netwerkstoring gaat zo voorbij
    for wait in [0u64, 3, 8, 10, 12, 12] {
        if wait > 0 {
            if !patient || job.net_down() || start.elapsed().as_secs() > 60 { break; }
            job.sleep(std::time::Duration::from_secs(wait)).await?;
        }
        match client.get(url).send().await.and_then(|r| r.error_for_status()) {
            Ok(r) => match r.text().await {
                Ok(t) => { job.set_net(true); SHA_LISTS.lock().unwrap().get_or_insert_with(Default::default).insert(url.to_string(), t.clone()); return Ok(t); }
                Err(e) => last = e.to_string(),
            },
            Err(e) => last = e.status().map(|s| format!("HTTP {}", s.as_u16())).unwrap_or_else(|| if e.is_timeout() { "timeout".into() } else { "no answer".into() }),
        }
    }
    if !last.starts_with("HTTP") { job.set_net(false); }
    Err(last)
}

fn is_sha(s: &str) -> bool { s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit()) }

/// Controlegetal van dit bestand uit een officiële lijst, of uit een bestand met alleen de hash.
fn sha_in(txt: &str, file: &str) -> Option<String> {
    for l in txt.lines().map(str::trim) {
        if !l.split(|c: char| c.is_whitespace() || c == '*' || c == '(' || c == ')').any(|w| w == file) { continue; }
        if let Some(h) = l.split(|c: char| !c.is_ascii_hexdigit()).find(|w| is_sha(w)) { return Some(h.to_lowercase()); }
    }
    txt.split_whitespace().find(|w| is_sha(w)).filter(|_| txt.lines().filter(|l| !l.trim().is_empty()).count() == 1).map(str::to_lowercase)
}

/// Controlegetal van de nieuwste uitgave volgens de maker: één korte poging, None als dat niet lukt.
pub async fn latest_sha(item: &Item) -> Option<String> {
    static TRIED: std::sync::Mutex<Option<std::collections::HashMap<String, std::time::Instant>>> = std::sync::Mutex::new(None);
    let url = item.sha256_url.as_deref().filter(|u| u.starts_with("https://"))?;
    if let Some(t) = SHA_LISTS.lock().unwrap().as_ref().and_then(|m| m.get(url).cloned()) { return sha_in(&t, &item.file); }
    {
        // Pas geprobeerd en geen antwoord: niet bij elke klik opnieuw wachten
        let mut g = TRIED.lock().unwrap();
        let m = g.get_or_insert_with(Default::default);
        if m.get(url).is_some_and(|t| t.elapsed().as_secs() < 600) { return None; }
        m.insert(url.to_string(), std::time::Instant::now());
    }
    let client = reqwest::Client::builder().referer(false).user_agent(concat!("Flashr/", env!("CARGO_PKG_VERSION")))
        .timeout(std::time::Duration::from_secs(5)).build().ok()?;
    let txt = client.get(url).send().await.ok()?.error_for_status().ok()?.text().await.ok()?;
    SHA_LISTS.lock().unwrap().get_or_insert_with(Default::default).insert(url.to_string(), txt.clone());
    sha_in(&txt, &item.file)
}

/// `patient` = langer blijven proberen als de lijst niet antwoordt.
pub async fn resolve_sha(item: &mut Item, patient: bool) -> Result<(), String> {
    if is_sha(&item.sha256) { return Ok(()); }
    let url = item.sha256_url.clone().filter(|u| u.starts_with("https://")).ok_or(format!("No checksum known for {}.", item.name))?;
    let host = url.trim_start_matches("https://").split('/').next().unwrap_or_default().to_string();
    let txt = fetch_list(&url, patient).await
        .map_err(|why| if why == crate::job::STOPPED { why } else { format!("{SOURCE_DOWN}: the official checksum list for {} ({host}) did not answer ({why}).", item.name) })?;
    if let Some(h) = sha_in(&txt, &item.file) { item.sha256 = h; return Ok(()); }
    Err(format!("{SOURCE_DOWN}: the official checksum list ({host}) does not mention {} yet.", item.file))
}

pub fn load() -> Catalog {
    let base = builtin();
    if let Some(p) = CACHE.get() {
        if let Some(c) = std::fs::read_to_string(p).ok().and_then(|t| serde_json::from_str::<Catalog>(&t).ok()).map(merged) {
            if c.version >= base.version && valid(&c) { return c; }
        }
    }
    base
}

/// Bij het opstarten op de achtergrond de online catalogus ophalen en bewaren.
/// Plek van de online kopie vastleggen (bij het starten).
pub(crate) fn set_cache(data_dir: &std::path::Path) { let _ = CACHE.set(data_dir.join("catalog-online.json")); }

/// Online catalogus ophalen en (alleen als hij geldig en niet ouder is) bewaren.
/// Geeft "updated", "same" of "offline" terug.
pub async fn refresh_now(data_dir: std::path::PathBuf) -> &'static str {
    set_cache(&data_dir);
    let path = data_dir.join("catalog-online.json");
    let Ok(client) = reqwest::Client::builder().user_agent(concat!("Flashr/", env!("CARGO_PKG_VERSION"))).timeout(std::time::Duration::from_secs(5)).build() else { return "offline" };
    let Some(r) = client.get(REMOTE_URL).send().await.ok().filter(|r| r.status().is_success()) else { return "offline" };
    let Ok(text) = r.text().await else { return "offline" };
    let Ok(c) = serde_json::from_str::<Catalog>(&text).map(merged) else { return "offline" };
    if c.version < builtin().version || !valid(&c) { return "same"; }
    let old = std::fs::read_to_string(&path).ok();
    if old.as_deref() == Some(text.as_str()) { return "same"; }
    let _ = std::fs::create_dir_all(&data_dir);
    let _ = std::fs::write(&path, &text);
    "updated"
}

#[cfg(test)]
mod tests {
    #[test]
    fn catalog_parses() {
        let c = super::builtin();
        assert!(super::valid(&c));
        let raw: serde_json::Value = serde_json::from_str(super::CATALOG_JSON).unwrap();
        let all = |k: &str| raw[k].as_array().map_or(0, |a| a.len());
        assert_eq!(c.items.len(), all("items") + all("moreItems") + all("drivers"), "een extra item valt weg");
        for i in &c.items {
            assert!(i.sha256.len() == 64 || i.sha256_url.is_some() || i.manual.is_some(), "{}", i.id);
        }
    }
}
