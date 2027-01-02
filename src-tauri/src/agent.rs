//! De Flashr-Client op de laptop zelf. Eén programma met drie taken:
//! - `--client-agent`: draait altijd als systeem, praat met FlashrNet en installeert. Alleen uit officiële bronnen.
//! - `--client-watch`: draait bij de gebruiker en opent het venster als er iets te vragen is.
//! - `--client`: het venster. Dat heeft geen beheerrechten nodig; het vraagt alles aan de agent, op deze pc zelf.
use crate::client::*;
use crate::{again::{self, Wipe}, pc::{self, Pc}};
use serde::{Deserialize, Serialize};
use crate::{apps::{self, Has, Inst, Mark}, winget};
use std::{collections::HashMap, path::PathBuf, sync::{Arc, Mutex}, time::{Duration, Instant}};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};

/// Alleen op deze pc bereikbaar.
const PORT: u16 = 47811;
/// Houdt bij dat het venster al open is.
#[cfg(windows)]
const WINDOW: u16 = 47812;

/// Wat op de laptop bewaard blijft. De map is alleen voor beheerders leesbaar: hier staat de sleutel.
#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
struct Saved {
    id: String, server: String, host: String,
    /// De FlashrNet waar deze laptop bij hoort; die is ook op een nieuw adres terug te vinden.
    home: String,
    key: String, paired: bool, n: u64,
    /// Laatste opdracht die aangenomen is, en wat daarvan nog moet (na een herstart gaat hij verder).
    job: u64, todo: Option<Job>,
    /// Er staat een BIOS of driver klaar tot de herstart; het moment waarop deze pc toen gestart was.
    restart: Option<u64>, next: String, checked: u64,
    /// Programma's die hier via Flashr kwamen, en wat de gebruiker zelf mag kiezen.
    apps: Vec<App>, offer: Vec<App>, marks: HashMap<String, Mark>,
    /// Bezig met opnieuw inspoelen. Start dezelfde Windows daarna gewoon weer, dan ging het niet door.
    wiping: String,
}

/// Stand voor het venster.
#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase")]
pub struct View { pub server: String, pub host: String, pub paired: bool, /** Praat de server nu met deze laptop? */ pub online: bool, pub code: String, pub help: String, pub report: Report, pub apps: Vec<App>, pub offer: Vec<App> }

struct State { saved: Saved, online: bool, code: String, help: String, report: Report, busy: bool,
    /// Waar de beheerder nu naar vraagt, wat er niet lukte, en of de lijst opnieuw moet.
    look: Vec<App>, bad: HashMap<String, String>, stale: bool,
    /// Loopt de tijd voor opnieuw inspoelen, en de laatste stap die zeker bij FlashrNet aankwam.
    wipe: bool, told: String }
type Shared = Arc<Mutex<State>>;

fn dir() -> PathBuf {
    if let (false, Some(d)) = (cfg!(windows), std::env::var_os("FLASHR_CLIENT_DIR")) { return d.into(); }
    if cfg!(windows) { PathBuf::from(std::env::var_os("ProgramData").unwrap_or_else(|| r"C:\ProgramData".into())).join("Flashr Client") } else { "/var/lib/flashr-client".into() }
}
fn load() -> Saved { std::fs::read(dir().join("client.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
fn save(s: &Saved) {
    let d = dir(); let _ = std::fs::create_dir_all(&d); let new = d.join("client.new");
    if std::fs::write(&new, serde_json::to_vec(s).unwrap_or_default()).is_ok() { let _ = std::fs::rename(new, d.join("client.json")); }
}
fn now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }
/// Wanneer deze pc gestart is.
fn started() -> u64 {
    #[cfg(windows)]
    let up = { #[link(name = "kernel32")] unsafe extern "system" { fn GetTickCount64() -> u64; } unsafe { GetTickCount64() / 1000 } };
    #[cfg(not(windows))]
    let up = std::fs::read_to_string("/proc/uptime").ok().and_then(|t| t.split('.').next()?.parse().ok()).unwrap_or(0);
    now().saturating_sub(up)
}
/// De klok kan een beetje verschuiven; meer verschil is een herstart.
fn same_start(a: u64, b: u64) -> bool { a.abs_diff(b) < 90 }
fn name() -> String { std::env::var("COMPUTERNAME").ok().or_else(|| std::fs::read_to_string("/etc/hostname").ok()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| "Laptop".into()) }

pub fn agent() -> i32 {
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return 1 };
    rt.block_on(async {
        let mut saved = load();
        if saved.id.len() != 32 { saved.id = hex::encode(random::<16>()); }
        let restarted = saved.restart.is_some_and(|b| !same_start(b, started()));
        if restarted { saved.restart = None; saved.next.clear(); }
        let kept = std::mem::take(&mut saved.wiping);
        save(&saved);
        let step = if !kept.is_empty() { "kept" } else if saved.restart.is_some() { "restart" } else if restarted { "done" } else { "idle" };
        let report = Report { step: step.into(), name: kept, next: saved.next.clone(), job: saved.job, checked: saved.checked, ..Default::default() };
        let s: Shared = Arc::new(Mutex::new(State { saved, online: false, code: String::new(), help: String::new(), report, busy: false, look: vec![], bad: HashMap::new(), stale: true, wipe: false, told: String::new() }));
        let Ok(l) = tokio::net::TcpListener::bind(("127.0.0.1", PORT)).await else { return 1 };
        tokio::join!(listen(l, s.clone()), talk(s.clone()), look_at_pc(s.clone()), look_at_apps(s.clone()), look_at_about(s.clone()), async { if let Some(j) = { let g = s.lock().unwrap(); g.saved.todo.clone() } { work(s.clone(), j).await; } });
        0
    })
}

// ---------- Het venster vraagt ----------

/// Eén regel per vraag. Geen http: zo kan een website in de browser hier niets vragen.
async fn listen(l: tokio::net::TcpListener, s: Shared) {
    loop {
        let Ok((c, _)) = l.accept().await else { tokio::time::sleep(Duration::from_millis(200)).await; continue };
        let s = s.clone();
        tokio::spawn(async move { let _ = tokio::time::timeout(Duration::from_secs(5), answer(c, s)).await; });
    }
}
async fn answer(c: tokio::net::TcpStream, s: Shared) -> std::io::Result<()> {
    let (r, mut w) = c.into_split(); let mut line = String::new();
    BufReader::new(r.take(200)).read_line(&mut line).await?;
    let mut p = line.trim().split(' ');
    if p.next() != Some("FLASHR") { return Ok(()); }
    match (p.next().unwrap_or(""), p.next().unwrap_or("")) {
        ("check", _) => { let go = !s.lock().unwrap().busy; if go { tokio::spawn(work(s.clone(), Job { drivers: true, bios: true, update: true, ..Default::default() })); } }
        // Alleen wat de beheerder aanbiedt of eerder stuurde
        ("app", id) => { let a = { let g = s.lock().unwrap(); g.saved.offer.iter().chain(&g.saved.apps).find(|a| a.id == id && !g.busy).cloned() }; if let Some(a) = a { tokio::spawn(work(s.clone(), Job { apps: vec![a], ..Default::default() })); } }
        ("helped", _) => s.lock().unwrap().help.clear(),
        // "Niet nu": de gebruiker houdt het opnieuw inspoelen tegen
        ("keep", _) => keep(&s, "USER"),
        // Ander adres: alleen zolang hij nog niet gekoppeld is
        ("server", a) => if let Ok(a) = a.parse::<std::net::SocketAddrV4>() { let mut g = s.lock().unwrap(); if !g.saved.paired { g.saved.server = a.to_string(); g.saved.key.clear(); g.code.clear(); save(&g.saved); } },
        _ => {}
    }
    let v = { let g = s.lock().unwrap(); View { server: g.saved.server.clone(), host: g.saved.host.clone(), paired: g.saved.paired, online: g.online, code: g.code.clone(), help: g.help.clone(), report: g.report.clone(), apps: g.saved.apps.clone(), offer: g.saved.offer.clone() } };
    w.write_all(&serde_json::to_vec(&v).unwrap_or_default()).await
}
/// Vraag aan de agent op deze pc.
async fn ask(q: &str) -> Result<View, String> {
    let go = async {
        let mut c = tokio::net::TcpStream::connect(("127.0.0.1", PORT)).await.map_err(|_| "NO_AGENT".to_string())?;
        c.write_all(format!("FLASHR {q}\n").as_bytes()).await.map_err(|e| e.to_string())?;
        let mut b = vec![]; c.take(1 << 20).read_to_end(&mut b).await.map_err(|e| e.to_string())?;
        serde_json::from_slice(&b).map_err(|_| "NO_AGENT".to_string())
    };
    tokio::time::timeout(Duration::from_secs(6), go).await.map_err(|_| "NO_AGENT".to_string())?
}
#[tauri::command]
pub async fn client_state() -> Result<View, String> { ask("state").await }
#[tauri::command]
pub async fn client_check() -> Result<View, String> { ask("check").await }
#[tauri::command]
pub async fn client_keep() -> Result<View, String> { ask("keep").await }
#[tauri::command]
pub async fn client_app(id: String) -> Result<View, String> { if !good_app(&id) { return Err("NOT_LISTED".into()); } ask(&format!("app {id}")).await }
/// Opent Quick Assist van Windows. Via explorer, dan draait het als de gebruiker en niet als beheerder.
#[tauri::command]
pub fn quick_assist() -> Result<(), String> {
    #[cfg(windows)]
    { std::process::Command::new("explorer.exe").arg("ms-quick-assist:").spawn().map(|_| ()).map_err(|e| e.to_string()) }
    #[cfg(not(windows))]
    { Err("ONLY_WINDOWS".into()) }
}
#[tauri::command]
pub async fn client_helped() -> Result<View, String> { ask("helped").await }
#[tauri::command]
pub async fn client_server(addr: String) -> Result<View, String> {
    let a = addr.trim().trim_start_matches("http://").split('/').next().unwrap_or("").to_string();
    let a = if a.contains(':') { a } else { format!("{a}:8080") };
    a.parse::<std::net::SocketAddrV4>().map_err(|_| "BAD_ADDRESS".to_string())?; ask(&format!("server {a}")).await
}
#[tauri::command]
pub fn client_restart() -> Result<(), String> {
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; std::process::Command::new("shutdown").args(["/r", "/t", "0"]).creation_flags(crate::util::CREATE_NO_WINDOW).spawn().map(|_| ()).map_err(|e| e.to_string()) }
    #[cfg(not(windows))]
    { Err("ONLY_WINDOWS".into()) }
}

// ---------- Praten met FlashrNet ----------

async fn post<T: serde::de::DeserializeOwned>(http: &reqwest::Client, server: &str, what: &str, v: &impl Serialize) -> Result<T, Option<u16>> {
    let r = http.post(format!("http://{server}/client/{what}")).body(serde_json::to_vec(v).unwrap_or_default()).send().await.map_err(|_| None)?;
    if !r.status().is_success() { return Err(Some(r.status().as_u16())); }
    if r.content_length().is_some_and(|n| n > MAX as u64) { return Err(Some(0)); }
    r.bytes().await.ok().and_then(|b| serde_json::from_slice(&b).ok()).ok_or(Some(0))
}

async fn talk(s: Shared) {
    // Het adres is altijd in het eigen netwerk: nooit via een proxy
    let http = reqwest::Client::builder().no_proxy().timeout(Duration::from_secs(10)).redirect(reqwest::redirect::Policy::none()).build().unwrap_or_default();
    let (mut by_name, mut fails) = (false, 0u32);
    loop {
        let (sv, server) = { let g = s.lock().unwrap(); (g.saved.clone(), g.saved.server.clone()) };
        let wait = if server.is_empty() && sv.home.is_empty() { 2 }
            else if sv.key.is_empty() {
                if (server.is_empty() || !join(&http, &s, &sv, &server).await) && !sv.home.is_empty() {
                    for a in find(&sv.home).await { if join(&http, &s, &sv, &a).await { break; } }
                }
                // Geen Flashr-pc in de buurt: dan niet steeds iedereen vragen
                if sv.home.is_empty() || s.lock().unwrap().online { 2 } else { 15 }
            }
            else {
                // De Flashr-pc kan een nieuw adres hebben gekregen: dan op naam
                let port = server.rsplit(':').next().unwrap_or("8080");
                let to = if by_name && !sv.host.is_empty() { format!("{}:{port}", sv.host) } else { server.clone() };
                let ok = poll(&http, &s, &to).await;
                if ok { fails = 0 } else {
                    by_name = !by_name; fails += 1;
                    if fails % 6 == 2 && !sv.home.is_empty() {
                        if sv.paired { for a in find(&sv.home).await { if a != to && poll(&http, &s, &a).await { let mut g = s.lock().unwrap(); g.saved.server = a; save(&g.saved); fails = 0; break; } } }
                        else { let mut g = s.lock().unwrap(); g.saved.key.clear(); g.code.clear(); }
                    }
                }
                let g = s.lock().unwrap(); if !g.saved.paired || g.busy { 2 } else { 5 }
            };
        tokio::time::sleep(Duration::from_secs(wait)).await;
    }
}

/// Om een koppeling vragen: daarna staat op beide schermen dezelfde code.
async fn join(http: &reqwest::Client, s: &Shared, sv: &Saved, to: &str) -> bool {
    let (pc, serial) = { let g = s.lock().unwrap(); (g.report.pc.clone(), g.report.about.serial.clone()) };
    let half = Half::new(); let (key, commit) = (hex::encode(&half.public), half.commit());
    let Ok(w) = post::<Welcome>(http, to, "hello", &Hello { id: sv.id.clone(), name: name(), commit: commit.clone(), pc, serial }).await else { s.lock().unwrap().online = false; return false };
    // Door Flashr geïnstalleerd: alleen met de FlashrNet die hem installeerde
    if !sv.home.is_empty() && !from_home(&sv.home, &commit, &w) { s.lock().unwrap().online = false; return false; }
    let Some((shared, code)) = hex::decode(&w.key).ok().and_then(|k| half.join(&k, true)) else { return false };
    if post::<serde_json::Value>(http, to, "show", &Show { id: sv.id.clone(), key }).await.is_err() { return false; }
    let mut g = s.lock().unwrap();
    if g.saved.server != sv.server { return false; }
    g.saved.server = to.into(); g.saved.key = shared; g.saved.host = w.host; g.code = code; g.online = true;
    true
}

/// Vraagt op het eigen netwerk waar de FlashrNet met deze sleutel is. Alleen die kan goed antwoorden.
async fn find(home: &str) -> Vec<String> {
    let n = hex::encode(random::<16>()); let mut all = vec![];
    let Ok(u) = tokio::net::UdpSocket::bind(("0.0.0.0", 0)).await else { return all };
    if u.set_broadcast(true).is_err() || u.send_to(question(&n).as_bytes(), ("255.255.255.255", FIND)).await.is_err() { return all; }
    let end = tokio::time::Instant::now() + Duration::from_millis(1500); let mut b = [0u8; 512];
    while let Ok(r) = tokio::time::timeout_at(end, u.recv_from(&mut b)).await {
        // Windows meldt hier ook dat een eerder bericht niet aankwam
        let Ok((len, from)) = r else { continue };
        if let Some(port) = found(home, &n, &b[..len]) { let a = format!("{}:{port}", from.ip()); if !all.contains(&a) { all.push(a); } }
    }
    all
}

async fn poll(http: &reqwest::Client, s: &Shared, to: &str) -> bool {
    let (id, key, paired, step, m) = {
        let mut g = s.lock().unwrap();
        g.saved.n = (g.saved.n + 1).max(now() * 1000);
        let r = Report { job: g.saved.job, ..g.report.clone() };
        (g.saved.id.clone(), g.saved.key.clone(), g.saved.paired, r.step.clone(), sign(&g.saved.key, "c", &g.saved.id, g.saved.n, &r))
    };
    let r = post::<Signed>(http, to, "poll", &m).await;
    let mut g = s.lock().unwrap();
    if g.saved.key != key { return true; }
    let a = match r {
        Ok(a) => a,
        // Kent hij ons niet meer (server herstart voor het koppelen), dan opnieuw vragen
        Err(Some(403)) if !paired => { g.saved.key.clear(); g.code.clear(); return true; }
        // Nog niet goedgekeurd
        Err(Some(0)) if !paired => { g.online = true; return true; }
        Err(_) => { g.online = false; return false; }
    };
    if a.n != m.n { return !paired; }
    let Some(a) = open::<Answer>(&key, "s", &id, &a) else { g.online = false; return false };
    g.online = true; g.told = step;
    let mut keep = !paired;
    if !paired { g.saved.paired = true; g.code.clear(); }
    if !a.host.is_empty() && a.host != g.saved.host { g.saved.host = a.host; keep = true; }
    if good_home(&a.home) && a.home != g.saved.home { g.saved.home = a.home; keep = true; }
    if !a.help.is_empty() { g.help = a.help; }
    if a.offer != g.saved.offer { g.saved.offer = a.offer; keep = true; g.stale = true; }
    if a.look != g.look { g.look = a.look; g.stale = true; }
    // Stoppen gaat altijd voor
    let mut job = a.job;
    if let Some(j) = job.take_if(|j| j.stop && j.no > g.saved.job) { g.saved.job = j.no; g.report.job = j.no; keep = true; if std::mem::take(&mut g.wipe) { g.report.step = "idle".into(); } }
    if let Some(j) = job.filter(|j| j.no > g.saved.job && !g.busy) {
        g.saved.job = j.no; g.report.job = j.no; keep = true;
        if let Some(w) = j.wipe { g.busy = true; tokio::spawn(wipe(s.clone(), w)); }
        else { g.saved.todo = Some(j.clone()); tokio::spawn(work(s.clone(), j)); }
    }
    if keep { save(&g.saved); }
    true
}

async fn look_at_pc(s: Shared) {
    loop {
        if let Ok(pc) = pc::pc_info().await { s.lock().unwrap().report.pc = pc; }
        tokio::time::sleep(Duration::from_secs(300)).await;
    }
}

/// Van wie deze laptop is en wat er nodig is om hem opnieuw in te spoelen.
async fn look_at_about(s: Shared) {
    loop {
        let a = again::look().await; let ok = a.is_ok();
        s.lock().unwrap().report.about = a.unwrap_or_else(|e| again::About { error: e, ..Default::default() });
        tokio::time::sleep(Duration::from_secs(if ok { 900 } else { 30 })).await;
    }
}

// ---------- Opnieuw inspoelen ----------

fn wait_secs() -> u64 { if cfg!(windows) { again::WAIT } else { std::env::var("FLASHR_WIPE_SECS").ok().and_then(|v| v.parse().ok()).unwrap_or(again::WAIT) } }
/// Houdt het tegen zolang het nog niet begonnen is.
fn keep(s: &Shared, why: &str) { let mut g = s.lock().unwrap(); if std::mem::take(&mut g.wipe) { g.report.step = "kept".into(); g.report.name = why.into(); } }

/// Eerst kijken of het kan, dan vijf minuten wachten, dan pas wissen. De gebruiker en de beheerder kunnen het in die tijd tegenhouden.
async fn wipe(s: Shared, w: Wipe) {
    let set = |step: &str, at: u64, name: &str| { let mut g = s.lock().unwrap(); let r = &mut g.report; r.step = step.into(); r.at = at as usize; r.of = again::WAIT as usize; r.name = name.into(); };
    { let mut g = s.lock().unwrap(); g.wipe = true; g.report.failed.clear(); }
    let r = async {
        again::check(w).await?;
        let end = Instant::now() + Duration::from_secs(wait_secs());
        loop {
            { let mut g = s.lock().unwrap(); if !g.wipe { return Ok(()); } let r = &mut g.report; r.step = "wipe".into(); r.name.clear(); r.at = end.saturating_duration_since(Instant::now()).as_secs() as usize; }
            if Instant::now() >= end { break; }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        // Weg bij de stroom of van het netwerk: dan niet beginnen aan iets dat halverwege kan stoppen
        if let Ok(p) = pc::pc_info().await { let ok = strong(&p); s.lock().unwrap().report.pc = p; if !ok { return Err("NO_POWER".into()); } }
        again::check(w).await?;
        // Vanaf hier kan het niet meer tegengehouden worden
        { let mut g = s.lock().unwrap(); if !std::mem::take(&mut g.wipe) { return Ok(()); } g.told.clear(); }
        set("wiping", 0, "");
        // De server moet weten dat deze laptop zo vanaf het netwerk start
        let end = Instant::now() + Duration::from_secs(20);
        while s.lock().unwrap().told != "wiping" { if Instant::now() > end { return Err("NO_SERVER".to_string()); } tokio::time::sleep(Duration::from_millis(200)).await; }
        { let mut g = s.lock().unwrap(); g.saved.wiping = if w.net { "NOT_STARTED" } else { "RESET_FAILED" }.into(); save(&g.saved); }
        again::go(w, |at| s.lock().unwrap().report.name = at.into()).await?;
        // Windows start nu zelf opnieuw op. Staat deze laptop er dan nog, dan is het niet gelukt
        tokio::time::sleep(Duration::from_secs(if w.net { 300 } else { 2700 })).await;
        Err(if w.net { "NO_RESTART" } else { "RESET_FAILED" }.to_string())
    }.await;
    if let Err(e) = r { set("kept", 0, &e); }
    let mut g = s.lock().unwrap(); g.wipe = false; g.busy = false; g.saved.wiping.clear(); save(&g.saved);
}

// ---------- Installeren ----------

fn strong(p: &Pc) -> bool { p.plugged && p.battery.is_none_or(|b| b >= 30) }

/// Eerst drivers, dan programma's, de BIOS als laatste. Start de pc nooit zelf opnieuw.
async fn work(s: Shared, job: Job) {
    { let mut g = s.lock().unwrap(); if g.busy { return; } g.busy = true; g.report.failed.clear(); }
    let set = |step: &str, at: usize, of: usize, name: &str| { let mut g = s.lock().unwrap(); let r = &mut g.report; r.step = step.into(); r.at = at; r.of = of; r.name = name.into(); };
    let fail = |m: String| s.lock().unwrap().report.failed.push(m);
    let mut restart = false;
    if job.drivers || job.bios {
        set("look", 0, 0, "");
        match pc::pc_updates().await {
            Err(e) => fail(format!("Windows Update: {e}")),
            Ok(all) => {
                { let mut g = s.lock().unwrap(); g.saved.checked = now(); g.report.checked = g.saved.checked; }
                let (bios, drv): (Vec<_>, Vec<_>) = all.into_iter().partition(|u| u.bios);
                if job.drivers { for (i, u) in drv.iter().enumerate() {
                    set("drv", i + 1, drv.len(), &u.name);
                    match pc::pc_install(u.id.clone()).await { Ok(d) => restart |= d.restart, Err(e) => fail(format!("{}: {e}", u.name)) }
                } }
                put_apps(&s, &job, &set, &mut restart).await;
                // Staat er al een BIOS klaar, dan niet nog eens
                let ready = { let g = s.lock().unwrap(); g.saved.restart.is_some() && !g.saved.next.is_empty() };
                if job.bios && !ready { for (i, u) in bios.iter().enumerate() {
                    s.lock().unwrap().report.next = u.version.clone();
                    loop {
                        if let Ok(p) = pc::pc_info().await { let ok = strong(&p); s.lock().unwrap().report.pc = p; if ok { break; } }
                        set("power", i + 1, bios.len(), &u.name);
                        tokio::time::sleep(Duration::from_secs(20)).await;
                    }
                    set("bios", i + 1, bios.len(), &u.name);
                    match pc::pc_install(u.id.clone()).await {
                        Ok(_) => { restart = true; s.lock().unwrap().saved.next = if u.version.is_empty() { u.name.clone() } else { u.version.clone() }; }
                        Err(e) => { fail(format!("{}: {e}", u.name)); s.lock().unwrap().report.next.clear(); }
                    }
                } }
            }
        }
    } else { put_apps(&s, &job, &set, &mut restart).await; }
    let mut g = s.lock().unwrap();
    if restart { g.saved.restart = Some(started()); }
    g.saved.todo = None; g.busy = false; g.stale = true; save(&g.saved);
    let (next, waits) = (g.saved.next.clone(), g.saved.restart.is_some());
    let r = &mut g.report; r.at = 0; r.of = 0; r.name.clear(); r.next = next; r.step = if waits { "restart" } else { "done" }.into();
}

/// De nieuwste versie uit de lijst, een paar uur onthouden.
async fn newest(id: &str) -> Result<winget::Plan, String> {
    static SEEN: Mutex<Option<HashMap<String, (Instant, winget::Plan)>>> = Mutex::new(None);
    if let Some((t, p)) = SEEN.lock().unwrap().as_ref().and_then(|m| m.get(id)) { if t.elapsed() < Duration::from_secs(3 * 3600) { return Ok(p.clone()); } }
    let p = winget::find(id).await?;
    SEEN.lock().unwrap().get_or_insert_default().insert(id.into(), (Instant::now(), p.clone())); Ok(p)
}

/// Kijkt bij elk programma waar het hier om gaat of het er staat en of er een nieuwere is: meteen als er iets verandert, en elk half uur.
async fn look_at_apps(s: Shared) {
    let mut last: Option<Instant> = None;
    loop {
        tokio::time::sleep(Duration::from_secs(2)).await;
        let (list, sv) = {
            let mut g = s.lock().unwrap();
            if !g.saved.paired || g.busy || !(g.stale || last.is_none_or(|t| t.elapsed() > Duration::from_secs(1800))) { continue; }
            g.stale = false;
            let mut l = g.saved.apps.clone();
            for a in g.look.iter().chain(&g.saved.offer) { if !l.iter().any(|x| x.id == a.id) { l.push(a.clone()); } }
            (l, g.saved.clone())
        };
        last = Some(Instant::now());
        let Ok(all) = apps::installed().await else { continue };
        let mut out = vec![];
        for a in list {
            let mine = sv.apps.iter().any(|x| x.id == a.id); let mark = sv.marks.get(&a.id);
            let why = s.lock().unwrap().bad.get(&a.id).cloned();
            let mut h = Has { id: a.id.clone(), name: a.name.clone(), mine, ..Default::default() };
            match newest(&a.id).await {
                Ok(p) => match apps::find(&all, &p, mark) {
                    Some(i) => { h.version = i.version.clone(); if apps::is_old(i, &p, mark) { h.newest = p.version; h.state = "old".into(); } else { h.state = "ok".into(); } }
                    None => h.state = if mine { "gone" } else { "" }.into(),
                },
                // Zonder internet: alleen wat we zelf opschreven
                Err(_) => if let Some(i) = mark.and_then(|m| all.iter().find(|i| i.key == m.key)) { h.version = i.version.clone(); h.state = "ok".into(); },
            }
            if let (Some(w), true) = (why, h.state != "ok") { h.state = "failed".into(); h.why = w; }
            if !h.state.is_empty() { out.push(h); }
        }
        s.lock().unwrap().report.apps = out;
    }
}

/// Zet programma's erop. Wat er al staat en nieuw genoeg is, blijft zoals het is. Na elke installatie kijkt hij of Windows het ook echt kent.
async fn put_apps(s: &Shared, job: &Job, set: &impl Fn(&str, usize, usize, &str), restart: &mut bool) {
    let mut list: Vec<App> = job.apps.iter().filter(|a| good_app(&a.id)).cloned().collect();
    let (known, marks) = { let g = s.lock().unwrap(); (g.saved.apps.clone(), g.saved.marks.clone()) };
    let sent = list.len();
    if job.update { for a in known { if !list.iter().any(|x| x.id == a.id) { list.push(a); } } }
    if list.is_empty() { return; }
    let name = |id: &str| list.iter().find(|a| a.id == id).map(|a| a.name.clone()).unwrap_or_else(|| id.to_string());
    let wrong = |id: &str, e: String| { let mut g = s.lock().unwrap(); g.report.failed.push(format!("{}: {e}", name(id))); g.bad.insert(id.into(), e); };
    // Hoort bij Flashr: voortaan ook in de gaten houden
    let keep = |id: &str, m: Mark| { let mut g = s.lock().unwrap(); g.bad.remove(id); if let Some(a) = list.iter().find(|a| a.id == id) { if !g.saved.apps.iter().any(|x| x.id == id) { g.saved.apps.push(a.clone()); } g.saved.marks.insert(id.into(), m); save(&g.saved); } };
    set("app", 1, sent.max(1), &list[0].name);
    let mut all = match apps::installed().await { Ok(a) => a, Err(e) => { s.lock().unwrap().report.failed.push(format!("Apps: {e}")); return; } };
    let (plans, bad) = winget::plans(&list.iter().map(|a| a.id.clone()).collect::<Vec<_>>()).await;
    for (id, e) in bad { if list.iter().position(|a| a.id == id).is_some_and(|i| i < sent) { wrong(&id, e); } }
    // Wat klaar is valt af
    let todo: Vec<_> = plans.into_iter().filter(|(p, _)| {
        let (at, mark) = (list.iter().position(|a| a.id == p.id), marks.get(&p.id));
        match apps::find(&all, p, mark) {
            Some(i) if !apps::is_old(i, p, mark) => { if at.is_some() { keep(&p.id, mark.filter(|m| m.version == i.version).cloned().unwrap_or(Mark { key: i.key.clone(), version: i.version.clone(), package: String::new() })); } false }
            Some(_) => true,
            // Alleen bijwerken: wat iemand weghaalde komt niet vanzelf terug
            None => at.is_none_or(|i| i < sent),
        }
    }).collect();
    let (store, of) = (dir().join("apps"), todo.len());
    for (i, (p, with)) in todo.into_iter().enumerate() {
        set("app", i + 1, of, &name(&p.id));
        let r = async {
            let mut deps = vec![];
            for x in &with { let k = winget::fetch(&store, x, |_, _| {}).await?; deps.push(store.join(&k.id).join("files").join(&k.file)); }
            let k = winget::fetch(&store, &p, |_, _| {}).await?;
            setup(&store.join(&k.id).join("files"), &k, &deps).await
        }.await;
        let _ = std::fs::remove_dir_all(&store);
        match r {
            Ok(again) => {
                *restart |= again;
                // Sommige installers zijn al klaar terwijl een tweede programma nog bezig is
                let mut got: Option<Inst> = None;
                for wait in [0u64, 5, 15, 40] {
                    tokio::time::sleep(Duration::from_secs(wait)).await;
                    let Ok(new) = apps::installed().await else { continue };
                    got = apps::find(&new, &p, marks.get(&p.id)).filter(|i| !all.contains(i)).or_else(|| apps::changed(&all, &new)).cloned().or_else(|| apps::find(&new, &p, None).cloned());
                    if got.is_some() { all = new; break; }
                }
                match got { Some(i) => keep(&p.id, Mark { key: i.key, version: i.version, package: p.version.clone() }), None => wrong(&p.id, "NOT_THERE".into()) }
            }
            Err(e) => wrong(&p.id, e),
        }
    }
}

/// Goed afgelopen? En wil Windows een herstart?
fn outcome(code: i32, codes: &str) -> Result<bool, String> {
    match code {
        0 => Ok(false), 1641 | 3010 => Ok(true),
        c if codes.split(',').any(|x| x == c.to_string() || x == (c as u32).to_string()) => Ok(false),
        c => Err(format!("the installer gave code {c}")),
    }
}

#[cfg(windows)]
async fn setup(files: &std::path::Path, k: &crate::deploy::Pack, deps: &[PathBuf]) -> Result<bool, String> {
    let file = files.join(&k.file);
    let mut c = match k.kind.as_str() {
        // Installeert alleen bij de gebruiker die aangemeld is; het systeem kan dat niet voor hem doen
        "Portable" => return Err("ONLY_USER".into()),
        _ if k.user => return Err("ONLY_USER".into()),
        "MSIX" => {
            let q = |p: &std::path::Path| format!("'{}'", p.display().to_string().replace('\'', "''"));
            let with = if deps.is_empty() { String::new() } else { format!(" -DependencyPackagePath {}", deps.iter().map(|d| q(d)).collect::<Vec<_>>().join(",")) };
            return crate::util::powershell_for(&format!("$ErrorActionPreference='Stop'; [void](Add-AppxProvisionedPackage -Online -SkipLicense -PackagePath {}{with})", q(&file)), 1800).await.map(|_| false);
        }
        "MSI" => { let mut c = tokio::process::Command::new("msiexec.exe"); c.arg("/i").arg(&file).raw_arg(&k.args); c }
        _ => { let mut c = tokio::process::Command::new(&file); c.raw_arg(&k.args); c }
    };
    let run = c.current_dir(files).creation_flags(crate::util::CREATE_NO_WINDOW).kill_on_drop(true).status();
    let st = tokio::time::timeout(Duration::from_secs(1800), run).await.map_err(|_| "timeout".to_string())?.map_err(|e| e.to_string())?;
    outcome(st.code().unwrap_or(-1), &k.codes)
}
#[cfg(not(windows))]
async fn setup(_: &std::path::Path, k: &crate::deploy::Pack, _: &[PathBuf]) -> Result<bool, String> { outcome(-1, &k.codes).map_err(|_| "ONLY_WINDOWS".into()) }

// ---------- Installeren en het venster (Windows) ----------

#[cfg(windows)]
/// Gestart als het gedownloade bestand "Flashr-Client <adres>.exe"?
pub fn is_setup() -> bool {
    std::env::args().len() == 1 && std::env::current_exe().ok().and_then(|e| e.file_name().map(|n| n.to_string_lossy().starts_with("Flashr-Client"))).unwrap_or(false)
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::os::windows::process::CommandExt;

    fn script(mode: &str, exe: &str) -> Result<(), String> {
        let t = format!("$mode='{mode}'; $exe='{}'; $version='{}'\n{}", exe.replace('\'', "''"), env!("CARGO_PKG_VERSION"), include_str!("../netboot/client.ps1"));
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
        rt.block_on(crate::util::powershell_for(&t, 180)).map(|_| ())
    }
    /// Zet de Client op deze laptop en opent het venster.
    pub fn install() -> Result<(), String> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let addr = exe.file_name().and_then(|n| server_in(&n.to_string_lossy()));
        script("stop", "")?;
        script("install", &exe.display().to_string())?;
        // Opnieuw gedownload = opnieuw koppelen. Hiervoor waren beheerrechten nodig
        if let Some(a) = addr { let old = load(); save(&Saved { id: hex::encode(random::<16>()), server: a, restart: old.restart, next: old.next, ..Default::default() }); }
        script("start", "")?;
        // Bij de volgende aanmelding start dit vanzelf; nu meteen alvast
        if let Some(d) = std::env::var_os("ProgramFiles") { let _ = std::process::Command::new(PathBuf::from(d).join("Flashr Client").join("Flashr-Client.exe")).arg("--client-watch").creation_flags(crate::util::CREATE_NO_WINDOW).spawn(); }
        Ok(())
    }
    /// Zonder vragen of venster: bij de eerste installatie van Windows, door de Flashr-Deployer of FlashrNet. `home` = bij welke FlashrNet hij hoort.
    pub fn install_quiet(home: &str) -> i32 {
        if !good_home(home) { return 87; }
        let go = || -> Result<(), String> {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            script("stop", "")?; script("install", &exe.display().to_string())?;
            let old = load();
            if !old.paired { save(&Saved { id: hex::encode(random::<16>()), home: home.into(), ..Default::default() }); }
            script("start", "")
        };
        match go() { Ok(_) => 0, Err(e) => { eprintln!("{e}"); 1 } }
    }
    pub fn remove() -> i32 { match script("remove", "") { Ok(_) => 0, Err(_) => 1 } }

    /// Opent het venster als er hulp gevraagd wordt of als de BIOS klaarstaat. Zelf heeft dit geen venster en bijna geen geheugen nodig.
    pub fn watch() -> i32 {
        let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return 1 };
        let (mut help, mut step) = (String::new(), String::new());
        loop {
            if let Ok(v) = rt.block_on(ask("state")) {
                let call = (!v.help.is_empty() && v.help != help) || (v.report.step == "restart" && step != "restart") || (["power", "wipe"].contains(&v.report.step.as_str()) && step != v.report.step);
                help = v.help; step = v.report.step;
                if call { if let Ok(e) = std::env::current_exe() { let _ = std::process::Command::new(e).arg("--client").creation_flags(crate::util::CREATE_NO_WINDOW).spawn(); } }
            }
            std::thread::sleep(Duration::from_secs(5));
        }
    }
    pub fn first() -> Option<std::net::TcpListener> { std::net::TcpListener::bind(("127.0.0.1", WINDOW)).ok() }
}
#[cfg(windows)]
pub use win::{first, install, install_quiet, remove, watch};

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn knows_a_good_end() {
        assert_eq!(outcome(0, ""), Ok(false)); assert_eq!(outcome(3010, ""), Ok(true));
        assert_eq!(outcome(-1978335189, "1,-1978335189"), Ok(false)); assert_eq!(outcome(-1978335189, "2316632107"), Ok(false));
        assert!(outcome(1603, "").is_err() && outcome(1, "11").is_err());
        assert!(same_start(1000, 1060) && !same_start(1000, 1200));
        assert!(strong(&Pc { plugged: true, ..Default::default() }) && !strong(&Pc { plugged: true, battery: Some(20), ..Default::default() }) && !strong(&Pc { battery: Some(90), ..Default::default() }));
    }
}
