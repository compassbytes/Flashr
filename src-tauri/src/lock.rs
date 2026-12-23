//! Wachtwoord op de map Backup. Elk bestand wordt los versleuteld met age (age-encryption.org), dus
//! ook zonder Flashr te openen met de herstelsleutel. Versleutelen gebeurt met een openbare sleutel:
//! een back-up maken kan zonder wachtwoord, bekijken en terugzetten niet.

use crate::files::{self, DIR, Way};
use crate::job::Job;
use age::secrecy::{ExposeSecret, SecretString};
use age::pq::{Identity, Recipient};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Versleuteld bestand: "foto.jpg" staat op de stick als "foto.jpg.flashr.age".
pub const SUF: &str = ".flashr.age";
/// Apart van de gegevens van de back-up: een oudere Flashr schrijft die opnieuw en zou dit weggooien.
pub const FILE: &str = ".flashr-lock.json";
/// De geheime sleutel, zelf versleuteld met het wachtwoord.
pub const KEY: &str = ".flashr-key.age";
pub const LOCKED: &str = "This backup is locked. Unlock it with the password first.";
/// Het venster herkent deze tekst en toont hem in de eigen taal.
pub const WRONG: &str = "That password is not right.";
const MIN: usize = 10;
/// Rekenwerk per poging (2^18 = 256 MB geheugen, ongeveer een seconde): maakt raden duur.
const WORK: u8 = if cfg!(test) { 2 } else { 18 };

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct Lock {
    public: String,
    /// false = sleutel gemaakt, maar nog niets versleuteld
    pub on: bool,
    /// Bezig met omzetten, of daarin onderbroken
    pub half: bool,
    /// Reservekopie van KEY (hex)
    key: String,
}

/// Ontgrendelde sleutels, alleen in het geheugen: weg zodra Flashr sluit.
static OPEN: Mutex<Option<HashMap<String, Identity>>> = Mutex::new(None);

pub fn load(root: &Path) -> Option<Lock> { serde_json::from_str(&std::fs::read_to_string(root.join(DIR).join(FILE)).ok()?).ok() }
fn store(root: &Path, l: &Lock) -> Result<(), String> { write(&root.join(DIR).join(FILE), &serde_json::to_vec_pretty(l).unwrap_or_default()) }
/// Eerst ernaast, dan pas eroverheen: nooit een halve sleutel op de stick.
fn write(p: &Path, b: &[u8]) -> Result<(), String> {
    let part = p.with_extension("new");
    let run = || { let mut f = std::fs::File::create(&part)?; f.write_all(b)?; f.sync_all()?; drop(f); std::fs::rename(&part, p) };
    run().map_err(|e: std::io::Error| format!("Write failed: {e}"))
}

impl Lock {
    pub fn recipient(&self) -> Result<Recipient, String> { self.public.parse().map_err(|_| "The key on this stick is damaged.".into()) }
    pub fn identity(&self) -> Option<Identity> { OPEN.lock().unwrap().as_ref()?.get(&self.public).cloned() }
    fn remember(&self, id: Identity) { OPEN.lock().unwrap().get_or_insert_default().insert(self.public.clone(), id); }
    pub fn forget(&self) { if let Some(m) = OPEN.lock().unwrap().as_mut() { m.remove(&self.public); } }
}

/// De actieve vergrendeling, of niets als er geen wachtwoord op staat.
pub fn active(root: &Path) -> Option<Lock> { load(root).filter(|l| l.on) }
/// De stick waar dit pad op staat, als het in een vergrendelde map Backup ligt.
pub fn around(p: &Path) -> Option<Lock> { p.ancestors().filter(|a| a.file_name().is_some_and(|n| n == DIR)).find_map(|a| active(a.parent()?)) }

pub fn with_suf(p: &Path) -> PathBuf { let mut n = p.as_os_str().to_owned(); n.push(SUF); n.into() }
pub fn plain_name(n: &str) -> &str { n.strip_suffix(SUF).filter(|x| !x.is_empty()).unwrap_or(n) }
pub fn is_enc(p: &Path) -> bool { p.file_name().is_some_and(|n| { let n = n.to_string_lossy(); plain_name(&n).len() != n.len() }) }
pub fn plain_path(p: &Path) -> PathBuf { if is_enc(p) { p.with_file_name(plain_name(&p.file_name().unwrap_or_default().to_string_lossy())) } else { p.into() } }
/// Bestaat dit, gewoon of versleuteld?
pub fn taken(p: &Path) -> bool { p.exists() || with_suf(p).exists() }
/// De app werkt met gewone namen; dit is waar het echt staat.
pub fn real(p: &Path) -> PathBuf { if !p.exists() { let e = with_suf(p); if e.is_file() { return e; } } p.into() }

/// Grootte van de inhoud, zonder te ontsleutelen: na de kop 16 bytes, en per blok van 64 kB nog eens 16.
pub fn plain_len(p: &Path) -> Option<u64> {
    let mut f = std::fs::File::open(p).ok()?;
    let len = f.metadata().ok()?.len();
    let mut b = vec![];
    Read::by_ref(&mut f).take(16 << 10).read_to_end(&mut b).ok()?;
    if !b.starts_with(b"age-encryption.org/v1\n") { return None; }
    let at = b.windows(5).position(|w| w == b"\n--- ")? + 1;
    let head = at + b[at..].iter().position(|c| *c == b'\n')? + 1;
    let body = len.checked_sub(head as u64 + 16)?;
    body.checked_sub(16 * body.div_ceil(65552))
}

pub fn reader(p: &Path, id: &Identity) -> Result<impl Read + use<>, String> {
    let f = std::fs::File::open(p).map_err(|e| e.to_string())?;
    let d = age::Decryptor::new_buffered(BufReader::with_capacity(1 << 20, f)).map_err(|e| e.to_string())?;
    d.decrypt(std::iter::once(id as &dyn age::Identity)).map_err(|e| e.to_string())
}
pub fn writer<W: Write>(w: W, to: &Recipient) -> Result<age::stream::StreamWriter<W>, String> {
    age::Encryptor::with_recipients(std::iter::once(to as &dyn age::Recipient)).map_err(|e| e.to_string())?.wrap_output(w).map_err(|e| e.to_string())
}

/// Leest een bestand voor de verkenner, ook als het versleuteld op de stick staat.
pub fn open(p: &Path) -> Result<Box<dyn Read>, String> {
    let at = real(p);
    if at == p { return Ok(Box::new(std::fs::File::open(p).map_err(|e| e.to_string())?)); }
    let id = around(p).ok_or(LOCKED)?.identity().ok_or(LOCKED)?;
    Ok(Box::new(reader(&at, &id)?))
}

fn wrap(id: &Identity, password: &str) -> Result<Vec<u8>, String> {
    let mut r = age::scrypt::Recipient::new(SecretString::from(password.to_string()));
    r.set_work_factor(WORK);
    age::encrypt(&r, id.to_string().expose_secret().as_bytes()).map_err(|e| e.to_string())
}
fn unwrap(blob: &[u8], password: &str) -> Option<Identity> {
    let mut i = age::scrypt::Identity::new(SecretString::from(password.to_string()));
    // Een vreemde stick mag de pc niet eindeloos laten rekenen
    i.set_max_work_factor(20);
    std::str::from_utf8(&age::decrypt(&i, blob).ok()?).ok()?.parse().ok()
}
fn keep(root: &Path, l: &mut Lock, id: &Identity, password: &str) -> Result<(), String> {
    if password.chars().count() < MIN { return Err(format!("The password needs at least {MIN} characters.")); }
    let blob = wrap(id, password)?;
    let p = root.join(DIR).join(KEY);
    write(&p, &blob)?;
    // Alleen verder met een sleutel die ook echt weer open gaat
    let back = std::fs::read(&p).ok().and_then(|b| unwrap(&b, password)).ok_or("The key could not be saved on the stick.")?;
    if back.to_public().to_string() != id.to_public().to_string() { return Err("The key could not be saved on the stick.".into()); }
    l.key = hex::encode(blob);
    store(root, l)
}

/// Nieuwe sleutel op de stick; geeft de herstelsleutel. Er is dan nog niets versleuteld.
pub fn create(root: &Path, password: &str) -> Result<String, String> {
    if load(root).is_some_and(|l| l.on) { return Err("There already is a password on this backup.".into()); }
    let id = Identity::generate();
    let mut l = Lock { public: id.to_public().to_string(), ..Default::default() };
    keep(root, &mut l, &id, password)?;
    let key = id.to_string().expose_secret().to_string();
    l.remember(id);
    Ok(key)
}
pub fn unlock(root: &Path, secret: &str, is_key: bool) -> Result<bool, String> {
    let l = active(root).ok_or("There is no password on this backup.")?;
    let id = if is_key { secret.trim().to_uppercase().parse::<Identity>().ok() } else {
        [std::fs::read(root.join(DIR).join(KEY)).ok(), hex::decode(&l.key).ok()].into_iter().flatten().find_map(|b| unwrap(&b, secret))
    };
    let Some(id) = id.filter(|i| i.to_public().to_string() == l.public) else { return Ok(false) };
    l.remember(id);
    Ok(true)
}
/// Ontgrendeld zijn is niet genoeg om het slot te wijzigen of weg te halen: dan opnieuw het wachtwoord of de herstelsleutel.
fn prove(root: &Path, secret: &str, is_key: bool) -> Result<(), String> { if unlock(root, secret, is_key)? { Ok(()) } else { Err(WRONG.into()) } }
pub fn password(root: &Path, secret: &str, is_key: bool, new: &str) -> Result<(), String> {
    prove(root, secret, is_key)?;
    let mut l = active(root).ok_or("There is no password on this backup.")?;
    let id = l.identity().ok_or(LOCKED)?;
    keep(root, &mut l, &id, new)
}
/// De herstelsleutel, alleen zolang het wachtwoord nog wordt ingesteld: daarna geeft een ontgrendelde stick hem niet meer af.
pub fn secret(root: &Path) -> Result<String, String> { Ok(load(root).filter(|l| !l.on).and_then(|l| l.identity()).ok_or(LOCKED)?.to_string().expose_secret().to_string()) }

/// Versleuteling eraf, alleen met het wachtwoord.
pub fn remove(job: &Job, root: &Path, password: &str, free: Option<u64>, step: impl FnMut(&str, f64, &str)) -> Result<(), String> {
    prove(root, password, false)?;
    run(job, root, false, free, step)
}
/// Alles versleutelen, of de versleuteling eraf. Onderbroken? Dan gaat het de volgende keer verder.
pub fn run(job: &Job, root: &Path, on: bool, free: Option<u64>, step: impl FnMut(&str, f64, &str)) -> Result<(), String> {
    let mut l = load(root).ok_or("There is no password on this backup.")?;
    if !on && l.identity().is_none() { return Err(LOCKED.into()); }
    (l.on, l.half) = (true, true);
    store(root, &l)?;
    convert(job, root, &l, on, free, step)?;
    if on { l.half = false; return store(root, &l); }
    std::fs::remove_file(root.join(DIR).join(FILE)).map_err(|e| format!("Write failed: {e}"))?;
    let _ = std::fs::remove_file(root.join(DIR).join(KEY));
    l.forget();
    Ok(())
}
/// Zet elk bestand om naast het origineel. Dat gaat pas weg als het nieuwe goed is teruggelezen.
pub fn convert(job: &Job, root: &Path, l: &Lock, on: bool, free: Option<u64>, mut step: impl FnMut(&str, f64, &str)) -> Result<(), String> {
    let (to, id) = (l.recipient()?, l.identity());
    let (mut all, mut bad) = (vec![], vec![]);
    files::walk(&root.join(DIR), &mut all, &mut vec![], &mut bad);
    if on { files::sweep(&root.join(DIR)); }
    all.retain(|f| is_enc(&f.0) != on);
    if let (Some(free), Some(max)) = (free, all.iter().map(|f| f.1).max()) { files::need_room(Some(free), max, 1)?; }
    let total = all.iter().map(|f| f.1).sum::<u64>().max(1);
    let (mut done, mut buf) = (0u64, vec![0u8; 4 << 20]);
    for (from, len, date) in &all {
        job.check()?;
        let name = files::name_of(&plain_path(from));
        step("copy", done as f64 / total as f64, &name);
        let (dest, way) = if on { (with_suf(from), Way::In(&to)) } else { (plain_path(from), Way::Out(id.as_ref().ok_or(LOCKED)?)) };
        let mut part = 0u64;
        let r = files::copy_one(job, from, &dest, *date, &mut buf, way, |n| { part += n; step("copy", (done as f64 + 0.6 * part.min(*len) as f64) / total as f64, &name); }).and_then(|want| {
            let got = crate::health::sha256_direct_now(&dest, job, &mut |f: f64| step("check", (done as f64 + (0.6 + 0.4 * f) * *len as f64) / total as f64, &name))?;
            if got == hex::encode(want) { std::fs::remove_file(from).map_err(|e| e.to_string()) } else { let _ = std::fs::remove_file(&dest); Err("did not arrive intact".into()) }
        });
        match r { Ok(()) => {} Err(e) if crate::util::stops_all(&e) || e == crate::job::STOPPED => return Err(e), Err(e) => bad.push(format!("{name}: {e}")) }
        done += len;
    }
    step("check", 1.0, "");
    if bad.is_empty() { Ok(()) } else { bad.truncate(5); Err(format!("Not every file could be converted. {}", bad.join(", "))) }
}

/* ---------- Openen met een programma van de pc ---------- */

/// Ontsleuteld bestand voor zolang het open is; `clear` ruimt op bij op slot zetten, starten en afsluiten.
pub fn view(dir: &Path, p: &Path) -> Result<PathBuf, String> {
    let to = dir.join(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0).to_string());
    std::fs::create_dir_all(&to).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    { use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700)); }
    let file = to.join(files::name_of(p));
    std::io::copy(&mut open(p)?, &mut std::fs::File::create(&file).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    Ok(file)
}
pub fn clear(dir: &Path) { let _ = std::fs::remove_dir_all(dir); }
