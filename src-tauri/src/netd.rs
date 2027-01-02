//! Flashr netwerkserver op de pc zelf (pagina "FlashrNet").
//! Draait als apart hulpproces met beheerrechten: `flashr-app --netserver`.
//! Proxy-DHCP (de router blijft de DHCP-server), TFTP voor iPXE en een kleine HTTP-server
//! die kernel/initrd rechtstreeks uit de ISO leest (ISO9660, zonder koppelen).
//! Windows-ISO's (alleen als de app op Windows draait): koppelen + tijdelijke SMB-share.
//! Praat met de app via JSON-regels: stdin = eerst de config, daarna commando's; stdout = gebeurtenissen.
use serde::Deserialize;
use std::collections::HashMap;
use crate::relay::Step;
use std::io::{BufRead, Read, Seek, SeekFrom, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use crate::netcard;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

static UNDI: &[u8] = include_bytes!("../netboot/undionly.kpxe");
static IPXE_EFI: &[u8] = include_bytes!("../netboot/ipxe.efi");
static SNP_EFI: &[u8] = include_bytes!("../netboot/snponly.efi");
/// Officiële, door Microsoft ondertekende shim + ondertekende iPXE (github.com/ipxe/ipxe, ipxeboot.tar.gz), voor Secure Boot.
pub(crate) static SB_SHIM: &[u8] = include_bytes!("../netboot/sb/shimx64.efi");
pub(crate) static SB_IPXE: &[u8] = include_bytes!("../netboot/sb/snponly.efi");
pub(crate) static WIMBOOT: &[u8] = include_bytes!("../netboot/wimboot");
static BG: &[u8] = include_bytes!("../netboot/bg.png");
/// GRUB voor UEFI zonder netwerkdeel, met ruimte voor het hele menu (netboot-image/grub/build.sh).
static GRUB_MENU: &[u8] = include_bytes!("../netboot/grubmenu.efi.gz");
/// Kleinere letters voor de veilige schermstand (1024x768).
static SAFE_FONTS: [(&str, &[u8]); 3] = [("inter-regular-16.pf2", include_bytes!("../netboot/fonts/inter-regular-16.pf2")),
    ("inter-semibold-16.pf2", include_bytes!("../netboot/fonts/inter-semibold-16.pf2")), ("inter-regular-13.pf2", include_bytes!("../netboot/fonts/inter-regular-13.pf2"))];
static GRUB_PXE: &[u8] = include_bytes!("../netboot/core.0");
static IPXE_LKRN: &[u8] = include_bytes!("../netboot/ipxe.lkrn");

/// Versie van FlashrNet, dezelfde als van de server op de stick.
pub static NETBOOT: &str = include_str!("../../netboot-image/rootfs/lib/flashr/version");

/// Stap: GRUB is verstuurd, maar vroeg zelf nog niets op.
const GRUB_SENT: &str = "GRUB downloaded";
/// Stap (UEFI): het hele menu is verstuurd. Daarna hoort de server pas weer iets bij een keuze.
const MENU_SENT: &str = "graphical menu sent";

/// Na zoveel stilte (geen verzoeken, geen lopende overdracht) meldt de server een item als "ongebruikt".
const IDLE: Duration = Duration::from_secs(10 * 60);

#[derive(Deserialize, Clone)]
struct Cfg {
    ip: String,
    #[serde(default)] iface: Option<String>,
    /// Geen router op deze kaart: zelf een adres nemen en adressen uitdelen.
    #[serde(default)] direct: bool,
    port: u16,
    items: Vec<CItem>,
    #[serde(default)] default: Option<usize>,
    #[serde(default)] timeout: u32,
    #[serde(default)] macs: Vec<String>,
    #[serde(default)] firewall: bool,
    /// Map met netwerkdrivers (.cab van Microsoft) voor Windows Setup; de app vult hem.
    #[serde(default)] lan: Option<String>,
    /// Laptops met de Flashr-Client die al gekoppeld zijn, en het programma dat een nieuwe laptop krijgt.
    #[serde(default)] clients: Vec<crate::client::Paired>,
    #[serde(default)] client_exe: Option<String>,
    #[serde(default)] client_key: Option<String>,
    /// Programma's die laptops zelf mogen kiezen
    #[serde(default)] offer: Vec<crate::client::App>,
    #[serde(default)] opts: Opts,
}
/// Beheeropties die tijdens het draaien kunnen wijzigen.
#[derive(Deserialize, Clone, Default)]
struct Opts {
    #[serde(default)] favs: Vec<usize>,
    #[serde(default)] pin: String,
    #[serde(default)] banner: String,
    #[serde(default)] paused: bool,
    /// Per pc (MAC-adres, of IP als dat er niet is) een vaste keuze: menu staat daar al op en start na 5 s.
    #[serde(default)] autos: HashMap<String, usize>,
    /// Per pc een keuze voor alleen de volgende start.
    #[serde(default)] once: HashMap<String, usize>,
    /// Nieuwe pc's wachten tot de beheerder ze toelaat; `known` zijn de pc's die al mogen.
    #[serde(default)] approve: bool,
    #[serde(default)] known: std::collections::HashSet<String>,
    #[serde(default)] blocked: std::collections::HashSet<String>,
    /// De toegangscode geldt alleen voor deze items; leeg = voor alles.
    #[serde(default)] locks: Vec<usize>,
    /// Hoogste snelheid voor alle pc's samen in MB/s, 0 = geen grens.
    #[serde(default)] limit: u32,
    /// Zonder router: het internet van deze pc doorgeven aan de pc aan de kabel.
    #[serde(default)] internet: bool,
    /// Na een gewone installatie van Windows 10 of 11 haalt die pc zelf drivers en de BIOS-update op bij Windows Update.
    #[serde(default)] updates: bool,
    /// Nieuwe Windows krijgt de Flashr-Client meteen mee.
    #[serde(default)] client: bool,
    /// Per pc het soort menu: "gfx" = altijd grafisch, "text" = altijd tekst, leeg = automatisch.
    #[serde(default)] styles: HashMap<String, String>,
    /// Uiterlijk van het grafische menu: "light" of "dark", zoals op een stick.
    #[serde(default)] look: String,
}
#[derive(Deserialize, Clone)]
struct CItem { name: String, folder: String, #[serde(default)] path: Option<String>, #[serde(default)] size: u64, #[serde(default)] windows: bool,
    #[serde(default)] icon: Option<String>, #[serde(default)] family: Option<String>,
    /// Uit de catalogus: start dit met Secure Boot aan? Telt tot het bestand er zelf is.
    #[serde(default)] secure: Option<bool> }

enum Boot {
    Linux { kernel: String, initrds: Vec<String>, args: String, sure: bool },
    Windows { root: String, wim: String, bcd: String, sdi: String },
    /// Windows PE (zoals Hiren's): wimboot rechtstreeks uit de ISO, zonder Setup of netwerkmap
    /// root: map waar de ISO gekoppeld is; leeg = rechtstreeks uit de ISO lezen (kan niet bij UDF, zoals zelfgemaakte WinPE meestal is).
    WinPe { root: Option<String>, wim: String, bcd: String, sdi: String },
    San,
}
enum St { Missing, Down(f64), Failed(String), Checking, Ready(Box<Ready>) }
struct Ready { path: String, idx: Option<IsoIdx>, boot: Boot, size: u64,
    /// Zip met de map OSDCloud van een WinPE-ISO: over het netwerk is er geen cd of stick waar WinPE die kan vinden.
    extra: Option<Arc<Vec<u8>>>,
    /// winpeshl.ini voor een WinPE: eerst de ISO aankoppelen (flashr.cmd), dan wat hij zelf al deed.
    shell: Option<String>,
    /// Start dit met Secure Boot aan? Uit het bestand zelf.
    secure: bool }
struct Item { c: CItem, st: St, last: Instant, active: u32, told_idle: bool }

struct EfiTry { signed: bool, at: Instant, ok: bool }

struct Client { n: usize, bytes: u64, last_emit: Instant }

/// Een laptop die opnieuw ingespoeld wordt via het netwerk.
struct Again { id: String, name: String, n: usize, free: bool, about: crate::again::About, /** Alleen de nieuwe Windows kent dit, zo meldt die dat hij klaar is. */ token: String,
    /// Vanaf wanneer hij zo van het netwerk start, en wanneer hij dat deed.
    armed: Option<Instant>, booted: Option<Instant>, peer: String, pct: u32 }

struct Srv {
    cfg: Cfg,
    seats: crate::client::Seats,
    again: Mutex<Vec<Again>>,
    /// Serienummer per pc, zoals iPXE het doorgaf.
    serials: Mutex<HashMap<String, String>>,
    client_exe: Mutex<Option<String>>,
    items: Mutex<Vec<Item>>,
    clients: Mutex<HashMap<String, Client>>,
    out: Mutex<std::io::Stdout>,
    stop: std::sync::atomic::AtomicBool,
    smb_pass: String,
    host: String,
    mounted: Mutex<Vec<String>>,
    /// Gedeelde map (reserve voor Windows Setup) is in gebruik: gebruiker en poort 445 weer opruimen bij stoppen.
    smb: std::sync::atomic::AtomicBool,
    /// Pc's die een ISO als dvd-station hebben (sinds wanneer).
    discs: Mutex<HashMap<(String, usize), Instant>>,
    /// MAC-adres per IP (uit de adrestabel van deze pc), met het moment van opzoeken.
    macs: Mutex<HashMap<String, (Option<String>, Instant)>>,
    /// Pc's die op toestemming wachten: laatste teken van leven.
    waiting: Mutex<HashMap<String, Instant>>,
    /// Eenmalige keuzes die al gestart zijn; de app haalt ze daarna uit de instellingen.
    used: Mutex<HashMap<String, usize>>,
    /// Tot wanneer de lijn bezet is bij een snelheidsgrens.
    pace: Mutex<Instant>,
    /// Keuze uit het grafische menu (GRUB) per pc: daarna start iPXE opnieuw en pakt dit item
    picks: Mutex<HashMap<String, (usize, Instant)>>,
    /// ISO's die een pc niet zelf als dvd-station kon aankoppelen: die gaan via iPXE.
    slow: Mutex<std::collections::HashSet<usize>>,
    opts: Mutex<Opts>,
    /// Pc's (MAC) die Windows of WinPE laadden en daarna nog geen adres vroegen.
    silent: Mutex<HashMap<String, Instant>>,
    /// Pc's die hun merk en model al doorgaven.
    hw: Mutex<std::collections::HashSet<String>>,
    /// Sites die een pc via deze pc bezocht: elke komt één keer in het logboek.
    online: Mutex<std::collections::HashSet<String>>,
    /// Pc's die het grafische menu (GRUB) kregen en nog niets kozen; komen ze terug bij het begin, dan faalde het.
    gtry: Mutex<HashMap<String, Instant>>,
    /// Pc's waarop het grafische menu niet werkt: die krijgen het tekstmenu.
    textonly: Mutex<std::collections::HashSet<String>>,
    /// Laatste stap die een pc haalde in het grafische menu (voor het logboek).
    gstage: Mutex<HashMap<String, &'static str>>,
    /// Aantal keer dat het grafische menu op een pc mislukte (1e keer: opnieuw met veilige schermstand).
    gfail: Mutex<HashMap<String, u8>>,
    /// Pc's die één keer herstartten terwijl het menu op het scherm leek te staan; een tweede keer telt als mislukt.
    gshown: Mutex<std::collections::HashSet<String>>,
    /// Pc's (UEFI) die al eens iets kozen in het grafische menu: daar werkt het, dus een herstart telt nooit als mislukt.
    gok: Mutex<std::collections::HashSet<String>>,
    /// Pc's waarop GRUB na een minuut nog geen menu ophaalde (zie diag_watch).
    gslow: Mutex<std::collections::HashSet<String>>,
    /// Diagnose: aanbod per MAC (tijd), opstartbestand per IP (tijd, UEFI) en laatste TFTP-verzoek.
    offered: Mutex<HashMap<String, Instant>>,
    bootfile: Mutex<HashMap<String, (Instant, bool)>>,
    /// Per MAC: welk UEFI-bootbestand we het laatst aanboden, wanneer, en of iPXE daarna echt startte.
    efi_try: Mutex<HashMap<String, EfiTry>>,
    /// Wanneer een pc (MAC-adres, leeg als dat onbekend is) voor het laatst een UEFI-bestand ophaalde.
    last_efi: Mutex<HashMap<String, Instant>>,
    /// Pc's (IP) die met de ondertekende iPXE draaien (Secure Boot aan).
    sb: Mutex<std::collections::HashSet<String>>,
    last_tftp: Mutex<Option<Instant>>,
    /// Zonder router: stand van het adressen uitdelen (LINK..FOREIGN), uitgedeelde adressen (MAC, laatste deel) en het MAC-adres van deze pc.
    dhcp: std::sync::atomic::AtomicU8,
    leases: Mutex<Vec<(String, u8)>>,
    own_mac: String,
    /// Gaat omhoog als de kabel er (weer) in zit: dan opnieuw luisteren.
    link_no: std::sync::atomic::AtomicU32,
}
const LINK: u8 = 0;
const WAIT: u8 = 1;
const ON: u8 = 2;
const FOREIGN: u8 = 3;

impl Srv {
    fn ev(&self, v: serde_json::Value) {
        let mut o = self.out.lock().unwrap();
        let _ = writeln!(o, "{v}");
        let _ = o.flush();
    }
    /// Hetzelfde maar één keer melden, `key` = wat hetzelfde is.
    fn log_once(&self, key: String, m: impl FnOnce() -> String) { if self.online.lock().unwrap().insert(key) { self.log(m()); } }
    fn log(&self, m: impl Into<String>) { self.ev(serde_json::json!({"ev": "log", "msg": m.into()})); }
    fn srv(&self) -> String { format!("{}:{}", self.cfg.ip, self.cfg.port) }
    fn stopped(&self) -> bool { self.stop.load(std::sync::atomic::Ordering::Relaxed) }
}

pub fn main() -> i32 {
    let stdin = std::io::stdin();
    let mut lines = stdin.lock().lines();
    let Some(Ok(first)) = lines.next() else { return 2 };
    let mut cfg: Cfg = match serde_json::from_str(&first) { Ok(c) => c, Err(e) => { println!("{}", serde_json::json!({"ev":"error","msg":format!("bad config: {e}")})); return 2 } };
    let fail = |e: String| { println!("{}", serde_json::json!({"ev":"error","msg":e})); 1 };
    let mut own = None;
    let mut own_mac = String::new();
    if cfg.direct {
        netcard::clean_up();
        let all = netcard::cards();
        let Some(c) = all.iter().find(|c| Some(&c.name) == cfg.iface.as_ref()) else { return fail("This network card is not there any more.".into()) };
        own_mac = mac_text(&c.mac);
        let ip = netcard::free_net(&all);
        cfg.ip = ip.to_string();
        own = match netcard::OwnAddress::set(c, ip) { Ok(o) => Some(o), Err(e) => return fail(e) };
    }
    let items = cfg.items.iter().cloned().map(|c| Item { c, st: St::Missing, last: Instant::now(), active: 0, told_idle: false }).collect();
    let srv = Arc::new(Srv {
        cfg: cfg.clone(), seats: crate::client::Seats::new(cfg.clients.clone(), hostname(), cfg.client_key.as_deref().and_then(crate::client::Me::from)), client_exe: Mutex::new(cfg.client_exe.clone()), again: Mutex::new(vec![]), serials: Mutex::new(HashMap::new()), items: Mutex::new(items), clients: Mutex::new(HashMap::new()), out: Mutex::new(std::io::stdout()),
        stop: false.into(), silent: Mutex::new(HashMap::new()), smb_pass: password(), host: hostname(), mounted: Mutex::new(vec![]), smb: false.into(), discs: Mutex::new(HashMap::new()), macs: Mutex::new(HashMap::new()), waiting: Mutex::new(HashMap::new()), used: Mutex::new(HashMap::new()), pace: Mutex::new(Instant::now()), slow: Mutex::new(Default::default()), picks: Mutex::new(HashMap::new()), opts: Mutex::new(cfg.opts.clone()), gtry: Mutex::new(HashMap::new()), textonly: Mutex::new(Default::default()), gstage: Mutex::new(HashMap::new()), gfail: Mutex::new(HashMap::new()), gshown: Mutex::new(Default::default()), gslow: Mutex::new(Default::default()), gok: Mutex::new(Default::default()), offered: Mutex::new(HashMap::new()), bootfile: Mutex::new(HashMap::new()), last_tftp: Mutex::new(None), efi_try: Mutex::new(HashMap::new()), online: Mutex::new(Default::default()), hw: Mutex::new(Default::default()), last_efi: Mutex::new(HashMap::new()), sb: Mutex::new(Default::default()),
        dhcp: LINK.into(), leases: Mutex::new(vec![]), own_mac, link_no: 0.into(),
    });
    srv.seats.offer(cfg.offer.clone());
    if let Err(e) = start(&srv) {
        srv.ev(serde_json::json!({"ev":"error","msg":e}));
        cleanup(&srv);
        return 1;
    }
    // Aanwezige ISO's nakijken (op de achtergrond, het menu werkt al)
    { let s = srv.clone(); std::thread::spawn(move || {
        let n = s.items.lock().unwrap().len();
        for i in 0..n {
            let p = s.items.lock().unwrap()[i].c.path.clone();
            if let Some(p) = p { if std::path::Path::new(&p).is_file() { prepare(&s, i, p); } }
        }
        s.ev(serde_json::json!({"ev":"scanned"}));
    }); }
    { let s = srv.clone(); std::thread::spawn(move || idle_watch(s)); }
    { let s = srv.clone(); std::thread::spawn(move || diag_watch(s)); }
    { let s = srv.clone(); std::thread::spawn(move || client_find(s)); }
    if srv.opts.lock().unwrap().client { need_client(&srv); }
    #[cfg(windows)]
    { let s = srv.clone(); std::thread::spawn(move || firewall_watch(s)); }
    let guard = own.map(|o| { let s = srv.clone(); std::thread::spawn(move || direct_guard(s, o)) });
    srv.ev(serde_json::json!({"ev":"ready","ip":srv.cfg.ip,"port":srv.cfg.port}));
    let _awake = stay_awake();
    // Commando's van de app
    for l in lines {
        let Ok(l) = l else { break };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&l) else { continue };
        let n = v["n"].as_u64().unwrap_or(0) as usize;
        match v["cmd"].as_str().unwrap_or("") {
            "stop" => break,
            "progress" => if let Some(it) = srv.items.lock().unwrap().get_mut(n) { if matches!(it.st, St::Down(_) | St::Missing) { it.st = St::Down(v["pct"].as_f64().unwrap_or(0.0)); it.last = Instant::now(); } },
            "failed" => if let Some(it) = srv.items.lock().unwrap().get_mut(n) { it.st = St::Failed(v["msg"].as_str().unwrap_or("").to_string()); },
            "ready" => { let p = v["path"].as_str().unwrap_or("").to_string(); let s = srv.clone(); std::thread::spawn(move || prepare(&s, n, p)); }
            "opts" => if let Ok(o) = serde_json::from_value::<Opts>(v["opts"].clone()) {
                if o.paused != srv.opts.lock().unwrap().paused { srv.log(if o.paused { "Paused: PCs start from their own disk" } else { "Running again" }); }
                set_opts(&srv, o);
            },
            // Laptops met de Flashr-Client
            "client-ok" => if let Some(p) = srv.seats.accept(v["id"].as_str().unwrap_or("")) { srv.log(format!("{} is connected with the Flashr Client", p.name)); srv.ev(serde_json::json!({"ev":"paired","client":p})); },
            "client-job" => if let Ok(j) = serde_json::from_value::<crate::client::Job>(v["job"].clone()) { let id = v["id"].as_str().unwrap_or(""); again_ask(&srv, id, &j, v["item"].as_u64().map(|n| n as usize)); srv.seats.give(id, j); },
            "client-help" => srv.seats.help(v["id"].as_str().unwrap_or(""), v["code"].as_str().unwrap_or("")),
            "client-offer" => if let Ok(a) = serde_json::from_value(v["apps"].clone()) { srv.seats.offer(a); },
            "client-look" => if let Ok(a) = serde_json::from_value(v["apps"].clone()) { srv.seats.look(a); },
            "client-gone" => srv.seats.forget(v["id"].as_str().unwrap_or("")),
            "client-exe" => *srv.client_exe.lock().unwrap() = v["path"].as_str().map(String::from),
            // Tijdelijke downloads die nu niemand gebruikt
            "clean" => for i in unused(&srv, Duration::from_secs(30)) { srv.ev(serde_json::json!({"ev":"idle","n":i})); },
            "gone" => if let Some(it) = srv.items.lock().unwrap().get_mut(n) { it.st = St::Missing; it.c.path = None; },
            _ => {}
        }
    }
    srv.stop.store(true, std::sync::atomic::Ordering::Relaxed);
    if let Some(g) = guard { let _ = g.join(); } // zet de netwerkkaart terug zoals hij was
    cleanup(&srv);
    srv.ev(serde_json::json!({"ev":"stopped"}));
    0
}

/// Nieuwe beheeropties overnemen. Een eenmalige keuze die al gestart is, komt niet terug.
fn set_opts(s: &Srv, mut o: Opts) {
    {
        let mut used = s.used.lock().unwrap();
        used.retain(|id, n| o.once.get(id) == Some(n));
        o.once.retain(|id, _| !used.contains_key(id));
    }
    if o.internet != s.opts.lock().unwrap().internet { s.log(if o.internet { "Internet for other PCs is now on (a PC that is already running has to start again)" } else { "Internet for other PCs is now off" }); }
    let old = std::mem::replace(&mut *s.opts.lock().unwrap(), o.clone());
    for id in o.blocked.difference(&old.blocked) { s.log(format!("{id} blocked")); }
    for id in old.blocked.difference(&o.blocked) { s.log(format!("{id} allowed again")); }
}

/// Klare items zonder lopende overdracht die al zo lang niet gebruikt zijn.
fn unused(s: &Srv, quiet: Duration) -> Vec<usize> {
    s.items.lock().unwrap().iter().enumerate().filter(|(_, x)| matches!(x.st, St::Ready(_)) && x.active == 0 && x.last.elapsed() > quiet).map(|(i, _)| i).collect()
}

/// Vaste naam voor een pc: zijn MAC-adres. Het IP-adres verandert, en een pc krijgt er tijdens het opstarten soms meer dan één.
fn who(s: &Srv, ip: &str) -> String { mac_of(s, ip).unwrap_or_else(|| ip.to_string()) }
fn mac_of(s: &Srv, ip: &str) -> Option<String> {
    let mut m = s.macs.lock().unwrap();
    if let Some((mac, t)) = m.get(ip) { if t.elapsed() < Duration::from_secs(if mac.is_some() { 60 } else { 3 }) { return mac.clone(); } }
    let mac = ip.parse().ok().and_then(netcard::neighbour).map(|m| mac_text(&m));
    m.insert(ip.to_string(), (mac.clone(), Instant::now()));
    mac
}

/// Instelling van een pc: op MAC-adres, of op IP (zo stond het in oudere versies).
fn of_pc<'a, T>(m: &'a HashMap<String, T>, id: &str, ip: &str) -> Option<&'a T> { m.get(id).or_else(|| m.get(ip)) }

fn is_blocked(s: &Srv, ip: &str) -> bool { let id = who(s, ip); let o = s.opts.lock().unwrap(); o.blocked.contains(&id) || o.blocked.contains(ip) }
/// Moet deze pc nog op toestemming wachten?
fn must_wait(s: &Srv, ip: &str) -> bool { let id = who(s, ip); let o = s.opts.lock().unwrap(); o.approve && !o.known.contains(&id) && !o.known.contains(ip) }

fn set_waiting(s: &Srv, ip: &str, on: bool) {
    let id = who(s, ip);
    let new = { let mut w = s.waiting.lock().unwrap(); if on { w.insert(id.clone(), Instant::now()).is_none() } else { w.remove(&id).is_some() } };
    if !new { return; }
    if on { s.log(format!("{ip} is new here and waits until you allow it")); }
    s.ev(serde_json::json!({"ev":"pending","id":id,"ip":ip,"on":on}));
}

const BLOCKED: &str = "#!ipxe\necho This PC is blocked on the Flashr server.\nsleep 10\nexit 1\n";

/// Wachtscherm voor een pc die nog niet is toegelaten. `first`: het scherm opbouwen; daarna wacht de server met antwoorden,
/// zodat er niets knippert en de pc meteen verder gaat na toestemming.
fn hold_script(s: &Srv, ip: &str, first: bool) -> String {
    let srv = s.srv();
    if !first {
        let t = Instant::now();
        while t.elapsed() < Duration::from_secs(8) && must_wait(s, ip) && !is_blocked(s, ip) && !s.stopped() { std::thread::sleep(Duration::from_millis(250)); }
    }
    if is_blocked(s, ip) { set_waiting(s, ip, false); return BLOCKED.into(); }
    if !must_wait(s, ip) { set_waiting(s, ip, false); return format!("#!ipxe\nchain --replace http://{srv}/first.ipxe\n"); }
    set_waiting(s, ip, true);
    let text = if first { format!("{}echo This PC is new here.\necho\necho Ask the person who runs FlashrNet to allow it. It then continues by itself.\necho Address of this PC: {}\necho\necho Ctrl+C = start from its own disk\n", screen(s), who(s, ip)) } else { String::new() };
    format!("#!ipxe\n{text}chain --replace http://{srv}/hold/1 || exit 1\n")
}

/// Wacht zo lang als nodig om onder de ingestelde snelheid te blijven (alle pc's samen).
fn slow_down(s: &Srv, bytes: u64) {
    let limit = s.opts.lock().unwrap().limit;
    if limit == 0 { return; }
    let wait = {
        let mut p = s.pace.lock().unwrap();
        let now = Instant::now();
        *p = (*p).max(now) + Duration::from_secs_f64(bytes as f64 / (limit as f64 * 1e6));
        p.saturating_duration_since(now)
    };
    std::thread::sleep(wait);
}

/// Deze pc niet laten slapen zolang de server draait: een slapende laptop laat een installatie op een andere pc halverwege hangen.
#[cfg(windows)]
fn stay_awake() {
    use windows_sys::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED};
    // Geldt zolang deze thread bestaat
    unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED); }
}
#[cfg(not(windows))]
fn stay_awake() -> Option<std::process::Child> {
    // Stopt vanzelf als dit proces stopt: dan sluit de invoer van cat
    std::process::Command::new("systemd-inhibit").args(["--what=sleep:idle", "--who=Flashr", "--why=FlashrNet is running", "cat"])
        .stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().ok()
}

fn start(s: &Arc<Srv>) -> Result<(), String> {
    let ip: Ipv4Addr = s.cfg.ip.parse().map_err(|_| "Invalid network address".to_string())?;
    // HTTP eerst: als de poort bezet is, is dat de meest voorkomende fout
    let http = TcpListener::bind(("0.0.0.0", s.cfg.port)).map_err(|e| format!("Port {} is already in use ({e}). Pick another port.", s.cfg.port))?;
    if s.cfg.direct { share_internet(s, ip); }
    if s.cfg.direct && cfg!(windows) {
        // Windows geeft een kaart pas een adres als de kabel erin zit: elke lus luistert zodra het kan
        #[cfg(windows)]
        if s.cfg.firewall { firewall(s, true); }
        for port in [67, 4011, 69] {
            let s = s.clone();
            std::thread::spawn(move || if let Some(k) = udp_wait(&s, ip, port) { if port == 69 { tftp_loop(s, k, ip) } else { dhcp_loop(s, k, ip, port == 4011) } });
        }
        serve_http(s, http);
        s.log(format!("Server started on {}:{}, without a router", s.cfg.ip, s.cfg.port));
        return Ok(());
    }
    let d67 = udp(ip, 67, s.cfg.iface.as_deref()).map_err(|e| format!("Port 67 (DHCP) is in use by another program ({e}). Is another DHCP or PXE server running on this PC?"))?;
    let d4011 = udp(ip, 4011, s.cfg.iface.as_deref()).map_err(|e| format!("Port 4011 is in use ({e})"))?;
    let tftp = udp(ip, 69, s.cfg.iface.as_deref()).map_err(|e| format!("Port 69 (TFTP) is in use by another program ({e})"))?;
    #[cfg(target_os = "linux")]
    lx::stale();
    if s.cfg.firewall { firewall(s, true); }
    { let s = s.clone(); std::thread::spawn(move || dhcp_loop(s, d67, ip, false)); }
    { let s = s.clone(); std::thread::spawn(move || dhcp_loop(s, d4011, ip, true)); }
    { let s = s.clone(); std::thread::spawn(move || tftp_loop(s, tftp, ip)); }
    serve_http(s, http);
    s.log(format!("Server started on {}:{}{}", s.cfg.ip, s.cfg.port, if s.cfg.direct { ", without a router" } else { "" }));
    Ok(())
}

fn serve_http(s: &Arc<Srv>, http: TcpListener) {
    let s = s.clone();
    std::thread::spawn(move || {
        for c in http.incoming().flatten() { let s = s.clone(); std::thread::spawn(move || { let _ = http_conn(&s, c); }); }
    });
}

/// Internet doorgeven (zie relay.rs): naamvragen beantwoorden en webverkeer doorsturen, zolang de schakelaar aan staat.
fn share_internet(s: &Arc<Srv>, ip: Ipv4Addr) {
    let on = |s: &Srv| s.opts.lock().unwrap().internet;
    // Wachten tot het aan staat en de kaart een adres heeft; daarna blijft het luisteren
    fn open<T>(s: &Srv, port: u16, on: impl Fn(&Srv) -> bool, f: impl Fn() -> std::io::Result<T>) -> Option<T> {
        let mut told = false;
        while !s.stopped() {
            if on(s) { match f() {
                Ok(k) => return Some(k),
                Err(e) if e.kind() != std::io::ErrorKind::AddrNotAvailable && !told => { told = true; s.log(if port == 123 { "The clock of this PC itself uses port 123: only PCs installed with OSDCloud get the time from here".to_string() } else { format!("Port {port} is in use by another program ({e}), so {} cannot be passed on.", match port { 80 => "http sites", 443 => "https sites", _ => "the internet of this PC" }) }); }
                Err(_) => {}
            } }
            std::thread::sleep(Duration::from_millis(500));
        }
        None
    }
    let s2 = s.clone();
    std::thread::spawn(move || {
        let mut link = 0;
        let mut k: Option<UdpSocket> = None;
        let mut b = [0u8; 1500];
        let places: Arc<Mutex<(crate::relay::Places, std::collections::HashSet<(u8, u16)>)>> = Default::default();
        while !s2.stopped() {
            // Op Windows is het adres even weg als de kabel eruit gaat
            let now = s2.link_no.load(std::sync::atomic::Ordering::Relaxed);
            if k.is_none() || now != link { link = now; drop(k.take()); k = open(&s2, 53, on, || UdpSocket::bind((ip, 53))); if let Some(k) = &k { let _ = k.set_read_timeout(Some(Duration::from_secs(1))); } }
            let Some(sock) = &k else { return };
            let Ok((n, from)) = sock.recv_from(&mut b) else { continue };
            if !on(&s2) || is_blocked(&s2, &from.ip().to_string()) { continue; }
            // Een naam opzoeken kan even duren: niet op elkaar laten wachten
            let (q, Ok(sock)) = (b[..n].to_vec(), sock.try_clone()) else { continue };
            let (s, places) = (s2.clone(), places.clone());
            std::thread::spawn(move || {
                let find = |name: &str| {
                    let l = crate::relay::lookup(name);
                    // Namen van het eigen netwerk (.local en dergelijke) bestaan hier nooit: geen fout
                    let own = !name.contains('.') || name.starts_with("wpad.") || [".local", ".lan", ".arpa", ".home", ".internal"].iter().any(|e| name.ends_with(e));
                    if l.is_empty() && !own { s.log_once(format!("{} no name {name}", from.ip()), || format!("{} asks for {name}, but this PC cannot find that site", from.ip())); }
                    l
                };
                // Elke site op een eigen adres (zie relay.rs). Luisteren begint bij de eerste vraag, vóór het antwoord weggaat
                let place = |name: &str| {
                    let mut p = places.lock().unwrap();
                    let n = p.0.of(name);
                    let a = netcard::extra_address(ip, n);
                    // Elke poort apart: 80 is op sommige pc's bezet, en https moet dan toch goed gaan
                    for port in [80, 443] {
                        if p.1.contains(&(n, port)) { continue; }
                        let Ok(l) = TcpListener::bind((a, port)) else { continue };
                        p.1.insert((n, port));
                        let s = s.clone();
                        std::thread::spawn(move || pass_on(s, l, port, ip));
                    }
                    // Staat het adres er (nog) niet, dan gaat het via het gewone adres
                    if p.1.contains(&(n, 443)) { a } else { ip }
                };
                if let Some(r) = crate::relay::dns(&q, ip, place, find) { let _ = sock.send_to(&r, from); }
            });
        }
    });
    // Hoe laat het is: een pc zonder juiste klok kan zich niet aanmelden, ook niet voor Autopilot. Op Windows houdt de eigen
    // tijdservice deze poort vaak bezet; na OSDCloud zet autopilot.ps1 de klok daarom zelf goed
    let s2 = s.clone();
    std::thread::spawn(move || {
        let mut link = 0;
        let mut k: Option<UdpSocket> = None;
        let mut b = [0u8; 256];
        while !s2.stopped() {
            let now = s2.link_no.load(std::sync::atomic::Ordering::Relaxed);
            if k.is_none() || now != link { link = now; drop(k.take()); k = open(&s2, 123, on, || UdpSocket::bind((ip, 123))); if let Some(k) = &k { let _ = k.set_read_timeout(Some(Duration::from_secs(1))); } }
            let Some(sock) = &k else { return };
            let Ok((n, from)) = sock.recv_from(&mut b) else { continue };
            let peer = from.ip().to_string();
            if !on(&s2) || is_blocked(&s2, &peer) || must_wait(&s2, &peer) { continue; }
            if let Some(r) = crate::relay::clock(&b[..n], unix_time()) {
                if sock.send_to(&r, from).is_ok() { s2.log_once(format!("{peer} clock"), || format!("{peer} gets the time from this PC")); }
            }
        }
    });
    for port in [80, 443] {
        if port == s.cfg.port { continue; }
        let s = s.clone();
        std::thread::spawn(move || {
            let Some(l) = open(&s, port, on, || TcpListener::bind((ip, port))) else { return };
            pass_on(s, l, port, ip);
        });
    }
}

/// Verbindingen op één adres en poort doorgeven aan de site die ze bedoelen.
fn pass_on(s: Arc<Srv>, l: TcpListener, port: u16, ip: Ipv4Addr) {
    let on = |s: &Srv| s.opts.lock().unwrap().internet;
    for c in l.incoming() {
        if s.stopped() { return; }
        let Ok(c) = c else { std::thread::sleep(Duration::from_millis(200)); continue };
        let peer = c.peer_addr().map(|a| a.ip().to_string()).unwrap_or_default();
        if !on(&s) || is_blocked(&s, &peer) || must_wait(&s, &peer) { continue; }
        let s = s.clone();
        std::thread::spawn(move || {
            let say = |x: Step| match x {
                Step::Open(h) => s.log_once(format!("{peer} {h}"), || format!("{peer} uses the internet of this PC: {h}")),
                Step::NoAnswer(h, e) => s.log_once(format!("{peer} no answer {h}"), || format!("{peer} could not reach {h}:{port} through this PC: {e}")),
                Step::Unknown => s.log_once(format!("{peer} unknown {port}"), || format!("{peer} opened port {port} without naming a site, that cannot be passed on")),
                Step::Done(d) => {
                    let what = if d.file.is_empty() { d.host.clone() } else { format!("{} from {}", d.file, d.host) };
                    if d.status >= 400 { s.log_once(format!("{peer} {} {what}", d.status), || format!("{peer}: {} answered error {} for {}", d.host, d.status, if d.file.is_empty() { "the page" } else { &d.file })); }
                    else if d.bytes >= 5 << 20 { s.log(format!("{peer}: {what} {} ({} in {})", if d.whole { "downloaded" } else { "broke off" }, gb(d.bytes), took(d.secs))); }
                }
            };
            crate::relay::pass(c, port, ip, say, |n| { slow_down(&s, n); on(&s) && !s.stopped() && !is_blocked(&s, &peer) });
        });
    }
}

fn unix_time() -> Duration { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default() }

/// Luisteren zodra de kaart een adres heeft (Windows, kabel er misschien nog niet in).
fn udp_wait(s: &Srv, ip: Ipv4Addr, port: u16) -> Option<netcard::Port> {
    let mut told = false;
    while !s.stopped() {
        match udp(ip, port, s.cfg.iface.as_deref()) {
            Ok(k) => return Some(k),
            Err(e) if e.kind() != std::io::ErrorKind::AddrNotAvailable && !told => { told = true; s.log(format!("Port {port} is in use by another program ({e}). Is another DHCP or PXE server running on this PC?")); }
            Err(_) => {}
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    None
}

/// Kabel er opnieuw in: op Windows is het adres dan even weg geweest, dus opnieuw beginnen met luisteren.
fn relink(s: &Srv, sock: &mut netcard::Port, ip: Ipv4Addr, port: u16, no: &mut u32) {
    if !cfg!(windows) || !s.cfg.direct { return; }
    let now = s.link_no.load(std::sync::atomic::Ordering::Relaxed);
    if now == *no { return; }
    if let Some(k) = udp_wait(s, ip, port) { *sock = k; *no = now; }
}

// ---------- Zonder router: zelf adressen uitdelen ----------

fn mac_text(m: &[u8]) -> String { m.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(":") }

/// Houdt het eigen adres op de kaart en deelt alleen adressen uit zolang er geen andere DHCP-server op de kabel zit.
fn direct_guard(s: Arc<Srv>, own: netcard::OwnAddress) {
    use std::sync::atomic::Ordering::Relaxed;
    let ip: Ipv4Addr = s.cfg.ip.parse().unwrap_or(Ipv4Addr::UNSPECIFIED);
    let name = s.cfg.iface.clone().unwrap_or_default();
    let say = |v: u8| if s.dhcp.swap(v, Relaxed) != v { s.ev(serde_json::json!({"ev":"dhcp","state":(["link", "wait", "on", "foreign"][v as usize])})); };
    s.ev(serde_json::json!({"ev":"dhcp","state":"link"}));
    let mut up_at: Option<Instant> = None;
    let mut checked: Option<Instant> = None;
    let mut told = LINK;
    while !s.stopped() {
        std::thread::sleep(Duration::from_millis(500));
        own.keep(s.opts.lock().unwrap().internet);
        let Some(c) = netcard::card(&name).filter(|c| c.up) else { if up_at.take().is_some() { s.log("Cable: no connection (the other PC is off or restarting, or the cable is out)"); } checked = None; say(LINK); continue };
        let since = *up_at.get_or_insert_with(|| { s.link_no.fetch_add(1, Relaxed); s.log("Cable: connected"); Instant::now() });
        if checked.is_none() { say(WAIT); }
        // Windows vraagt zelf ook steeds om een adres: kreeg het er een, dan is er een router
        let leased = c.ips.iter().find(|x| x.1 && x.0 != ip && !x.0.is_link_local()).map(|x| x.0);
        if leased.is_none() && checked.is_some_and(|t| t.elapsed() < Duration::from_secs(20)) { continue; }
        let found = match leased {
            Some(a) => Some(a),
            // Windows vraagt zelf om een adres zodra de kabel erin zit; geef een echte router even de tijd om te antwoorden
            None if cfg!(windows) && since.elapsed() < Duration::from_secs(6) => continue,
            None => match netcard::find_dhcp(&c, ip) {
                Ok(f) => f,
                // Kan zelf niet vragen: wacht tot Windows ruim de tijd heeft gehad
                Err(_) if since.elapsed() < Duration::from_secs(8) => continue,
                Err(_) => None,
            },
        };
        if s.stopped() { break; }
        checked = Some(Instant::now());
        let now = if found.is_some() { FOREIGN } else { ON };
        if now != told {
            told = now;
            match found {
                Some(f) => s.log(format!("There is a router or other DHCP server on this cable ({f}). This PC does not hand out addresses. Stop the server and start it again to use that network.")),
                None => s.log(format!("No router on this cable: this PC hands out addresses itself ({}100 to 200)", &s.cfg.ip[..s.cfg.ip.len() - 1])),
            }
        }
        say(now);
    }
}

/// Vast adres per pc zolang de server draait. Alles op? Dan het oudste opnieuw.
fn lease(l: &mut Vec<(String, u8)>, mac: &str) -> u8 {
    if let Some(x) = l.iter().find(|x| x.0 == mac) { return x.1; }
    let n = (100..=200).find(|n| !l.iter().any(|x| x.1 == *n)).unwrap_or_else(|| l.remove(0).1);
    l.push((mac.to_string(), n));
    n
}

/// Antwoord als gewone DHCP-server: adres, en voor een pc die van het netwerk start ook het bootbestand. None = niet voor ons.
fn direct_reply(p: &[u8], opts: &HashMap<u8, Vec<u8>>, ip: Ipv4Addr, give: Ipv4Addr, file: Option<&str>, internet: bool) -> Option<Vec<u8>> {
    let mtype = opts.get(&53)?.first().copied()?;
    let kind = match mtype {
        1 => 2,
        3 => {
            if opts.get(&54).is_some_and(|v| v[..] != ip.octets()) { return None; }
            let want = opts.get(&50).map(|v| v.to_vec()).unwrap_or(p[12..16].to_vec());
            if want[..] == give.octets() { 5 } else { 6 }
        }
        _ => return None,
    };
    let mut r = vec![0u8; 240];
    r[0] = 2; r[1..3].copy_from_slice(&p[1..3]);
    r[4..8].copy_from_slice(&p[4..8]); r[10..12].copy_from_slice(&p[10..12]);
    r[28..44].copy_from_slice(&p[28..44]);
    r[236..240].copy_from_slice(&[99, 130, 83, 99]);
    r.extend_from_slice(&[53, 1, kind, 54, 4]); r.extend_from_slice(&ip.octets());
    if kind != 6 {
        if kind == 5 { r[12..16].copy_from_slice(&p[12..16]); }
        r[16..20].copy_from_slice(&give.octets());
        r.extend_from_slice(&[51, 4]); r.extend_from_slice(&7200u32.to_be_bytes());
        r.extend_from_slice(&[1, 4, 255, 255, 255, 0]);
        if internet { for o in [3, 6] { r.extend_from_slice(&[o, 4]); r.extend_from_slice(&ip.octets()); } }
        if let Some(f) = file {
            r[20..24].copy_from_slice(&ip.octets());
            r[108..108 + f.len()].copy_from_slice(f.as_bytes());
            let a = ip.to_string();
            r.extend_from_slice(&[66, a.len() as u8]); r.extend_from_slice(a.as_bytes());
            r.extend_from_slice(&[67, f.len() as u8]); r.extend_from_slice(f.as_bytes());
        }
    }
    r.push(255);
    r.resize(r.len().max(300), 0);
    Some(r)
}

fn udp(ip: Ipv4Addr, port: u16, iface: Option<&str>) -> std::io::Result<netcard::Port> { netcard::Port::open(ip, port, iface) }

// ---------- Proxy-DHCP ----------

fn dhcp_loop(s: Arc<Srv>, mut sock: netcard::Port, ip: Ipv4Addr, is4011: bool) {
    let mut buf = [0u8; 1500];
    let mut link = s.link_no.load(std::sync::atomic::Ordering::Relaxed);
    let mut seen: HashMap<String, Instant> = HashMap::new();
    while !s.stopped() {
        relink(&s, &mut sock, ip, if is4011 { 4011 } else { 67 }, &mut link);
        let Ok((n, from)) = sock.recv_from(&mut buf) else { continue };
        let p = &buf[..n];
        if n < 240 || p[0] != 1 || p[236..240] != [99, 130, 83, 99] { continue; }
        let opts = dhcp_opts(&p[240..]);
        let class = opts.get(&60).map(|v| String::from_utf8_lossy(v).to_string()).unwrap_or_default();
        let pxe = class.starts_with("PXEClient");
        if !pxe && (!s.cfg.direct || is4011) { continue; }
        let mtype = opts.get(&53).and_then(|v| v.first().copied()).unwrap_or(0);
        if !(mtype == 1 || mtype == 3) { continue; }
        let mac = mac_text(&p[28..34]);
        if s.cfg.direct {
            if mac == s.own_mac { continue; }
            // Pas adressen uitdelen als zeker is dat er geen router is; een pc die er al een heeft hoeft niet te wachten
            match s.dhcp.load(std::sync::atomic::Ordering::Relaxed) { ON => {}, FOREIGN => continue, _ => if !s.leases.lock().unwrap().iter().any(|l| l.0 == mac) { continue } }
        }
        if !s.cfg.macs.is_empty() && !s.cfg.macs.iter().any(|m| m.eq_ignore_ascii_case(&mac)) {
            if seen.get(&mac).map(|t| t.elapsed() > Duration::from_secs(30)).unwrap_or(true) {
                s.log(format!("Ignored {mac}: not on the allowed list")); seen.insert(mac.clone(), Instant::now());
            }
            continue;
        }
        if pxe && s.opts.lock().unwrap().blocked.contains(&mac) { continue; }
        let give = s.cfg.direct.then(|| { let mut o = ip.octets(); o[3] = lease(&mut s.leases.lock().unwrap(), &mac); Ipv4Addr::from(o) });
        let to: SocketAddr = if is4011 || !from.ip().is_unspecified() && from.port() != 68 { from }
            else if from.ip().is_unspecified() { SocketAddr::from(([255, 255, 255, 255], 68)) } else { from };
        if let (Some(g), 3) = (give, mtype) {
            let what = if pxe { "network start" } else if class.starts_with("MSFT") { "Windows" } else if class.is_empty() { "other system" } else { "Linux or other system" };
            if what == "Windows" { s.silent.lock().unwrap().remove(&mac); }
            let key = format!("{mac} {what}");
            if seen.get(&key).is_none_or(|t| t.elapsed() > Duration::from_secs(90)) { s.log(format!("PC {mac} gets address {g} ({what}{})", if s.opts.lock().unwrap().internet { ", with internet" } else { "" })); }
            seen.insert(key, Instant::now());
        }
        // Het systeem dat via het netwerk start (Linux, Windows Setup) vraagt zelf nog eens om een adres
        if let (Some(g), false) = (give, pxe) {
            if let Some(r) = direct_reply(p, &opts, ip, g, None, s.opts.lock().unwrap().internet) { let _ = sock.send_to(&r, to); }
            continue;
        }
        let arch = opts.get(&93).filter(|v| v.len() >= 2).map(|v| u16::from_be_bytes([v[0], v[1]])).unwrap_or(0);
        let ipxe = opts.get(&77).map(|v| v.starts_with(b"iPXE")).unwrap_or(false) || opts.contains_key(&175);
        let file = match arch { 0 => "undionly.kpxe", 7 | 9 => efi_file(&s, &mac, ipxe, mtype == 1 && !is4011), _ => {
            if seen.get(&mac).map(|t| t.elapsed() > Duration::from_secs(90)).unwrap_or(true) {
                seen.insert(mac.clone(), Instant::now());
                let what = match arch { 6 => "32-bit UEFI", 10 | 11 => "ARM", _ => "this type of PC" };
                s.log(format!("PC {mac} asks for FlashrNet, but {what} (architecture {arch}) is not supported. Switch that PC to 64-bit UEFI or Legacy/CSM if it can."));
            }
            continue } };
        if !is4011 && seen.get(&mac).map(|t| t.elapsed() > Duration::from_secs(90)).unwrap_or(true) {
            seen.insert(mac.clone(), Instant::now());
            let kind = if arch == 0 { "BIOS" } else { "UEFI" };
            s.log(format!("PC {mac} asks for FlashrNet ({kind})"));
            s.ev(serde_json::json!({"ev":"pxe","mac":mac,"arch":kind}));
        }
        if !is4011 { s.offered.lock().unwrap().entry(mac.clone()).or_insert_with(Instant::now); }
        if let (Some(g), false) = (give, is4011) {
            if let Some(r) = direct_reply(p, &opts, ip, g, Some(file), s.opts.lock().unwrap().internet) { let _ = sock.send_to(&r, to); }
            continue;
        }
        let mut r = vec![0u8; 240];
        r[0] = 2; r[1] = p[1]; r[2] = p[2]; r[4..8].copy_from_slice(&p[4..8]);
        r[10..12].copy_from_slice(&p[10..12]);
        r[20..24].copy_from_slice(&ip.octets());
        r[28..44].copy_from_slice(&p[28..44]);
        let fb = file.as_bytes(); r[108..108 + fb.len()].copy_from_slice(fb);
        r[236..240].copy_from_slice(&[99, 130, 83, 99]);
        let ack = is4011 || mtype == 3;
        r.extend_from_slice(&[53, 1, if ack { 5 } else { 2 }]);
        r.push(54); r.push(4); r.extend_from_slice(&ip.octets());
        r.push(60); r.push(9); r.extend_from_slice(b"PXEClient");
        if let Some(g) = opts.get(&97) { r.push(97); r.push(g.len() as u8); r.extend_from_slice(g); }
        r.extend_from_slice(&[43, 3, 6, 1, 8]);
        r.push(67); r.push(fb.len() as u8); r.extend_from_slice(fb);
        r.push(255);
        let _ = sock.send_to(&r, to);
    }
}

/// Bootbestand voor een UEFI-pc: eerst de ondertekende versie, die start met Secure Boot aan en uit (uit: dan gaat hij zelf
/// door naar onze eigen iPXE). Haalde een pc de vorige keer een bestand op zonder dat iPXE daarna startte, dan krijgt hij
/// het andere bestand.
fn efi_file(s: &Srv, mac: &str, ipxe: bool, discover: bool) -> &'static str {
    let mut m = s.efi_try.lock().unwrap();
    let t = m.entry(mac.to_string()).or_insert(EfiTry { signed: true, at: Instant::now(), ok: true });
    if ipxe { t.ok = true; }
    else if discover {
        let fetched = { let l = s.last_efi.lock().unwrap(); [mac, ""].iter().any(|k| l.get(*k).is_some_and(|l| *l > t.at)) };
        if !t.ok && fetched {
            t.signed = !t.signed;
            s.log(format!("PC {mac} did not start the boot file last time. It now gets the {} one.", if t.signed { "signed" } else { "unsigned" }));
        }
        if t.ok || fetched { t.at = Instant::now(); }
        t.ok = false;
    }
    if t.signed { "sb/snponly-shim.efi" } else { "snponly.efi" }
}

/// Bestaat de ISO uit niet meer dan één UEFI-programma?
fn one_efi(r: &Ready) -> bool { r.idx.as_ref().map(|i| i.files.len() < 8 && i.has("EFI/BOOT/BOOTX64.EFI")).unwrap_or(false) }

/// Eerste UEFI-lader in het startdeel van een ISO (El Torito): een klein FAT-schijfje, waarin bestanden op een sector beginnen.
fn start_part(iso: &str) -> Option<bool> {
    let mut f = std::fs::File::open(iso).ok()?;
    let mut read = |at: u64, n: usize| { let mut b = vec![]; f.seek(SeekFrom::Start(at)).ok()?; (&mut f).take(n as u64).read_to_end(&mut b).ok()?; Some(b) };
    let d = read(17 * 2048, 2048)?;
    if d.get(7..30) != Some(b"EL TORITO SPECIFICATION") { return None; }
    let list = read(u32::from_le_bytes(d[71..75].try_into().ok()?) as u64 * 2048, 2048)?;
    let mut efi = *list.get(1)? == 0xef;
    let mut found = None;
    for e in list.chunks_exact(32).skip(1) {
        if e[0] == 0x90 || e[0] == 0x91 { efi = e[1] == 0xef; continue; }
        if e[0] != 0x88 || !efi { continue; }
        let b = read(u32::from_le_bytes(e[8..12].try_into().ok()?) as u64 * 2048, 16 << 20)?;
        for i in (0..b.len()).step_by(512) { match crate::secure::by_microsoft(&b[i..]) { Some(true) => return Some(true), Some(false) => found = Some(false), None => {} } }
    }
    found
}

/// Start dit met Secure Boot aan? Windows gaat via het ondertekende wimboot, een Linux-kernel alleen via de shim uit de ISO zelf.
fn starts_secure(boot: &Boot, idx: Option<&IsoIdx>, iso: &str) -> bool {
    let own = || idx.and_then(|i| i.read_small(iso, "EFI/BOOT/BOOTX64.EFI")).and_then(|b| crate::secure::by_microsoft(&b));
    match boot { Boot::Windows { .. } | Boot::WinPe { .. } => true, Boot::Linux { kernel, .. } => idx.is_some_and(|i| crate::secure::kernel_starts(iso, i, kernel)), Boot::San => own().or_else(|| start_part(iso)) == Some(true) }
}

/// Kan dit op een pc met Secure Boot aan niet starten? Wat nog niet te zeggen is telt niet.
fn not_secure(x: &Item) -> bool {
    match &x.st { St::Ready(r) => !r.secure, _ => is_nbxyz(&x.c) || x.c.secure == Some(false) }
}

/// Startscript voor de ondertekende iPXE. Staat Secure Boot toch uit, dan verder met onze eigen iPXE.
fn sb_script(ip: &str) -> String {
    format!("#!ipxe\nset n:int32 0\n:retry\ndhcp && goto go ||\ninc n\niseq ${{n}} 6 && exit 1 ||\nsleep 3\ngoto retry\n:go\n\
iseq ${{efi/SecureBoot}} 01 || chain --autofree tftp://{ip}/snponly.efi ||\nchain --replace tftp://{ip}/flashr-sb.ipxe\n")
}

fn dhcp_opts(mut b: &[u8]) -> HashMap<u8, Vec<u8>> {
    let mut m = HashMap::new();
    while let Some(&t) = b.first() {
        if t == 255 { break; }
        if t == 0 { b = &b[1..]; continue; }
        if b.len() < 2 { break; }
        let l = b[1] as usize;
        if b.len() < 2 + l { break; }
        m.insert(t, b[2..2 + l].to_vec());
        b = &b[2 + l..];
    }
    m
}

// ---------- TFTP ----------

/// iPXE draait: deze pc hangt niet op het opstartbestand. De router kan iPXE een ander adres geven dan
/// de BIOS had; staat er precies één UEFI/BIOS-download open, dan is dat dezelfde pc.
fn menu_loaded(b: &mut HashMap<String, (Instant, bool)>, ip: &str) {
    if b.remove(ip).is_none() && b.len() == 1 { b.clear(); }
}

fn tftp_file(s: &Srv, name: &str, peer: &str) -> Option<Vec<u8>> {
    match name.trim_start_matches('/') {
        "grub/menu.cfg" => Some(grub_menu(s, peer, false).into_bytes()),
        "undionly.kpxe" => Some(UNDI.to_vec()),
        "ipxe.efi" => Some(IPXE_EFI.to_vec()),
        "snponly.efi" => Some(SNP_EFI.to_vec()),
        "sb/snponly-shim.efi" => Some(SB_SHIM.to_vec()),
        "sb/snponly.efi" => Some(SB_IPXE.to_vec()),
        // Alleen onder sb/: onze eigen iPXE zoekt "autoexec.ipxe" ook in de hoofdmap. Kreeg hij hem, dan bleef het
        // script geladen en kwam het vóór de initrd terecht (kernel panic: unable to mount root fs).
        "sb/autoexec.ipxe" => Some(sb_script(&s.cfg.ip).into_bytes()),
        "flashr-sb.ipxe" => {
            if s.sb.lock().unwrap().insert(peer.to_string()) { s.log(format!("{peer} runs with Secure Boot on: simple text menu, only signed systems start")); }
            Some(first_script(s, peer).into_bytes())
        }
        "flashr.ipxe" => { s.sb.lock().unwrap().remove(peer); Some(first_script(s, peer).into_bytes()) }
        _ => None,
    }
}

fn tftp_loop(s: Arc<Srv>, mut sock: netcard::Port, ip: Ipv4Addr) {
    let mut buf = [0u8; 1500];
    let mut link = s.link_no.load(std::sync::atomic::Ordering::Relaxed);
    while !s.stopped() {
        relink(&s, &mut sock, ip, 69, &mut link);
        let Ok((n, from)) = sock.recv_from(&mut buf) else { continue };
        if n < 4 || buf[1] != 1 { continue; }
        let parts: Vec<String> = buf[2..n].split(|b| *b == 0).map(|x| String::from_utf8_lossy(x).to_string()).collect();
        let name = parts.first().cloned().unwrap_or_default();
        let mut blk = 512usize; let mut want_tsize = false; let mut want_blk = false;
        let mut i = 2;
        while i + 1 < parts.len() {
            match parts[i].to_ascii_lowercase().as_str() {
                "blksize" => if let Ok(b) = parts[i + 1].parse::<usize>() { blk = b.clamp(512, 1428); want_blk = true; },
                "tsize" => want_tsize = true,
                _ => {}
            }
            i += 2;
        }
        let data = tftp_file(&s, &name, &from.ip().to_string());
        let s2 = s.clone();
        std::thread::spawn(move || {
            let Ok(t) = UdpSocket::bind((if cfg!(target_os = "linux") { Ipv4Addr::UNSPECIFIED } else { ip }, 0)) else { return };
            let _ = t.set_read_timeout(Some(Duration::from_millis(1000)));
            let Some(data) = data else {
                // Hier zoekt iPXE of de shim altijd naar; dat het er niet is, is geen fout
                if !["autoexec", "revocation", "certificate"].iter().any(|n| name.contains(n)) { s2.log_once(format!("{} no file {name}", from.ip()), || format!("{} asks for {name}, a file this server does not have", from.ip())); }
                let mut e = vec![0, 5, 0, 1]; e.extend_from_slice(b"File not found\0"); let _ = t.send_to(&e, from); return;
            };
            let fip = from.ip().to_string();
            *s2.last_tftp.lock().unwrap() = Some(Instant::now());
            if name.contains("flashr.ipxe") || name.contains("flashr-sb.ipxe") { s2.log(format!("{fip} loaded the Flashr menu")); menu_loaded(&mut s2.bootfile.lock().unwrap(), &fip); }
            // Dit script vraagt alleen iPXE zelf: het bootbestand draait dus
            else if name.ends_with("sb/autoexec.ipxe") { menu_loaded(&mut s2.bootfile.lock().unwrap(), &fip); }
            else if name.ends_with(".efi") || name.ends_with(".kpxe") { if name.ends_with(".efi") { let id = mac_of(&s2, &fip).unwrap_or_default(); s2.last_efi.lock().unwrap().insert(id, Instant::now()); } s2.bootfile.lock().unwrap().insert(fip, (Instant::now(), name.ends_with(".efi"))); }
            let mut ab = [0u8; 64];
            if want_blk || want_tsize {
                let mut o = vec![0, 6];
                if want_blk { o.extend_from_slice(format!("blksize\0{blk}\0").as_bytes()); }
                if want_tsize { o.extend_from_slice(format!("tsize\0{}\0", data.len()).as_bytes()); }
                let mut ok = false;
                for _ in 0..5 {
                    let _ = t.send_to(&o, from);
                    if let Ok((m, f)) = t.recv_from(&mut ab) { if f == from && m >= 4 && ab[1] == 4 { ok = true; break; } if f == from && ab[1] == 5 { return; } }
                }
                if !ok { return; }
            } else { blk = 512; }
            let mut block: u16 = 1;
            let mut off = 0usize;
            loop {
                let end = (off + blk).min(data.len());
                let mut pk = vec![0, 3]; pk.extend_from_slice(&block.to_be_bytes()); pk.extend_from_slice(&data[off..end]);
                let mut ok = false;
                for _ in 0..6 {
                    let _ = t.send_to(&pk, from);
                    let until = Instant::now() + Duration::from_millis(1000);
                    while Instant::now() < until {
                        if let Ok((m, f)) = t.recv_from(&mut ab) {
                            if f == from && m >= 4 && ab[1] == 4 && u16::from_be_bytes([ab[2], ab[3]]) == block { ok = true; break; }
                            if f == from && ab[1] == 5 { return; }
                        } else { break; }
                    }
                    if ok { break; }
                }
                if !ok { s2.log(format!("{}: sending {name} broke off after {} of {} KB", from.ip(), off / 1024, data.len() / 1024)); return; }
                if end - off < blk { if name.ends_with(".efi") || name.ends_with(".kpxe") { s2.log(format!("{} received boot file {name} ({} KB)", from.ip(), data.len() / 1024)); } return; }
                off = end; block = block.wrapping_add(1);
            }
        });
    }
}

// ---------- ISO's nakijken ----------

fn prepare(s: &Arc<Srv>, n: usize, path: String) {
    let (name, windows) = { let mut it = s.items.lock().unwrap(); let Some(x) = it.get_mut(n) else { return }; x.st = St::Checking; (x.c.name.clone(), x.c.windows) };
    let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    let idx = iso_index(&path);
    let srv = s.srv();
    let mut boot = Boot::San;
    if let Some(ix) = &idx {
        if let Some(b) = linux_boot(ix, &path, &srv, n) { boot = b; }
        else if !ix.has("setup.exe") {
            let f = |c: &[&str]| c.iter().find(|x| ix.has(x)).map(|x| x.to_string());
            if let (Some(wim), Some(bcd), Some(sdi)) = (f(&["sources/boot.wim"]), f(&["boot/bcd", "efi/microsoft/boot/bcd"]), f(&["boot/boot.sdi"])) { boot = Boot::WinPe { root: None, wim, bcd, sdi }; }
        }
    }
    let looks_win = windows || idx.as_ref().is_some_and(|ix| ix.has("sources/boot.wim") && ix.has("setup.exe")) || idx.as_ref().map(|ix| !ix.has("sources/boot.wim") && ix.files.len() < 5 && !ix.has("EFI/BOOT/BOOTX64.EFI")).unwrap_or(true);
    if matches!(boot, Boot::San) && looks_win {
        match win_prepare(s, n, &path) { Ok(b) => boot = b, Err(e) => if windows { s.log(format!("{name}: {e}")); } }
    }
    let kind = match &boot { Boot::Linux { sure: true, .. } => "linux", Boot::Linux { .. } => "try", Boot::Windows { .. } | Boot::WinPe { .. } => "windows", Boot::San => "sanboot" };
    s.log(format!("{name}: ready ({kind})"));
    let extra = osdcloud_zip(&boot, idx.as_ref(), &path).map(|(z, n, skipped)| {
        s.log(format!("{name}: {n} files from the OSDCloud folder go along to the other PC{}", if skipped > 0 { format!(", {skipped} left out (too big)") } else { String::new() }));
        Arc::new(z)
    });
    let shell = pe_shell(&boot, idx.as_ref(), &path).map(|(t, old)| { if old { s.slow.lock().unwrap().insert(n); } t });
    if matches!(boot, Boot::WinPe { .. }) && shell.is_none() { s.log(format!("{name}: its boot.wim could not be read, so it starts without the rest of the ISO")); }
    s.ev(serde_json::json!({"ev":"item","n":n,"kind":kind}));
    let secure = starts_secure(&boot, idx.as_ref(), &path);
    let mut it = s.items.lock().unwrap();
    if let Some(x) = it.get_mut(n) { x.c.path = Some(path.clone()); x.st = St::Ready(Box::new(Ready { path, idx, boot, size, extra, shell, secure })); x.last = Instant::now(); x.told_idle = false; }
}

/// OSDCloud leest zijn instellingen uit \\OSDCloud op een schijf. Die map gaat als zip mee en wordt op X: uitgepakt. (zip, aantal, te groot)
fn osdcloud_zip(boot: &Boot, idx: Option<&IsoIdx>, iso: &str) -> Option<(Vec<u8>, usize, usize)> {
    const ONE: u64 = 16 << 20; // alles staat straks in het geheugen van de andere pc
    const ALL: u64 = 48 << 20;
    let mut files: Vec<(String, u64, Option<std::path::PathBuf>)> = vec![];
    match boot {
        Boot::WinPe { root: Some(root), .. } => {
            let top = std::fs::read_dir(root).ok()?.flatten().find(|e| e.file_name().eq_ignore_ascii_case("OSDCloud"))?.path();
            let mut todo = vec![(top, "OSDCloud".to_string())];
            while let Some((d, rel)) = todo.pop() {
                for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
                    let n = format!("{rel}/{}", e.file_name().to_string_lossy());
                    let Ok(m) = std::fs::metadata(e.path()) else { continue };
                    if m.is_dir() { todo.push((e.path(), n)); } else { files.push((n, m.len(), Some(e.path()))); }
                }
            }
        }
        Boot::WinPe { root: None, .. } => for (k, parts) in &idx?.files { if k.starts_with("osdcloud/") { files.push((k.clone(), parts.iter().map(|p| p.1).sum(), None)); } },
        _ => return None,
    }
    // Instellingen eerst, dan van klein naar groot
    files.sort_by_key(|f| (!f.0.to_lowercase().contains("/automate/") && !f.0.to_lowercase().contains("/config/"), f.1));
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
    let (mut n, mut skipped, mut total) = (0, 0, 0);
    for (name, size, path) in files {
        if size > ONE || total + size > ALL { skipped += 1; continue; }
        let data = match path {
            Some(p) => std::fs::read(p).ok(),
            None => idx.and_then(|i| i.ext(&name)).and_then(|e| {
                let mut f = std::fs::File::open(iso).ok()?;
                let mut o = vec![];
                for (at, len) in e { f.seek(SeekFrom::Start(*at)).ok()?; (&mut f).take(*len).read_to_end(&mut o).ok()?; }
                Some(o)
            }),
        };
        let Some(data) = data else { skipped += 1; continue };
        z.start_file(name, zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated)).ok()?;
        z.write_all(&data).ok()?;
        n += 1; total += size;
    }
    if n == 0 { return None; }
    Some((z.finish().ok()?.into_inner(), n, skipped))
}

/// Wat deze WinPE zelf start (winpeshl.ini in boot.wim, anders startnet.cmd), met flashr.cmd ervoor. None = boot.wim niet te lezen, dan niets aanpassen.
fn pe_shell(boot: &Boot, idx: Option<&IsoIdx>, iso: &str) -> Option<(String, bool)> {
    let Boot::WinPe { root, wim, .. } = boot else { return None };
    let mut w = match root {
        Some(root) => {
            #[cfg(target_os = "linux")]
            let f = lx::find_ci(root, wim)?;
            #[cfg(not(target_os = "linux"))]
            let f = format!("{root}{wim}");
            let f = std::fs::File::open(f).ok()?;
            let n = f.metadata().ok()?.len();
            crate::wim::Wim::open(f, vec![(0, n)])?
        }
        None => crate::wim::Wim::open(std::fs::File::open(iso).ok()?, idx?.ext(wim)?.clone())?,
    };
    let own = w.file("Windows/System32/winpeshl.ini").ok()?;
    Some((crate::wim::shell_with(own.as_deref(), "flashr.cmd"), crate::wim::old32(&mut w)))
}

/// OSDCloud voert na het plaatsen van Windows alle scripts in Config\\Scripts\\Shutdown uit. Daar komt het script bij dat drivers ophaalt.
const OSD: &str = "set OSD=\nif defined ISO if exist %ISO%\\OSDCloud set OSD=1\nif exist \"%ProgramFiles%\\WindowsPowerShell\\Modules\\OSD*\" set OSD=1\nif defined OSD md %SystemDrive%\\OSDCloud\\Config\\Scripts\\Shutdown >nul 2>&1\nif defined OSD copy /y %SystemRoot%\\System32\\flashr.ps1 %SystemDrive%\\OSDCloud\\Config\\Scripts\\Shutdown\\flashr-drivers.ps1 >nul\n";
static DRIVERS: &str = include_str!("../netboot/drivers.ps1");
/// Zit in het script hierboven en stuurt bij de eerste start van Windows de hash voor Autopilot.
static AUTOPILOT: &str = include_str!("../netboot/autopilot.ps1");

/// Gaat in het antwoordbestand mee naar een gewone Windows 10 of 11.
static UPDATES: &str = include_str!("../netboot/updates.ps1");
/// Map Updates: voor een pc waar al Windows op staat. Die start dan even de Windows PE van een Windows-ISO uit dit menu, zie updates.cmd.
/// De nummers staan los van die van de systemen.
const UPD_PICK: usize = 9000;
const UPD_KINDS: [(&str, &str, &str); 3] = [("Drivers and BIOS", "both", "upd-both"), ("Drivers only", "drivers", "upd-drivers"), ("BIOS and firmware only", "bios", "upd-bios")];
fn upd_kind(n: usize) -> Option<&'static (&'static str, &'static str, &'static str)> { n.checked_sub(UPD_PICK).and_then(|k| UPD_KINDS.get(k)) }
/// De Windows-ISO die daarvoor start: liefst Windows 11, anders een andere die klaarstaat.
fn upd_host(it: &[Item]) -> Option<usize> {
    let ok = |x: &Item| matches!(&x.st, St::Ready(r) if matches!(r.boot, Boot::Windows { .. }));
    it.iter().position(|x| ok(x) && x.c.name.contains("11")).or_else(|| it.iter().position(ok))
}
const PESHL: &[u8] = b"[LaunchApps]\r\n\"%SYSTEMROOT%\\System32\\cmd.exe\", \"/c %SYSTEMROOT%\\System32\\flashr.cmd\"\r\n";
fn updates_ps1(s: &Srv, what: &str, client: &str) -> String { updates_script(what, client, &s.srv()) }
/// Niets te melden aan FlashrNet.
const NO_READY: &str = "function Ready { $true }";
pub fn updates_script(what: &str, client: &str, srv: &str) -> String { UPDATES.replace("@READY@", NO_READY).replace("@COMMON@", crate::pc::COMMON).replace("@CLIENT@", client).replace("@WHAT@", what).replace("@SRV@", srv) }
/// Voor een nieuwe Windows: haalt de Flashr-Client hier op en installeert hem. Leeg als dat niet aanstaat.
/// De controle van het bestand gaat mee: later zit die laptop misschien op een ander netwerk met hetzelfde adres.
fn client_ps1(s: &Srv) -> String {
    let none = "function Client { $true }".to_string();
    if !s.opts.lock().unwrap().client { return none; }
    let (Some(me), Some(exe)) = (&s.seats.me, s.client_exe.lock().unwrap().clone()) else { need_client(s); s.log("The Flashr Client is not ready yet, so this PC starts without it"); return none };
    let Some(sum) = sha_of(&exe) else { return none };
    include_str!("../netboot/client-get.ps1").trim_end().replace("@HOME@", &me.home()).replace("@SHA@", &sum)
}
fn sha_of(p: &str) -> Option<String> {
    use sha2::Digest;
    static DONE: Mutex<Option<(String, String)>> = Mutex::new(None);
    let mut d = DONE.lock().unwrap();
    if let Some((_, h)) = d.as_ref().filter(|x| x.0 == p) { return Some(h.clone()); }
    let (mut f, mut h) = (std::fs::File::open(p).ok()?, sha2::Sha256::new()); std::io::copy(&mut f, &mut h).ok()?;
    let h = hex::encode(h.finalize()); *d = Some((p.into(), h.clone())); Some(h)
}
fn need_client(s: &Srv) { if s.client_exe.lock().unwrap().is_none() { s.ev(serde_json::json!({"ev":"client-need"})); } }
/// Laptops met de Client vragen op het netwerk waar hun FlashrNet is; het adres van deze pc kan veranderen.
fn client_find(s: Arc<Srv>) {
    let Some(me) = &s.seats.me else { return };
    // Op Linux komt een bericht aan iedereen alleen binnen als er geen adres gekozen is
    let Ok(u) = UdpSocket::bind((if cfg!(windows) { s.cfg.ip.as_str() } else { "0.0.0.0" }, crate::client::FIND)) else { s.log("Laptops cannot look this PC up: the port for it is in use"); return };
    let _ = u.set_read_timeout(Some(Duration::from_secs(1))); let mut b = [0u8; 512];
    while !s.stop.load(std::sync::atomic::Ordering::Relaxed) { if let Ok((n, from)) = u.recv_from(&mut b) { if let Some(a) = me.here(&b[..n], s.cfg.port) { let _ = u.send_to(a.as_bytes(), from); } } }
}
/// Alleen als drivers en BIOS of de Flashr-Client aanstaat, en niet voor Windows Server. Of het Windows 10 of nieuwer is, ziet win_cmd op de pc zelf.
fn updates_on(s: &Srv, name: &str) -> bool { let on = { let o = s.opts.lock().unwrap(); o.updates || o.client }; on && !name.to_lowercase().contains("server") }

/// Drivers voor netwerkkaarten die Windows Setup zelf niet kent (nieuwe laptops): de namen in de map die de app vult.
fn lan_files(s: &Srv) -> Vec<String> {
    let mut v: Vec<String> = s.cfg.lan.iter().filter_map(|d| std::fs::read_dir(d).ok()).flatten().flatten().map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|f| f.starts_with("flashr-lan") && f.ends_with(".cab")).collect();
    v.sort();
    v
}

/// Opdrachten voor WinPE: geen adres in dit netwerk gekregen, dan de meegestuurde drivers laden en nog eens proberen.
/// Setup zet ze daarna ook in de nieuwe Windows: vanaf 24H2 met een optie (%DRV%), want via de map $WinPEDriver$ laadt die ze nog eens en valt het netwerk weg. Ouder kent de optie niet, wel de map.
fn lan_cmd(ip: &str) -> String {
    let net = ip.rsplit_once('.').map_or(ip, |x| x.0);
    format!("set DRV=\nset NONET=\nif not exist %SystemRoot%\\System32\\flashr-lan*.cab goto lanok\nwpeutil InitializeNetwork >nul 2>&1\nset n=0\n:lanwait\n\
ipconfig | find \" {net}.\" >nul && goto lanok\nset /a n+=1\nif %n% LSS 5 ping -n 3 127.0.0.1 >nul& goto lanwait\n\
if %n% GEQ 20 goto lanno\nif not %n%==5 ping -n 3 127.0.0.1 >nul& goto lanwait\n\
echo   No network yet: loading network drivers...\nset LAN=%SystemDrive%\\$WinPEDriver$\\Flashr\nset B=0\n\
for /f \"tokens=3 delims=.\" %%b in ('ver') do set B=%%b\n\
if %B% GEQ 26100 set LAN=%SystemDrive%\\flashr-lan\nif %B% GEQ 26100 set DRV=/InstallDrivers %SystemDrive%\\flashr-lan\n\
for %%f in (%SystemRoot%\\System32\\flashr-lan*.cab) do md %LAN%\\%%~nf >nul 2>&1& expand %%f -F:* %LAN%\\%%~nf >nul 2>&1\n\
for /r %LAN% %%i in (*.inf) do drvload \"%%i\" >nul 2>&1\nwpeutil InitializeNetwork >nul 2>&1\ngoto lanwait\n\
:lanno\nset NONET=1\necho   This PC has no network in Windows yet. Its network card may need a driver that Flashr does not have.\n:lanok\n")
}

/// In WinPE: de hele ISO als dvd-station aankoppelen, dat blijft zo tot de pc herstart. Lukt dat niet, dan tenminste de map OSDCloud op X: zetten.
fn pe_cmd(s: &Srv, n: usize, zip: bool) -> String {
    let mut o = format!("@echo off\ntitle Flashr\necho Flashr: connecting the ISO as a drive...\n{}{}if defined ISO echo Flashr: the ISO is drive %ISO%\n{OSD}", lan_cmd(&s.cfg.ip), crate::iscsi::find_cmd(&s.cfg.ip, s.cfg.port, &n.to_string()));
    if zip { o += "if defined ISO exit /b\necho Flashr: copying the OSDCloud folder...\npowershell -NoProfile -ExecutionPolicy Bypass -Command \"Add-Type -A System.IO.Compression.FileSystem; $z = [IO.Compression.ZipFile]::OpenRead($env:SystemRoot + '\\System32\\flashr.zip'); foreach ($e in $z.Entries) { $f = Join-Path ($env:SystemDrive + '\\') $e.FullName; if (-not (Test-Path -LiteralPath $f)) { [void](New-Item -Force -ItemType Directory (Split-Path $f)); [IO.Compression.ZipFileExtensions]::ExtractToFile($e, $f) } }\"\n"; }
    o.replace('\n', "\r\n")
}

fn first_entry(cfg: &str) -> Option<(String, Vec<String>, Vec<String>)> {
    let (mut k, mut ir, mut a): (Option<String>, Vec<String>, Vec<String>) = (None, vec![], vec![]);
    for l in cfg.lines() {
        let w: Vec<&str> = l.trim().split_whitespace().collect();
        let Some(c0) = w.first() else { continue };
        let c: String = c0.to_lowercase().chars().filter(|c| !"${}".contains(*c)).collect();
        match c.as_str() {
            "linux" | "linuxefi" | "linux16" | "linux_cmd" if k.is_none() && w.len() > 1 => { k = Some(w[1].into()); a = w[2..].iter().map(|x| x.to_string()).collect(); }
            "initrd" | "initrdefi" | "initrd16" | "initrd_cmd" if k.is_some() && ir.is_empty() => { ir = w[1..].iter().map(|x| x.to_string()).collect(); }
            "kernel" if k.is_none() && w.len() > 1 => { k = Some(w[1].into()); }
            "append" if k.is_some() && a.is_empty() => for x in &w[1..] {
                if let Some(r) = x.strip_prefix("initrd=") { ir.extend(r.split(',').map(|y| y.to_string())); } else { a.push(x.to_string()); }
            },
            "}" if k.is_some() => break,
            _ => {}
        }
    }
    k.map(|k| (k, ir, a))
}

fn isopath(p: &str, ix: &IsoIdx) -> String {
    let mut p = p.to_string();
    if p.starts_with('(') { if let Some(e) = p.find(')') { p = p[e + 1..].to_string(); } }
    if p.starts_with("${") { if let Some(e) = p.find('}') { p = p[e + 1..].to_string(); } }
    if p.starts_with('/') { return p; }
    let t = format!("/isolinux/{p}");
    if ix.has(&t) { t } else { format!("/{p}") }
}

fn drop_args(a: &[String]) -> String {
    const DROP: [&str; 16] = ["initrd=", "iso-scan/filename=", "findiso=", "root=", "archisolabel=", "archisodevice=", "archisosearchuuid=", "archisosearchfilename=",
        "img_dev=", "img_loop=", "inst.stage2=", "inst.repo=", "cdrom-detect/", "live-media=", "live-media-path=", "bootfrom="];
    a.iter().filter(|w| !(w.contains('$') || DROP.iter().any(|d| w.starts_with(d)) || w.starts_with("vga=") || w.starts_with("BOOT_IMAGE=")
        || *w == "rd.live.check" || *w == "---" || *w == "--")).map(|w| format!(" {w}")).collect()
}

/// Wat de ISO zelf als eerste start: kernel, initrds en instellingen (zonder wat bij het starten vanaf een dvd hoort).
pub(crate) fn own_start(ix: &IsoIdx, path: &str) -> Option<(String, Vec<String>, String)> {
    const CFGS: [&str; 11] = ["boot/grub/loopback.cfg", "boot/grub/grub.cfg", "EFI/BOOT/grub.cfg", "boot/grub2/grub.cfg", "isolinux/isolinux.cfg", "isolinux/txt.cfg",
        "isolinux/live.cfg", "syslinux/syslinux.cfg", "boot/syslinux/syslinux.cfg", "syslinux.cfg", "EFI/boot/grub.cfg"];
    let mut ent = None;
    for c in CFGS {
        let Some(t) = ix.read_small(path, c) else { continue };
        if let Some(e) = first_entry(&String::from_utf8_lossy(&t)) { ent = Some(e); break; }
    }
    let (k, ir, a) = ent?;
    let k = isopath(&k, ix);
    if !ix.has(&k) { return None; }
    let initrds: Vec<String> = ir.iter().map(|x| isopath(x, ix)).filter(|x| ix.has(x)).collect();
    Some((k, initrds, drop_args(&a)))
}

fn linux_boot(ix: &IsoIdx, path: &str, srv: &str, n: usize) -> Option<Boot> {
    let (k, initrds, args) = own_start(ix, path)?;
    let u = format!("http://{srv}/m/{n}"); let iso = format!("http://{srv}/f/{n}.iso");
    let strip = |s: &str, pre: &str| s.split(' ').filter(|w| !w.starts_with(pre)).collect::<Vec<_>>().join(" ");
    let (args, sure) = if ix.has("casper") { (format!("boot=casper ip=dhcp url={iso}{}", strip(&args, "boot=casper")), true) }
        else if ix.has("live/filesystem.squashfs") { 
            // Past de hele ISO ongeveer net zo goed in het geheugen, dan die: zo blijft alles wat erop staat beschikbaar, net als op een stick
            let size = |p: &str| ix.ext(p).map(|e| e.iter().map(|x| x.1).sum::<u64>()).unwrap_or(0);
            let rest = std::fs::metadata(path).map(|m| m.len()).unwrap_or(u64::MAX).saturating_sub(size("live/filesystem.squashfs"));
            let from = if rest < 512 << 20 { iso } else { format!("{u}/live/filesystem.squashfs") };
            (format!("boot=live fetch={from}{}", strip(&args, "boot=live")), true)
        }
        else if ix.has("arch") || ix.has("sysresccd") {
            let d = if ix.has("sysresccd") { "sysresccd" } else { "arch" };
            (format!("archisobasedir={d} archiso_http_srv={u}/ ip=dhcp{}", strip(&args, "archisobasedir=")), true)
        }
        else if ix.has("LiveOS/squashfs.img") { (format!("root=live:{iso} rd.live.image rd.neednet=1 ip=dhcp{args}"), true) }
        else if ix.has("images/install.img") { (format!("inst.repo={u}/ ip=dhcp{args}"), true) }
        else if initrds.is_empty() { (args, true) }
        else { (args, false) };
    Some(Boot::Linux { kernel: k, initrds, args, sure })
}

// ---------- ISO9660 (+ Rock Ridge / Joliet) ----------

#[derive(Default)]
pub(crate) struct IsoIdx { pub files: HashMap<String, Vec<(u64, u64)>>, pub dirs: std::collections::HashSet<String> }
impl IsoIdx {
    fn key(p: &str) -> String { p.trim_matches('/').to_lowercase() }
    pub fn has(&self, p: &str) -> bool { let k = Self::key(p); self.files.contains_key(&k) || self.dirs.contains(&k) }
    pub fn ext(&self, p: &str) -> Option<&Vec<(u64, u64)>> { self.files.get(&Self::key(p)) }
    pub fn read_small(&self, iso: &str, p: &str) -> Option<Vec<u8>> {
        let e = self.ext(p)?;
        let tot: u64 = e.iter().map(|x| x.1).sum();
        if tot > 4 << 20 { return None; }
        let mut f = std::fs::File::open(iso).ok()?;
        let mut out = vec![];
        for (o, l) in e { f.seek(SeekFrom::Start(*o)).ok()?; let mut b = vec![0; *l as usize]; f.read_exact(&mut b).ok()?; out.extend(b); }
        Some(out)
    }
}

pub(crate) fn iso_index(path: &str) -> Option<IsoIdx> {
    let mut f = std::fs::File::open(path).ok()?;
    let sec = |f: &mut std::fs::File, lba: u64, len: usize| -> Option<Vec<u8>> {
        f.seek(SeekFrom::Start(lba * 2048)).ok()?; let mut b = vec![0u8; len]; f.read_exact(&mut b).ok()?; Some(b)
    };
    let (mut prim, mut joliet) = (None, None);
    for i in 16..40u64 {
        let d = sec(&mut f, i, 2048)?;
        if &d[1..6] != b"CD001" { return None; }
        let root = (u32::from_le_bytes(d[158..162].try_into().ok()?) as u64, u32::from_le_bytes(d[166..170].try_into().ok()?) as u64);
        match d[0] { 1 if prim.is_none() => prim = Some(root), 2 if d[88] == 0x25 && d[89] == 0x2f && matches!(d[90], 0x40 | 0x43 | 0x45) => joliet = Some(root), 255 => break, _ => {} }
    }
    let prim = prim?;
    // Rock Ridge? Kijk in het eerste record ("." ) van de hoofdmap naar "SP"
    let r0 = sec(&mut f, prim.0, 2048)?;
    let l0 = r0[0] as usize; let nl = r0[32] as usize; let su0 = 33 + nl + (1 - nl % 2);
    let rr = l0 > su0 + 2 && r0[su0..l0].windows(2).any(|w| w == b"SP");
    let (root, mode) = if rr { (prim, 1) } else if let Some(j) = joliet { (j, 2) } else { (prim, 0) };
    let mut idx = IsoIdx { files: HashMap::new(), dirs: Default::default() };
    let mut queue = vec![(String::new(), root.0, root.1, 0u32)];
    let mut count = 0usize;
    while let Some((dir, lba, size, depth)) = queue.pop() {
        if depth > 8 || size > 64 << 20 { continue; }
        let data = sec(&mut f, lba, size as usize)?;
        let mut pos = 0usize;
        let mut more = false;
        while pos < data.len() {
            let l = data[pos] as usize;
            if l == 0 { pos = (pos / 2048 + 1) * 2048; continue; }
            if pos + l > data.len() || l < 34 { break; }
            let r = &data[pos..pos + l];
            pos += l;
            let nl = r[32] as usize;
            if 33 + nl > r.len() { continue; }
            let raw = &r[33..33 + nl];
            if nl == 1 && (raw[0] == 0 || raw[0] == 1) { continue; }
            let mut ext = u32::from_le_bytes(r[2..6].try_into().unwrap()) as u64;
            let len = u32::from_le_bytes(r[10..14].try_into().unwrap()) as u64;
            let flags = r[25];
            let mut is_dir = flags & 2 != 0;
            let mut name = match mode {
                2 => { let u: Vec<u16> = raw.chunks(2).filter(|c| c.len() == 2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect(); String::from_utf16_lossy(&u) }
                _ => String::from_utf8_lossy(raw).to_string(),
            };
            if mode == 1 {
                let su = &r[(33 + nl + (1 - nl % 2)).min(r.len())..];
                let (mut nm, mut i, mut skip) = (String::new(), 0usize, false);
                while i + 4 <= su.len() {
                    let sl = su[i + 2] as usize; if sl < 4 || i + sl > su.len() { break; }
                    match &su[i..i + 2] {
                        b"NM" if sl > 5 => nm.push_str(&String::from_utf8_lossy(&su[i + 5..i + sl])),
                        b"RE" => skip = true,
                        b"CL" if sl >= 12 => { ext = u32::from_le_bytes(su[i + 4..i + 8].try_into().unwrap()) as u64; is_dir = true; }
                        _ => {}
                    }
                    i += sl;
                }
                if skip { continue; }
                if !nm.is_empty() { name = nm; }
            }
            if mode != 1 { if let Some(p) = name.find(';') { name.truncate(p); } if !is_dir { name = name.trim_end_matches('.').to_string(); } }
            let full = if dir.is_empty() { name.clone() } else { format!("{dir}/{name}") };
            let key = full.to_lowercase();
            if is_dir {
                if mode == 1 && flags & 2 == 0 {
                    // CL: map is verplaatst, grootte uit het doel lezen
                    if let Some(t) = sec(&mut f, ext, 2048) { queue.push((full, ext, u32::from_le_bytes(t[10..14].try_into().unwrap()) as u64, depth + 1)); }
                } else { queue.push((full, ext, len, depth + 1)); }
                idx.dirs.insert(key);
            } else {
                // Grote bestanden kunnen uit meerdere delen bestaan: dan staat bij elk deel behalve het laatste bit 0x80 aan.
                // Alleen op de naam letten kan niet: Fedora heeft BOOTX64.EFI én bootx64.efi.
                let e = idx.files.entry(key).or_default();
                if !more { e.clear(); }
                e.push((ext * 2048, len));
                more = flags & 0x80 != 0;
            }
            count += 1;
            if count > 300_000 { return Some(idx); }
        }
    }
    Some(idx)
}

// ---------- Windows (alleen op een Windows-pc) ----------

#[cfg(windows)]
fn ps(script: &str) -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    let o = std::process::Command::new("powershell").args(["-NoProfile", "-NonInteractive", "-Command", script])
        .creation_flags(0x0800_0000).output().map_err(|e| e.to_string())?;
    if o.status.success() { Ok(String::from_utf8_lossy(&o.stdout).trim().to_string()) } else { Err(String::from_utf8_lossy(&o.stderr).lines().next().unwrap_or("error").to_string()) }
}
#[cfg(not(windows))]
fn ps(_: &str) -> Result<String, String> { Err("Windows only".into()) }

#[cfg(target_os = "linux")]
fn win_prepare(s: &Srv, n: usize, path: &str) -> Result<Boot, String> {
    lx::prepare(s, n, path)
}
#[cfg(not(any(windows, target_os = "linux")))]
fn win_prepare(_: &Srv, _: usize, _: &str) -> Result<Boot, String> { Err("Windows installs over the network are not supported on this system".into()) }

#[cfg(windows)]
fn win_prepare(s: &Srv, n: usize, path: &str) -> Result<Boot, String> {
    let q = path.replace('\'', "''");
    let letter = ps(&format!("$i=Get-DiskImage -ImagePath '{q}'; if(-not $i.Attached){{$i=Mount-DiskImage -ImagePath '{q}' -PassThru; 'M'}}; ($i|Get-Volume).DriveLetter"))?;
    let mounted = letter.starts_with('M');
    let l = letter.lines().last().unwrap_or("").trim().to_string();
    if l.len() != 1 { return Err("Could not open the ISO".into()); }
    if mounted { s.mounted.lock().unwrap().push(path.to_string()); }
    let root = format!("{l}:\\");
    let find = |c: &[&str]| c.iter().map(|x| x.to_string()).find(|x| std::path::Path::new(&format!("{root}{}", x.replace('/', "\\"))).is_file());
    let wim = find(&["sources/boot.wim"]).ok_or("No sources\\boot.wim: not a Windows installer")?;
    let bcd = find(&["boot/bcd", "efi/microsoft/boot/bcd"]).ok_or("No BCD")?;
    let sdi = find(&["boot/boot.sdi"]).ok_or("No boot.sdi")?;
    if find(&["setup.exe"]).is_none() { return Ok(Boot::WinPe { root: Some(root), wim, bcd, sdi }); } // eigen WinPE: geen installatie, dus geen share nodig
    let share = format!("flashrwin{n}");
    smb_on(s);
    let _ = ps(&format!("Remove-SmbShare -Name {share} -Force -ErrorAction SilentlyContinue; New-SmbShare -Name {share} -Path '{root}' -ReadAccess '{}\\flashrnet' -Temporary | Out-Null", s.host));
    Ok(Boot::Windows { root, wim, bcd, sdi })
}

/// Gebruiker en poort 445 voor de gedeelde map, pas als er echt een Windows-ISO is (ook een eigen).
#[cfg(any(windows, target_os = "linux"))]
fn smb_on(s: &Srv) {
    if s.smb.swap(true, std::sync::atomic::Ordering::SeqCst) { return; }
    #[cfg(windows)]
    {
        win_user(s);
        if s.cfg.firewall { let _ = ps("netsh advfirewall firewall delete rule name='FlashrNet SMB' | Out-Null; netsh advfirewall firewall add rule name='FlashrNet SMB' dir=in action=allow protocol=TCP localport=445 profile=any remoteip=localsubnet | Out-Null"); }
    }
    #[cfg(target_os = "linux")]
    if s.cfg.firewall { lx::smb_port(true); }
}

#[cfg(windows)]
fn win_user(s: &Srv) {
    let _ = ps(&format!("net user flashrnet /delete 2>$null | Out-Null; net user flashrnet '{}' /add /y /expires:never /passwordchg:no | Out-Null; \
        reg add 'HKLM\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Winlogon\\SpecialAccounts\\UserList' /v flashrnet /t REG_DWORD /d 0 /f | Out-Null", s.smb_pass));
}

/// Het antwoordbestand voor de updates meegeven, tenzij de ISO of een stick in die pc er zelf een heeft: dat gaat voor.
const UPD: &str = "set UPD=\nset W=0\nfor /f \"tokens=3 delims=.\" %%b in ('ver') do set W=%%b\nif not exist %SystemRoot%\\System32\\flashr.xml goto upno\nif %W% LSS 10240 goto upno\n\
set UPD=/unattend:%SystemRoot%\\System32\\flashr.xml\nfor %%d in (C D E F G H I J K L M N O P Q R S T U V W Y Z) do if exist %%d:\\autounattend.xml set UPD=\n\
if not defined UPD echo   This PC has an answer file of its own: Flashr does not update its drivers and BIOS.\n:upno\n";

/// `pick`: opdrachten die de schijf van deze laptop zoeken, zie again_disk.
fn win_cmd(s: &Srv, n: usize, pick: &str) -> String {
    // Eerst de ISO als dvd-station; lukt dat niet, dan de gedeelde map
    format!("@echo off\ntitle Flashr network install\ncolor f1\necho.\necho   Flashr - Windows network install\necho   Connecting to the Flashr server {ip} ...\nwpeinit\n{lan}{attach}\
if defined ISO if exist %ISO%\\setup.exe goto go\nif defined NONET goto fail\nset ISO=Z:\nset n=0\n:retry\n\
net use Z: \\\\{ip}\\flashrwin{n} {pw} /user:{host}\\flashrnet >nul 2>&1 && goto go\nset /a n+=1\nif %n% GEQ 40 goto fail\nping -n 3 127.0.0.1 >nul\ngoto retry\n:go\n{UPD}{pick}\
echo   Connected. Starting Windows Setup...\n%ISO%\\setup.exe %DRV% %UPD%\nif not defined UPD exit\n\
rem With an answer file Setup of Windows 11 stops without a word on a PC that does not meet its requirements. Without one it says so. There is no findstr here.\n\
type X:\\$WINDOWS.~BT\\Sources\\Panther\\setuperr.log 2>nul | find \"ExecuteSysReqScan\" >nul || exit\n%ISO%\\setup.exe %DRV%\nexit\n:fail\necho.\necho   Could not reach the Flashr server. Check the firewall on the server PC, or this PC's network card may need a driver.\necho   Type \"exit\" to restart.\ncmd\n",
        ip = s.cfg.ip, lan = lan_cmd(&s.cfg.ip), pw = s.smb_pass, host = s.host, attach = crate::iscsi::find_cmd(&s.cfg.ip, s.cfg.port, &n.to_string())).replace('\n', "\r\n")
}

fn password() -> String {
    let mut seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(7) as u64 ^ (std::process::id() as u64) << 32;
    let cs = b"abcdefghjkmnpqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut p = String::from("Fx7");
    for _ in 0..14 { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; p.push(cs[(seed % cs.len() as u64) as usize] as char); }
    p
}
fn hostname() -> String {
    std::env::var("COMPUTERNAME").ok().or_else(|| std::fs::read_to_string("/etc/hostname").ok().map(|s| s.trim().to_string())).unwrap_or_else(|| "flashr".into())
}

fn firewall(s: &Srv, on: bool) {
    #[cfg(windows)]
    {
        let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
        let _ = ps("foreach ($n in 'FlashrNet','FlashrNet SMB','FlashrNet DHCP','Flashr netboot','Flashr netboot SMB') { netsh advfirewall firewall delete rule name=$n | Out-Null }");
        if on {
            let r = ps(&format!("netsh advfirewall firewall add rule name='FlashrNet' dir=in action=allow program='{exe}' enable=yes profile=any remoteip=localsubnet | Out-Null"));
            // Een pc die net start heeft nog geen adres (0.0.0.0) en hoort dus niet bij "localsubnet"
            let _ = ps(&format!("netsh advfirewall firewall add rule name='FlashrNet DHCP' dir=in action=allow program='{exe}' protocol=UDP localport=67 enable=yes profile=any | Out-Null"));
            if r.is_ok() { s.log("Firewall: Flashr allowed (removed again when you stop)"); }
        }
    }
    #[cfg(target_os = "linux")]
    {
        let fw = |a: &[&str]| std::process::Command::new("firewall-cmd").args(a).output().map(|o| o.status.success()).unwrap_or(false);
        let ufw = |a: &[&str]| std::process::Command::new("ufw").args(a).output().map(|o| (o.status.success(), String::from_utf8_lossy(&o.stdout).to_string())).unwrap_or((false, String::new()));
        let ports_ufw = |s: &Srv| { let mut p = vec!["67/udp".to_string(), "69/udp".into(), format!("{}/udp", crate::client::FIND), "4011/udp".into(), format!("{}/tcp", s.cfg.port)]; if s.cfg.direct { p.extend(["68/udp", "53/udp", "123/udp", "80/tcp", "443/tcp"].map(String::from)); } p };
        if !fw(&["--state"]) {
            // Ubuntu/Mint: ufw in plaats van firewalld
            if ufw(&["status"]).1.contains("Status: active") {
                let ports = ports_ufw(s);
                for p in &ports { if on { ufw(&["allow", p]); } else { ufw(&["delete", "allow", p]); } }
                if on { s.log(format!("Firewall (ufw): opened {} until you stop", ports.join(", "))); }
            } else if on { s.log("Firewall: no active firewall found, nothing to open"); }
            return;
        }
        let flag = if on { "--add-port" } else { "--remove-port" };
        let mut ports = vec!["67/udp".to_string(), "69/udp".into(), format!("{}/udp", crate::client::FIND), "4011/udp".into(), format!("{}/tcp", s.cfg.port)];
        if s.cfg.direct { ports.extend(["68/udp", "53/udp", "123/udp", "80/tcp", "443/tcp"].map(String::from)); } // 53, 123, 80 en 443: internet en de tijd doorgeven. 68: antwoord van een router, om te zien of die er is
        for p in &ports { fw(&[&format!("{flag}={p}")]); }
        if on { s.log(format!("Firewall: opened {} until you stop", ports.join(", "))); }
    }
}

/// Op pc's van een bedrijf kan beleid de regels van apps negeren, vaak alleen op Openbaar (en een losse kabel is altijd Openbaar).
/// Dan komt er niets binnen en lijkt alles goed te staan, dus dat melden.
#[cfg(windows)]
fn firewall_watch(s: Arc<Srv>) {
    let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default().replace('\'', "''");
    let card = s.cfg.iface.clone().unwrap_or_default().replace('\'', "''");
    // Zelfde volgorde als Windows: staat de firewall aan op dit profiel, telt een regel van de app daar, en is er anders een regel uit beleid?
    let ask = format!("$c = (Get-NetConnectionProfile -InterfaceAlias '{card}' -ErrorAction SilentlyContinue).NetworkCategory; \
        $n = if ($c -eq 'Private') {{ 'Private' }} elseif ($c -eq 'DomainAuthenticated') {{ 'Domain' }} else {{ 'Public' }}; \
        $p = Get-NetFirewallProfile -PolicyStore ActiveStore -Name $n; \
        if ($p.Enabled -ne 'True' -or ($p.AllowLocalFirewallRules -ne 'False' -and $p.AllowInboundRules -ne 'False')) {{ 'ok' }} \
        elseif ($p.AllowInboundRules -ne 'False' -and (Get-NetFirewallApplicationFilter -PolicyStore ActiveStore -Program '{exe}' -ErrorAction SilentlyContinue | Get-NetFirewallRule | ? {{ $_.PolicyStoreSourceType -ne 'Local' -and $_.Direction -eq 'Inbound' -and $_.Action -eq 'Allow' -and $_.Enabled -eq 'True' }})) {{ 'ok' }} \
        else {{ $n }}");
    let mut last = String::new();
    while !s.stopped() {
        // Zonder router eerst wachten tot de kabel erin zit: dan pas kent Windows het profiel
        if s.cfg.direct && s.dhcp.load(std::sync::atomic::Ordering::Relaxed) != ON { std::thread::sleep(Duration::from_secs(1)); continue; }
        if let Ok(now) = ps(&ask) {
            if now != last && !now.is_empty() {
                let blocked = now != "ok";
                if blocked { s.log(format!("The firewall policy of this PC ignores the rules of apps on the {now} profile, so other PCs cannot reach this server. Set this connection to Private, or have your administrator allow {}.", exe.replace("''", "'"))); }
                else if !last.is_empty() { s.log("The firewall lets other PCs through now"); }
                s.ev(serde_json::json!({"ev":"firewall","blocked":if blocked { now.as_str() } else { "" }}));
                last = now;
            }
        }
        for _ in 0..20 { if s.stopped() { return; } std::thread::sleep(Duration::from_secs(1)); }
    }
}

fn cleanup(s: &Srv) {
    if s.cfg.firewall { firewall(s, false); }
    #[cfg(target_os = "linux")]
    lx::cleanup(s);
    let smb = s.smb.load(std::sync::atomic::Ordering::SeqCst);
    #[cfg(target_os = "linux")]
    if smb && s.cfg.firewall { lx::smb_port(false); }
    if cfg!(windows) {
        if smb { let _ = ps("Get-SmbShare -Name 'flashrwin*' -ErrorAction SilentlyContinue | Remove-SmbShare -Force; net user flashrnet /delete 2>$null | Out-Null; \
            reg delete 'HKLM\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Winlogon\\SpecialAccounts\\UserList' /v flashrnet /f 2>$null | Out-Null"); }
        for p in s.mounted.lock().unwrap().iter() { let _ = ps(&format!("Dismount-DiskImage -ImagePath '{}' | Out-Null", p.replace('\'', "''"))); }
    }
}

fn idle_watch(s: Arc<Srv>) {
    while !s.stopped() {
        std::thread::sleep(Duration::from_secs(15));
        let mut idle = vec![];
        {
            let mut it = s.items.lock().unwrap();
            for (i, x) in it.iter_mut().enumerate() {
                if matches!(x.st, St::Ready(_)) && x.active == 0 && !x.told_idle && x.last.elapsed() > if s.smb.load(std::sync::atomic::Ordering::Relaxed) && matches!(&x.st, St::Ready(r) if matches!(r.boot, Boot::Windows { .. })) { IDLE * 12 } else { IDLE } { x.told_idle = true; idle.push(i); }
            }
        }
        for i in idle { s.ev(serde_json::json!({"ev":"idle","n":i})); }
        let gone: Vec<String> = { let mut w = s.waiting.lock().unwrap(); let g = w.iter().filter(|(_, t)| t.elapsed() > Duration::from_secs(45)).map(|(k, _)| k.clone()).collect(); w.retain(|_, t| t.elapsed() <= Duration::from_secs(45)); g };
        for id in gone { s.ev(serde_json::json!({"ev":"pending","id":id,"on":false})); }
        // Pc's die al een tijd niets meer vragen uit de lijst halen
        s.clients.lock().unwrap().retain(|_, c| c.last_emit.elapsed() < Duration::from_secs(30 * 60));
    }
}

/// Uitleg in het logboek als een pc halverwege blijft hangen: zo weet je wat je moet doen.
fn diag_watch(s: Arc<Srv>) {
    while !s.stopped() {
        s.silent.lock().unwrap().retain(|mac, t| {
            let wait = t.elapsed() < Duration::from_secs(300);
            if !wait { s.log(format!("PC {mac}: Windows was loaded 5 minutes ago, but it did not ask for an address. Its network card may need a driver that Windows does not have")); }
            wait
        });
        std::thread::sleep(Duration::from_secs(5));
        let last = *s.last_tftp.lock().unwrap();
        let mut gone = vec![];
        s.offered.lock().unwrap().retain(|mac, t| {
            if t.elapsed() < Duration::from_secs(25) { return true; }
            if last.map(|l| l < *t).unwrap_or(true) { gone.push(mac.clone()); }
            false
        });
        for mac in gone {
            s.log(format!("PC {mac} asked for FlashrNet but did not download anything from this server. Another PXE server may be answering first, or a firewall blocks port 69 (TFTP)."));
        }
        // GRUB verstuurd, maar na een minuut geen menu opgehaald: hij hangt. Volgende start krijgt het tekstmenu.
        let mut hung = vec![];
        { let st = s.gstage.lock().unwrap();
          s.gtry.lock().unwrap().retain(|ip, t| { let h = t.elapsed() > Duration::from_secs(60) && st.get(ip) == Some(&GRUB_SENT); if h { hung.push(ip.clone()); } !h }); }
        for ip in hung {
            if s.opts.lock().unwrap().styles.get(&ip).map(|x| x == "gfx").unwrap_or(false) {
                s.log(format!("{ip}: the graphical menu does not start on this PC. Set Menu to Text or Auto for it under PCs, then restart it."));
                continue;
            }
            s.gslow.lock().unwrap().insert(ip.clone());
            s.textonly.lock().unwrap().insert(ip.clone());
            s.log(format!("{ip}: the graphical menu does not start on this PC. Restart it from the network: it now gets the simple text menu."));
        }
        let mut stuck = vec![];
        s.bootfile.lock().unwrap().retain(|ip, (t, efi)| { if t.elapsed() < Duration::from_secs(90) { return true; } stuck.push((ip.clone(), *efi)); false });
        for (ip, efi) in stuck {
            if efi { s.log(format!("{ip} downloaded the boot file but did not start it. Start it from the network once more: it then gets the other boot file. Still nothing with Secure Boot on? In the BIOS of that PC, allow the Microsoft 3rd party UEFI CA, or turn Secure Boot off.")); }
            else { s.log(format!("{ip} downloaded the boot file but did not start it. Try Legacy/CSM boot off and UEFI on, or update the BIOS of that PC.")); }
        }
    }
}

// ---------- HTTP ----------

fn http_conn(s: &Arc<Srv>, mut c: TcpStream) -> std::io::Result<()> {
    c.set_read_timeout(Some(Duration::from_secs(30)))?;
    c.set_write_timeout(Some(Duration::from_secs(90)))?;
    let peer = c.peer_addr().map(|a| a.ip().to_string()).unwrap_or_default();
    // Een pc in WinPE of Windows Setup koppelt de ISO aan als dvd-station
    let mut one = [0u8];
    if c.peek(&mut one)? == 1 && crate::iscsi::is_login(one[0]) {
        if is_blocked(s, &peer) || must_wait(s, &peer) { return Ok(()); }
        let ready = |n: usize| match s.items.lock().unwrap().get(n) { Some(Item { st: St::Ready(r), c, .. }) => Some((c.name.clone(), r.path.clone(), r.size)), _ => None };
        return crate::iscsi::serve(&mut c, &|n| ready(n).map(|(_, path, size)| crate::iscsi::Disc { path, size }),
            &|| (0..s.items.lock().unwrap().len()).filter(|n| ready(*n).is_some()).collect(),
            &mut |n, b| if let Some((name, ..)) = ready(n) { served(s, &peer, n, b, &name, "ISO"); slow_down(s, b); },
            &|n, on| {
                touch(s, n, if on { 1 } else { -1 });
                // iPXE koppelt aan, WinPE neemt over en kan opnieuw verbinden: één melding is genoeg
                let first = on && s.discs.lock().unwrap().insert((peer.clone(), n), Instant::now()).is_none_or(|t| t.elapsed() > Duration::from_secs(600));
                if let (true, Some((name, ..))) = (first, ready(n)) { s.log(format!("{peer}: {name} stays connected as a drive until that PC restarts")); }
            });
    }
    if is_blocked(s, &peer) {
        // Geblokkeerde pc: alleen een korte uitleg, verder niets
        let b = BLOCKED;
        let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{b}", b.len());
        return Ok(());
    }
    let mut r = std::io::BufReader::new(c.try_clone()?);
    loop {
        let mut line = String::new();
        if (&mut r).take(8192).read_line(&mut line)? == 0 { return Ok(()); }
        if !line.ends_with('\n') { return Ok(()); }
        let mut parts = line.split_whitespace();
        let method = parts.next().unwrap_or("").to_string();
        let url = parts.next().unwrap_or("/").to_string();
        let mut range: Option<(u64, Option<u64>)> = None;
        let mut close = line.contains("HTTP/1.0");
        let mut size = 0usize;
        loop {
            let mut h = String::new();
            if (&mut r).take(8192).read_line(&mut h)? == 0 || !h.ends_with('\n') { return Ok(()); }
            let h = h.trim_end();
            if h.is_empty() { break; }
            let lh = h.to_ascii_lowercase();
            if let Some(v) = lh.strip_prefix("range: bytes=") {
                let (a, b) = v.split_once('-').unwrap_or((v, ""));
                if let Ok(a) = a.trim().parse() { range = Some((a, b.trim().parse().ok())); }
            }
            if lh == "connection: close" { close = true; }
            if let Some(v) = lh.strip_prefix("content-length:") { size = v.trim().parse().unwrap_or(usize::MAX); }
        }
        // Alleen de Flashr-Client stuurt iets op
        if method == "POST" {
            let Some(what) = url.strip_prefix("/client/").filter(|_| size <= crate::client::MAX) else { not_found(&mut c)?; return Ok(()); };
            let mut body = vec![0; size]; r.read_exact(&mut body)?;
            match s.seats.post(what, &body, &peer) {
                Some((a, seen)) => { if let Some(x) = seen { again_seen(s, &x); s.ev(serde_json::json!({"ev":"seat","seat":x})); } send_bytes(&mut c, "application/json", a.as_bytes(), false)?; }
                None => write!(c, "HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n")?,
            }
            if close { return Ok(()); }
            continue;
        }
        let raw = url.split('?').next().unwrap_or("/");
        // Geen bestanden maar tekst, met tekens die in een pad niet mogen: pas bij het lezen omzetten
        let path = if ["/hw/", "/say/", "/ap/"].iter().any(|x| raw.starts_with(x)) { raw.to_string() } else { pct_decode(raw) };
        let head = method == "HEAD";
        if !safe_rel(&path) { not_found(&mut c)?; return Ok(()); }
        let p = path.trim_start_matches('/');
        // Nog niet toegelaten: alleen het wachtscherm
        if let Some(x) = p.strip_prefix("hold/") { send_bytes(&mut c, "text/plain", hold_script(s, &peer, x == "0").as_bytes(), head)?; }
        else if p != "bg.png" && !p.starts_with("hw/") && p != "client" && !p.starts_with("client/") && must_wait(s, &peer) { not_found(&mut c)?; }
        else { serve(s, &mut c, &peer, &path, range, head)?; }
        if close { return Ok(()); }
    }
}

pub fn pct_decode(p: &str) -> String {
    // Werkt op bytes: een % met daarna een vreemd teken mag de server nooit laten stoppen.
    let hex = |c: u8| (c as char).to_digit(16).map(|d| d as u8);
    let b = p.as_bytes(); let mut o = vec![]; let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2])) { o.push(h * 16 + l); i += 3; continue; }
        }
        o.push(b[i]); i += 1;
    }
    String::from_utf8_lossy(&o).to_string()
}

/// Pad uit een verzoek is veilig: geen ".." of schijfletters, dus nooit buiten de ISO.
fn safe_rel(p: &str) -> bool {
    !p.split(['/', '\\']).any(|x| x == ".." || x.contains(':')) && !p.contains('\0')
}

fn send_bytes(c: &mut TcpStream, ctype: &str, body: &[u8], head: bool) -> std::io::Result<()> {
    write!(c, "HTTP/1.1 200 OK\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n\r\n", body.len())?;
    if !head { c.write_all(body)?; }
    Ok(())
}
fn not_found(c: &mut TcpStream) -> std::io::Result<()> { write!(c, "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n") }

fn serve(s: &Arc<Srv>, c: &mut TcpStream, peer: &str, path: &str, range: Option<(u64, Option<u64>)>, head: bool) -> std::io::Result<()> {
    let p = path.trim_start_matches('/');
    if p == "menu.ipxe" { return send_bytes(c, "text/plain", menu(s, &peer).as_bytes(), head); }
    if p == "bg.png" { return send_bytes(c, "image/png", &text_background(s), head); }
    if p == "client" || p == "client/" {
        let exe = s.client_exe.lock().unwrap().is_some();
        if !exe && !head { s.ev(serde_json::json!({"ev":"client-need"})); }
        if !head { s.log_once(format!("{peer} client page"), || format!("{peer} opened the page of the Flashr Client")); }
        return send_bytes(c, "text/html; charset=utf-8", crate::client::page(&s.cfg.ip, s.cfg.port, exe).as_bytes(), head);
    }
    if p.starts_with("client/") && p.ends_with(".exe") {
        let Some(mut f) = s.client_exe.lock().unwrap().clone().and_then(|e| std::fs::File::open(e).ok()) else { return not_found(c) };
        let size = f.metadata()?.len();
        write!(c, "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {size}\r\nContent-Disposition: attachment; filename=\"{}\"\r\nCache-Control: no-store\r\n\r\n", crate::client::file_name(&s.cfg.ip, s.cfg.port))?;
        if !head { std::io::copy(&mut f, c)?; }
        return Ok(());
    }
    if p == "wimboot" { return send_bytes(c, "application/octet-stream", WIMBOOT, head); }
    if let Some(x) = p.strip_prefix("hw/") {
        let id = who(s, peer);
        if !head && s.hw.lock().unwrap().insert(id.clone()) {
            let (maker, model, serial) = hardware(x);
            s.serials.lock().unwrap().insert(id.clone(), serial.clone());
            // Het logboek wordt gedeeld om problemen op te lossen: daar komt het serienummer niet in
            if !(maker.is_empty() && model.is_empty()) { s.log(format!("{peer} is a {}", format!("{maker} {model}").trim())); }
            s.ev(serde_json::json!({"ev":"hw","id":id,"maker":maker,"model":model,"serial":serial,"make":bios_text(x, "m="),"product":bios_text(x, "p=")}));
        }
        return send_bytes(c, "text/plain", b"ok\n", head);
    }
    // De hash voor Autopilot, uit het pas geplaatste Windows. Komt net als het serienummer nooit in het logboek
    if let Some(x) = p.strip_prefix("ap/") {
        let Some(hash) = autopilot_hash(x) else { return not_found(c) };
        if !head {
            s.log_once(format!("{peer} sent hash"), || format!("{peer} sent its hash for Windows Autopilot"));
            let (maker, model, serial) = hardware(x);
            s.ev(serde_json::json!({"ev":"ap","id":who(s, peer),"maker":maker,"model":model,"serial":serial,"make":bios_text(x, "m="),"product":bios_text(x, "p="),"hash":hash}));
        }
        return send_bytes(c, "text/plain", b"ok\n", head);
    }
    // Wat het driverscript op een andere pc deed
    if let Some(x) = p.strip_prefix("say/") {
        let t: String = pct_decode(x).chars().filter(|c| !c.is_control()).take(240).collect();
        if !head { s.log_once(format!("{peer} said {t}"), || format!("{peer}: {t}")); }
        return send_bytes(c, "text/plain", b"ok\n", head);
    }
    // De nieuwe Windows van een laptop die opnieuw ingespoeld is
    if let Some(t) = p.strip_prefix("again/") {
        let mut g = s.again.lock().unwrap();
        let Some(i) = g.iter().position(|a| a.token == t && a.booted.is_some()) else { return not_found(c) };
        if !head { let a = g.remove(i); s.log(format!("{} is reinstalled and ready", a.name)); again_tell(s, &a.id, "ready", 100); }
        return send_bytes(c, "text/plain", b"ok\n", head);
    }
    // Voor autopilot.ps1: seconden sinds 1970
    if p == "time" { return send_bytes(c, "text/plain", unix_time().as_secs().to_string().as_bytes(), head); }
    if p == "after.ipxe" { return send_bytes(c, "text/plain", after_script(s, peer, None).as_bytes(), head); }
    if let Some(x) = p.strip_prefix("after/") { return send_bytes(c, "text/plain", after_script(s, peer, Some(x)).as_bytes(), head); }
    if p == "pick/local" { s.picks.lock().unwrap().insert(peer.to_string(), (usize::MAX, Instant::now())); return send_bytes(c, "text/plain", b"Starting from disk...\n", head); }
    if p == "first.ipxe" { return send_bytes(c, "text/plain", first_script(s, peer).as_bytes(), head); }
    if (p == "grub/menu.efi" || p == "grub/core.0") && !head { s.log(format!("{peer} is loading the graphical menu")); s.gtry.lock().unwrap().insert(peer.to_string(), Instant::now()); }
    if !head && p.starts_with("grub/") {
        let st: Option<&'static str> = if p == "grub/menu.efi" { Some(MENU_SENT) } else if p == "grub/core.0" { Some(GRUB_SENT) } else if p == "grub/menu.cfg" { Some("menu list loaded") }
            else if p.ends_with(".pf2") { Some("fonts loaded") } else if p == "grub/stage/gfx" { Some("screen mode set") } else if p == "grub/theme/theme.txt" { Some("look loaded") } else if p.contains("/icons/") { Some("menu on screen") } else { None };
        if let Some(st) = st {
            let old = s.gstage.lock().unwrap().insert(peer.to_string(), st);
            if st == "menu on screen" && old != Some(st) { s.log(format!("{peer}: the graphical menu is on screen")); }
        }
    }
    // Toch nog op gang gekomen: dan was het alleen traag
    if p == "grub/menu.cfg" && !head && s.gslow.lock().unwrap().remove(peer) { s.textonly.lock().unwrap().remove(peer); }
    if p.starts_with("pick/") { s.gtry.lock().unwrap().remove(peer); s.gshown.lock().unwrap().remove(peer); }
    if p == "pick/restart" { return send_bytes(c, "text/plain", b"Restarting...\n", head); }
    if p == "grub/stage/gfx" { return send_bytes(c, "text/plain", b"", head); }
    if p == "grub/menu.cfg" && !head { s.log(format!("{peer} got the menu, loading the look")); }
    if p == "grub/menu.efi" { return match grub_efi(s, peer) { Some(b) => send_bytes(c, "application/octet-stream", &b, head), None => not_found(c) }; }
    if p == "grub/core.0" { return send_bytes(c, "application/octet-stream", GRUB_PXE, head); }
    if p == "grub/menu.cfg" { return send_bytes(c, "text/plain", grub_menu(s, peer, false).as_bytes(), head); }
    if p == "ipxe.lkrn" { return send_bytes(c, "application/octet-stream", IPXE_LKRN, head); }
    if p == "ipxe.efi" { return send_bytes(c, "application/octet-stream", IPXE_EFI, head); }
    if let Some(f) = p.strip_prefix("grub/theme/nb/") {
        return match SAFE_FONTS.iter().find(|x| x.0 == f) { Some(x) => send_bytes(c, "application/octet-stream", x.1, head), None => not_found(c) };
    }
    if p == "grub/theme/background.png" { let r = send_bytes(c, "image/png", net_background(s), head); if !head { s.log(format!("{peer}: background sent{}", if r.is_ok() { "" } else { " (failed)" })); } return r; }
    if let Some(t) = p.strip_prefix("grub/theme/") {
        let Some(f) = look(s).file(t) else { return not_found(c) };
        if t == "theme.txt" { return send_bytes(c, "text/plain", net_theme(s, peer, &String::from_utf8_lossy(f)).as_bytes(), head); }
        return send_bytes(c, "application/octet-stream", f, head);
    }
    if let Some(n) = p.strip_prefix("pick/").and_then(|x| x.parse::<usize>().ok()) {
        let name = upd_kind(n).map(|k| k.0.to_string()).or_else(|| s.items.lock().unwrap().get(n).map(|x| clean(&x.c.name))).unwrap_or_default();
        s.picks.lock().unwrap().insert(peer.to_string(), (n, Instant::now()));
        return send_bytes(c, "text/plain", format!("Starting {name}...\n").as_bytes(), head);
    }
    if let Some((n, old)) = p.strip_prefix("boot/").and_then(|x| { let (a, b) = x.split_once('/').unwrap_or((x, "")); Some((a.parse::<usize>().ok()?, b.parse::<u32>().ok())) }) {
        // Wachtscherm: pas antwoorden als het percentage verandert (hooguit 10 s), zo knippert en schuift er niets.
        let t = Instant::now();
        while old.is_some() && !head && t.elapsed() < Duration::from_secs(10) && s.items.lock().unwrap().get(n).and_then(|x| wait_step(&x.st)) == old { std::thread::sleep(Duration::from_millis(250)); } return send_bytes(c, "text/plain", boot_script(s, n, peer, old).as_bytes(), head); }
    if let Some(rest) = p.strip_prefix("w/") {
        let (n, f) = rest.split_once('/').unwrap_or((rest, ""));
        let n: usize = n.parse().unwrap_or(usize::MAX);
        if let Some(k) = upd_kind(n) {
            return match f {
                "winpeshl.ini" => send_bytes(c, "text/plain", PESHL, head),
                "flashr.cmd" => send_bytes(c, "text/plain", include_str!("../netboot/updates.cmd").replace("@NAME@", k.0).replace("@WHAT@", k.1).replace("\r\n", "\n").replace('\n', "\r\n").as_bytes(), head),
                "flashr-updates.ps1" => send_bytes(c, "text/plain", updates_ps1(s, "both", "function Client { $true }").as_bytes(), head),
                _ => not_found(c),
            };
        }
        if f == "flashriso.exe" { return send_bytes(c, "application/octet-stream", include_bytes!("../netboot/flashriso.exe"), head); }
        if lan_files(s).iter().any(|x| x == f) { if let Ok(b) = std::fs::read(std::path::Path::new(s.cfg.lan.as_deref().unwrap_or("")).join(f)) { return send_bytes(c, "application/octet-stream", &b, head); } }
        if f == "nodisc" { if !head && s.slow.lock().unwrap().insert(n) { s.log(format!("{peer}: connecting the ISO as a drive did not work, the next start does it another way")); } return send_bytes(c, "text/plain", b"ok", head); }
        let pe = match s.items.lock().unwrap().get(n).map(|x| &x.st) { Some(St::Ready(r)) => r.shell.clone().map(|x| (x, r.extra.clone())), _ => None };
        if let Some((ini, zip)) = pe {
            return match (f, zip) {
                ("winpeshl.ini", _) => send_bytes(c, "text/plain", ini.as_bytes(), head),
                ("flashr.cmd", z) => send_bytes(c, "text/plain", pe_cmd(s, n, z.is_some()).as_bytes(), head),
                ("flashr.ps1", _) => send_bytes(c, "text/plain", DRIVERS.replace("@AUTOPILOT@", AUTOPILOT).replace("@CLIENT@", &client_ps1(s)).replace("@READY@", &ready_ps1(s, peer)).replace("@FREE@", if again_of(s, peer, n, |a| a.free) == Some(true) { "$true" } else { "$false" }).replace("@SRV@", &s.srv()).as_bytes(), head),
                ("flashr.zip", Some(z)) => send_bytes(c, "application/zip", &z, head),
                _ => not_found(c),
            };
        }
        if f == "winpeshl.ini" { return send_bytes(c, "text/plain", PESHL, head); }
        if f == "flashr.xml" || f.starts_with("flashr-d") {
            let run = crate::unattend::run_once(&updates_ps1(s, if s.opts.lock().unwrap().updates { "both" } else { "client" }, &client_ps1(s)).replace(NO_READY, &ready_ps1(s, peer)));
            // Opnieuw inspoelen: alles ingevuld, ook de schijf
            let all = f.strip_prefix("flashr-d").and_then(|d| d.trim_end_matches(".xml").parse::<u32>().ok()).map(|d| again_xml(s, peer, n, d));
            return match all { Some(None) => not_found(c), Some(Some(pe)) => send_bytes(c, "text/xml", run.replacen("  <settings pass=\"specialize\">", &format!("{pe}  <settings pass=\"specialize\">"), 1).as_bytes(), head), None => send_bytes(c, "text/xml", run.as_bytes(), head) };
        }
        if f == "flashr.cmd" { return send_bytes(c, "text/plain", win_cmd(s, n, &again_disk(s, peer, n)).as_bytes(), head); }
        return not_found(c);
    }
    // Bestanden: /f/N.iso (hele ISO) of /m/N/<pad in de ISO>
    let (n, inner) = if let Some(x) = p.strip_prefix("f/") { (x.trim_end_matches(".iso").parse::<usize>().ok(), None) }
        else if let Some(x) = p.strip_prefix("m/") { let (a, b) = x.split_once('/').unwrap_or((x, "")); (a.parse().ok(), Some(b.to_string())) }
        else { (None, None) };
    let Some(n) = n else { return not_found(c) };
    // Welke stukken van welk bestand?
    let (file, parts, name): (String, Vec<(u64, u64)>, String) = {
        let it = s.items.lock().unwrap();
        let Some(x) = it.get(n) else { return not_found(c) };
        let St::Ready(r) = &x.st else { return not_found(c) };
        match (&inner, &r.boot) {
            (None, _) => (r.path.clone(), vec![(0, r.size)], x.c.name.clone()),
            (Some(i), Boot::Windows { root, .. } | Boot::WinPe { root: Some(root), .. }) => {
                #[cfg(target_os = "linux")]
                let f = lx::find_ci(root, i).unwrap_or_default();
                #[cfg(not(target_os = "linux"))]
                let f = format!("{root}{}", i.replace('/', "\\"));
                let l = std::fs::metadata(&f).map(|m| m.len()).unwrap_or(0);
                if l == 0 { return not_found(c); }
                (f, vec![(0, l)], x.c.name.clone())
            }
            (Some(i), _) => match r.idx.as_ref().and_then(|ix| ix.ext(i)) { Some(e) => (r.path.clone(), e.clone(), x.c.name.clone()), None => return not_found(c) },
        }
    };
    let total: u64 = parts.iter().map(|x| x.1).sum();
    let (start, end) = match range { Some((a, b)) => (a.min(total), b.map(|b| (b + 1).min(total)).unwrap_or(total)), None => (0, total) };
    if range.is_some() && start >= total && total > 0 { return write!(c, "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{total}\r\nContent-Length: 0\r\n\r\n"); }
    let len = end.saturating_sub(start);
    if range.is_some() { write!(c, "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {start}-{}/{total}\r\n", end.saturating_sub(1))?; } else { write!(c, "HTTP/1.1 200 OK\r\n")?; }
    write!(c, "Content-Type: application/octet-stream\r\nAccept-Ranges: bytes\r\nContent-Length: {len}\r\n\r\n")?;
    if head || len == 0 { return Ok(()); }
    touch(s, n, 1);
    let res = (|| -> std::io::Result<()> {
        let mut f = std::fs::File::open(&file)?;
        let mut pos = 0u64; // positie binnen het logische bestand
        let mut buf = vec![0u8; 256 * 1024];
        for (off, l) in &parts {
            let (ps_, pe) = (pos, pos + l); pos = pe;
            if pe <= start || ps_ >= end { continue; }
            let a = start.max(ps_); let b = end.min(pe);
            f.seek(SeekFrom::Start(off + (a - ps_)))?;
            let mut left = b - a;
            while left > 0 {
                let k = (buf.len() as u64).min(left) as usize;
                f.read_exact(&mut buf[..k])?;
                c.write_all(&buf[..k])?;
                left -= k as u64;
                served(s, peer, n, k as u64, &name, inner.as_deref().unwrap_or("ISO"));
                slow_down(s, k as u64);
            }
        }
        Ok(())
    })();
    touch(s, n, -1);
    served(s, peer, n, 0, &name, "");
    // Verbinding weg midden in het laden: de app meldt dit als "vastgelopen"
    // Kernel en initrd: grootte en status in het logboek, zo zie je of alles is aangekomen.
    if let Some(i) = inner.as_deref() {
        let boot = matches!(s.items.lock().unwrap().get(n).map(|x| &x.st), Some(St::Ready(r))
            if matches!(&r.boot, Boot::Linux { kernel, initrds, .. } if std::iter::once(kernel).chain(initrds).any(|f| IsoIdx::key(f) == IsoIdx::key(i))));
        if boot { s.log(format!("{peer}: {i} {} ({len} of {total} bytes, HTTP {})", if res.is_ok() { "sent" } else { "broke off halfway" }, if range.is_some() { 206 } else { 200 })); }
    }
    if res.is_err() { s.ev(serde_json::json!({"ev":"broken","id":who(s, peer),"ip":peer,"n":n,"name":name,"file":inner.as_deref().unwrap_or("ISO")})); }
    res
}

// ---------- Opnieuw inspoelen ----------

fn again_tell(s: &Srv, id: &str, stage: &str, pct: u32) { s.ev(serde_json::json!({"ev":"again","id":id,"stage":stage,"pct":pct})); }
/// Opdracht van de app: onthouden wat deze laptop straks vanaf het netwerk moet starten.
fn again_ask(s: &Srv, id: &str, j: &crate::client::Job, n: Option<usize>) {
    let mut g = s.again.lock().unwrap();
    if j.wipe.is_some() || j.stop { g.retain(|a| a.id != id || (j.stop && a.armed.is_some())); }
    if let (Some(w), Some(n)) = (j.wipe.filter(|w| w.net), n) {
        g.push(Again { id: id.into(), name: String::new(), n, free: w.free, about: Default::default(), token: hex::encode(crate::client::random::<16>()), armed: None, booted: None, peer: String::new(), pct: 0 });
    }
}
/// Een laptop meldt zich. Pas als hij zegt dat hij begint, telt zijn volgende start van het netwerk.
fn again_seen(s: &Srv, x: &crate::client::Seen) {
    let Some(r) = &x.report else { return };
    let mut g = s.again.lock().unwrap();
    let Some(i) = g.iter().position(|a| a.id == x.id) else { return };
    match r.step.as_str() {
        "wiping" if g[i].armed.is_none() => { let a = &mut g[i]; a.armed = Some(Instant::now()); a.name = x.name.clone(); a.about = r.about.clone(); s.log(format!("{} is going to be reinstalled and now starts from the network", x.name)); }
        // Dezelfde Windows is er nog: het ging niet door
        "kept" => { g.remove(i); }
        _ => {}
    }
}
/// Welke nieuwe start hoort bij een laptop die erop wacht? Op MAC-adres, of op serienummer als de netwerkkaart er in Windows anders uitziet.
fn again_script(s: &Srv, peer: &str) -> Option<String> {
    let mut g = s.again.lock().unwrap();
    // Wie binnen een half uur niet van het netwerk start, doet dat ook niet meer vanzelf
    g.retain(|a| a.armed.is_none_or(|t| t.elapsed() < Duration::from_secs(if a.booted.is_some() { 6 * 3600 } else { 1800 })));
    if !g.iter().any(|a| a.armed.is_some() && a.booted.is_none()) { return None; }
    let (id, srv) = (who(s, peer), s.srv());
    let serial = s.serials.lock().unwrap().get(&id).cloned();
    let Some(a) = g.iter_mut().find(|a| a.armed.is_some() && a.booted.is_none() && (a.about.macs.contains(&id) || serial.as_ref().is_some_and(|x| !x.is_empty() && *x == a.about.serial))) else {
        // Nog onbekend: eerst het serienummer vragen (first_script zet die vraag ervoor)
        return (serial.is_none() && s.hw.lock().unwrap().insert(format!("asked {id}"))).then(|| format!("#!ipxe\nchain --replace http://{srv}/first.ipxe\n"));
    };
    a.booted = Some(Instant::now()); a.peer = id;
    s.log(format!("{peer} is {}, its new Windows starts by itself", a.name));
    again_tell(s, &a.id, "boot", 0);
    Some(format!("#!ipxe\nchain --replace http://{srv}/boot/{}\n", a.n))
}
fn again_of<T>(s: &Srv, peer: &str, n: usize, f: impl FnOnce(&Again) -> T) -> Option<T> { let id = who(s, peer); s.again.lock().unwrap().iter().find(|a| a.booted.is_some() && a.peer == id && a.n == n).map(f) }
fn again_here(s: &Srv, peer: &str, n: usize) -> bool { again_of(s, peer, n, |_| ()).is_some() }
/// Zoveel schijven kan een laptop hebben; het antwoordbestand noemt een nummer, en dat weet alleen Windows PE.
const AGAIN_DISKS: u32 = 4;
/// Zoekt de schijf waar de Windows van deze laptop op stond, en gebruikt alleen dan het antwoordbestand dat hem wist. Leeg = Setup vraagt alles zelf.
fn again_disk(s: &Srv, peer: &str, n: usize) -> String {
    let Some(disk) = again_of(s, peer, n, |a| a.about.disk.clone()).filter(|d| !d.is_empty()) else { return String::new() };
    if again_xml(s, peer, n, 0).is_none() { return String::new(); }
    format!("set WD=\nfor /l %%d in (0,1,{}) do (echo select disk %%d& echo uniqueid disk) > X:\\d.txt& diskpart /s X:\\d.txt | find /i \"{disk}\" >nul && set WD=%%d\n\
if defined UPD if defined WD set UPD=/unattend:%SystemRoot%\\System32\\flashr-d%WD%.xml\n", AGAIN_DISKS - 1)
}
/// Het deel voor Setup: taal, editie en de schijf. Niets als de ISO niet heeft wat deze laptop had.
fn again_xml(s: &Srv, peer: &str, n: usize, disk: u32) -> Option<String> {
    let about = again_of(s, peer, n, |a| a.about.clone())?;
    let root = match s.items.lock().unwrap().get(n).map(|x| &x.st) { Some(St::Ready(r)) => match &r.boot { Boot::Windows { root, .. } => root.clone(), _ => return None }, _ => return None };
    #[cfg(target_os = "linux")]
    let f = |p: &str| lx::find_ci(&root, p).filter(|p| std::path::Path::new(p).is_file());
    #[cfg(not(target_os = "linux"))]
    let f = |p: &str| Some(format!("{root}{}", p.replace('/', "\\"))).filter(|p| std::path::Path::new(p).is_file());
    let lang = std::fs::read(f("sources/lang.ini")?).ok().and_then(|b| crate::unattend::iso_lang(&String::from_utf8_lossy(&b)))?;
    let wim = f("sources/install.wim").or_else(|| f("sources/install.esd"))?;
    crate::unattend::wipe(disk, &lang, &about, &crate::wim::editions(std::fs::File::open(wim).ok()?)?)
}
/// Voor de nieuwe Windows: meldt dat hij er is, en haalt zo nodig het Autopilot-bestand weg.
fn ready_ps1(s: &Srv, peer: &str) -> String {
    let id = who(s, peer);
    let Some((token, free)) = s.again.lock().unwrap().iter().find(|a| a.booted.is_some() && a.peer == id).map(|a| (a.token.clone(), a.free)) else { return NO_READY.into() };
    include_str!("../netboot/ready.ps1").trim_end().replace("@TOKEN@", &token).replace("@FREE@", if free { "$true" } else { "$false" })
}
/// Hoe ver Setup is, aan wat hij van de ISO las. Alleen een schatting.
fn again_pct(s: &Srv, peer_id: &str, n: usize, bytes: u64) {
    let size = match s.items.lock().unwrap().get(n).map(|x| &x.st) { Some(St::Ready(r)) if matches!(r.boot, Boot::Windows { .. }) => r.size.max(1), _ => return };
    let mut g = s.again.lock().unwrap();
    let Some(a) = g.iter_mut().find(|a| a.booted.is_some() && a.peer == peer_id && a.n == n) else { return };
    let pct = (bytes.saturating_mul(90) / size).min(95) as u32;
    if pct > a.pct { a.pct = pct; again_tell(s, &a.id, "boot", pct); }
}

fn touch(s: &Srv, n: usize, d: i32) {
    if let Some(x) = s.items.lock().unwrap().get_mut(n) { x.active = (x.active as i32 + d).max(0) as u32; x.last = Instant::now(); x.told_idle = false; }
}

fn served(s: &Srv, peer: &str, n: usize, add: u64, name: &str, file: &str) {
    let id = who(s, peer);
    let mut cl = s.clients.lock().unwrap();
    let e = cl.entry(id.clone()).or_insert(Client { n, bytes: 0, last_emit: Instant::now() - Duration::from_secs(5) });
    if e.n != n { e.n = n; e.bytes = 0; }
    e.bytes += add;
    if add == 0 || e.last_emit.elapsed() > Duration::from_millis(800) {
        e.last_emit = Instant::now();
        let b = e.bytes;
        drop(cl);
        again_pct(s, &id, n, b);
        s.ev(serde_json::json!({"ev":"client","id":id,"mac":mac_of(s, peer),"ip":peer,"n":n,"name":name,"bytes":b,"file":file,"step":"load"}));
        if let Some(x) = s.items.lock().unwrap().get_mut(n) { x.last = Instant::now(); }
    }
}

// ---------- iPXE-menu ----------

const FOLDERS: [(&str, &str); 6] = [("Windows", "Windows"), ("Linux", "Linux"), ("Server", "Server & NAS"), ("Tools", "Tools & rescue"), ("Own", "My own ISOs"), ("Other", "Other")];

pub fn took(secs: u64) -> String { if secs < 60 { format!("{secs} s") } else { format!("{} min {} s", secs / 60, secs % 60) } }

pub fn gb(b: u64) -> String { if b >= 1 << 30 { format!("{:.1} GB", b as f64 / (1u64 << 30) as f64) } else { format!("{} MB", (b >> 20).max(1)) } }

fn clean(t: &str) -> String { t.chars().filter(|c| !"$|\"\r\n".contains(*c)).collect() }

fn menu(s: &Srv, peer: &str) -> String {
    if s.opts.lock().unwrap().paused { return PAUSED.into(); }
    let op = s.opts.lock().unwrap().clone();
    let it = s.items.lock().unwrap();
    let mut o = String::from("#!ipxe\n");
    o += &format!("set srv {}\n", s.srv());
    o += &screen(s);
    // Met Secure Boot aan staat erbij wat dan niet kan starten; zoiets start ook nooit vanzelf
    let sb = s.sb.lock().unwrap().contains(peer);
    let off = |x: &Item| sb && not_secure(x);
    let label = |i: usize, x: &Item| -> String {
        let n = clean(&x.c.name);
        if is_nbxyz(&x.c) { return format!("{n}  (needs internet{})", if sb { " and Secure Boot off" } else { "" }); }
        if off(x) { return format!("{n}  (needs Secure Boot off)"); }
        match &x.st {
            St::Ready(r) => match &r.boot { Boot::San if one_efi(r) => n, Boot::Linux { sure: false, .. } => format!("{n}  (may not work over the network)"), Boot::San => format!("{n}  (whole ISO, older PCs only)"), _ => format!("{n}   ({})", need(x)) },
            St::Down(p) => format!("{n}  (server is downloading it: {:.0}%)", p * 100.0),
            _ if x.c.path.is_none() => format!("{n}  (server downloads it first, {})", gb(x.c.size)),
            _ => { let _ = i; n }
        }
    };
    o += ":top\nmenu FlashrNet\n";
    if !op.banner.trim().is_empty() { o += &format!("item --gap {}\nitem --gap\n", clean(op.banner.trim())); }
    let dt = default_for(s, peer, it.len()).filter(|d| !off(&it[d.0]));
    let def = dt.map(|x| x.0);
    if let Some(d) = def { o += &format!("item s{d} {}\n", label(d, &it[d])); }
    for f in op.favs.iter().filter(|f| **f < it.len() && Some(**f) != def) { o += &format!("item s{f} * {}\n", label(*f, &it[*f])); }
    if def.is_some() || !op.favs.is_empty() { o += "item --gap\n"; }
    for (k, t) in FOLDERS {
        let c = it.iter().filter(|x| x.c.folder == k).count();
        if c > 0 { o += &format!("item dir_{k} {t}  ({c})\n"); }
    }
    let upd = upd_host(&it).is_some();
    if upd { o += &format!("item dir_updates Updates  ({})\n", UPD_KINDS.len()); }
    o += "item --gap\nitem local Start this PC from its own disk\nitem reboot Restart this PC\n";
    match dt {
        Some((d, t)) if t > 0 => o += &format!("choose --default s{d} --timeout {} sel || goto top\n", t as u64 * 1000),
        _ => o += "choose sel || goto top\n",
    }
    o += "goto ${sel}\n:local\nexit 0\n:reboot\nreboot\n";
    for (k, t) in FOLDERS {
        if !it.iter().any(|x| x.c.folder == k) { continue; }
        o += &format!(":dir_{k}\nmenu {t}\n");
        for (i, x) in it.iter().enumerate().filter(|(_, x)| x.c.folder == k) { o += &format!("item s{i} {}\n", label(i, x)); }
        o += "item --gap\nitem top < Back\nchoose sel || goto top\ngoto ${sel}\n";
    }
    if upd {
        o += ":dir_updates\nmenu Updates\n";
        for (k, x) in UPD_KINDS.iter().enumerate() { o += &format!("item s{} {}\n", UPD_PICK + k, x.0); }
        o += "item --gap\nitem top < Back\nchoose sel || goto top\ngoto ${sel}\n";
    }
    let pin = clean(op.pin.trim());
    let ask = |i: usize| if !needs_code(s, &op, peer, i) { String::new() } else { format!("echo Enter the access code (any user name).\nlogin || goto top\niseq ${{password}} {pin} || goto badpin\n") };
    for i in (0..it.len()).chain(if upd { UPD_PICK..UPD_PICK + UPD_KINDS.len() } else { 0..0 }) { o += &format!(":s{i}\n{}chain --replace http://${{srv}}/boot/{i} || goto failed\n", ask(i)); }
    o += ":badpin\necho Wrong access code.\nsleep 2\ngoto top\n";
    o += ":failed\necho Starting failed. Press a key to go back to the menu.\nprompt\ngoto top\n";
    o
}

/// Vlak voor het starten: scherm terug naar de gewone stand (memtest tekende anders op een te klein stuk scherm).
const RESET: &str = "console ||\n";

/// Flashr-achtergrond en kleuren voor alles wat iPXE zelf op het scherm zet (tekstmenu, laden, meldingen).
fn screen(s: &Srv) -> String {
    let c = colours(s);
    let mut o = format!("console --x 1024 --y 768 --picture http://{}/bg.png --left 292 --right 58 --top 208 --bottom 150 || console --x 800 --y 600 || echo\n", s.srv());
    for (n, rgb) in [(0, &c.ink), (4, &c.sel), (7, &"FFFFFF".to_string()), (6, &c.mute), (2, &c.card), (1, &"D64545".to_string())] { o += &format!("colour --rgb 0x{rgb} {n} ||\n"); }
    for l in ["0 --background 9 0", "0 --background 9 1", "7 --background 4 2", "0 --background 9 3", "1 --background 9 5"] { o += &format!("cpair --foreground {l} ||\n"); }
    o
}

/// Kleuren van het gekozen uiterlijk (RRGGBB), uit theme.txt.
struct Colours { ink: String, mute: String, card: String, sel: String, track: String }
fn colours(s: &Srv) -> Colours {
    let txt = String::from_utf8_lossy(look(s).file("theme.txt").unwrap_or_default()).to_string();
    let get = |after: &str, other: &str| txt.split(after).nth(1).and_then(|x| x.split('#').nth(1)).and_then(|x| x.get(..6)).unwrap_or(other).to_string();
    Colours { ink: get("item_color = ", "0A1020"), mute: get("@VTOY_HOTKEY_TIP@", "566176"), card: get("desktop-color: ", "FFFFFF"), sel: get("text screen: sel ", "0B63E5"), track: get(" track ", "E8EDF4") }
}
/// Achtergrond van het tekstscherm in het gekozen uiterlijk; één keer omgezet en dan bewaard.
fn text_background(s: &Srv) -> std::sync::Arc<Vec<u8>> {
    static LAST: Mutex<Option<(String, std::sync::Arc<Vec<u8>>)>> = Mutex::new(None);
    let name = s.opts.lock().unwrap().look.clone();
    let mut last = LAST.lock().unwrap();
    if let Some((n, png)) = last.as_ref() { if *n == name { return png.clone(); } }
    let png = std::sync::Arc::new(crate::builder::look(&name).text_background(Some(&s.cfg.ip.to_string())).unwrap_or_else(|_| BG.to_vec()));
    *last = Some((name, png.clone()));
    png
}

/// Tekst van het wachtscherm. De balk bestaat uit tekens in dezelfde kleur als hun achtergrond, want iPXE kent alleen tekst.
fn wait_text(c: &Colours, name: &str, what: &str, pct: Option<u32>, ip: &str) -> String {
    let rgb = |h: &str| { let v = u32::from_str_radix(h, 16).unwrap_or(0); format!("{};{};{}", v >> 16, v >> 8 & 255, v & 255) };
    let line = |colour: &str, text: &str| format!("echo ${{esc:string}}[38;2;{}m{text}\n", rgb(colour));
    let block = |colour: &str, n: usize| if n == 0 { String::new() } else { format!("${{esc:string}}[38;2;{0}m${{esc:string}}[48;2;{0}m{1}", rgb(colour), "#".repeat(n)) };
    let bar = pct.map(|p| { let on = (p.min(100) as usize * WAIT_BAR + 50) / 100; format!("echo {}{}${{esc:string}}[49m\n", block(&c.sel, on), block(&c.track, WAIT_BAR - on)) }).unwrap_or_else(|| line(&c.ink, ""));
    format!("{}echo\n{}echo\n{bar}echo\n{}echo\n{}", line(&c.ink, name), line(&c.ink, what), line(&c.mute, "It starts by itself. Ctrl+C = back to the menu"),
        line(&c.mute, &format!("FlashrNet v{} on {ip}", NETBOOT.trim())))
}
const WAIT_BAR: usize = 72;

/// netboot.xyz is zelf een iPXE: die start rechtstreeks van hun site, een hele ISO via het netwerk blijft hangen.
fn is_nbxyz(c: &CItem) -> bool { c.icon.as_deref() == Some("netbootxyz") || c.name.to_lowercase().starts_with("netboot.xyz") }

/// Stand van het wachtscherm: 0-100 = downloaden, 101 = nakijken, None = klaar om te starten (of mislukt).
fn wait_step(st: &St) -> Option<u32> {
    match st { St::Down(p) => Some((p * 100.0).clamp(0.0, 100.0).round() as u32), St::Checking => Some(101), _ => None }
}

/// `old`: stand die deze pc al op het wachtscherm heeft staan.
fn boot_script(s: &Srv, n: usize, peer: &str, old: Option<u32>) -> String {
    let srv = s.srv();
    let back = format!(":back\nchain --replace http://{srv}/menu.ipxe\n");
    let fail = format!(":failed\necho\necho Starting failed. Press a key to go back to the menu.\nprompt\n{back}");
    // Eerste keer: het scherm opbouwen. Daarna alleen de tekst overschrijven (ANSI: wissen en/of naar linksboven),
    // want opnieuw opbouwen geeft op echte pc's elke keer een zwarte flits.
    let ansi = |code: &str| format!("set esc:hex 1b\ncpair --foreground 0 --background 9 0 ||\necho -n {code}\n");
    let col = colours(s);
    let ip = s.cfg.ip.to_string();
    let fresh = if old.is_some() { ansi("${esc:string}[2J${esc:string}[H") } else { screen(s) };
    // Losse scripts eerst uit het geheugen, die komen anders in de initrd.
    let clean_up = format!("imgfree autoexec.ipxe ||\n{fresh}");
    let (ag, mine) = (!again_disk(s, peer, n).is_empty(), again_here(s, peer, n));
    let mut it = s.items.lock().unwrap();
    if let Some(k) = upd_kind(n) {
        let Some(h) = upd_host(&it) else { return format!("#!ipxe\n{back}") };
        it[h].last = Instant::now();
        let St::Ready(r) = &it[h].st else { return format!("#!ipxe\n{back}") };
        let Boot::Windows { wim, bcd, sdi, .. } = &r.boot else { return format!("#!ipxe\n{back}") };
        forget_said(s, peer);
        drop_log(s, format!("{peer} starts Updates: {}", k.0));
        let id = who(s, peer); s.clients.lock().unwrap().remove(&id);
        s.ev(serde_json::json!({"ev":"boot","id":id,"mac":mac_of(s, peer),"ip":peer,"n":h,"name":format!("Updates: {}", k.0),"total":load_size(r)}));
        let more: String = ["winpeshl.ini", "flashr.cmd", "flashr-updates.ps1"].iter().map(|f| format!("initrd --name {f} http://{srv}/w/{n}/{f} {f} || goto failed\n")).collect();
        return format!("#!ipxe\n{clean_up}echo Starting Updates...\nkernel http://{srv}/wimboot gui || goto failed\n{more}\
initrd --name BCD http://{srv}/m/{h}/{bcd} BCD || goto failed\ninitrd --name boot.sdi http://{srv}/m/{h}/{sdi} boot.sdi || goto failed\ninitrd --name boot.wim http://{srv}/m/{h}/{wim} boot.wim || goto failed\n{RESET}boot || goto failed\n{fail}");
    }
    let Some(x) = it.get_mut(n) else { return format!("#!ipxe\n{back}") };
    x.last = Instant::now();
    let name = clean(&x.c.name);
    // Gekozen door de beheerder, of pas na het downloaden gebleken: zeggen wat er aan de hand is in plaats van een foutcode
    if not_secure(x) && s.sb.lock().unwrap().contains(peer) {
        s.log(format!("{peer}: {name} only starts with Secure Boot off"));
        return format!("#!ipxe\n{clean_up}{}", fail.replace("echo Starting failed.", &format!("echo {name} is not signed for Secure Boot.\necho To use it, turn Secure Boot off in the BIOS of this PC.\necho")));
    }
    if is_nbxyz(&x.c) {
        drop(it);
        s.log(format!("{peer} starts {name} straight from the internet"));
        seen(s, peer, Some(n), &name);
        return format!("#!ipxe\n{clean_up}echo Starting {name} from the internet...\niseq ${{platform}} efi || goto bios\n{RESET}\
chain --autofree http://boot.netboot.xyz/ipxe/netboot.xyz.efi || goto failed\ngoto back\n:bios\n{RESET}\
chain --autofree http://boot.netboot.xyz/ipxe/netboot.xyz.lkrn || goto failed\ngoto back\n{}",
            fail.replace("echo Starting failed.", "echo Starting failed. This needs internet."));
    }
    let same = old.is_some_and(|o| o <= 100);
    let wait = |step: u32, what: String| format!("#!ipxe\n{}set esc:hex 1b\necho -n ${{esc:string}}[?25l\n{}sleep 1 || goto back\ncpair --foreground 2 --background 9 0 ||\nchain --replace http://{srv}/boot/{n}/{step} || goto back\n{back}",
        if same && step <= 100 { ansi("${esc:string}[H${esc:string}[?25l") } else { fresh.clone() }, wait_text(&col, &name, &what, Some(step).filter(|p| *p <= 100), &ip));
    match &x.st {
        St::Ready(r) => {
            forget_said(s, peer);
            drop_log(s, format!("{peer} starts {}", x.c.name));
            let id = who(s, peer);
            s.clients.lock().unwrap().remove(&id);
            s.ev(serde_json::json!({"ev":"boot","id":id,"mac":mac_of(s, peer),"ip":peer,"n":n,"name":x.c.name,"total":load_size(r)}));
            // De keuze voor alleen deze keer is nu gebruikt
            if s.opts.lock().unwrap().once.remove(&id).is_some_and(|k| { s.used.lock().unwrap().insert(id.clone(), k); true }) { s.ev(serde_json::json!({"ev":"once","id":id})); }
            // Kan de andere pc de ISO zelf aankoppelen, dan niet via iPXE: Windows start dan minuten later
            let own = match &r.boot { Boot::Windows { .. } => true, Boot::WinPe { .. } => r.shell.is_some(), _ => false } && !s.slow.lock().unwrap().contains(&n);
            let disc = if own { String::new() } else { crate::iscsi::hook(&ip, s.cfg.port, n) };
            // Zonder netwerkdriver vraagt Windows geen adres aan: dan staat in het logboek waarom het stil blijft
            if let (true, Boot::Windows { .. } | Boot::WinPe { .. }, Some(mac)) = (s.cfg.direct, &r.boot, mac_of(s, peer)) {
                s.silent.lock().unwrap().insert(mac, Instant::now());
            }
            let lan: String = lan_files(s).iter().map(|f| format!("initrd --name {f} http://{srv}/w/{n}/{f} {f} || goto failed\n")).collect();
            match &r.boot {
                // Memtest86+ en dergelijke: de ISO is niet meer dan één UEFI-programma, dat start rechtstreeks.
                Boot::San if one_efi(r) => format!("#!ipxe\n{clean_up}echo Starting {name}...\niseq ${{platform}} efi || goto bios\n{RESET}\
chain --autofree http://{srv}/m/{n}/EFI/BOOT/BOOTX64.EFI || goto failed\ngoto back\n:bios\nkernel http://{srv}/m/{n}/EFI/BOOT/BOOTX64.EFI || goto san\n{RESET}boot ||\n:san\nimgfree ||\nsanboot --no-describe http://{srv}/f/{n}.iso || goto failed\n{fail}"),
                Boot::San => format!("#!ipxe\n{clean_up}echo Starting {name} as a whole ISO...\n{RESET}sanboot --no-describe http://{srv}/f/{n}.iso || goto failed\n{fail}"),
                Boot::Linux { kernel, initrds, args, .. } => {
                    let il: String = (1..=initrds.len()).map(|j| format!(" initrd=i{j}")).collect();
                    let mut o = format!("#!ipxe\n{clean_up}echo Starting {name}...\nkernel http://{srv}/m/{n}{kernel}{il} {args} || goto failed\n");
                    for (j, x) in initrds.iter().enumerate() { o += &format!("initrd --name i{} http://{srv}/m/{n}{x} || goto failed\n", j + 1); }
                    // Secure Boot: de kernel start alleen via de ondertekende shim uit de ISO zelf.
                    let sb = s.sb.lock().unwrap().contains(peer);
                    if sb { o += &format!("shim http://{srv}/m/{n}/EFI/BOOT/BOOTX64.EFI || goto failed\n"); }
                    let fail = if sb { fail.replace("echo Starting failed.", "echo Starting failed. Secure Boot is on, that can be the reason.") } else { fail.clone() };
                    o + RESET + "boot || goto failed\n" + &fail
                }
                Boot::WinPe { wim, bcd, sdi, .. } => { let files: &[&str] = match (&r.shell, &r.extra) { (None, _) => &[], (_, None) => &["winpeshl.ini", "flashr.cmd", "flashriso.exe", "flashr.ps1"], _ => &["winpeshl.ini", "flashr.cmd", "flashriso.exe", "flashr.ps1", "flashr.zip"] };
                    let more: String = files.iter().map(|f| format!("initrd --name {f} http://{srv}/w/{n}/{f} {f} || goto failed\n")).collect();
                    format!("#!ipxe\n{clean_up}echo Starting {name}...\n{disc}kernel http://{srv}/wimboot gui || goto failed\n{more}{lan}\
initrd --name BCD http://{srv}/m/{n}/{bcd} BCD || goto failed\ninitrd --name boot.sdi http://{srv}/m/{n}/{sdi} boot.sdi || goto failed\ninitrd --name boot.wim http://{srv}/m/{n}/{wim} boot.wim || goto failed\n{RESET}boot || goto failed\n{fail}") }
                Boot::Windows { wim, bcd, sdi, .. } => { let mut upd = String::new();
                    if ag || updates_on(s, &name) || mine { upd += &format!("initrd --name flashr.xml http://{srv}/w/{n}/flashr.xml flashr.xml || goto failed\n"); }
                    if ag { for d in 0..AGAIN_DISKS { upd += &format!("initrd --name flashr-d{d}.xml http://{srv}/w/{n}/flashr-d{d}.xml flashr-d{d}.xml || goto failed\n"); } }
                    format!("#!ipxe\n{clean_up}echo Starting {name} (Windows Setup)...\n{disc}kernel http://{srv}/wimboot gui || goto failed\n{lan}{upd}\
initrd --name winpeshl.ini http://{srv}/w/{n}/winpeshl.ini winpeshl.ini || goto failed\ninitrd --name flashr.cmd http://{srv}/w/{n}/flashr.cmd flashr.cmd || goto failed\ninitrd --name flashriso.exe http://{srv}/w/{n}/flashriso.exe flashriso.exe || goto failed\n\
initrd --name BCD http://{srv}/m/{n}/{bcd} BCD || goto failed\ninitrd --name boot.sdi http://{srv}/m/{n}/{sdi} boot.sdi || goto failed\ninitrd --name boot.wim http://{srv}/m/{n}/{wim} boot.wim || goto failed\n{RESET}boot || goto failed\n{fail}") }
            }
        }
        St::Checking => wait(101, "The Flashr server is checking the download...".into()),
        St::Down(_) => { let step = wait_step(&x.st).unwrap_or(0); drop(it); seen(s, peer, Some(n), &name); wait(step, format!("The Flashr server is downloading it: {step}%")) }
        St::Failed(m) => {
            let m = clean(m);
            x.st = St::Missing;
            format!("#!ipxe\n{fresh}echo The Flashr server could not download {name}:\necho {m}\necho Press a key to go back to the menu.\nprompt\n{back}")
        }
        St::Missing => {
            x.st = St::Down(0.0);
            drop(it);
            s.log(format!("{peer} asks for {}: downloading it first", name));
            s.ev(serde_json::json!({"ev":"need","n":n}));
            seen(s, peer, Some(n), &name);
            wait(0, "The Flashr server is downloading it: 0%".into())
        }
    }
}

/// Pc meteen tonen in de app (ook als hij nog in het menu zit of op een download wacht).
fn seen(s: &Srv, peer: &str, n: Option<usize>, name: &str) {
    s.ev(serde_json::json!({"ev":"client","id":who(s, peer),"mac":mac_of(s, peer),"ip":peer,"n":n,"name":name,"bytes":0,"file":"","step":if n.is_some() { "get" } else { "menu" }}));
}

/// Een nieuwe start: wat deze pc de vorige keer meldde mag nu weer in het logboek.
fn forget_said(s: &Srv, peer: &str) { s.online.lock().unwrap().retain(|k| !k.starts_with(&format!("{peer} said "))); }
fn drop_log(s: &Srv, m: String) {
    // Niet loggen onder de items-lock vandaan: stdout is apart, dus dit mag.
    s.ev(serde_json::json!({"ev":"log","msg":m}));
}

// ---------- Grafisch menu (GRUB met het Flashr-thema van de stick) ----------

/// Eerste script voor iPXE: heeft deze pc net iets gekozen in het grafische menu, dan dat starten;
/// anders het grafische menu laden (lukt dat niet: het tekstmenu).
/// --autofree: anders blijft GRUB als los bestand in iPXE staan en plakt die het voor de initrd (kernel panic).
fn first_script(s: &Srv, peer: &str) -> String {
    let t = first_step(s, peer);
    // Eén keer per pc: merk, model en serienummer uit de BIOS. Lenovo zet de gewone naam bij "version".
    if s.hw.lock().unwrap().contains(&who(s, peer)) { return t; }
    let ask = format!("#!ipxe\nimgfetch --name hw http://{}/hw/m=${{manufacturer:uristring}}/p=${{product:uristring}}/v=${{smbios/1.6.0:uristring}}/s=${{serial:uristring}} ||\nimgfree hw ||\n", s.srv());
    t.replacen("#!ipxe\n", &ask, 1)
}

/// Eén tekst uit de BIOS, precies zoals die er staat. Plaatshouders die fabrikanten laten staan tellen niet.
fn bios_text(p: &str, k: &str) -> String {
    let v = p.split('/').find_map(|x| x.strip_prefix(k)).unwrap_or("");
    let v = pct_decode(v).chars().filter(|c| !c.is_control()).take(60).collect::<String>().trim().to_string();
    let l = v.to_ascii_lowercase();
    if ["to be filled", "o.e.m", "default string", "system product", "system manufacturer", "system version", "system serial", "not specified", "not applicable", "invalid"].iter().any(|b| l.contains(b)) || l == "none" || l == "n/a" || l.chars().all(|c| "0-. ".contains(c)) { String::new() } else { v }
}

/// De hash is base64, onderweg met - en _ omdat het in een adres staat.
fn autopilot_hash(p: &str) -> Option<String> {
    let h = p.split('/').find_map(|x| x.strip_prefix("h="))?.replace('-', "+").replace('_', "/");
    (h.len() >= 1000 && h.len() % 4 == 0 && h.trim_end_matches('=').bytes().all(|c| c.is_ascii_alphanumeric() || c == b'+' || c == b'/')).then_some(h)
}

/// Wat een pc over zichzelf vertelt: (merk, model, serienummer).
fn hardware(p: &str) -> (String, String, String) {
    let get = |k: &str| bios_text(p, k);
    let (mut maker, product, version) = (get("m="), get("p="), get("v="));
    for (a, b) in [("lenovo", "Lenovo"), ("hewlett", "HP"), ("hp", "HP"), ("dell", "Dell"), ("asus", "ASUS"), ("acer", "Acer"), ("micro-star", "MSI"), ("microsoft", "Microsoft"), ("gigabyte", "Gigabyte")] { if maker.to_ascii_lowercase().starts_with(a) { maker = b.into(); break; } }
    let model = if maker == "Lenovo" && version.len() > 3 { version } else { product };
    let model = if !maker.is_empty() && model.to_lowercase().starts_with(&format!("{} ", maker.to_lowercase())) { model[maker.len() + 1..].to_string() } else { model };
    (maker, model, get("s="))
}

fn first_step(s: &Srv, peer: &str) -> String {
    let srv = s.srv();
    if is_blocked(s, peer) { return BLOCKED.into(); }
    if let Some(t) = again_script(s, peer) { return t; }
    if must_wait(s, peer) && !s.opts.lock().unwrap().paused { return format!("#!ipxe\nchain --replace http://{srv}/hold/0 || exit 1\n"); }
    if let Some(t) = pick_script(s, peer) { return t; }
    if s.opts.lock().unwrap().paused { return PAUSED.into(); }
    seen(s, peer, None, "");
    // Secure Boot aan: GRUB is niet ondertekend, dus meteen het tekstmenu.
    if s.sb.lock().unwrap().contains(peer) { return format!("#!ipxe\nchain --replace http://{srv}/menu.ipxe\n"); }
    // Faalde het grafische menu op deze pc (terug bij het begin zonder keuze)? Dan voortaan het tekstmenu.
    // Stond het menu al op het scherm, dan herstartte iemand de pc waarschijnlijk zelf: dat telt de eerste keer niet
    // als mislukt. De tweede keer wel, want GRUB kan ook na het eerste icoon nog vastlopen.
    let back = s.gtry.lock().unwrap().remove(peer).map(|t| t.elapsed() < Duration::from_secs(300)).unwrap_or(false);
    let shown = s.gstage.lock().unwrap().get(peer) == Some(&"menu on screen");
    let failed = back && !s.gok.lock().unwrap().contains(peer) && (!shown || !s.gshown.lock().unwrap().insert(peer.to_string()));
    let style = { let id = who(s, peer); of_pc(&s.opts.lock().unwrap().styles, &id, peer).cloned().unwrap_or_default() };
    if failed {
        let stage = s.gstage.lock().unwrap().get(peer).copied().unwrap_or("GRUB not started");
        let n = { let mut g = s.gfail.lock().unwrap(); let e = g.entry(peer.to_string()).or_insert(0); *e = e.saturating_add(1); *e };
        // GRUB haalde het menu nooit op: een andere schermstand helpt dan niet, dus meteen het tekstmenu.
        let n = if stage == GRUB_SENT { 2 } else { n };
        let next = if style == "gfx" || n == 1 { ". Trying again with a safe screen mode" } else { ". It gets the simple text menu" };
        s.log(format!("{peer}: the graphical menu did not work on this PC (last step: {stage}){next}"));
        if style != "gfx" && n >= 2 { s.textonly.lock().unwrap().insert(peer.to_string()); }
    }
    s.gstage.lock().unwrap().remove(peer);
    if style == "text" || (style != "gfx" && s.textonly.lock().unwrap().contains(peer)) { return format!("#!ipxe\nchain --replace http://{srv}/menu.ipxe\n"); }
    let ip = srv.split(':').next().unwrap_or("");
    format!("#!ipxe\nprompt --key t --timeout 3000 Flashr: starting the graphical menu. Press T for the simple text menu. && goto text ||\niseq ${{platform}} efi || goto bios\nchain --autofree http://{srv}/grub/menu.efi ||\nisset ${{efi/FlashrPick:string}} && chain --replace http://{srv}/after/${{efi/FlashrPick:string}} ||\nchain --replace http://{srv}/after.ipxe\n:text\nchain --replace http://{srv}/menu.ipxe\n:bios\niseq ${{platform}} pcbios && set netX.dhcp/next-server {ip} ; iseq ${{platform}} pcbios && set netX/next-server {ip} ; iseq ${{platform}} pcbios && chain --replace http://{srv}/grub/core.0 ||\nchain --replace http://{srv}/menu.ipxe\n")
}

/// Keuze die deze pc net in het grafische menu maakte (max 3 min oud).
fn pick_script(s: &Srv, peer: &str) -> Option<String> {
    let srv = s.srv();
    let (n, _) = s.picks.lock().unwrap().remove(peer).filter(|(_, t)| t.elapsed() < Duration::from_secs(180))?;
    if n == usize::MAX { return Some("#!ipxe\nexit\n".into()); }
    Some(format!("#!ipxe\nchain --replace http://{srv}/boot/{n}\n"))
}

/// Na het grafische menu (UEFI): de keuze starten, of anders het tekstmenu.
fn after_script(s: &Srv, peer: &str, pick: Option<&str>) -> String {
    s.gtry.lock().unwrap().remove(peer);
    let srv = s.srv();
    let Some(pick) = pick else {
        s.log(format!("{peer}: the graphical menu closed without a choice, showing the simple text menu"));
        return format!("#!ipxe\nchain --replace http://{srv}/menu.ipxe\n");
    };
    s.gok.lock().unwrap().insert(peer.to_string());
    match pick {
        "local" => "#!ipxe\nexit\n".into(),
        "restart" => "#!ipxe\nreboot\n".into(),
        n => match n.parse::<usize>() { Ok(n) => format!("#!ipxe\nchain --replace http://{srv}/boot/{n}\n"), Err(_) => format!("#!ipxe\nchain --replace http://{srv}/menu.ipxe\n") },
    }
}

/// Eén bestand in een tar-archief (ustar), zoals GRUB het leest.
fn tar_add(out: &mut Vec<u8>, name: &str, data: &[u8]) {
    let mut h = [0u8; 512];
    h[..name.len().min(100)].copy_from_slice(&name.as_bytes()[..name.len().min(100)]);
    h[100..108].copy_from_slice(b"0000644\0"); h[108..116].copy_from_slice(b"0000000\0"); h[116..124].copy_from_slice(b"0000000\0");
    h[124..136].copy_from_slice(format!("{:011o}\0", data.len()).as_bytes());
    h[136..148].copy_from_slice(b"00000000000\0");
    h[148..156].copy_from_slice(b"        "); h[156] = b'0';
    h[257..265].copy_from_slice(b"ustar\x0000");
    let sum: u32 = h.iter().map(|b| *b as u32).sum();
    h[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
    out.extend_from_slice(&h);
    out.extend_from_slice(data);
    out.resize(out.len().div_ceil(512) * 512, 0);
}

/// Zet het archief op de gereserveerde plek in GRUB. None als het niet past.
fn fill_menu(room: &[u8], tar: &[u8]) -> Option<Vec<u8>> {
    const MARK: &[u8] = b"FLASHRMENUDISK__";
    let i = room.windows(MARK.len()).position(|w| w == MARK)?;
    let space = MARK.len() + room[i + MARK.len()..].iter().take_while(|b| **b == 0).count().min((4 << 20) - MARK.len());
    if tar.len() + 1024 > space { return None; }
    let mut o = room.to_vec();
    o[i..i + MARK.len()].fill(0);
    o[i..i + tar.len()].copy_from_slice(tar);
    Some(o)
}

/// Het hele grafische menu voor UEFI in één bestand: iPXE haalt het op, GRUB hoeft zelf het netwerk niet op.
/// (GRUB liep op echte laptops vast zodra het de netwerkkaart van iPXE wilde overnemen.)
fn grub_efi(s: &Srv, peer: &str) -> Option<Vec<u8>> {
    let mut room = vec![];
    flate2::read::GzDecoder::new(GRUB_MENU).read_to_end(&mut room).ok()?;
    let lk = look(s);
    let cfg = grub_menu(s, peer, true);
    let mut files: Vec<(String, Vec<u8>)> = vec![("menu.cfg".into(), cfg.clone().into_bytes())];
    for f in crate::builder::THEME.files() {
        let Some(n) = f.path().file_name().map(|n| n.to_string_lossy().to_string()) else { continue };
        if n.starts_with("background.") || n.ends_with(".webp") { continue; }
        let Some(d) = lk.file(&n) else { continue };
        files.push((format!("theme/{n}"), if n == "theme.txt" { net_theme(s, peer, &String::from_utf8_lossy(d)).into_bytes() } else { d.to_vec() }));
    }
    if safe_gfx(s, peer) { for (f, d) in SAFE_FONTS { files.push((format!("theme/nb/{f}"), d.to_vec())); } }
    let icons: std::collections::BTreeSet<&str> = cfg.split("--class ").skip(1).filter_map(|x| x.split_whitespace().next()).collect();
    for i in icons { if let Some(d) = lk.file(&format!("icons/{i}.png")) { files.push((format!("theme/icons/{i}.png"), d.to_vec())); } }
    let pack = |bg: &[u8]| { let mut t = vec![]; for (n, d) in &files { tar_add(&mut t, n, d); } tar_add(&mut t, "theme/background.png", bg); t };
    let plain = look(s).base.get_file("background.png").map(|f| f.contents()).unwrap_or_default();
    fill_menu(&room, &pack(net_background(s))).or_else(|| fill_menu(&room, &pack(plain)))
}

const PAUSED: &str = "#!ipxe\necho\necho FlashrNet is paused by the admin.\necho This PC starts from its own disk in 10 seconds.\nsleep 10\nexit\n";

/// Wat de beheerder voor deze pc koos: de volgende start, anders zijn vaste keuze.
fn chosen(s: &Srv, op: &Opts, peer: &str) -> Option<usize> { let id = who(s, peer); of_pc(&op.once, &id, peer).or_else(|| of_pc(&op.autos, &id, peer)).copied() }

/// Vraagt dit item op deze pc om de toegangscode? Wat de beheerder zelf voor die pc klaarzette start zonder.
fn needs_code(s: &Srv, op: &Opts, peer: &str, n: usize) -> bool {
    !op.pin.trim().is_empty() && (op.locks.is_empty() || op.locks.contains(&n)) && chosen(s, op, peer) != Some(n)
}

/// Hoeveel een pc ongeveer laadt voordat het systeem draait. 0 = onbekend.
fn load_size(r: &Ready) -> u64 {
    let one = |p: &str| match &r.boot {
        #[cfg(target_os = "linux")]
        Boot::Windows { root, .. } | Boot::WinPe { root: Some(root), .. } => lx::find_ci(root, p).and_then(|f| std::fs::metadata(f).ok()).map(|m| m.len()).unwrap_or(0),
        #[cfg(not(target_os = "linux"))]
        Boot::Windows { root, .. } | Boot::WinPe { root: Some(root), .. } => std::fs::metadata(format!("{root}{}", p.replace('/', "\\"))).map(|m| m.len()).unwrap_or(0),
        _ => r.idx.as_ref().and_then(|i| i.ext(p)).map(|e| e.iter().map(|x| x.1).sum()).unwrap_or(0),
    };
    match &r.boot {
        Boot::Linux { kernel, initrds, args, .. } => {
            // Deze halen daarna de hele ISO op
            let iso = args.contains(" url=") || args.contains("root=live:");
            if !iso && (args.contains("fetch=") || args.contains("archiso_http_srv=") || args.contains("inst.repo=")) { return 0; }
            one(kernel) + initrds.iter().map(|i| one(i)).sum::<u64>() + if iso { r.size } else { 0 }
        }
        Boot::Windows { wim, bcd, sdi, .. } | Boot::WinPe { wim, bcd, sdi, .. } => one(wim) + one(bcd) + one(sdi),
        Boot::San => 0,
    }
}

/// Standaardkeuze voor deze pc: eigen keuze, anders die van de server.
fn default_for(s: &Srv, peer: &str, len: usize) -> Option<(usize, u32)> {
    let op = s.opts.lock().unwrap().clone();
    if let Some(n) = chosen(s, &op, peer).filter(|n| *n < len) { return Some((n, 5)); }
    s.cfg.default.filter(|d| *d < len).map(|d| (d, s.cfg.timeout))
}

fn look(s: &Srv) -> crate::builder::Look { crate::builder::look(&s.opts.lock().unwrap().look) }
/// Achtergrond van het netwerkmenu.
fn net_background(s: &Srv) -> &'static [u8] { look(s).file("background.png").unwrap_or_default() }
fn safe_gfx(s: &Srv, peer: &str) -> bool { s.gfail.lock().unwrap().get(peer).copied().unwrap_or(0) > 0 }

/// Rechtsonder: "FlashrNet" op pill.png (vlak met icoon, 180x40, veilige stand 126x28, zie tools/build_theme.py) met het adres ernaast.
/// GRUB kan een plaatje niet naast rechts uitgelijnde tekst zetten, dus de breedte van het adres wordt hier geteld.
fn net_badge(ip: &str, ink: &str, safe: bool) -> String {
    let (one, dot, digit, w, h, gap, font) = if safe { (7, 5, 11, 126, 28, 10, 16) } else { (10, 8, 16, 180, 40, 14, 24) };
    let text: i32 = ip.chars().map(|c| match c { '1' => one, '.' => dot, _ => digit }).sum();
    let (icon, lh) = if safe { (36, 22) } else { (50, 34) };
    let (left, top) = (text + gap + w, if safe { 5 } else { 4 });
    // GRUB tekent van achter naar voren: wat eerst staat, ligt bovenop. Dus de tekst vóór het vlak.
    format!("\n+ label {{ left = 94%-{} top = 87%+9 width = {} height = {lh} text = \"FlashrNet\" color = \"#FFFFFF\" font = \"Inter SemiBold Regular {font}\" align = \"left\" }}\n+ label {{ left = 94%-{text} top = 87%+9 width = {} height = {lh} text = \"{ip}\" color = \"{ink}\" font = \"Inter SemiBold Regular {font}\" align = \"left\" }}\n+ image {{ left = 94%-{left} top = 87%+{top} width = {w} height = {h} file = \"pill{}.png\" }}\n", left - icon, w - icon, text + 4, if safe { "-small" } else { "" })
}

/// Stickthema voor het netwerk: rechtsonder "FlashrNet" met versie en adres, en in de veilige schermstand kleiner.
fn net_theme(s: &Srv, peer: &str, txt: &str) -> String {
    let safe = safe_gfx(s, peer);
    let ink = txt.split("item_color = \"").nth(1).and_then(|x| x.split('"').next()).unwrap_or("#0A1020").to_string();
    let mut t = txt.replace("@VTOY_HOTKEY_TIP@", "Arrows: choose   Enter: start   Esc: back").replace("@VTOY_MEM_DISK@", "")
        .replace("@FLASHR_VERSION@", env!("CARGO_PKG_VERSION"))
        // Aftellen gaat naar rechtsboven in de kaart, want rechtsonder staat het adres
        .replace("left = 82% top = 88%+1", "left = 82% top = 16%+4");
    if safe {
        for (a, b) in [("Inter Regular 24", "Inter Regular 16"), ("Inter SemiBold Regular 24", "Inter SemiBold Regular 16"), ("Inter Regular 18", "Inter Regular 13"),
            ("item_height = 74", "item_height = 44"), ("item_spacing = 10", "item_spacing = 6"),
            ("icon_width = 52", "icon_width = 30"), ("icon_height = 52", "icon_height = 30"), ("item_icon_space = 22", "item_icon_space = 12"), ("height = 34", "height = 22")] {
            t = t.replace(a, b);
        }
    }
    t += &net_badge(&s.cfg.ip.to_string(), &ink, safe);
    // Het netwerkmenu heeft geen tips per regel: vaste ondertitel op die plek
    let mute = look(s).mute;
    t + &format!("\n+ label {{ left = 28%+17 top = 16% width = 50% height = 30 text = \"Everything this Flashr server offers.\" color = \"{mute}\" font = \"Inter Regular {}\" align = \"left\" }}\n", if safe { 13 } else { 24 })
}

/// Grootte en geschat geheugen: Ubuntu, Fedora en Debian live laden (een deel van) de ISO in het RAM.
fn need(x: &Item) -> String {
    let (size, ram) = match &x.st {
        St::Ready(r) => (r.size, match &r.boot {
            Boot::Linux { args, .. } if args.contains(" url=") || args.contains("root=live:") => Some(r.size as f64 / 1073741824.0 + 1.5),
            Boot::Linux { args, .. } if args.contains("fetch=") || args.contains("archiso_http_srv=") => Some(r.size as f64 / 1073741824.0 + 1.0),
            Boot::Linux { args, .. } if args.contains("inst.repo=") => Some(3.0),
            Boot::Windows { .. } => Some(4.0),
            Boot::WinPe { .. } => Some(2.0),
            _ => None,
        }),
        _ => (x.c.size, None),
    };
    let mut o = if size > 0 { gb(size) } else { String::new() };
    if let Some(r) = ram { o += &format!("{}{} GB RAM", if o.is_empty() { "" } else { ", " }, r.ceil().max(2.0) as u64); }
    o
}

fn gq(t: &str) -> String { t.chars().filter(|c| !"\"\\$`'\n\r{}".contains(*c)).collect() }

/// Het menu voor GRUB. `efi`: alles staat in de memdisk en de keuze gaat via een EFI-variabele naar iPXE;
/// BIOS: GRUB haalt alles zelf over het netwerk op.
fn grub_menu(s: &Srv, peer: &str, efi: bool) -> String {
    let op = s.opts.lock().unwrap().clone();
    let it = s.items.lock().unwrap();
    let srv = s.srv();
    let icon = |x: &Item| -> String {
        let i = x.c.icon.clone().unwrap_or_default();
        if !i.is_empty() && crate::builder::THEME.get_file(format!("icons/{i}.png")).is_some() { i }
        else if x.c.folder == "Windows" { "win11".into() } else { "flashr-own".into() }
    };
    let dir = if efi { "(memdisk)" } else { "(http,$srv)/grub" };
    let mut o = if efi { "set root=memdisk\n".to_string() } else { format!("set srv={srv}\nexport srv\nset root=http,$srv\n") };
    o += &format!("insmod all_video\ninsmod gfxterm\ninsmod png\n");
    for f in crate::builder::THEME.files().filter(|f| f.path().extension().map(|e| e == "pf2").unwrap_or(false)) {
        o += &format!("loadfont {dir}/theme/{}\n", f.path().display());
    }
    // Mislukte het eerder op deze pc, dan een veilige schermstand (geen wissel naar hoge resolutie).
    let safe = safe_gfx(s, peer);
    if safe { for (f, _) in SAFE_FONTS { o += &format!("loadfont {dir}/theme/nb/{f}\n"); } }
    o += if safe { "set gfxmode=1024x768,800x600,auto\n" } else { "set gfxmode=1920x1080,1600x900,1366x768,1280x1024,1280x800,1024x768,auto\n" };
    o += "terminal_output gfxterm\n";
    if !efi { o += "cat (http,$srv)/grub/stage/gfx\n"; }
    o += &format!("set theme={dir}/theme/theme.txt\nexport theme\n");
    let dt = default_for(s, peer, it.len());
    match dt {
        Some((d, t)) if t > 0 => o += &format!("set default=pick{d}\nset timeout={t}\n"),
        _ => o += "set timeout=-1\n",
    }
    let pin = gq(op.pin.trim());
    let un = if pin.is_empty() { "" } else { " --unrestricted" };
    if !pin.is_empty() { o += &format!("set superusers=\"flashr\"\npassword flashr {pin}\nexport superusers\n"); }
    let go = |i: usize| if efi { format!("    flashrpick {i}\n    exit\n") } else { format!("    cat (http,$srv)/pick/{i}\n    linux16 (http,$srv)/ipxe.lkrn\n    boot\n") };
    let label = |x: &Item| -> String {
        let n = gq(&x.c.name);
        if is_nbxyz(&x.c) { return format!("{n}  (needs internet)"); }
        match &x.st {
            St::Ready(r) => match &r.boot { Boot::San if one_efi(r) => n, Boot::Linux { sure: false, .. } => format!("{n}  (may not work over the network)"), Boot::San => format!("{n}  (whole ISO, older PCs)"), _ => format!("{n}   ({})", need(x)) },
            St::Down(p) => format!("{n}  (downloading {:.0}%)", p * 100.0),
            _ if x.c.path.is_none() => format!("{n}  (downloads first, {})", gb(x.c.size)),
            _ => n,
        }
    };
    let entry = |i: usize, x: &Item, ind: &str| format!("{ind}menuentry \"{}\" --class {} --id pick{i}{} {{\n{}{ind}}}\n", label(x), icon(x), if pin.is_empty() || needs_code(s, &op, peer, i) { "" } else { un }, go(i));
    if !op.banner.trim().is_empty() { o += &format!("menuentry \"{}\" --class flashr-own{un} {{ true }}\n", gq(op.banner.trim())); }
    let def = dt.map(|x| x.0);
    if let Some(d) = def { o += &entry(d, &it[d], ""); }
    for f in op.favs.iter().filter(|f| **f < it.len() && Some(**f) != def) { o += &entry(*f, &it[*f], "").replacen(&format!("--id pick{f}"), &format!("--id fav{f}"), 1); }
    for (k, t) in FOLDERS {
        let list: Vec<(usize, &Item)> = it.iter().enumerate().filter(|(_, x)| x.c.folder == k).collect();
        if list.is_empty() { continue; }
        let fic = match k { "Windows" => "folder-windows", "Server" => "folder-server", "Tools" => "folder-tools", "Linux" => "folder-linux", _ => "folder-own" };
        o += &format!("submenu \"{t}  ({})\" --class {fic}{un} {{\n", list.len());
        let mut done = std::collections::HashSet::new();
        for (i, x) in &list {
            match &x.c.family {
                Some(f) if list.iter().filter(|(_, y)| y.c.family.as_ref() == Some(f)).count() > 1 => {
                    if !done.insert(f.clone()) { continue; }
                    let fam: Vec<&(usize, &Item)> = list.iter().filter(|(_, y)| y.c.family.as_ref() == Some(f)).collect();
                    o += &format!("  submenu \"{}  ({})\" --class {}{un} {{\n", gq(f), fam.len(), icon(x));
                    for (j, y) in fam { o += &entry(*j, y, "    "); }
                    o += "  }\n";
                }
                _ => o += &entry(*i, x, "  "),
            }
        }
        o += "}\n";
    }
    if upd_host(&it).is_some() {
        o += &format!("submenu \"Updates  ({})\" --class folder-updates{un} {{\n", UPD_KINDS.len());
        for (k, x) in UPD_KINDS.iter().enumerate() { let i = UPD_PICK + k; o += &format!("  menuentry \"{}\" --class {} --id pick{i}{} {{\n{}  }}\n", x.0, x.2, if pin.is_empty() || needs_code(s, &op, peer, i) { "" } else { un }, go(i)); }
        o += "}\n";
    }
    let (local, restart) = if efi { ("flashrpick local; exit", "flashrpick restart; exit") } else { ("exit", "cat (http,$srv)/pick/restart; reboot") };
    o += &format!("menuentry \"Start this PC from its own disk\" --class vtoyret --unrestricted {{ {local} }}\nmenuentry \"Restart this PC\" --class vtoyret --unrestricted {{ {restart} }}\n");
    o
}


// ---------- Windows op een Linux-server: ISO koppelen + eigen Samba ----------

#[cfg(target_os = "linux")]
mod lx {
    use super::*;
    use std::process::Command;
    const BASE: &str = "/run/flashr-netboot";
    static SMBD: Mutex<Option<std::process::Child>> = Mutex::new(None);
    static SHARES: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
    static USER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

    fn run(c: &str, a: &[&str]) -> Result<String, String> {
        let o = Command::new(c).args(a).output().map_err(|e| format!("{c}: {e}"))?;
        if o.status.success() { Ok(String::from_utf8_lossy(&o.stdout).to_string()) }
        else { Err(format!("{c}: {}", String::from_utf8_lossy(&o.stderr).lines().last().unwrap_or("failed"))) }
    }
    fn which(b: &str) -> Option<String> {
        ["/usr/sbin", "/usr/bin", "/sbin", "/bin", "/usr/local/sbin"].iter().map(|d| format!("{d}/{b}")).find(|p| std::path::Path::new(p).is_file())
    }

    /// Bestand in de gekoppelde ISO zoeken, hoofdletters maken niet uit (UDF van Windows-ISO's).
    pub fn find_ci(root: &str, rel: &str) -> Option<String> {
        let mut cur = std::path::PathBuf::from(root);
        for part in rel.split(['/', '\\']).filter(|x| !x.is_empty()) {
            let direct = cur.join(part);
            if direct.exists() { cur = direct; continue; }
            let hit = std::fs::read_dir(&cur).ok()?.flatten().find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(part))?;
            cur = hit.path();
        }
        Some(cur.to_string_lossy().to_string())
    }

    /// Poort 445 openen of sluiten (firewalld of ufw).
    pub fn smb_port(on: bool) {
        if run("firewall-cmd", &["--state"]).is_ok() { let _ = run("firewall-cmd", &[if on { "--add-port=445/tcp" } else { "--remove-port=445/tcp" }]); }
        else if run("ufw", &["status"]).is_ok_and(|x| x.contains("Status: active")) { let _ = if on { run("ufw", &["allow", "445/tcp"]) } else { run("ufw", &["delete", "allow", "445/tcp"]) }; }
    }

    fn write_conf(s: &Srv) -> Result<String, String> {
        let d = format!("{BASE}/smb");
        for sub in ["private", "lock", "state", "cache", "pid", "log", "ncalrpc"] { std::fs::create_dir_all(format!("{d}/{sub}")).map_err(|e| e.to_string())?; }
        let mut c = format!("[global]\n server role = standalone server\n workgroup = WORKGROUP\n netbios name = FLASHR\n interfaces = {ip}\n bind interfaces only = yes\n smb ports = 445\n\
 security = user\n map to guest = never\n passdb backend = tdbsam:{d}/private/passdb.tdb\n private dir = {d}/private\n lock directory = {d}/lock\n state directory = {d}/state\n\
 cache directory = {d}/cache\n ncalrpc dir = {d}/ncalrpc\n pid directory = {d}/pid\n log file = {d}/log/%m.log\n max log size = 500\n load printers = no\n printing = bsd\n printcap name = /dev/null\n disable spoolss = yes\n\
 server min protocol = SMB2_02\n disable netbios = yes\n", ip = s.cfg.ip);
        for (name, path) in SHARES.lock().unwrap().iter() { c += &format!("[{name}]\n path = {path}\n read only = yes\n browseable = no\n valid users = flashrnet\n"); }
        let f = format!("{d}/smb.conf");
        std::fs::write(&f, c).map_err(|e| e.to_string())?;
        Ok(f)
    }

    fn ensure_user(s: &Srv, conf: &str) -> Result<(), String> {
        if USER.load(std::sync::atomic::Ordering::SeqCst) { return Ok(()); }
        if run("id", &["flashrnet"]).is_err() {
            let nologin = which("nologin").unwrap_or("/bin/false".into());
            run("useradd", &["--system", "--no-create-home", "--shell", &nologin, "flashrnet"])?;
        }
        let pw = format!("{0}\n{0}\n", s.smb_pass);
        let mut ch = Command::new(which("smbpasswd").ok_or("smbpasswd is missing (package samba)")?)
            .args(["-c", conf, "-s", "-a", "flashrnet"]).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::piped()).spawn().map_err(|e| e.to_string())?;
        ch.stdin.take().map(|mut i| i.write_all(pw.as_bytes()));
        let o = ch.wait_with_output().map_err(|e| e.to_string())?;
        if !o.status.success() { return Err(format!("smbpasswd: {}", String::from_utf8_lossy(&o.stderr).trim())); }
        USER.store(true, std::sync::atomic::Ordering::SeqCst);
        Ok(())
    }

    fn start_or_reload(s: &Srv, smbd: &str, conf: &str) -> Result<(), String> {
        let mut g = SMBD.lock().unwrap();
        if let Some(ch) = g.as_mut() {
            if ch.try_wait().ok().flatten().is_none() { let _ = run("kill", &["-HUP", &ch.id().to_string()]); return Ok(()); }
        }
        if std::net::TcpListener::bind((s.cfg.ip.as_str(), 445)).is_err() {
            return Err("Port 445 is in use by another file share on this PC (Samba). Stop it (systemctl stop smb smbd) and start the server again.".into());
        }
        let ch = Command::new(smbd).args(["--foreground", "--no-process-group", "-s", conf]).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().map_err(|e| format!("smbd: {e}"))?;
        *g = Some(ch);
        std::thread::sleep(Duration::from_millis(1500));
        if let Some(st) = g.as_mut().and_then(|c| c.try_wait().ok().flatten()) {
            *g = None;
            return Err(format!("The file share for Windows Setup stopped right away ({st}). Log: {BASE}/smb/log/smbd.log"));
        }
        drop(g);
        s.log("File share for Windows Setup started");
        Ok(())
    }

    fn share(s: &Srv, n: usize, mp: &str, smbd: &str) -> Result<(), String> {
        { let mut sh = SHARES.lock().unwrap(); let name = format!("flashrwin{n}"); sh.retain(|x| x.0 != name); sh.push((name, mp.to_string())); }
        let conf = write_conf(s)?;
        ensure_user(s, &conf)?;
        start_or_reload(s, smbd, &conf)?;
        smb_on(s);
        Ok(())
    }

    pub fn prepare(s: &Srv, n: usize, path: &str) -> Result<Boot, String> {
        let mp = format!("{BASE}/win{n}");
        std::fs::create_dir_all(&mp).map_err(|e| e.to_string())?;
        let _ = run("umount", &[&mp]);
        if run("mount", &["-t", "udf", "-o", "loop,ro", path, &mp]).is_err() {
            run("mount", &["-o", "loop,ro", path, &mp]).map_err(|e| format!("Could not open the ISO ({e})"))?;
        }
        s.mounted.lock().unwrap().push(mp.clone());
        let root = format!("{mp}/");
        let rel = |c: &[&str]| c.iter().find(|x| find_ci(&root, x).map(|p| std::path::Path::new(&p).is_file()).unwrap_or(false)).map(|x| x.to_string());
        let wim = rel(&["sources/boot.wim"]).ok_or("No sources/boot.wim: not a Windows installer")?;
        let bcd = rel(&["boot/bcd", "efi/microsoft/boot/bcd"]).ok_or("No BCD")?;
        let sdi = rel(&["boot/boot.sdi"]).ok_or("No boot.sdi")?;
        if rel(&["setup.exe"]).is_none() { return Ok(Boot::WinPe { root: Some(root), wim, bcd, sdi }); }
        // Setup krijgt de ISO als dvd-station. Staat Samba op deze pc, dan is een gedeelde map de reserve.
        if let Some(smbd) = which("smbd") {
            if let Err(e) = share(s, n, &mp, &smbd) { s.log(format!("No shared folder as a fallback for Windows Setup: {e}")); }
        }
        Ok(Boot::Windows { root, wim, bcd, sdi })
    }

    /// Resten van een vorige keer (bijv. na een stroomstoring) opruimen.
    pub fn stale() {
        if let Ok(rd) = std::fs::read_dir(BASE) {
            for e in rd.flatten() { let p = e.path(); let _ = run("umount", &[&p.to_string_lossy()]); }
        }
        let _ = std::fs::remove_dir_all(BASE);
        if run("id", &["flashrnet"]).is_ok() { let _ = run("userdel", &["flashrnet"]); }
    }

    pub fn cleanup(s: &Srv) {
        if let Some(mut ch) = SMBD.lock().unwrap().take() { let _ = ch.kill(); let _ = ch.wait(); }
        for mp in s.mounted.lock().unwrap().drain(..) { let _ = run("umount", &[&mp]); let _ = std::fs::remove_dir(&mp); }
        if USER.swap(false, std::sync::atomic::Ordering::SeqCst) { let _ = run("userdel", &["flashrnet"]); }
        let _ = std::fs::remove_dir_all(format!("{BASE}/smb"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn boot_file_warning_follows_address_change() {
        let e = || (Instant::now(), true);
        let mut m = HashMap::from([("192.168.1.88".to_string(), e())]);
        menu_loaded(&mut m, "192.168.1.44");
        assert!(m.is_empty());
        let mut m = HashMap::from([("a".to_string(), e()), ("b".to_string(), e())]);
        menu_loaded(&mut m, "c");
        assert_eq!(m.len(), 2);
        menu_loaded(&mut m, "a");
        assert!(m.contains_key("b") && m.len() == 1);
    }
    #[test]
    fn gives_addresses_without_router() {
        let me = Ipv4Addr::new(10, 42, 0, 1); let give = Ipv4Addr::new(10, 42, 0, 100);
        let mut p = vec![0u8; 240]; p[0] = 1; p[1] = 1; p[2] = 6; p[28] = 7;
        let o = |v: &[(u8, &[u8])]| v.iter().map(|(k, x)| (*k, x.to_vec())).collect::<HashMap<u8, Vec<u8>>>();
        let r = direct_reply(&p, &o(&[(53, &[1])]), me, give, Some("snponly.efi"), false).unwrap();
        let a = dhcp_opts(&r[240..]);
        assert_eq!((r[16..20].to_vec(), r[20..24].to_vec(), &a[&53][..], &a[&1][..]), (give.octets().to_vec(), me.octets().to_vec(), &[2u8][..], &[255u8, 255, 255, 0][..]));
        assert!(r[108..].starts_with(b"snponly.efi\0"));
        // Kiest hij een andere server, dan zwijgen; vraagt hij een ander adres, dan weigeren
        assert!(direct_reply(&p, &o(&[(53, &[3]), (54, &[1, 2, 3, 4])]), me, give, None, false).is_none());
        let kind = |r: Vec<u8>| dhcp_opts(&r[240..])[&53][0];
        assert_eq!(kind(direct_reply(&p, &o(&[(53, &[3]), (50, &[192, 168, 1, 9])]), me, give, None, false).unwrap()), 6);
        assert_eq!(kind(direct_reply(&p, &o(&[(53, &[3]), (50, &give.octets())]), me, give, None, false).unwrap()), 5);
        let mut l = vec![];
        for i in 0..150 { lease(&mut l, &i.to_string()); }
        assert_eq!(l.len(), 101);
        assert_eq!(lease(&mut l, "149"), lease(&mut l, "149"));
    }
    #[test]
    fn knows_who_signed_a_loader() {
        use crate::secure::by_microsoft;
        let shim = include_bytes!("../secureboot/debian/shimx64.efi");
        assert_eq!(by_microsoft(shim), Some(true));
        // Zonder handtekening, met een andere, en geen programma
        let mut own = shim.to_vec();
        let pe = u32::from_le_bytes(own[60..64].try_into().unwrap()) as usize + 24 + 112 + 32;
        let at = u32::from_le_bytes(own[pe..pe + 4].try_into().unwrap()) as usize;
        for b in &mut own[at..] { if *b == b'M' { *b = b'N'; } }
        assert_eq!(by_microsoft(&own), Some(false));
        own[pe..pe + 8].fill(0);
        assert_eq!(by_microsoft(&own), Some(false));
        assert_eq!((by_microsoft(b""), by_microsoft(b"MZ"), by_microsoft(&[0; 4096])), (None, None, None));
        // Een ISO met de lader alleen in het startdeel
        let mut iso = vec![0u8; 20 * 2048];
        iso[17 * 2048 + 7..17 * 2048 + 30].copy_from_slice(b"EL TORITO SPECIFICATION"); iso[17 * 2048 + 71] = 18;
        let t = 18 * 2048; iso[t + 32] = 0x88; iso[t + 64] = 0x91; iso[t + 65] = 0xef; iso[t + 96] = 0x88; iso[t + 104] = 19;
        iso.extend_from_slice(shim);
        let f = std::env::temp_dir().join(format!("flashr-signed-{}.iso", std::process::id())); let p = f.to_string_lossy().to_string();
        std::fs::write(&f, &iso).unwrap();
        assert!(starts_secure(&Boot::San, None, &p));
        std::fs::write(&f, &iso[..20 * 2048]).unwrap();
        assert!(!starts_secure(&Boot::San, None, &p));
        std::fs::remove_file(f).unwrap();
    }
    #[test]
    fn reads_what_a_pc_says_about_itself() {
        let h = |p: &str| { let (a, b, c) = hardware(p); format!("{a}|{b}|{c}") };
        assert_eq!(h("m=LENOVO/p=21XX0000MH/v=ThinkBook%2014%20G7/s=AB%2F12"), "Lenovo|ThinkBook 14 G7|AB/12");
        assert_eq!(h("m=Dell%20Inc./p=Latitude%205450/v=/s=X1"), "Dell|Latitude 5450|X1");
        assert_eq!(h("m=HP/p=HP%20EliteBook%20840/v=SBKPF/s="), "HP|EliteBook 840|");
        assert_eq!(h("m=ASUS/p=System%20Product%20Name/v=System%20Version/s=Default%20string"), "ASUS||");
        assert_eq!(h("nonsense"), "||");
        assert_eq!(bios_text("m=LENOVO/p=21XX0000MH/v=ThinkBook%2014", "p="), "21XX0000MH");
        let hash = "aB3-_z09".repeat(500);
        assert_eq!(autopilot_hash(&format!("m=X/p=Y/s=1/h={hash}")).unwrap(), "aB3+/z09".repeat(500));
        assert!(autopilot_hash("m=X/h=abcd").is_none() && autopilot_hash(&format!("h={}", "a\"b,".repeat(500))).is_none() && autopilot_hash("m=X").is_none());
        assert!(safe_rel("/hw/m=Dell%20Inc./p=Latitude%205450/v=/s=X1"));
    }

    #[test]
    fn osdcloud_folder_goes_along() {
        let d = std::env::temp_dir().join(format!("flashr-osd-{}", std::process::id()));
        std::fs::create_dir_all(d.join("osdcloud/Automate/sub")).unwrap();
        std::fs::write(d.join("osdcloud/Automate/Start-OSDCloudGUI.json"), b"{}").unwrap();
        std::fs::write(d.join("osdcloud/Automate/sub/a.txt"), b"a").unwrap();
        std::fs::File::create(d.join("osdcloud/big.wim")).unwrap().set_len(17 << 20).unwrap();
        let pe = |root| Boot::WinPe { root, wim: String::new(), bcd: String::new(), sdi: String::new() };
        let (z, n, skipped) = osdcloud_zip(&pe(Some(d.to_string_lossy().to_string())), None, "").unwrap();
        let mut a = zip::ZipArchive::new(std::io::Cursor::new(z)).unwrap();
        assert_eq!((n, skipped, a.len()), (2, 1, 2));
        assert!(a.by_name("OSDCloud/Automate/Start-OSDCloudGUI.json").is_ok());
        assert!(osdcloud_zip(&pe(Some(d.join("osdcloud").to_string_lossy().to_string())), None, "").is_none());
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn updates_cmd_is_whole() {
        let c = include_str!("../netboot/updates.cmd").replace("\r\n", "\n");
        assert!(c.is_ascii());
        for l in c.lines().filter_map(|l| l.split("goto ").nth(1)) { let n = l.split_whitespace().next().unwrap(); assert!(c.contains(&format!("\n:{n}\n")), "{n}"); }
        for (k, x) in UPD_KINDS.iter().enumerate() { assert_eq!(upd_kind(UPD_PICK + k).unwrap().1, x.1); assert!(crate::builder::THEME.get_file(format!("icons/{}.png", x.2)).is_some()); }
        assert!(upd_kind(0).is_none() && upd_kind(usize::MAX).is_none());
    }
    #[test]
    fn menu_fits_in_grub() {
        let mut room = vec![];
        flate2::read::GzDecoder::new(GRUB_MENU).read_to_end(&mut room).unwrap();
        let mut tar = vec![];
        tar_add(&mut tar, "menu.cfg", b"set timeout=-1\n");
        assert_eq!(tar.len(), 1024);
        let o = fill_menu(&room, &tar).unwrap();
        assert_eq!(o.len(), room.len());
        assert!(fill_menu(&room, &vec![1; 4 << 20]).is_none());
        // Elk uiterlijk moet passen, met alle iconen erbij
        let icons: usize = crate::builder::THEME.get_dir("icons").unwrap().files().map(|f| f.contents().len() + 1024).sum();
        for id in ["light", "dark"] {
            let bg = crate::builder::look(id).file("background.png").unwrap();
            assert!(bg.len() + icons + 300_000 < 4 << 20, "{id}: {} bytes", bg.len());
        }
    }
}
