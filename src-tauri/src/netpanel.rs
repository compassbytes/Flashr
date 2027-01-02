//! Pagina "FlashrNet": deze pc als netwerkserver. Start het hulpproces (netd) met beheerrechten,
//! houdt de stand bij voor het paneel en downloadt op aanvraag ontbrekende ISO's.
//! Offline modus aan: download blijft in de offline map. Uit: tijdelijke map, weg zodra geen pc hem meer gebruikt.
use crate::{builder, catalog, client};
use serde::{Deserialize, Serialize};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::AppHandle;

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Offer { pub key: String, pub name: String, pub folder: String, pub present: bool, pub size: u64, pub windows: bool, pub source: String }

#[derive(Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct NbItem { pub key: String, pub name: String, pub folder: String, pub status: String, pub pct: f64, pub temp: bool, pub size: u64 }
/// `id` = MAC-adres (of IP als dat onbekend is). `state`: menu, get (wacht op een download), load, done of stuck. `total` 0 = onbekend.
#[derive(Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct NbClient { pub id: String, pub ip: String, pub mac: String, pub bios: bool, pub key: String, pub name: String, pub state: String, pub bytes: u64, pub total: u64, pub file: String, pub ago: u64 }
/// Merk, model en serienummer van een pc, alleen in het geheugen zolang de server aanstaat.
#[derive(Serialize, Clone, Default)]
pub struct Hw {
    pub maker: String, pub model: String, pub serial: String,
    /// Merk en model letterlijk uit de BIOS: zo wil Intune ze.
    #[serde(skip)] pub make: String, #[serde(skip)] pub product: String,
    /// De hash zelf gaat niet naar het scherm, alleen of hij er is.
    #[serde(serialize_with = "is_there")] pub hash: String,
}
fn is_there<S: serde::Serializer>(v: &str, s: S) -> Result<S::Ok, S::Error> { s.serialize_bool(!v.is_empty()) }

/// Een lijst voor Intune, elke pc één keer. `hash`: het Autopilot-bestand, anders merk, model en serienummer (corporate identifiers, zonder kopregel).
/// Intune neemt hooguit 500 regels per Autopilot-bestand en 5000 per andere lijst: meer pc's worden meer bestanden.
fn intune_csv<'a>(pcs: impl Iterator<Item = &'a Hw>, hash: bool) -> Vec<String> {
    let rows: std::collections::BTreeMap<String, String> = pcs.filter(|h| !h.serial.is_empty()).filter_map(|h| {
        // Alleen gewone tekens: Intune weigert een Autopilot-bestand in Unicode
        let f = |v: &str| { let v: String = v.chars().filter(|c| c.is_ascii() && *c != '"').collect(); if v.contains(',') { format!("\"{v}\"") } else { v } };
        if hash { (!h.hash.is_empty()).then(|| (h.serial.clone(), format!("{},,{}", h.serial.replace([',', '"'], ""), h.hash))) }
        else { (!h.make.is_empty() && !h.product.is_empty()).then(|| (h.serial.clone(), format!("{},{},{}", f(&h.make), f(&h.product), h.serial.replace(['.', ',', '"'], "")))) }
    }).collect();
    let head = if hash { "Device Serial Number,Windows Product ID,Hardware Hash\r\n" } else { "" };
    rows.into_values().collect::<Vec<_>>().chunks(if hash { 500 } else { 5000 }).map(|c| format!("{head}{}\r\n", c.join("\r\n"))).collect()
}

/// Schrijft zo'n lijst, van één pc of van alle, op de plek die de gebruiker koos (`path`). Geeft het pad van het eerste bestand terug.
#[tauri::command(async)]
pub fn nb_intune(id: Option<String>, hash: bool, path: PathBuf) -> Result<String, String> {
    let files = P.lock().unwrap().as_ref().map(|p| intune_csv(p.st.hw.iter().filter(|(k, _)| id.as_ref().is_none_or(|i| i == *k)).map(|(_, h)| h), hash)).unwrap_or_default();
    if files.is_empty() { return Err("No PC has sent this yet".into()); }
    let to = crate::util::save_paths(&path, "csv", files.len());
    for (p, text) in to.iter().zip(&files) { std::fs::write(p, text).map_err(|e| e.to_string())?; }
    Ok(to[0].to_string_lossy().to_string())
}
/// Regel in het logboek, met de tijd (unix) erbij.
#[derive(Serialize, Clone)]
pub struct LogLine { pub at: u64, pub msg: String }
#[derive(Serialize, Clone)]
pub struct Pending { pub id: String, pub ip: String }
#[derive(Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct NbState {
    pub running: bool, pub starting: bool, pub ip: String, pub port: u16, pub error: Option<String>,
    pub items: Vec<NbItem>, pub clients: Vec<NbClient>, pub log: Vec<LogLine>, pub requests: u32,
    pub notes: Vec<Note>,
    pub hw: std::collections::HashMap<String, Hw>,
    /// Nieuwe pc's die op toestemming wachten.
    pub pending: Vec<Pending>,
    /// Pc's die hun keuze voor alleen de volgende start gebruikt hebben.
    pub once_done: Vec<String>,
    pub since: u64,
    /// Server stopt vanzelf op dit moment (unix-tijd), 0 = nooit.
    pub stop_at: u64,
    /// Zonder router: "link" (geen kabel), "wait" (zoekt router), "on" (deelt adressen uit), "foreign" (er is een router). Anders leeg.
    pub dhcp: String,
    /// Laptops met de Flashr-Client.
    pub seats: Vec<Seat>,
    /// Profiel (Public, Private, Domain) waarop beleid de firewallregel van Flashr negeert. Anders leeg.
    pub fw_blocked: String,
}

#[derive(Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Seat { #[serde(flatten)] pub seen: client::Seen, /** Seconden sinds het laatste teken; leeg = nog niet gezien. */ pub ago: Option<u64>, /** Opdracht die nog niet aangenomen is. */ pub waiting: bool, /** Wordt opnieuw ingespoeld. */ pub again: Option<Again>, #[serde(skip)] at: Option<std::time::Instant>, #[serde(skip)] job: u64 }

/// `stage`: leeg = nog bij de laptop zelf, boot = nieuwe Windows wordt geïnstalleerd (`pct`, 0 = onbekend), ready = klaar.
#[derive(Serialize, Clone, Default)]
pub struct Again { pub net: bool, pub free: bool, pub stage: String, pub pct: u64 }

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Note { pub kind: String, pub id: String, pub ip: String, pub name: String, pub at: u64 }

/// Eén opstartbeurt: welke pc startte wat, wanneer en hoelang het laden duurde.
#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Session { #[serde(default)] pub id: String, pub ip: String, pub name: String, pub start: u64, pub secs: u64, pub bytes: u64, pub result: String }

struct Live { s: Session, last_data: std::time::Instant, data: bool, broken: Option<std::time::Instant> }

#[derive(Deserialize, Clone, Copy)]
pub struct Notify { pub boot: bool, pub dl: bool, pub stuck: bool }
static NOTIFY: Mutex<Notify> = Mutex::new(Notify { boot: true, dl: true, stuck: true });


struct Panel {
    stdin: Option<std::process::ChildStdin>,
    st: NbState,
    keys: Vec<String>,
    temps: Vec<Option<PathBuf>>,
    seen: std::collections::HashMap<String, std::time::Instant>,
    offline: bool,
    live: std::collections::HashMap<String, Live>,
    /// MAC-adressen van pc's die als oudere pc (BIOS) starten.
    bios: std::collections::HashSet<String>,
}
static P: Mutex<Option<Panel>> = Mutex::new(None);

fn push_log(p: &mut Panel, m: String) {
    p.st.log.push(LogLine { at: now(), msg: m });
    let n = p.st.log.len(); if n > 1000 { p.st.log.drain(0..n - 1000); }
}
fn send(p: &mut Panel, v: serde_json::Value) {
    if let Some(s) = p.stdin.as_mut() { let _ = writeln!(s, "{v}"); let _ = s.flush(); }
}

#[derive(Serialize)]
pub struct Iface { pub name: String, pub ip: String, /** Geen router: deze pc deelt zelf adressen uit. */ pub direct: bool, pub up: bool }

/// Netwerkkaarten om uit te kiezen; de eerste is de beste gok: eerst met een gewoon adres, dan een losse kabel, virtueel onderaan.
#[tauri::command]
pub async fn nb_interfaces() -> Vec<Iface> {
    let all = tokio::task::spawn_blocking(crate::netcard::cards).await.unwrap_or_default();
    let mut v: Vec<Iface> = all.iter().filter_map(|c| match c.ip() {
        Some(ip) if c.up => Some(Iface { name: c.name.clone(), ip: ip.to_string(), direct: false, up: true }),
        _ if c.direct() => Some(Iface { name: c.name.clone(), ip: String::new(), direct: true, up: c.up }),
        _ => None,
    }).collect();
    v.sort_by_key(|i| (crate::netcard::is_virtual(&i.name), i.direct, !i.up));
    v
}

fn iso_files(root: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(root) else { return };
    for e in rd.flatten() {
        let p = e.path(); let n = e.file_name().to_string_lossy().to_lowercase();
        if p.is_dir() { if depth > 0 && !["ventoy", "updates", "persistence", "system volume information", "$recycle.bin"].contains(&n.as_str()) { iso_files(&p, depth - 1, out); } }
        else if n.ends_with(".iso") && !n.contains("flashr-netserver") { out.push(p); }
    }
}

fn folder_of_name(n: &str, fallback: &str) -> String {
    let l = n.to_lowercase();
    if l.starts_with("win") || l.contains("windows") { "Windows".into() } else { fallback.into() }
}

/// Wat de server kan aanbieden: catalogus (aanwezig of niet), eigen ISO's in de offline map, ISO's op een stick.
#[derive(Deserialize, Clone)]
pub struct WinPick { pub product: String, pub lang: String }

/// Waar een ontbrekend item vandaan komt als een pc erom vraagt.
#[derive(Clone)]
enum Src { Cat(catalog::Item), Win(WinPick), None }

/// Windows-ISO van Microsoft in de offline map of tijdelijke map? (naam zoals Win11_25H2_Dutch_x64.iso of Windows11_Client_x64_nl-nl_26300.9457.iso)
fn win_file(dirs: &[PathBuf], w: &WinPick) -> Option<PathBuf> {
    let lang = w.lang.replace(' ', "").to_lowercase();
    let code = crate::unattend::language(&w.lang).map(str::to_lowercase);
    for d in dirs {
        let Ok(rd) = std::fs::read_dir(d) else { continue };
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_lowercase();
            if crate::builder::windows_id(&n) == Some(w.product.as_str()) && n.split('_').any(|p| p == lang || Some(p) == code.as_deref()) { return Some(e.path()); }
        }
    }
    None
}

async fn offers(app: &AppHandle, disk: Option<String>, whole: bool, win: &[WinPick]) -> Vec<(Offer, Option<PathBuf>, Src)> {
    let cat = catalog::load();
    let lib = builder::library_dir(app).ok();
    let tmp = builder::cache_dir(app).ok().map(|c| c.join("netboot"));
    let win_host = cfg!(windows) || cfg!(target_os = "linux");
    let mut out = vec![];
    let mut known = std::collections::HashSet::new();
    for it in cat.items.iter().filter(|i| i.manual.is_none() && i.bootable() && i.file.to_lowercase().ends_with(".iso")) {
        // Windows PE-tools (Hiren's) staan bij Windows in het menu; ze starten via wimboot en werken op elke host.
        let pe = is_winpe(&it.id);
        let folder = if pe { "Windows" } else { match it.dir().as_str() { "Windows" => "Windows", "Server" => "Server", "Tools" => "Tools", _ => "Linux" } }.to_string();
        if folder == "Windows" && !pe && !win_host { continue; }
        let path = [lib.clone(), tmp.clone()].into_iter().flatten().map(|d| d.join(&it.file)).find(|p| p.is_file());
        if path.is_none() && !whole { continue; }
        known.insert(it.file.to_lowercase());
        let name = if it.version.is_empty() || it.name.contains(&it.version) { it.name.clone() } else { format!("{} {}", it.name, it.version) };
        out.push((Offer { key: it.id.clone(), name, folder: folder.clone(), present: path.is_some(), size: it.size_bytes, windows: folder == "Windows" && !pe, source: if path.is_some() { "offline".into() } else { "catalog".into() } }, path, Src::Cat(it.clone())));
    }
    // Windows 10/11 per taal, rechtstreeks van Microsoft (alleen als deze pc Windows draait)
    if win_host {
        let dirs: Vec<PathBuf> = [lib.clone(), tmp.clone()].into_iter().flatten().collect();
        for w in win {
            let path = win_file(&dirs, w);
            if let Some(p) = &path { known.insert(p.file_name().unwrap_or_default().to_string_lossy().to_lowercase()); }
            let pname = if w.product == "win10" { "Windows 10" } else { "Windows 11" };
            out.push((Offer { key: format!("win:{}:{}", w.product, w.lang), name: format!("{pname} · {}", w.lang), folder: "Windows".into(), present: path.is_some(),
                size: path.as_ref().and_then(|p| std::fs::metadata(p).ok()).map(|m| m.len()).unwrap_or(6_500_000_000), windows: true,
                source: if path.is_some() { "offline".into() } else { "microsoft".into() } }, path, Src::Win(w.clone())));
        }
    }
    let mut extra: Vec<(PathBuf, &str)> = vec![];
    if let Some(l) = &lib { let mut v = vec![]; iso_files(l, 1, &mut v); extra.extend(v.into_iter().map(|p| (p, "offline"))); }
    if let Some(d) = disk { if let Ok(Some(root)) = builder::mount_of(&d).await { let mut v = vec![]; iso_files(&root, 3, &mut v); extra.extend(v.into_iter().map(|p| (p, "stick"))); } }
    for (p, src) in extra {
        let file = p.file_name().unwrap_or_default().to_string_lossy().to_string();
        if !known.insert(file.to_lowercase()) { continue; }
        let it = cat.items.iter().find(|i| i.file == file);
        let rel = p.to_string_lossy().replace('\\', "/");
        let fallback = if rel.contains("/Server/") { "Server" } else if rel.contains("/Tools/") { "Tools" } else if rel.contains("/Linux/") { "Linux" } else if it.is_some() { "Linux" } else { "Own" };
        let folder = if rel.contains("/Windows/") { "Windows".to_string() } else { folder_of_name(&file, fallback) };
        if folder == "Windows" && !win_host { continue; }
        let name = it.map(|i| i.name.clone()).unwrap_or_else(|| file.trim_end_matches(".iso").trim_end_matches(".ISO").replace('_', " "));
        let size = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
        out.push((Offer { key: format!("file:{}", p.display()), name, folder: folder.clone(), present: true, size, windows: folder == "Windows", source: src.into() }, Some(p), Src::None));
    }
    out
}

#[tauri::command]
pub async fn nb_items(app: AppHandle, disk_id: Option<String>, whole: bool, win: Vec<WinPick>) -> Vec<Offer> {
    offers(&app, disk_id, whole, &win).await.into_iter().map(|o| o.0).collect()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartOpts {
    pub ip: String, pub iface: Option<String>, #[serde(default)] pub direct: bool, pub port: u16,
    pub keys: Option<Vec<String>>, pub default_key: Option<String>, pub timeout: u32,
    pub macs: Vec<String>, pub firewall: bool, pub disk_id: Option<String>, pub whole: bool, pub offline: bool,
    pub notify: Notify,
    pub win: Vec<WinPick>,
    #[serde(default)] pub menu: MenuOpts,
    #[serde(default)] pub stop_after: u64,
}

/// Beheeropties die ook tijdens het draaien mogen wijzigen (op sleutel; de server krijgt nummers).
#[derive(Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct MenuOpts { #[serde(default)] pub favs: Vec<String>, #[serde(default)] pub pin: String, #[serde(default)] pub banner: String,
    #[serde(default)] pub paused: bool, #[serde(default)] pub autos: std::collections::HashMap<String, String>, #[serde(default)] pub styles: std::collections::HashMap<String, String>,
    #[serde(default)] pub look: String, #[serde(default)] pub once: std::collections::HashMap<String, String>, #[serde(default)] pub approve: bool, #[serde(default)] pub known: Vec<String>,
    #[serde(default)] pub blocked: Vec<String>, #[serde(default)] pub locks: Vec<String>, #[serde(default)] pub limit: u32, #[serde(default)] pub internet: bool, #[serde(default)] pub updates: bool, #[serde(default)] pub client: bool }

fn menu_json(keys: &[String], m: &MenuOpts) -> serde_json::Value {
    let idx = |k: &String| keys.iter().position(|x| x == k);
    let numbers = |m: &std::collections::HashMap<String, String>| m.iter().filter_map(|(id, k)| idx(k).map(|n| (id.clone(), n.into()))).collect::<serde_json::Map<String, serde_json::Value>>();
    let mut locks: Vec<usize> = m.locks.iter().filter_map(idx).collect();
    // Alle gekozen systemen staan nu niet in het menu: dan geldt de code voor niets, en niet ineens voor alles
    if locks.is_empty() && !m.locks.is_empty() { locks.push(usize::MAX); }
    serde_json::json!({ "favs": m.favs.iter().filter_map(idx).collect::<Vec<_>>(), "pin": m.pin.chars().filter(|c| c.is_ascii_alphanumeric()).take(12).collect::<String>(),
        "banner": m.banner.chars().take(80).collect::<String>(), "paused": m.paused, "autos": numbers(&m.autos), "styles": m.styles,
        "look": m.look, "once": numbers(&m.once), "approve": m.approve, "known": m.known, "blocked": m.blocked, "locks": locks, "limit": m.limit, "internet": m.internet, "updates": m.updates, "client": m.client })
}

// ---------- Laptops met de Flashr-Client ----------

/// Hier staan ook de sleutels; alleen deze gebruiker mag erbij.
fn clients_path(app: &AppHandle) -> Option<PathBuf> { builder::data_dir(app).ok().map(|d| d.join("flashrnet-clients.json")) }
fn clients_load(app: &AppHandle) -> Vec<client::Paired> { clients_path(app).and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default() }
fn clients_save(app: &AppHandle, v: &[client::Paired]) -> Result<(), String> {
    client::write_own(&clients_path(app).ok_or("No folder for settings")?, &serde_json::to_vec_pretty(v).map_err(|e| e.to_string())?)
}
/// Het programma dat een laptop krijgt: deze Flashr zelf. Op Linux komt de losse Windows-versie van GitHub, zodra een laptop erom vraagt (zie "client-need").
fn client_exe() -> Option<PathBuf> { if cfg!(windows) { std::env::current_exe().ok() } else { None } }

fn to_seat(p: &mut Panel, id: &str, f: impl FnOnce(&mut Seat)) { if let Some(s) = p.st.seats.iter_mut().find(|s| s.seen.id == id) { f(s); } }

#[tauri::command]
pub fn client_accept(id: String) { if let Some(p) = P.lock().unwrap().as_mut() { send(p, serde_json::json!({"cmd":"client-ok","id":id})); } }

/// Opdracht voor één of meer laptops. Staat er een uit, dan begint hij zodra hij weer aan is.
#[tauri::command]
pub fn client_send(ids: Vec<String>, mut job: client::Job) -> Result<(), String> {
    if let Some(a) = job.apps.iter().find(|a| !client::good_app(&a.id)) { return Err(format!("{} cannot be sent", a.name)); }
    job.no = now_ms();
    let mut g = P.lock().unwrap(); let Some(p) = g.as_mut().filter(|p| p.st.running) else { return Err("The server is not running.".into()) };
    for id in ids { to_seat(p, &id, |s| { s.again = None; s.waiting = true; s.job = job.no; }); send(p, serde_json::json!({"cmd":"client-job","id":id,"job":job})); }
    Ok(())
}
/// Laptops wissen en opnieuw inspoelen. `key` = wat ze van het menu starten; zonder `net` zet Windows zichzelf terug.
/// De laptop wacht eerst vijf minuten, zodat de gebruiker het nog kan tegenhouden.
#[tauri::command]
pub fn client_again(ids: Vec<String>, wipe: crate::again::Wipe, key: String) -> Result<(), String> {
    let mut g = P.lock().unwrap(); let Some(p) = g.as_mut().filter(|p| p.st.running) else { return Err("The server is not running.".into()) };
    let item = p.keys.iter().position(|k| *k == key);
    if wipe.net && item.is_none() { return Err("This Windows is not in the menu any more.".into()); }
    let job = client::Job { no: now_ms(), wipe: Some(wipe), ..Default::default() };
    for id in ids { to_seat(p, &id, |s| { s.waiting = true; s.job = job.no; s.again = Some(Again { net: wipe.net, free: wipe.free, ..Default::default() }); }); send(p, serde_json::json!({"cmd":"client-job","id":id,"job":job,"item":item.filter(|_| wipe.net)})); }
    Ok(())
}
/// Houdt het tegen, zolang de laptop nog niet begonnen is.
#[tauri::command]
pub fn client_stop(id: String) {
    let mut g = P.lock().unwrap(); let Some(p) = g.as_mut() else { return };
    let job = client::Job { no: now_ms(), stop: true, ..Default::default() };
    to_seat(p, &id, |s| { s.again = None; s.waiting = false; s.job = job.no; });
    send(p, serde_json::json!({"cmd":"client-job","id":id,"job":job}));
}
/// Wat laptops zelf mogen installeren: de kant-en-klare programma's uit de Deployer.
#[tauri::command]
pub fn client_offer(apps: Vec<client::App>) { if let Some(p) = P.lock().unwrap().as_mut() { send(p, serde_json::json!({"cmd":"client-offer","apps":apps})); } }
/// Gekozen in de Updater: staat het er al op?
#[tauri::command]
pub fn client_look(apps: Vec<client::App>) { if let Some(p) = P.lock().unwrap().as_mut() { send(p, serde_json::json!({"cmd":"client-look","apps":apps})); } }
#[tauri::command]
pub fn client_help(id: String, code: String) { if let Some(p) = P.lock().unwrap().as_mut() { send(p, serde_json::json!({"cmd":"client-help","id":id,"code":code})); } }
#[tauri::command(async)]
pub fn client_forget(app: AppHandle, id: String) -> Result<(), String> {
    let mut v = clients_load(&app); v.retain(|c| c.id != id); clients_save(&app, &v)?;
    if let Some(p) = P.lock().unwrap().as_mut() { p.st.seats.retain(|s| s.seen.id != id); send(p, serde_json::json!({"cmd":"client-gone","id":id})); }
    Ok(())
}
fn now_ms() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0) }

/// Beheeropties bijwerken terwijl de server draait.
#[tauri::command]
pub fn nb_menu(menu: MenuOpts) {
    if let Some(p) = P.lock().unwrap().as_mut() { p.st.once_done.retain(|id| menu.once.contains_key(id)); let v = menu_json(&p.keys, &menu); send(p, serde_json::json!({"cmd":"opts","opts":v})); }
}

/// Automatisch stoppen na zoveel minuten (0 = uit).
#[tauri::command]
pub fn nb_stop_after(mins: u64) {
    if let Some(p) = P.lock().unwrap().as_mut() { p.st.stop_at = if mins == 0 { 0 } else { now() + mins * 60 }; }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Health { pub free: Option<u64>, pub port_free: bool, pub cache: String, /** Offline map en tijdelijke downloads voor pc's, in bytes. */ pub library: u64, pub temp: u64 }

fn dir_size(d: &Path) -> u64 {
    std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| match e.metadata() { Ok(m) if m.is_dir() => dir_size(&e.path()), Ok(m) => m.len(), _ => 0 }).sum()
}

/// Tijdelijke downloads die geen pc nu gebruikt meteen weghalen.
#[tauri::command(async)]
pub fn nb_clean(app: AppHandle) -> Result<(), String> {
    let dir = builder::cache_dir(&app)?.join("netboot");
    let mut g = P.lock().unwrap();
    match g.as_mut().filter(|p| p.st.running || p.st.starting) { Some(p) => send(p, serde_json::json!({"cmd":"clean"})), None => { let _ = std::fs::remove_dir_all(dir); } }
    Ok(())
}

/// Gegevens voor de servercheck: vrije ruimte voor downloads en of de poort vrij is.
#[tauri::command]
pub async fn nb_health(app: AppHandle, port: u16) -> Health {
    let dir = builder::cache_dir(&app).map(|d| d.join("netboot")).unwrap_or_default();
    let free = crate::util::free_bytes(&dir).await;
    let running = P.lock().unwrap().as_ref().map(|p| p.st.running).unwrap_or(false);
    let port_free = running || std::net::TcpListener::bind(("0.0.0.0", port)).is_ok();
    let lib = builder::library_dir(&app).unwrap_or_default();
    let (d, l) = (dir.clone(), lib.clone());
    let (temp, library) = tokio::task::spawn_blocking(move || (dir_size(&d), dir_size(&l))).await.unwrap_or_default();
    Health { free, port_free, cache: dir.to_string_lossy().to_string(), library, temp }
}

#[tauri::command]
pub async fn nb_start(app: AppHandle, opts: StartOpts) -> Result<(), String> {
    if P.lock().unwrap().as_ref().map(|p| p.st.running || p.st.starting).unwrap_or(false) { return Err("The server is already running.".into()); }
    let mut list = offers(&app, opts.disk_id.clone(), opts.whole, &opts.win).await;
    if let Some(k) = &opts.keys { list.retain(|o| k.contains(&o.0.key)); }
    if list.is_empty() { return Err("There is nothing to offer yet. Add ISOs to the offline folder or turn on the whole catalog.".into()); }
    let items: Vec<serde_json::Value> = list.iter().map(|(o, p, src)| {
        let (icon, family) = match src { Src::Cat(i) => (Some(i.id.clone()), i.family.clone()), Src::Win(w) => (Some(w.product.clone()), None), Src::None => (None, None) };
        serde_json::json!({ "name": o.name, "folder": o.folder, "path": p.as_ref().map(|p| p.to_string_lossy().to_string()), "size": o.size, "windows": o.windows, "icon": icon, "family": family, "secure": if let Src::Cat(i) = src { i.secure_boot } else { None } })
    }).collect();
    let default = opts.default_key.as_ref().and_then(|k| list.iter().position(|o| &o.0.key == k));
    let macs: Vec<String> = opts.macs.iter().map(|m| m.trim().to_lowercase().replace('-', ":")).filter(|m| m.len() == 17).collect();
    let lan = builder::cache_dir(&app)?.join("network-drivers");
    let paired = clients_load(&app);
    let offer: Vec<client::App> = crate::deploy::deploy_load(app.clone()).unwrap_or_default().list.into_iter().filter(|p| p.kind == "winget" && !p.off).map(|p| client::App { id: p.id, name: p.name }).collect();
    let cfg = serde_json::json!({ "ip": opts.ip, "iface": opts.iface, "direct": opts.direct, "port": opts.port, "items": items, "default": default, "timeout": opts.timeout, "macs": macs, "firewall": opts.firewall, "lan": lan, "clients": paired, "client_exe": client_exe(), "client_key": builder::data_dir(&app).and_then(|d| client::me(&d)).ok(), "offer": offer,
        "opts": menu_json(&list.iter().map(|x| x.0.key.clone()).collect::<Vec<_>>(), &opts.menu) });
    let tmpdir = builder::cache_dir(&app)?.join("netboot");
    let st = NbState { starting: true, ip: opts.ip.clone(), port: opts.port, stop_at: if opts.stop_after > 0 { now() + opts.stop_after * 60 } else { 0 }, items: list.iter().map(|(o, _, _)| NbItem {
        key: o.key.clone(), name: o.name.clone(), folder: o.folder.clone(), status: if o.present { "checking".into() } else { "missing".into() }, pct: 0.0, temp: false, size: o.size }).collect(),
        seats: paired.into_iter().map(|c| Seat { seen: client::Seen { id: c.id, name: c.name, pc: c.pc, ..Default::default() }, ..Default::default() }).collect(), ..Default::default() };
    let cat_items: Vec<Src> = list.iter().map(|x| x.2.clone()).collect();
    *P.lock().unwrap() = Some(Panel { stdin: None, st, keys: list.iter().map(|x| x.0.key.clone()).collect(), temps: vec![None; list.len()], seen: Default::default(), offline: opts.offline, live: Default::default(), bios: Default::default() });
    *NOTIFY.lock().unwrap() = opts.notify;
    if let Some(p) = P.lock().unwrap().as_mut() {
        push_log(p, format!("Flashr {} on {} {}, FlashrNet {}", env!("CARGO_PKG_VERSION"), std::env::consts::OS, std::env::consts::ARCH, crate::netd::NETBOOT.trim()));
        let yes = |b: bool| if b { "on" } else { "off" };
        push_log(p, format!("Network: {} on {}, {}. Internet for other PCs: {}. Firewall rules: {}. {} systems in the menu", opts.ip, opts.iface.as_deref().unwrap_or("?"), if opts.direct { "direct cable" } else { "with a router" }, yes(opts.direct && opts.menu.internet), yes(opts.firewall), list.len()));
    }
    { let app = app.clone(); std::thread::spawn(move || watch(app)); }
    tauri::async_runtime::spawn(fetch_lan(lan));

    // Hulpproces starten: Windows = deze exe (de app draait al als beheerder), Linux = via pkexec.
    let exe = std::env::var("APPIMAGE").ok().map(PathBuf::from).unwrap_or(std::env::current_exe().map_err(|e| e.to_string())?);
    #[cfg(windows)]
    let mut cmd = { use std::os::windows::process::CommandExt; let mut c = std::process::Command::new(&exe); c.creation_flags(0x0800_0000); c };
    #[cfg(not(windows))]
    let mut cmd = { let mut c = std::process::Command::new("pkexec"); c.arg(&exe); c };
    cmd.arg("--netserver").stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null());
    let mut child = match cmd.spawn() { Ok(c) => c, Err(e) => { *P.lock().unwrap() = None; return Err(format!("Could not start the FlashrNet server: {e}")); } };
    let mut stdin = child.stdin.take().unwrap();
    let _ = writeln!(stdin, "{cfg}"); let _ = stdin.flush();
    let stdout = child.stdout.take().unwrap();
    if let Some(p) = P.lock().unwrap().as_mut() { p.stdin = Some(stdin); }
    let app2 = app.clone();
    std::thread::spawn(move || {
        for l in std::io::BufReader::new(stdout).lines() {
            let Ok(l) = l else { break };
            let Ok(v) = serde_json::from_str::<serde_json::Value>(&l) else { continue };
            on_event(&app2, &v, &cat_items, &tmpdir);
        }
        let _ = child.wait();
        // Klaar (gestopt, geweigerd wachtwoord of fout): tijdelijke downloads weg
        let mut g = P.lock().unwrap();
        if let Some(p) = g.as_mut() {
            if p.st.starting && p.st.error.is_none() { p.st.error = Some("The server did not start (administrator rights refused?)".into()); }
            p.st.running = false; p.st.starting = false; p.stdin = None; p.st.clients.clear();
            for t in p.temps.iter_mut() { if let Some(f) = t.take() { let _ = std::fs::remove_file(f); } }
        }
        let _ = std::fs::remove_dir_all(&tmpdir);
    });
    Ok(())
}

fn on_event(app: &AppHandle, v: &serde_json::Value, cat: &[Src], tmpdir: &Path) {
    let n = v["n"].as_u64().unwrap_or(0) as usize;
    let mut g = P.lock().unwrap();
    let Some(p) = g.as_mut() else { return };
    match v["ev"].as_str().unwrap_or("") {
        "ready" => { p.st.running = true; if let Some(ip) = v["ip"].as_str() { p.st.ip = ip.into(); } p.st.starting = false; p.st.error = None; p.st.since = now(); }
        "error" => { p.st.error = v["msg"].as_str().map(String::from); p.st.starting = false; }
        "log" => push_log(p, v["msg"].as_str().unwrap_or("").into()),
        "dhcp" => p.st.dhcp = v["state"].as_str().unwrap_or("").into(),
        "firewall" => p.st.fw_blocked = v["blocked"].as_str().unwrap_or("").into(),
        "pxe" => { p.st.requests += 1; if v["arch"].as_str() == Some("BIOS") { if let Some(m) = v["mac"].as_str() { p.bios.insert(m.into()); } } }
        "pending" => {
            let id = v["id"].as_str().unwrap_or("").to_string();
            p.st.pending.retain(|x| x.id != id);
            if v["on"].as_bool() == Some(true) { let ip = v["ip"].as_str().unwrap_or("").to_string(); note(app, p, "new", &id, &ip, ""); p.st.pending.push(Pending { id, ip }); }
        }
        "once" => { let id = v["id"].as_str().unwrap_or("").to_string(); if !p.st.once_done.contains(&id) { p.st.once_done.push(id); } }
        "seat" => if let Ok(x) = serde_json::from_value::<client::Seen>(v["seat"].clone()) {
            if !p.st.seats.iter().any(|s| s.seen.id == x.id) { if !x.code.is_empty() { note(app, p, "new", &x.id, &x.ip, &x.name); } p.st.seats.push(Seat::default()); p.st.seats.last_mut().unwrap().seen.id = x.id.clone(); }
            let id = x.id.clone();
            // Gekoppeld is gekoppeld: het laatste bericht van voor het koppelen kan nog onderweg zijn
            to_seat(p, &id, |s| { s.waiting &= x.report.as_ref().is_none_or(|r| r.job < s.job); s.at = Some(std::time::Instant::now()); s.seen = x; });
        },
        "paired" => if let Ok(x) = serde_json::from_value::<client::Paired>(v["client"].clone()) {
            to_seat(p, &x.id, |s| s.seen.code.clear());
            let mut all = clients_load(app);
            // Opnieuw ingespoeld en weer gekoppeld: de oude regel van dezelfde laptop kan weg
            let old: Vec<String> = all.iter().filter(|c| c.id != x.id && !x.serial.is_empty() && c.serial == x.serial && p.st.seats.iter().any(|s| s.seen.id == c.id && s.again.as_ref().is_some_and(|a| a.stage == "ready"))).map(|c| c.id.clone()).collect();
            for id in &old { p.st.seats.retain(|s| s.seen.id != *id); send(p, serde_json::json!({"cmd":"client-gone","id":id})); }
            all.retain(|c| c.id != x.id && !old.contains(&c.id)); all.push(x);
            if let Err(e) = clients_save(app, &all) { push_log(p, format!("The connection with this laptop could not be saved: {e}")); }
        },
        "again" => to_seat(p, v["id"].as_str().unwrap_or(""), |s| if let Some(a) = s.again.as_mut() { a.stage = v["stage"].as_str().unwrap_or("").into(); a.pct = v["pct"].as_u64().unwrap_or(0); }),
        "item" => if let Some(i) = p.st.items.get_mut(n) { i.status = v["kind"].as_str().unwrap_or("ready").into(); },
        "boot" => {
            let (id, ip) = (v["id"].as_str().unwrap_or("").to_string(), v["ip"].as_str().unwrap_or("").to_string());
            if let Some(old) = p.live.remove(&id) { finish(app, old, "stopped"); }
            let name: String = v["name"].as_str().unwrap_or("").into();
            p.live.insert(id.clone(), Live { s: Session { id: id.clone(), ip: ip.clone(), name: name.clone(), start: now(), secs: 0, bytes: 0, result: "loading".into() },
                last_data: std::time::Instant::now(), data: false, broken: None });
            let key = p.keys.get(n).cloned().unwrap_or_default();
            let c = client(p, v);
            c.key = key; c.name = name; c.bytes = 0; c.total = v["total"].as_u64().unwrap_or(0); c.state = "load".into();
        }
        "broken" => if let Some(l) = p.live.get_mut(v["id"].as_str().unwrap_or("")) { l.broken = Some(std::time::Instant::now()); },
        "hw" | "ap" => {
            let t = |k: &str| v[k].as_str().unwrap_or("").to_string();
            let new = Hw { maker: t("maker"), model: t("model"), serial: t("serial"), make: t("make"), product: t("product"), hash: t("hash") };
            let h = p.st.hw.entry(t("id")).or_default();
            // Dezelfde pc: wat al bekend was blijft staan. Windows weet het gewone model van een Lenovo niet
            let same = h.serial == new.serial;
            if !same || h.maker.is_empty() { *h = new } else if !new.hash.is_empty() { *h = Hw { maker: h.maker.clone(), model: h.model.clone(), ..new } }
        }
        "client" => {
            let id = v["id"].as_str().unwrap_or("").to_string();
            let bytes = v["bytes"].as_u64().unwrap_or(0);
            if let Some(l) = p.live.get_mut(&id) {
                if bytes != l.s.bytes || v["file"].as_str() == Some("") { if bytes > l.s.bytes { l.broken = None; l.last_data = std::time::Instant::now(); } l.s.bytes = bytes; l.data = true; }
            }
            let live = p.live.contains_key(&id);
            let key = v["n"].as_u64().and_then(|n| p.keys.get(n as usize)).cloned().unwrap_or_default();
            let c = client(p, v);
            c.file = v["file"].as_str().unwrap_or("").into();
            match v["step"].as_str().unwrap_or("") {
                // Leest een draaiend systeem later nog iets van de ISO, dan blijft het "draait"
                "load" => { if live { c.state = "load".into(); } else if c.state.is_empty() || c.state == "menu" { c.state = "done".into(); } }
                x => { c.state = x.into(); c.total = 0; }
            }
            c.key = key; c.name = v["name"].as_str().unwrap_or("").into(); c.bytes = bytes;
        }
        "client-need" => {
            static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
            if cfg!(windows) || BUSY.swap(true, std::sync::atomic::Ordering::SeqCst) { return }
            push_log(p, "Getting the Flashr Client for Windows from GitHub".into());
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                let r = crate::update::windows_exe(&app).await;
                if let Some(p) = P.lock().unwrap().as_mut() { match r {
                    Ok(f) => { push_log(p, "The Flashr Client is ready for laptops".into()); send(p, serde_json::json!({"cmd":"client-exe","path":f})); }
                    Err(e) => push_log(p, format!("The Flashr Client could not be downloaded: {e}")),
                } }
                // Niet bij elke klik opnieuw proberen
                tokio::time::sleep(std::time::Duration::from_secs(30)).await;
                BUSY.store(false, std::sync::atomic::Ordering::SeqCst);
            });
        }
        "need" => {
            let src = cat.get(n).cloned().unwrap_or(Src::None);
            if matches!(src, Src::None) { send(p, serde_json::json!({"cmd":"failed","n":n,"msg":"This item cannot be downloaded"})); return }
            if let Some(i) = p.st.items.get_mut(n) { i.status = "down".into(); i.pct = 0.0; i.temp = !p.offline; }
            let offline = p.offline;
            let name = p.st.items.get(n).map(|i| i.name.clone()).unwrap_or_default();
            push_log(p, format!("Downloading {name} for a PC on the network"));
            drop(g);
            let app = app.clone(); let tmpdir = tmpdir.to_path_buf();
            match src {
                Src::Cat(it) => { tauri::async_runtime::spawn(async move { fetch_for(app, n, it, offline, tmpdir).await; }); }
                Src::Win(w) => { tauri::async_runtime::spawn(async move { fetch_win(app, n, w, name, offline, tmpdir).await; }); }
                Src::None => {}
            }
        }
        "idle" => {
            // Niemand gebruikt dit item nog: tijdelijke download (offline modus uit) weghalen
            if let Some(f) = p.temps.get_mut(n).and_then(|t| t.take()) {
                let _ = std::fs::remove_file(&f);
                if let Some(i) = p.st.items.get_mut(n) { i.status = "missing".into(); i.temp = false; }
                let name = p.st.items.get(n).map(|i| i.name.clone()).unwrap_or_default();
                push_log(p, format!("{name}: no PC uses it any more, temporary download removed"));
                send(p, serde_json::json!({"cmd":"gone","n":n}));
            }
        }
        "stopped" => {
            p.st.running = false; push_log(p, "Server stopped".into());
            for (_, l) in p.live.drain() { finish(app, l, "stopped"); }
        }
        _ => {}
    }
}

/// De pc uit een bericht van de server, zo nodig nieuw in de lijst. Zelfde pc, ander IP-adres: dezelfde regel.
fn client<'a>(p: &'a mut Panel, v: &serde_json::Value) -> &'a mut NbClient {
    let t = |k: &str| v[k].as_str().unwrap_or("").to_string();
    let (id, ip, mac) = (t("id"), t("ip"), t("mac"));
    p.seen.insert(id.clone(), std::time::Instant::now());
    // Eerst alleen op IP bekend, nu met MAC-adres: de oude regel vervalt
    if !mac.is_empty() { p.st.clients.retain(|c| c.id == id || c.ip != ip); }
    let at = p.st.clients.iter().position(|c| c.id == id).unwrap_or_else(|| { p.st.clients.push(NbClient { id: id.clone(), ..Default::default() }); p.st.clients.len() - 1 });
    let bios = p.bios.contains(&mac);
    let c = &mut p.st.clients[at];
    c.ip = ip; c.bios = bios;
    if !mac.is_empty() { c.mac = mac; }
    c
}

fn progress(n: usize, pct: f64) {
    if let Some(p) = P.lock().unwrap().as_mut() {
        if let Some(i) = p.st.items.get_mut(n) { i.pct = pct; }
        send(p, serde_json::json!({"cmd":"progress","n":n,"pct":pct}));
    }
}

/// Afronden van een download voor een pc: klaar (pad doorgeven) of mislukt.
fn fetched(app: &AppHandle, n: usize, name: &str, offline: bool, r: Result<PathBuf, String>) {
    let mut g = P.lock().unwrap();
    let Some(p) = g.as_mut() else { return };
    match r {
        Ok(path) => {
            if !offline && path.starts_with(builder::cache_dir(app).unwrap_or_default()) { if let Some(t) = p.temps.get_mut(n) { *t = Some(path.clone()); } }
            if let Some(i) = p.st.items.get_mut(n) { i.status = "checking".into(); i.pct = 1.0; }
            push_log(p, format!("{name} downloaded and checked"));
            note(app, p, "dl", "", "", name);
            send(p, serde_json::json!({"cmd":"ready","n":n,"path":path.to_string_lossy()}));
        }
        Err(e) => {
            if let Some(i) = p.st.items.get_mut(n) { i.status = "failed".into(); }
            push_log(p, format!("{name}: download failed: {e}"));
            send(p, serde_json::json!({"cmd":"failed","n":n,"msg":e}));
        }
    }
}

/// Windows 10/11 in de gekozen taal rechtstreeks bij Microsoft (verse sessie per download).
async fn fetch_win(app: AppHandle, n: usize, w: WinPick, name: String, offline: bool, tmpdir: PathBuf) {
    let r: Result<PathBuf, String> = async {
        let dir = if offline { builder::library_dir(&app)? } else { tmpdir };
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let langs = crate::windl::languages(&w.product).await?;
        let l = crate::windl::find_lang(&langs.langs, &w.lang).ok_or(format!("Microsoft does not offer {} in {}", name, w.lang))?;
        let mut last = std::time::Instant::now();
        let p = crate::windl::download_with(&app, "", &w.product, &langs.session, &l.id, Some(&dir), |d, t| {
            if last.elapsed().as_millis() > 700 && t > 0 { last = std::time::Instant::now(); progress(n, d as f64 / t as f64); }
        }, |_| {}).await?;
        Ok(PathBuf::from(p))
    }.await;
    fetched(&app, n, &name, offline, r);
}

async fn fetch_for(app: AppHandle, n: usize, mut it: catalog::Item, offline: bool, tmpdir: PathBuf) {
    let r: Result<PathBuf, String> = async {
        builder::resolve_offline(&app, &mut it).await?;
        let lib = builder::library_dir(&app)?;
        if builder::library_has(&lib, &it, |_| {}).await { return Ok(lib.join(&it.file)); }
        let dir = if offline { lib } else { tmpdir };
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        crate::util::ensure_room(&dir, it.size_bytes).await?;
        let dest = dir.join(&it.file);
        let mut last = std::time::Instant::now();
        crate::util::download_item(&it, &dest, |d, t| {
            if last.elapsed().as_millis() > 700 { last = std::time::Instant::now(); progress(n, d as f64 / t.max(it.size_bytes).max(1) as f64); }
        }, |_| {}).await?;
        if offline { let _ = std::fs::write(dir.join(format!("{}.sha256", it.file)), &it.sha256); }
        Ok(dest)
    }.await;
    fetched(&app, n, &it.name, offline, r);
}

/// Netwerkdrivers voor Windows Setup op nieuwe laptops (samen een paar MB, uit het item Drivers van de catalogus, rechtstreeks van Microsoft).
/// Zonder internet blijft het bij wat er al staat.
async fn fetch_lan(dir: PathBuf) {
    let parts: Vec<_> = catalog::load().items.into_iter().filter(|i| i.sub.as_deref() == Some("drivers")).flat_map(|i| i.parts).filter(|p| p.name.contains("Ethernet")).collect();
    if parts.is_empty() || std::fs::create_dir_all(&dir).is_err() { return; }
    let name = |p: &catalog::Part| format!("flashr-lan-{}.cab", &p.sha256[..8]);
    // Oude versies weg
    for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        let f = e.file_name().to_string_lossy().to_string();
        if !parts.iter().any(|p| f.starts_with(name(p).trim_end_matches(".cab"))) { let _ = std::fs::remove_file(e.path()); }
    }
    let mut bad = None;
    for p in &parts { if let Err(e) = crate::util::download_verified(&p.url, &p.sha256, &dir.join(name(p)), |_, _| {}).await { bad = Some(e); } }
    if let (Some(e), Some(p)) = (bad, P.lock().unwrap().as_mut()) { push_log(p, format!("Not all network drivers for Windows Setup could be downloaded: {e}")); }
}

#[tauri::command]
pub async fn nb_stop() -> Result<(), String> {
    if let Some(p) = P.lock().unwrap().as_mut() { send(p, serde_json::json!({"cmd":"stop"})); p.stdin = None; }
    Ok(())
}

#[tauri::command]
pub fn nb_state() -> NbState {
    let g = P.lock().unwrap();
    let Some(p) = g.as_ref() else { return NbState::default() };
    let mut st = p.st.clone();
    for c in st.clients.iter_mut() { c.ago = p.seen.get(&c.id).map(|t| t.elapsed().as_secs()).unwrap_or(0); }
    for c in st.seats.iter_mut() { c.ago = c.at.map(|t| t.elapsed().as_secs()); }
    // Vroeg om een koppeling en ging weg
    st.seats.retain(|s| s.seen.code.is_empty() || s.ago.is_some_and(|a| a < 60));
    let _ = &p.keys;
    st
}

fn now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }

/// Melding: in het paneel en (als aangezet) als melding van Windows/Linux.
fn note(app: &AppHandle, p: &mut Panel, kind: &str, id: &str, ip: &str, name: &str) {
    p.st.notes.push(Note { kind: kind.into(), id: id.into(), ip: ip.into(), name: name.into(), at: now() });
    let n = p.st.notes.len(); if n > 30 { p.st.notes.drain(0..n - 30); }
    let f = *NOTIFY.lock().unwrap();
    let (on, title, body) = match kind {
        "boot" => (f.boot, "PC started", format!("{ip} started {name}")),
        "new" => (true, "New PC", format!("{ip} wants to join")),
        "dl" => (f.dl, "Download ready", format!("{name} is downloaded and checked")),
        _ => (f.stuck, "PC stuck", format!("{ip} stopped while loading {name}")),
    };
    if on {
        use tauri_plugin_notification::NotificationExt;
        let _ = app.notification().builder().title(format!("FlashrNet · {title}")).body(body).show();
    }
}

fn stats_path(app: &AppHandle) -> Option<PathBuf> { builder::data_dir(app).ok().map(|d| d.join("netboot-stats.json")) }
fn stats_load(app: &AppHandle) -> Vec<Session> {
    stats_path(app).and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}
/// Opstartbeurt afronden en lokaal bewaren (alleen op deze pc, niets wordt verstuurd).
fn finish(app: &AppHandle, mut l: Live, result: &str) {
    if !l.data && result == "stopped" { return; }
    l.s.result = result.into();
    if l.s.secs == 0 { l.s.secs = now().saturating_sub(l.s.start); }
    let mut v = stats_load(app);
    v.push(l.s);
    let n = v.len(); if n > 2000 { v.drain(0..n - 2000); }
    if let Some(p) = stats_path(app) { let _ = std::fs::write(p, serde_json::to_string(&v).unwrap_or_default()); }
}

/// Kijkt elke 5 s: klaar met laden (20 s geen data meer na een volledige overdracht) of vastgelopen.
fn watch(app: AppHandle) {
    loop {
        std::thread::sleep(std::time::Duration::from_secs(5));
        let mut g = P.lock().unwrap();
        let Some(p) = g.as_mut() else { return };
        if !p.st.running && !p.st.starting { return; }
        if p.st.stop_at > 0 && now() >= p.st.stop_at {
            p.st.stop_at = 0;
            push_log(p, "Stopped automatically (timer)".into());
            send(p, serde_json::json!({"cmd":"stop"})); p.stdin = None;
            continue;
        }
        let mut done = vec![];
        for (id, l) in p.live.iter() {
            if let Some(b) = l.broken { if b.elapsed().as_secs() > 60 && l.last_data.elapsed().as_secs() > 60 { done.push((id.clone(), "stuck")); continue; } }
            if l.broken.is_none() && l.data && l.last_data.elapsed().as_secs() > 20 { done.push((id.clone(), "started")); }
            else if !l.data && l.last_data.elapsed().as_secs() > 300 { done.push((id.clone(), "stuck")); }
        }
        for (id, r) in done {
            if let Some(mut l) = p.live.remove(&id) {
                if let Some(c) = p.st.clients.iter_mut().find(|c| c.id == id) { c.state = if r == "started" { "done".into() } else { "stuck".into() }; }
                l.s.secs = now().saturating_sub(l.s.start).saturating_sub(l.last_data.elapsed().as_secs());
                let (kind, name) = (if r == "started" { "boot" } else { "stuck" }, l.s.name.clone());
                let ip = l.s.ip.clone();
                note(&app, p, kind, &id, &ip, &name);
                let (size, time) = (crate::netd::gb(l.s.bytes), crate::netd::took(l.s.secs));
                push_log(p, if r == "started" { format!("{ip}: {name} is loaded ({size} in {time})") } else if l.data { format!("{ip}: {name} got stuck after {size} and {time}") } else { format!("{ip}: {name} got stuck, no data was asked for") });
                finish(&app, l, r);
            }
        }
    }
}

#[tauri::command]
pub fn nb_set_notify(n: Notify) { *NOTIFY.lock().unwrap() = n; }

#[tauri::command(async)]
pub fn nb_stats(app: AppHandle) -> Vec<Session> { let mut v = stats_load(&app); v.reverse(); v }

#[tauri::command(async)]
pub fn nb_stats_clear(app: AppHandle) -> Result<(), String> {
    if let Some(p) = stats_path(&app) { let _ = std::fs::remove_file(p); }
    Ok(())
}

/// Lijst als CSV op de plek die de gebruiker koos; geeft het pad terug.
#[tauri::command(async)]
pub fn nb_stats_export(app: AppHandle, path: PathBuf) -> Result<String, String> {
    let mut out = String::from("start;pc;system;load_seconds;megabytes;result\n");
    for s in stats_load(&app) {
        let name = s.name.replace(';', ",");
        out += &format!("{};{};{};{};{};{}\n", iso_time(s.start), s.ip, name, s.secs, s.bytes / 1_048_576, s.result);
    }
    let p = crate::util::save_paths(&path, "csv", 1).remove(0);
    std::fs::write(&p, out).map_err(|e| e.to_string())?;
    Ok(p.to_string_lossy().to_string())
}

/// UTC-tijd als "2026-12-21 13:05:00" (zonder extra bibliotheek).
fn iso_time(t: u64) -> String {
    let (d, s) = (t / 86400, t % 86400);
    let z = d as i64 + 719468; let era = z.div_euclid(146097); let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365; let y = yoe + era * 400; let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153; let dd = doy - (153 * mp + 2) / 5 + 1; let m = if mp < 10 { mp + 3 } else { mp - 9 };
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02} UTC", if m <= 2 { y + 1 } else { y }, m, dd, s / 3600, s % 3600 / 60, s % 60)
}


/// Catalogusitems die een Windows PE zijn (geen installatie): starten via wimboot.
fn is_winpe(id: &str) -> bool { matches!(id, "hirens") }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_line_per_pc() {
        let mut p = Panel { stdin: None, st: NbState::default(), keys: vec![], temps: vec![], seen: Default::default(), offline: false, live: Default::default(), bios: Default::default() };
        client(&mut p, &serde_json::json!({"id":"192.168.1.5","ip":"192.168.1.5","mac":null}));
        client(&mut p, &serde_json::json!({"id":"a","ip":"192.168.1.5","mac":"a"}));
        client(&mut p, &serde_json::json!({"id":"a","ip":"192.168.1.9","mac":"a"}));
        assert_eq!(p.st.clients.iter().map(|c| (c.id.as_str(), c.ip.as_str())).collect::<Vec<_>>(), [("a", "192.168.1.9")]);
    }
    #[test]
    fn files_for_intune() {
        let pc = |make: &str, product: &str, serial: &str, hash: &str| Hw { make: make.into(), product: product.into(), serial: serial.into(), hash: hash.into(), ..Default::default() };
        let l = [pc("LENOVO", "21XX0000MH", "B.2", "qq+/=="), pc("Micro-Star Co., Ltd.", "Modern 14", "A1", ""), pc("LENOVO", "21XX0000MH", "B.2", "qq+/=="), pc("X", "Y", "", "zz")];
        assert_eq!(intune_csv(l.iter(), true), ["Device Serial Number,Windows Product ID,Hardware Hash\r\nB.2,,qq+/==\r\n"]);
        assert_eq!(intune_csv(l.iter(), false), ["\"Micro-Star Co., Ltd.\",Modern 14,A1\r\nLENOVO,21XX0000MH,B2\r\n"]);
        assert!(intune_csv(l[3..].iter(), true).is_empty());
        let many: Vec<Hw> = (0..501).map(|i| pc("X", "Y", &format!("S{i:03}"), "zz")).collect();
        assert_eq!(intune_csv(many.iter(), true).iter().map(|f| f.lines().count()).collect::<Vec<_>>(), [501, 2]);
        assert_eq!(intune_csv(many.iter(), false).len(), 1);
        let j = serde_json::to_string(&l[0]).unwrap();
        assert!(j.contains("\"hash\":true") && !j.contains("qq+") && !j.contains("21XX"));
    }
    #[test]
    fn code_never_widens() {
        let m = MenuOpts { locks: vec!["gone".into()], ..Default::default() };
        assert_eq!(menu_json(&["a".into()], &m)["locks"], serde_json::json!([usize::MAX]));
        let m = MenuOpts { locks: vec!["b".into()], ..Default::default() };
        assert_eq!(menu_json(&["a".into(), "b".into()], &m)["locks"], serde_json::json!([1]));
    }
}
