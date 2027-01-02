//! Flashr-Client: de kleine Flashr op een laptop, die updates krijgt van FlashrNet.
//! Hier staat wat beide kanten delen (koppelen, berichten) en de kant van de server. De laptop zelf staat in agent.rs.
//!
//! Koppelen gaat met een code van zes cijfers die op beide schermen gelijk moet zijn. De code komt uit de sleutels van beide
//! kanten, en de laptop legt zijn sleutel vast voordat hij die van de server ziet: wie ertussen zit, krijgt dus een andere code.
//! Daarna draagt elk bericht een handtekening met de gedeelde sleutel. De server stuurt nooit een programma of opdrachtregel,
//! alleen wát er bijgewerkt moet worden; de laptop haalt het zelf bij de officiële bron.
use ring::{agreement, digest, hmac, rand::{SecureRandom, SystemRandom}, signature::{Ed25519KeyPair, KeyPair, UnparsedPublicKey, ED25519}};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{collections::HashMap, sync::Mutex, time::{Duration, Instant}};

use crate::{again::{About, Wipe}, apps::Has, pc::Pc};

/// Grootste bericht van een laptop.
pub const MAX: usize = 128 << 10;
/// Zoveel laptops kunnen tegelijk om een koppeling vragen.
const WAITING: usize = 40;

/// Wat een laptop moet doen. Alleen keuzes, nooit een bestand of opdracht.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Job {
    pub no: u64, pub drivers: bool, pub bios: bool,
    /// Programma's uit de officiële lijst van winget, op id.
    pub apps: Vec<App>,
    /// Ook bijwerken wat er al via Flashr op staat.
    pub update: bool,
    /// Deze laptop opnieuw inspoelen, en het tegenhouden daarvan.
    pub wipe: Option<Wipe>, pub stop: bool,
}
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct App { pub id: String, pub name: String }

/// Hoe het met een laptop gaat.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Report {
    pub pc: Pc,
    /// idle, look, drv, app, bios, power, restart, done. Bij opnieuw inspoelen: wipe (nog `at` seconden), wiping en kept (ging niet door, `name` zegt waarom).
    pub step: String,
    /// Waar hij mee bezig is: nummer `at` van `of`, met de naam.
    pub at: usize, pub of: usize, pub name: String,
    /// De BIOS-versie die klaarstaat of gevonden is.
    pub next: String,
    /// Wat niet lukte, met de reden.
    pub failed: Vec<String>,
    /// Nummer van de laatste opdracht die hij aannam.
    pub job: u64,
    pub checked: u64,
    /// Programma's op deze laptop waar het hier om gaat, met hun versie.
    pub apps: Vec<Has>,
    pub about: About,
}

#[derive(Serialize, Deserialize, Default, Debug)]
#[serde(default)]
pub struct Hello { pub id: String, pub name: String, /** Vastgelegde sleutel, zie boven. */ pub commit: String, pub pc: Pc, pub serial: String }
#[derive(Serialize, Deserialize, Default, Debug)]
pub struct Welcome { pub key: String, pub host: String, /** Handtekening van deze FlashrNet, zie `Me`. */ #[serde(default)] pub sig: String }
#[derive(Serialize, Deserialize, Default, Debug)]
pub struct Show { pub id: String, pub key: String }
/// Een bericht met handtekening. `n` loopt altijd op, dus een oud bericht telt niet nog eens.
#[derive(Serialize, Deserialize, Default, Debug)]
pub struct Signed { #[serde(default)] pub id: String, pub n: u64, pub body: String, pub mac: String }
/// Het antwoord aan een gekoppelde laptop.
#[derive(Serialize, Deserialize, Default, Debug, PartialEq)]
#[serde(default)]
pub struct Answer { pub job: Option<Job>, /** Code van Quick Assist, als de beheerder wil meekijken. */ pub help: String, pub host: String, /** Programma's die de gebruiker van de laptop zelf mag kiezen. */ pub offer: Vec<App>, /** Waarvan de beheerder wil weten of het er al op staat. */ pub look: Vec<App>, /** Herkenning van deze FlashrNet, om hem later terug te vinden. */ pub home: String }

// ---------- Sleutels ----------

pub fn random<const N: usize>() -> [u8; N] { let mut b = [0; N]; SystemRandom::new().fill(&mut b).expect("random"); b }
fn sha(parts: &[&[u8]]) -> Vec<u8> { let mut c = digest::Context::new(&digest::SHA256); for p in parts { c.update(p); } c.finish().as_ref().to_vec() }

/// Eén kant van het koppelen.
pub struct Half { secret: agreement::EphemeralPrivateKey, pub public: Vec<u8> }
impl Half {
    pub fn new() -> Half {
        let secret = agreement::EphemeralPrivateKey::generate(&agreement::X25519, &SystemRandom::new()).expect("random");
        let public = secret.compute_public_key().expect("key").as_ref().to_vec();
        Half { secret, public }
    }
    pub fn commit(&self) -> String { commit(&self.public) }
    /// De gedeelde sleutel en de code op het scherm.
    pub fn join(self, other: &[u8], laptop: bool) -> Option<(String, String)> {
        let me = self.public.clone();
        let (l, s) = if laptop { (&me[..], other) } else { (other, &me[..]) };
        let key = agreement::agree_ephemeral(self.secret, &agreement::UnparsedPublicKey::new(&agreement::X25519, other), |x| sha(&[b"flashr-client key 1", x, l, s])).ok()?;
        let c = sha(&[b"flashr-client code 1", l, s]);
        let n = u64::from_be_bytes(c[..8].try_into().ok()?) % 1_000_000;
        Some((hex::encode(key), format!("{:03} {:03}", n / 1000, n % 1000)))
    }
}
fn commit(public: &[u8]) -> String { hex::encode(sha(&[b"flashr-client commit 1", public])) }

/// `side`: "c" = van de laptop, "s" = van de server. Zo kan een bericht nooit als antwoord teruggestuurd worden.
fn bytes(side: &str, id: &str, n: u64, body: &str) -> Vec<u8> { format!("{side}|{id}|{n}|{body}").into_bytes() }
pub fn sign(key: &str, side: &str, id: &str, n: u64, body: &impl Serialize) -> Signed {
    let body = serde_json::to_string(body).unwrap_or_default();
    let k = hmac::Key::new(hmac::HMAC_SHA256, &hex::decode(key).unwrap_or_default());
    let mac = hex::encode(hmac::sign(&k, &bytes(side, id, n, &body)).as_ref());
    Signed { id: id.into(), n, body, mac }
}
pub fn open<T: DeserializeOwned>(key: &str, side: &str, id: &str, m: &Signed) -> Option<T> {
    let k = hex::decode(key).ok().filter(|k| k.len() == 32)?;
    hmac::verify(&hmac::Key::new(hmac::HMAC_SHA256, &k), &bytes(side, id, m.n, &m.body), &hex::decode(&m.mac).ok()?).ok()?;
    serde_json::from_str(&m.body).ok()
}

fn good_id(id: &str) -> bool { id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()) }
fn tidy(s: &str) -> String { s.chars().filter(|c| !c.is_control()).take(80).collect() }
/// Alleen namen die in de lijst van winget kunnen staan.
pub fn good_app(id: &str) -> bool { id.len() <= 128 && id.contains('.') && !id.contains("..") && id.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-+".contains(&b)) }

// ---------- Welke FlashrNet? ----------

/// Poort waar een laptop op het eigen netwerk vraagt waar zijn FlashrNet is.
pub const FIND: u16 = 47810;

/// De vaste sleutel van deze FlashrNet. De openbare helft (`home`) mag iedereen zien: die gaat mee met een Client die Flashr
/// zelf installeert. Zo'n laptop koppelt dus nooit met een andere server, en er staat geen geheim op de stick.
pub struct Me(Ed25519KeyPair);
impl Me {
    pub fn from(seed: &str) -> Option<Me> { Ed25519KeyPair::from_seed_unchecked(&hex::decode(seed.trim()).ok()?).ok().map(Me) }
    pub fn home(&self) -> String { hex::encode(self.0.public_key().as_ref()) }
    fn sign(&self, what: &str) -> String { hex::encode(self.0.sign(what.as_bytes()).as_ref()) }
    /// Antwoord op `question`; niets als het geen goede vraag is.
    pub fn here(&self, q: &[u8], port: u16) -> Option<String> {
        let n = std::str::from_utf8(q).ok()?.strip_prefix("FLASHR-CLIENT? ")?.get(..32).filter(|n| good_id(n))?;
        // De vraag is altijd groter dan het antwoord: zo is dit niet te misbruiken om anderen te bestoken
        (q.len() >= ASK).then(|| format!("FLASHR-CLIENT! {port} {}", self.sign(&format!("here|{n}|{port}"))))
    }
}
const ASK: usize = 200;
pub fn good_home(h: &str) -> bool { h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()) }
fn by(home: &str, what: &str, sig: &str) -> bool {
    good_home(home) && hex::decode(sig).is_ok_and(|s| UnparsedPublicKey::new(&ED25519, hex::decode(home).unwrap_or_default()).verify(what.as_bytes(), &s).is_ok())
}
pub fn question(n: &str) -> String { format!("{:<ASK$}", format!("FLASHR-CLIENT? {n}")) }
/// Poort van de server, als dit antwoord echt van `home` komt.
pub fn found(home: &str, n: &str, a: &[u8]) -> Option<u16> {
    let (port, sig) = std::str::from_utf8(a).ok()?.strip_prefix("FLASHR-CLIENT! ")?.split_once(' ')?;
    let port: u16 = port.parse().ok().filter(|p| *p > 0)?;
    by(home, &format!("here|{n}|{port}"), sig).then_some(port)
}
/// Is dit welkom van `home`? `commit` is wat de laptop net zelf stuurde, dus een oud antwoord past nooit.
pub fn from_home(home: &str, commit: &str, w: &Welcome) -> bool { by(home, &format!("welcome|{commit}|{}", w.key), &w.sig) }

/// Leest de vaste sleutel van deze pc, of maakt hem.
pub fn me(dir: &std::path::Path) -> Result<String, String> {
    let p = dir.join("flashrnet-key");
    if let Some(s) = std::fs::read_to_string(&p).ok().filter(|s| Me::from(s).is_some()) { return Ok(s.trim().into()); }
    let s = hex::encode(random::<32>()); let _ = std::fs::create_dir_all(dir);
    write_own(&p, s.as_bytes())?; Ok(s)
}
/// Schrijft een bestand dat alleen deze gebruiker mag lezen.
pub fn write_own(p: &std::path::Path, b: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let new = p.with_extension("new"); let mut o = std::fs::OpenOptions::new(); o.write(true).create(true).truncate(true);
    #[cfg(unix)]
    { use std::os::unix::fs::OpenOptionsExt; o.mode(0o600); }
    o.open(&new).and_then(|mut f| f.write_all(b)).and_then(|_| std::fs::rename(&new, p)).map_err(|e| e.to_string())
}

// ---------- De server ----------

/// Een gekoppelde laptop, zoals de app hem bewaart.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Paired { pub id: String, pub name: String, pub key: String, pub pc: Pc, /** Zo herkent Flashr een laptop die opnieuw ingespoeld is. */ pub serial: String }

struct Seat { serial: String, name: String, pc: Pc, key: String, paired: bool, code: String, commit: String, half: Option<Half>, last: Instant, n: u64, job: Option<Job>, help: String }

/// Alle laptops met de Client die de server kent.
pub struct Seats { all: Mutex<HashMap<String, Seat>>, host: String, pub me: Option<Me>, offer: Mutex<Vec<App>>, look: Mutex<Vec<App>> }

/// Wat de app over een laptop moet weten.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Seen { pub id: String, pub name: String, pub ip: String, /** Leeg = gekoppeld. */ pub code: String, pub pc: Pc, pub report: Option<Report> }

impl Seats {
    pub fn new(known: Vec<Paired>, host: String, me: Option<Me>) -> Seats {
        let all = known.into_iter().filter(|p| good_id(&p.id)).map(|p| (p.id, Seat { serial: p.serial, name: p.name, pc: p.pc, key: p.key, paired: true, code: String::new(), commit: String::new(), half: None, last: Instant::now(), n: 0, job: None, help: String::new() })).collect();
        Seats { all: Mutex::new(all), host, me, offer: Mutex::new(vec![]), look: Mutex::new(vec![]) }
    }
    /// Een bericht van een laptop: antwoord, en wat de app moet weten. Geen antwoord = niet geldig.
    pub fn post(&self, what: &str, body: &[u8], ip: &str) -> Option<(String, Option<Seen>)> {
        let mut all = self.all.lock().unwrap();
        match what {
            "hello" => {
                let h: Hello = serde_json::from_slice(body).ok()?;
                if !good_id(&h.id) || h.commit.len() != 64 { return None; }
                // Een gekoppelde laptop kan niet door een ander bericht losgemaakt worden
                if all.get(&h.id).is_some_and(|s| s.paired) { return None; }
                all.retain(|_, s| s.paired || s.last.elapsed() < Duration::from_secs(600));
                if all.values().filter(|s| !s.paired).count() >= WAITING && !all.contains_key(&h.id) { return None; }
                let half = Half::new(); let key = hex::encode(&half.public);
                let sig = self.me.as_ref().map(|m| m.sign(&format!("welcome|{}|{key}", h.commit))).unwrap_or_default();
                all.insert(h.id, Seat { serial: About { serial: h.serial, ..Default::default() }.clean().serial, name: tidy(&h.name), pc: clean(h.pc), key: String::new(), paired: false, code: String::new(), commit: h.commit, half: Some(half), last: Instant::now(), n: 0, job: None, help: String::new() });
                Some((serde_json::to_string(&Welcome { key, host: self.host.clone(), sig }).ok()?, None))
            }
            "show" => {
                let h: Show = serde_json::from_slice(body).ok()?;
                let s = all.get_mut(&h.id).filter(|s| !s.paired)?;
                let public = hex::decode(&h.key).ok()?;
                if commit(&public) != s.commit { return None; }
                let (key, code) = s.half.take()?.join(&public, false)?;
                s.key = key; s.code = code; s.last = Instant::now();
                Some(("{}".into(), Some(Seen { id: h.id.clone(), name: s.name.clone(), ip: ip.into(), code: s.code.clone(), pc: s.pc.clone(), report: None })))
            }
            "poll" => {
                let m: Signed = serde_json::from_slice(body).ok()?;
                let s = all.get_mut(&m.id).filter(|s| !s.key.is_empty())?;
                let mut r: Report = open(&s.key, "c", &m.id, &m)?;
                if m.n <= s.n { return None; }
                s.n = m.n; s.last = Instant::now();
                r.about = r.about.clean(); if !r.about.serial.is_empty() { s.serial = r.about.serial.clone(); }
                // Nog niet toegelaten: wachten
                if !s.paired { let seen = Seen { id: m.id.clone(), name: s.name.clone(), ip: ip.into(), code: s.code.clone(), pc: s.pc.clone(), report: None }; return Some(("{}".into(), Some(seen))); }
                r.pc = clean(r.pc); r.name = tidy(&r.name); r.next = tidy(&r.next); r.step = tidy(&r.step); r.failed.truncate(20); r.failed.iter_mut().for_each(|f| *f = f.chars().filter(|c| !c.is_control()).take(200).collect());
                r.apps.truncate(400); r.apps.retain(|a| good_app(&a.id));
                for a in &mut r.apps { for x in [&mut a.name, &mut a.version, &mut a.newest, &mut a.state, &mut a.why] { *x = tidy(x); } }
                s.pc = r.pc.clone();
                if s.job.as_ref().is_some_and(|j| j.no <= r.job) { s.job = None; }
                let a = Answer { job: s.job.clone(), help: std::mem::take(&mut s.help), host: self.host.clone(), offer: self.offer.lock().unwrap().clone(), look: self.look.lock().unwrap().clone(), home: self.me.as_ref().map(Me::home).unwrap_or_default() };
                let seen = Seen { id: m.id.clone(), name: s.name.clone(), ip: ip.into(), code: String::new(), pc: s.pc.clone(), report: Some(r) };
                Some((serde_json::to_string(&sign(&s.key, "s", &m.id, m.n, &a)).ok()?, Some(seen)))
            }
            _ => None,
        }
    }
    /// De beheerder keurt de code goed.
    pub fn accept(&self, id: &str) -> Option<Paired> {
        let mut all = self.all.lock().unwrap(); let s = all.get_mut(id).filter(|s| !s.key.is_empty())?;
        s.paired = true; s.code.clear();
        Some(Paired { id: id.into(), name: s.name.clone(), key: s.key.clone(), pc: s.pc.clone(), serial: s.serial.clone() })
    }
    pub fn offer(&self, apps: Vec<App>) { *self.offer.lock().unwrap() = good(apps); }
    pub fn look(&self, apps: Vec<App>) { *self.look.lock().unwrap() = good(apps); }
    pub fn forget(&self, id: &str) { self.all.lock().unwrap().remove(id); }
    pub fn give(&self, id: &str, job: Job) { if let Some(s) = self.all.lock().unwrap().get_mut(id).filter(|s| s.paired) { s.job = Some(job); } }
    pub fn help(&self, id: &str, code: &str) { if let Some(s) = self.all.lock().unwrap().get_mut(id).filter(|s| s.paired) { s.help = code.chars().filter(|c| c.is_ascii_alphanumeric()).take(12).collect(); } }
}
fn good(apps: Vec<App>) -> Vec<App> { apps.into_iter().filter(|a| good_app(&a.id)).take(200).collect() }
fn clean(p: Pc) -> Pc { Pc { maker: tidy(&p.maker), model: tidy(&p.model), system: tidy(&p.system), bios: tidy(&p.bios), bios_date: tidy(&p.bios_date), ..p } }

/// Het adres van de server staat in de naam van het gedownloade bestand: "Flashr-Client 192.168.1.20-8080.exe".
pub fn file_name(ip: &str, port: u16) -> String { format!("Flashr-Client {ip}-{port}.exe") }
#[cfg_attr(not(windows), allow(dead_code))]
pub fn server_in(name: &str) -> Option<String> {
    let t = name.strip_prefix("Flashr-Client")?.trim_start_matches([' ', '+']).trim_start_matches("%20");
    let (ip, rest) = t.split_once('-')?;
    let ip: std::net::Ipv4Addr = ip.parse().ok()?;
    let port: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    Some(format!("{ip}:{}", port.parse::<u16>().ok().filter(|p| *p > 0)?))
}

/// De pagina waar een laptop de Client ophaalt. `exe` = de server heeft het bestand.
pub fn page(ip: &str, port: u16, exe: bool) -> String {
    include_str!("../netboot/client.html").replace("@FILE@", &file_name(ip, port).replace(' ', "%20")).replace("@READY@", if exe { "1" } else { "" })
}

#[cfg(test)]
mod tests {
    use super::*;
    const ID: &str = "0123456789abcdef0123456789abcdef";
    fn post<T: DeserializeOwned>(s: &Seats, what: &str, v: &impl Serialize) -> Option<(T, Option<Seen>)> { let (a, seen) = s.post(what, &serde_json::to_vec(v).unwrap(), "10.0.0.5")?; Some((serde_json::from_str(&a).unwrap(), seen)) }
    fn joined(s: &Seats) -> (String, String) {
        let half = Half::new(); let public = hex::encode(&half.public);
        let (w, _): (Welcome, _) = post(s, "hello", &Hello { id: ID.into(), name: "LAPTOP".into(), commit: half.commit(), ..Default::default() }).unwrap();
        let (_, seen): (serde_json::Value, _) = post(s, "show", &Show { id: ID.into(), key: public }).unwrap();
        let (key, code) = half.join(&hex::decode(w.key).unwrap(), true).unwrap();
        assert_eq!(seen.unwrap().code, code);
        (key, code)
    }
    #[test]
    fn pairs_and_works() {
        let s = Seats::new(vec![], "PC".into(), None); let (key, code) = joined(&s);
        assert!(code.len() == 7 && code.as_bytes()[3] == b' ');
        let r = Report { step: "idle".into(), ..Default::default() };
        // Zonder goedkeuring krijgt hij niets
        s.give(ID, Job { no: 1, drivers: true, ..Default::default() });
        let (a, seen): (serde_json::Value, _) = post(&s, "poll", &sign(&key, "c", ID, 1, &r)).unwrap();
        assert!(a == serde_json::json!({}) && seen.unwrap().report.is_none());
        let p = s.accept(ID).unwrap(); assert_eq!(p.key, key);
        s.give(ID, Job { no: 1, drivers: true, ..Default::default() });
        let (a, _): (Signed, _) = post(&s, "poll", &sign(&key, "c", ID, 2, &r)).unwrap();
        assert_eq!(a.n, 2); assert!(open::<Answer>(&key, "s", ID, &a).unwrap().job.unwrap().drivers);
        // Aangenomen: dan komt hij niet nog eens
        let (a, seen): (Signed, _) = post(&s, "poll", &sign(&key, "c", ID, 3, &Report { job: 1, ..r.clone() })).unwrap();
        assert!(open::<Answer>(&key, "s", ID, &a).unwrap().job.is_none() && seen.unwrap().report.is_some());
        // Tegenhouden vervangt de opdracht die nog niet aangenomen is
        s.give(ID, Job { no: 2, wipe: Some(Wipe { net: true, free: true }), ..Default::default() }); s.give(ID, Job { no: 3, stop: true, ..Default::default() });
        let (a, _): (Signed, _) = post(&s, "poll", &sign(&key, "c", ID, 4, &r)).unwrap(); let j = open::<Answer>(&key, "s", ID, &a).unwrap().job.unwrap(); assert!(j.stop && j.wipe.is_none());
        // Na een herstart van de server kent hij hem nog
        let s = Seats::new(vec![p], "PC".into(), None);
        assert!(post::<Signed>(&s, "poll", &sign(&key, "c", ID, 9, &r)).is_some());
    }
    #[test]
    fn refuses_what_is_not_right() {
        let s = Seats::new(vec![], "PC".into(), None); let (key, _) = joined(&s); s.accept(ID); let r = Report::default();
        assert!(post::<Signed>(&s, "poll", &sign(&key, "c", ID, 5, &r)).is_some());
        // Oud bericht, verkeerde sleutel, antwoord als vraag, veranderde inhoud
        assert!(post::<Signed>(&s, "poll", &sign(&key, "c", ID, 5, &r)).is_none());
        assert!(post::<Signed>(&s, "poll", &sign(&"00".repeat(32), "c", ID, 6, &r)).is_none());
        assert!(post::<Signed>(&s, "poll", &sign(&key, "s", ID, 6, &r)).is_none());
        let mut m = sign(&key, "c", ID, 7, &r); m.body = m.body.replace("\"at\":0", "\"at\":1"); assert!(post::<Signed>(&s, "poll", &m).is_none());
        // Een gekoppelde laptop blijft gekoppeld
        assert!(post::<Welcome>(&s, "hello", &Hello { id: ID.into(), commit: "0".repeat(64), ..Default::default() }).is_none());
        // Een andere sleutel dan vastgelegd
        let other = "f".repeat(32); let (a, b) = (Half::new(), Half::new());
        assert!(post::<Welcome>(&s, "hello", &Hello { id: other.clone(), commit: a.commit(), ..Default::default() }).is_some());
        assert!(post::<serde_json::Value>(&s, "show", &Show { id: other, key: hex::encode(&b.public) }).is_none());
        for b in [&b""[..], b"{}", b"[1]", b"\xff"] { for w in ["hello", "show", "poll", "x"] { assert!(s.post(w, b, "").is_none()); } }
    }
    #[test]
    fn a_client_from_flashr_knows_its_own_server() {
        let (me, other) = (Me::from(&"11".repeat(32)).unwrap(), Me::from(&"22".repeat(32)).unwrap()); let (home, n) = (me.home(), "a".repeat(32));
        let a = me.here(question(&n).as_bytes(), 8080).unwrap();
        assert_eq!(found(&home, &n, a.as_bytes()), Some(8080)); assert!(a.len() <= question(&n).len());
        assert!(found(&other.home(), &n, a.as_bytes()).is_none() && found(&home, &"b".repeat(32), a.as_bytes()).is_none() && found(&home, &n, a.replace("8080", "8081").as_bytes()).is_none() && found("", &n, a.as_bytes()).is_none());
        for q in ["", "FLASHR-CLIENT? ", "FLASHR-CLIENT? é", &format!("FLASHR-CLIENT? {n}")] { assert!(me.here(q.as_bytes(), 1).is_none()); }
        let s = Seats::new(vec![], "PC".into(), Some(me)); let c = Half::new().commit();
        let (w, _): (Welcome, _) = post(&s, "hello", &Hello { id: ID.into(), commit: c.clone(), ..Default::default() }).unwrap();
        assert!(from_home(&home, &c, &w) && !from_home(&other.home(), &c, &w) && !from_home(&home, &"0".repeat(64), &w));
    }
    #[test]
    fn finds_the_server_in_the_name() {
        for n in ["Flashr-Client 192.168.1.20-8080.exe", "Flashr-Client 192.168.1.20-8080 (1).exe", "Flashr-Client%20192.168.1.20-8080.exe", "Flashr-Client+192.168.1.20-8080.exe"] { assert_eq!(server_in(n).as_deref(), Some("192.168.1.20:8080")); }
        for n in ["Flashr-Client.exe", "Flashr.exe", "Flashr-Client 1.2-80.exe", "Flashr-Client 1.2.3.4-0.exe", "Flashr-Client 1.2.3.4-99999.exe"] { assert_eq!(server_in(n), None); }
        assert!(good_app("7zip.7zip") && good_app("Notepad++.Notepad++") && !good_app("x") && !good_app("a.b & c") && !good_app("../a.b"));
    }
}
