//! Flashr-Deployer: programma's die na Windows vanzelf installeren.
//! Pakketten staan op deze pc in deploy/packages; op de stick komen ze naast de antwoordbestanden, samen met een kleine
//! hulp (tools/deploy/flashr-deployer.c) die ze op de nieuwe pc installeert.
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Component, Path, PathBuf};
use tauri::{AppHandle, Emitter};

/// Map op de stick, onder de map van Windows op maat.
pub const DIR: &str = "ventoy/windows/deploy";
const HELPER: &str = "flashr-deployer.exe";
const CONFIG: &str = "deploy.ini";
static EXE: &[u8] = include_bytes!("../deploy/flashr-deployer.exe");

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Pack {
    pub id: String,
    pub name: String,
    pub version: String,
    /// Bestand in de pakketmap dat gestart wordt.
    pub file: String,
    /// Soort installer; leeg = onbekend.
    pub kind: String,
    pub args: String,
    /// Bestand of map die er na afloop moet zijn; leeg = niet controleren.
    pub found: String,
    pub bytes: u64,
    pub restart: bool,
    /// Staat in de lijst, maar gaat niet mee.
    pub off: bool,
    /// Uitkomsten die ook goed zijn, met komma's ertussen.
    pub codes: String,
    /// Wil niet als beheerder gestart worden.
    pub user: bool,
}
/// Kant-en-klaar programma uit de lijst van Microsoft: `id` is de naam daar, de bestanden komen pas bij het schrijven.
pub const READY: &str = "winget";

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Deploy { pub win: crate::unattend::Settings, pub use_win: bool, pub list: Vec<Pack>, pub copy: bool, pub reboot: bool, pub setups: Vec<Setup>,
    /// De Flashr-Client gaat mee, zodat FlashrNet de nieuwe pc daarna kan bijwerken.
    pub client: bool }

/// Bewaarde keuze voor een volgende pc.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Setup { pub name: String, pub list: Vec<Pack>, pub win: crate::unattend::Settings }
impl Default for Deploy {
    fn default() -> Self { Deploy { win: Default::default(), use_win: true, list: vec![], copy: true, reboot: true, setups: vec![], client: false } }
}

fn home(app: &AppHandle) -> Result<PathBuf, String> { Ok(crate::builder::data_dir(app)?.join("deploy")) }
fn err(e: impl std::fmt::Display) -> String { e.to_string() }

/// Alleen eigen namen: een id wordt een mapnaam.
fn good_id(id: &str) -> bool { !id.is_empty() && id.len() <= 60 && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') }

fn check(p: &Pack) -> Result<(), String> {
    let line = |s: &str| !s.chars().any(char::is_control);
    if p.kind == READY { return if !p.id.is_empty() && p.id.len() <= 128 && p.id.chars().all(|c| c.is_ascii_alphanumeric() || ".-_+".contains(c)) && p.name.len() <= 200 && line(&p.name) { Ok(()) } else { Err("This package is not complete.".into()) }; }
    let inside = !p.file.is_empty() && Path::new(&p.file).components().all(|c| matches!(c, Component::Normal(_)));
    if good_id(&p.id) && inside && !p.name.trim().is_empty() && p.name.len() <= 200 && p.args.len() <= 800 && p.found.len() <= 400
        && p.codes.chars().all(|c| c.is_ascii_digit() || ",-".contains(c)) && [&p.name, &p.version, &p.file, &p.args, &p.found].into_iter().all(|s| line(s)) { Ok(()) } else { Err("This package is not complete.".into()) }
}

fn read(dir: &Path) -> Deploy {
    let mut d: Deploy = std::fs::read_to_string(dir.join("deploy.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let here = |p: &Pack| check(p).is_ok() && (p.kind == READY || dir.join("packages").join(&p.id).join(&p.file).is_file());
    d.list.retain(here);
    for s in &mut d.setups { s.list.retain(here); }
    d
}

fn write(dir: &Path, d: &Deploy) -> Result<(), String> {
    for p in d.list.iter().chain(d.setups.iter().flat_map(|s| &s.list)) { check(p)?; }
    std::fs::create_dir_all(dir).map_err(err)?;
    let tmp = dir.join("deploy.json.new");
    std::fs::write(&tmp, serde_json::to_string_pretty(d).map_err(err)?).map_err(err)?;
    std::fs::rename(&tmp, dir.join("deploy.json")).map_err(err)?;
    // Pakketten die niet meer in de lijst of in een bewaarde opstelling staan
    for e in std::fs::read_dir(dir.join("packages")).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().to_string();
        if !d.list.iter().chain(d.setups.iter().flat_map(|s| &s.list)).any(|p| p.id == n) { let _ = std::fs::remove_dir_all(e.path()); }
    }
    Ok(())
}

// ---------- Een installer bekijken ----------

fn le(b: &[u8], at: usize, n: usize) -> usize { (0..n).fold(0, |a, i| a | (*b.get(at + i).unwrap_or(&0) as usize) << (8 * i)) }
fn wide(s: &str) -> Vec<u8> { s.encode_utf16().flat_map(u16::to_le_bytes).collect() }
fn has(b: &[u8], what: &[u8]) -> bool { b.windows(what.len()).any(|w| w == what) }

/// Tekst uit de versiegegevens van een .exe.
fn version_text(rsrc: &[u8], key: &str) -> String {
    let k = wide(&format!("{key}\0"));
    let Some(at) = rsrc.windows(k.len()).position(|w| w == k.as_slice()) else { return String::new() };
    let mut i = at + k.len();
    // Opvulling tot de volgende vier bytes
    while i + 1 < rsrc.len() && le(rsrc, i, 2) == 0 && i < at + k.len() + 4 { i += 2; }
    let mut out = vec![];
    while i + 1 < rsrc.len() && out.len() < 200 { let c = le(rsrc, i, 2) as u16; if c == 0 { break; } out.push(c); i += 2; }
    String::from_utf16_lossy(&out).trim().to_string()
}

/// (soort, stille opties)
fn exe_kind(head: &[u8], rsrc: &[u8], sections: &[String]) -> (&'static str, &'static str) {
    let any = |t: &str| has(head, t.as_bytes()) || has(rsrc, t.as_bytes()) || has(rsrc, &wide(t)) || has(head, &wide(t));
    if sections.iter().any(|s| s == ".wixburn") { ("WiX", "/quiet /norestart") }
    else if any("Nullsoft.NSIS") || any("NullsoftInst") { ("NSIS", "/S") }
    else if any("JR.Inno.Setup") || any("Inno Setup") { ("Inno Setup", "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART") }
    else if any("SquirrelTemp") { ("Squirrel", "--silent") }
    else if any("Advanced Installer") { ("Advanced Installer", "/exenoui /qn /norestart") }
    else if any("InstallShield") { ("InstallShield", "/s /v\"/qn /norestart\"") }
    else { ("", "") }
}

fn look_exe(path: &Path) -> Result<Pack, String> {
    let mut f = std::fs::File::open(path).map_err(err)?;
    let mut head = vec![];
    f.by_ref().take(6 << 20).read_to_end(&mut head).map_err(err)?;
    let pe = le(&head, 0x3c, 4);
    if head.get(..2) != Some(b"MZ") || head.get(pe..pe + 4) != Some(b"PE\0\0") { return Err("NOT_INSTALLER".into()); }
    let (n, opt) = (le(&head, pe + 6, 2), le(&head, pe + 20, 2));
    let (mut names, mut rsrc) = (vec![], vec![]);
    for i in 0..n.min(96) {
        let s = pe + 24 + opt + i * 40;
        let name = String::from_utf8_lossy(head.get(s..s + 8).unwrap_or_default()).trim_end_matches('\0').to_string();
        if name == ".rsrc" {
            f.seek(SeekFrom::Start(le(&head, s + 20, 4) as u64)).map_err(err)?;
            f.by_ref().take((le(&head, s + 16, 4) as u64).min(32 << 20)).read_to_end(&mut rsrc).map_err(err)?;
        }
        names.push(name);
    }
    let (kind, args) = exe_kind(&head, &rsrc, &names);
    let first = |a: &str, b: &str| { let t = version_text(&rsrc, a); if t.is_empty() { version_text(&rsrc, b) } else { t } };
    Ok(Pack { name: first("ProductName", "FileDescription"), version: first("ProductVersion", "FileVersion"), kind: kind.into(), args: args.into(), ..Default::default() })
}

/// Naam en versie uit een .msi, plus losse .cab-bestanden die ernaast horen te staan.
fn look_msi(path: &Path) -> Result<(Pack, Vec<String>), String> {
    let mut db = msi::open(path).map_err(|_| "NOT_INSTALLER".to_string())?;
    let mut get = |table: &str, a: &str, b: &str| -> Vec<(String, String)> {
        if !db.has_table(table) { return vec![]; }
        db.select_rows(msi::Select::table(table).columns(&[a, b])).map(|rows| rows.map(|r| (r[0].as_str().unwrap_or_default().to_string(), r[1].as_str().unwrap_or_default().to_string())).collect()).unwrap_or_default()
    };
    let props = get("Property", "Property", "Value");
    let prop = |k: &str| props.iter().find(|(a, _)| a == k).map(|(_, v)| v.clone()).unwrap_or_default();
    let cabs = get("Media", "Cabinet", "Cabinet").into_iter().map(|c| c.0).filter(|c| !c.is_empty() && !c.starts_with('#')).collect();
    Ok((Pack { name: prop("ProductName"), version: prop("ProductVersion"), kind: "MSI".into(), args: "/qn /norestart".into(), ..Default::default() }, cabs))
}

const TOOLKITS: [&str; 2] = ["Invoke-AppDeployToolkit.exe", "Deploy-Application.exe"];

/// Waarde uit het script van een PSADT-pakket: AppName = 'x' of $appName = 'x'.
fn script_value(text: &str, key: &str) -> String {
    text.lines().map(str::trim).find_map(|l| {
        let l = l.strip_prefix("[String]").or(l.strip_prefix("[string]")).unwrap_or(l).trim_start_matches('$');
        let (k, v) = l.split_once('=')?;
        if !k.trim().eq_ignore_ascii_case(key) { return None; }
        let v = v.trim(); let q = v.chars().next().filter(|c| "'\"".contains(*c))?;
        v[1..].split(q).next().filter(|v| !v.is_empty()).map(str::to_string)
    }).unwrap_or_default()
}

fn walk(dir: &Path, base: &Path, out: &mut Vec<(PathBuf, u64)>) -> Result<(), String> {
    for e in std::fs::read_dir(dir).map_err(err)? {
        let e = e.map_err(err)?; let t = e.file_type().map_err(err)?;
        if t.is_dir() { walk(&e.path(), base, out)?; }
        else if t.is_file() && !e.file_name().to_string_lossy().ends_with(".flashr-sha256") { out.push((e.path().strip_prefix(base).map_err(err)?.to_path_buf(), e.metadata().map_err(err)?.len())); }
        if out.len() > 20_000 { return Err("This folder holds too many files.".into()); }
    }
    Ok(())
}

/// Bekijkt een installer (of de map van een PSADT-pakket) zonder hem te starten. Geeft ook de bestanden die meegaan.
fn look(path: &Path) -> Result<(Pack, PathBuf, Vec<(PathBuf, u64)>), String> {
    let name = path.file_name().unwrap_or_default().to_string_lossy().to_string();
    let ps = if path.is_dir() { TOOLKITS.iter().find(|t| path.join(t).is_file()) } else { TOOLKITS.iter().find(|t| t.eq_ignore_ascii_case(&name)) };
    if let Some(t) = ps {
        let dir = if path.is_dir() { path.to_path_buf() } else { path.parent().unwrap_or(path).to_path_buf() };
        let text = std::fs::read(dir.join(t.replace(".exe", ".ps1"))).map(|b| String::from_utf8_lossy(&b).to_string()).unwrap_or_default();
        let mut files = vec![]; walk(&dir, &dir, &mut files)?;
        let folder = dir.file_name().unwrap_or_default().to_string_lossy().to_string();
        let named = script_value(&text, "AppName");
        let p = Pack { name: if named.is_empty() { folder } else { named }, version: script_value(&text, "AppVersion"), file: t.to_string(), kind: "PSADT".into(), args: "-DeploymentType Install -DeployMode Silent".into(),
            bytes: files.iter().map(|f| f.1).sum(), ..Default::default() };
        return Ok((p, dir, files));
    }
    if !path.is_file() { return Err("NOT_INSTALLER".into()); }
    let dir = path.parent().unwrap_or(path).to_path_buf();
    let (mut p, extra) = match path.extension().map(|e| e.to_string_lossy().to_lowercase()).as_deref() {
        Some("msi") => look_msi(path)?,
        Some("exe") => (look_exe(path)?, vec![]),
        _ => return Err("NOT_INSTALLER".into()),
    };
    let mut files = vec![(PathBuf::from(&name), std::fs::metadata(path).map_err(err)?.len())];
    for c in extra {
        let ok = Path::new(&c).components().all(|x| matches!(x, Component::Normal(_)));
        let m = std::fs::metadata(dir.join(&c)).ok().filter(|_| ok).ok_or(format!("{c} belongs to this installer and has to be next to it."))?;
        files.push((PathBuf::from(c), m.len()));
    }
    if p.name.is_empty() { p.name = path.file_stem().unwrap_or_default().to_string_lossy().to_string(); }
    p.file = name; p.bytes = files.iter().map(|f| f.1).sum();
    Ok((p, dir, files))
}

fn tidy(s: &str) -> String { s.chars().filter(|c| !c.is_control()).collect::<String>().trim().to_string() }

// ---------- Naar de stick ----------

#[derive(Serialize, Clone)]
struct Step { progress: f64, message: String }

/// Waarde in deploy.ini; het streepje houdt aanhalingstekens en spaties aan de randen heel.
fn ini(k: &str, v: &str) -> String { format!("{k}=|{}\r\n", v.replace(['\r', '\n'], " ")) }

fn config(d: &Deploy, on: &[&Pack], texts: &HashMap<String, String>) -> String {
    let mut o = String::from("[deploy]\r\n") + &ini("count", &on.len().to_string()) + &ini("copy", if d.copy { "1" } else { "0" }) + &ini("reboot", if d.reboot { "1" } else { "0" });
    for (i, p) in on.iter().enumerate() {
        o += &format!("[{}]\r\n", i + 1);
        for (k, v) in [("id", p.id.as_str()), ("name", &p.name), ("file", &p.file.replace('/', "\\")), ("kind", &p.kind), ("args", &p.args), ("found", &p.found), ("restart", if p.restart { "1" } else { "0" }), ("codes", &p.codes), ("user", if p.user { "1" } else { "0" })] { o += &ini(k, v); }
    }
    o += "[text]\r\n";
    let mut t: Vec<_> = texts.iter().filter(|(k, _)| k.chars().all(|c| c.is_ascii_alphanumeric())).collect(); t.sort();
    for (k, v) in t { o += &ini(k, v); }
    o
}
fn utf16(s: &str) -> Vec<u8> { let mut b = vec![0xff, 0xfe]; b.extend(wide(s)); b }

/// Kenmerk van wat er op de stick staat, om te zien of het bij de instellingen op deze pc hoort.
fn stamp(d: &Deploy, texts: &HashMap<String, String>) -> String {
    use sha2::Digest;
    let mut h = sha2::Sha256::new();
    h.update(EXE); h.update(config(d, &d.list.iter().filter(|p| !p.off).collect::<Vec<_>>(), texts)); for p in &d.list { if !p.off { h.update(format!("{}{}", p.id, p.bytes)); } }
    if d.client { h.update(concat!("client ", env!("CARGO_PKG_VERSION"))); }
    h.update(serde_json::to_string(&d.win).unwrap_or_default());
    hex::encode(&h.finalize()[..12])
}

pub fn on_stick(root: &Path) -> bool { root.join(DIR).join(CONFIG).is_file() }

/// Een pakket met de map waar het vandaan komt; `with` zijn onderdelen die Windows tegelijk wil hebben.
struct Source { pack: Pack, from: PathBuf, with: Vec<PathBuf> }

/// Programma dat nu niet mee kon, met de reden.
#[derive(Serialize, Clone, Debug)]
pub struct Skipped { pub name: String, pub why: String }

/// Zoekt bij elk kant-en-klaar programma de nieuwste versie en downloadt wat hier nog niet staat.
async fn gather(dir: &Path, d: &Deploy, on: &mut impl FnMut(f64, &str)) -> Result<(Vec<Source>, Vec<Skipped>), String> {
    use crate::winget;
    let want: Vec<&Pack> = d.list.iter().filter(|p| !p.off).collect(); let store = dir.join("ready");
    let ids: Vec<String> = want.iter().filter(|p| p.kind == READY).map(|p| p.id.clone()).collect();
    let name_of = |id: &str| want.iter().find(|p| p.id == id).map(|p| p.name.clone()).unwrap_or_else(|| id.to_string());
    let (mut out, mut skipped, mut keep) = (vec![], vec![], vec![]);
    let (plans, bad) = if ids.is_empty() { (vec![], vec![]) } else { on(0.0, ""); winget::plans(&ids).await };
    // Geen internet: dan helpt overslaan niet
    if !ids.is_empty() && plans.is_empty() && !bad.iter().any(|b| ["NOT_LISTED", "NO_INSTALLER"].contains(&b.1.as_str())) { return Err(bad.into_iter().next().map(|b| b.1).unwrap_or_default()); }
    for (id, why) in bad { skipped.push(Skipped { name: name_of(&id), why }); }
    let total = plans.iter().map(|p| 1 + p.1.len()).sum::<usize>().max(1) as f64; let mut at = 0.0;
    let mut got: HashMap<String, Source> = HashMap::new(); let mut order = vec![];
    for (p, with) in plans {
        let name = if ids.contains(&p.id) { name_of(&p.id) } else { p.name.clone() }; let mut parts = vec![]; let mut fail = None;
        for x in &with {
            match winget::fetch(&store, x, |a, b| on((at + a as f64 / b.max(1) as f64) / total, &name)).await { Ok(k) => { parts.push(store.join(&k.id).join("files")); keep.push(k.id); } Err(e) => fail = Some(e) }
            at += 1.0;
        }
        let r = match fail { Some(e) => Err(e), None => winget::fetch(&store, &p, |a, b| on((at + a as f64 / b.max(1) as f64) / total, &name)).await }; at += 1.0;
        match r {
            Ok(k) => { keep.push(k.id.clone()); let from = store.join(&k.id).join("files"); order.push(p.id.clone()); got.insert(p.id.clone(), Source { pack: Pack { name, ..k }, from, with: parts }); }
            Err(e) if crate::util::stops_all(&e) => return Err(e),
            Err(why) => skipped.push(Skipped { name, why }),
        }
    }
    // Volgorde van de gebruiker; wat een programma nodig heeft komt er direct voor
    for p in want {
        if p.kind != READY { out.push(Source { pack: p.clone(), from: dir.join("packages").join(&p.id), with: vec![] }); continue; }
        let Some(end) = order.iter().position(|i| *i == p.id) else { continue };
        for i in order.drain(..=end).collect::<Vec<_>>() { if let Some(s) = got.remove(&i) { out.push(s); } }
    }
    for e in std::fs::read_dir(&store).into_iter().flatten().flatten() { if !keep.iter().any(|k| *k == e.file_name().to_string_lossy()) { let _ = std::fs::remove_dir_all(e.path()); } }
    Ok((out, skipped))
}

const CLIENT: &str = "Flashr Client";
/// Het programma voor de Client en bij welke FlashrNet hij hoort. Die sleutel is openbaar: er komt geen geheim op de stick.
async fn client_for(app: &AppHandle, d: &Deploy) -> Option<Result<(PathBuf, String), String>> {
    if !d.client { return None; }
    let get = async {
        let home = crate::client::Me::from(&crate::client::me(&crate::builder::data_dir(app)?)?).ok_or("no key")?.home();
        let exe = if cfg!(windows) { std::env::current_exe().map_err(err)? } else { crate::update::windows_exe(app).await? };
        Ok((exe, home))
    };
    Some(get.await)
}

/// Zet de pakketten op de stick, of haalt ze eraf als er geen meegaan. Leest alles terug.
async fn put(dir: &Path, root: &Path, d: &Deploy, texts: &HashMap<String, String>, client: Option<Result<(PathBuf, String), String>>, mut on: impl FnMut(f64, &str)) -> Result<Vec<Skipped>, String> {
    let to = root.join(DIR);
    let part = if d.list.iter().any(|p| !p.off && p.kind == READY) { 0.6 } else { 0.0 };
    let (mut list, mut skipped) = gather(dir, d, &mut |p, m| on(p * part, m)).await?;
    match client {
        Some(Ok((exe, home))) => {
            // Als laatste: eerst de programma's die iemand nodig heeft. Kopie met een vaste naam, want op deze pc heet hij anders
            let from = dir.join("client"); let _ = std::fs::remove_dir_all(&from); std::fs::create_dir_all(&from).map_err(err)?;
            let bytes = std::fs::copy(&exe, from.join("Flashr-Client.exe")).map_err(err)?;
            list.push(Source { pack: Pack { id: "flashr-client".into(), name: CLIENT.into(), version: env!("CARGO_PKG_VERSION").into(), file: "Flashr-Client.exe".into(), kind: "EXE".into(), args: format!("--client-install {home}"), found: r"%ProgramFiles%\Flashr Client\Flashr-Client.exe".into(), bytes, ..Default::default() }, from, with: vec![] });
        }
        Some(Err(why)) => skipped.push(Skipped { name: CLIENT.into(), why }),
        None => {}
    }
    // Zonder deploy.ini start er niets: een halve kopie doet dus geen kwaad
    let _ = std::fs::remove_file(to.join(CONFIG));
    for e in std::fs::read_dir(to.join("packages")).into_iter().flatten().flatten() {
        if !list.iter().any(|p| p.pack.id == e.file_name().to_string_lossy()) { std::fs::remove_dir_all(e.path()).map_err(err)?; }
    }
    if list.is_empty() {
        for f in [HELPER, "stamp", ".ventoyignore"] { let _ = std::fs::remove_file(to.join(f)); }
        let _ = std::fs::remove_dir(to.join("packages")); let _ = std::fs::remove_dir(&to);
        return Ok(skipped);
    }
    let mut todo = vec![];
    for s in &list {
        check(&s.pack)?;
        let base = to.join("packages").join(&s.pack.id); let mut files = vec![];
        walk(&s.from, &s.from, &mut files)?;
        for (f, n) in files { todo.push((s.from.join(&f), base.join(&f), n, s.pack.name.clone())); }
        for w in &s.with { let mut files = vec![]; walk(w, w, &mut files)?; for (f, n) in files { todo.push((w.join(&f), base.join("deps").join(&f), n, s.pack.name.clone())); } }
    }
    // Zelfde naam en grootte staat er al: alleen nalezen
    let need: u64 = todo.iter().filter(|t| std::fs::metadata(&t.1).map(|m| m.len() != t.2).unwrap_or(true)).map(|t| t.2).sum();
    if let Some(free) = crate::util::free_bytes(root).await { if need + (8 << 20) > free {
        let g = |b: u64| format!("{:.1}", b as f64 / 1_073_741_824.0);
        return Err(format!("Not enough space on the stick: {} GB needed, {} GB free.", g(need), g(free)));
    } }
    std::fs::create_dir_all(&to).map_err(err)?;
    // Installers in deze map horen niet in het bootmenu
    std::fs::write(to.join(".ventoyignore"), b"").map_err(err)?;
    let total = todo.iter().map(|t| t.2).sum::<u64>().max(1) as f64; let mut done = 0u64;
    let mut on = |p: f64, m: &str| on(part + p * (1.0 - part), m);
    for (from, dest, n, name) in &todo {
        on(done as f64 / total, name);
        let same = std::fs::metadata(dest).map(|m| m.len() == *n).unwrap_or(false);
        let want = if same { crate::util::sha256_file(from).await? } else { crate::util::copy_hashed(from, dest, |a, _| on((done + a / 2) as f64 / total, name)).await? };
        if crate::util::sha256_file(dest).await? != want {
            let again = crate::util::copy_hashed(from, dest, |_, _| {}).await?;
            if crate::util::sha256_file(dest).await? != again { return Err(format!("{name} did not arrive on the stick correctly.")); }
        }
        done += n;
    }
    // Logo's komen als png mee met de teksten van de app
    for s in &list {
        use base64::Engine;
        if let Some(b) = texts.get(&format!("logo:{}", s.pack.id)).and_then(|t| base64::engine::general_purpose::STANDARD.decode(t).ok()).filter(|b| b.starts_with(b"\x89PNG") && b.len() < 1 << 20) { std::fs::write(to.join("packages").join(&s.pack.id).join("flashr-logo.png"), b).map_err(err)?; }
    }
    std::fs::write(to.join(HELPER), EXE).map_err(err)?;
    std::fs::write(to.join("stamp"), stamp(d, texts)).map_err(err)?;
    let mut f = std::fs::File::create(to.join(CONFIG)).map_err(err)?;
    std::io::Write::write_all(&mut f, &utf16(&config(d, &list.iter().map(|s| &s.pack).collect::<Vec<_>>(), texts))).map_err(err)?; f.sync_all().map_err(err)?;
    on(1.0, "");
    Ok(skipped)
}

/// Bij het maken van een stick: instellingen en programma's meteen mee.
pub async fn with_build(app: &AppHandle, root: &Path, texts: &HashMap<String, String>, on: impl FnMut(f64, &str)) -> Result<Vec<Skipped>, String> {
    let dir = home(app)?; let d = read(&dir);
    crate::unattend::save(root, &d.win)?;
    let c = client_for(app, &d).await; put(&dir, root, &d, texts, c, on).await
}

// ---------- Opdrachten van de app ----------

#[tauri::command]
pub fn deploy_load(app: AppHandle) -> Result<Deploy, String> { Ok(read(&home(&app)?)) }

#[tauri::command]
pub fn deploy_save(app: AppHandle, state: Deploy) -> Result<(), String> { write(&home(&app)?, &state) }

#[tauri::command]
pub async fn deploy_look(path: String) -> Result<Pack, String> {
    let mut p = tokio::task::spawn_blocking(move || look(Path::new(&path))).await.map_err(err)??.0;
    p.name = tidy(&p.name); p.version = tidy(&p.version);
    Ok(p)
}

/// Kopieert de installer naar de pakketmap op deze pc.
#[tauri::command]
pub async fn deploy_add(app: AppHandle, path: String, pack: Pack) -> Result<Pack, String> {
    let dir = home(&app)?;
    let (seen, from, files) = tokio::task::spawn_blocking(move || look(Path::new(&path))).await.map_err(err)??;
    let slug: String = pack.name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect::<String>().split('-').filter(|s| !s.is_empty()).collect::<Vec<_>>().join("-").chars().take(24).collect();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let p = Pack { id: format!("{}-{now:x}", if slug.is_empty() { "app" } else { &slug }), file: seen.file, bytes: seen.bytes, off: false, ..pack };
    check(&p)?;
    let to = dir.join("packages").join(&p.id);
    crate::util::ensure_room(&dir, p.bytes).await?;
    let mut done = 0u64;
    for (f, n) in files {
        let r = crate::util::copy_hashed(&from.join(&f), &to.join(&f), |a, _| { let _ = app.emit("deploy-progress", Step { progress: (done + a) as f64 / p.bytes.max(1) as f64, message: p.name.clone() }); }).await;
        if let Err(e) = r { let _ = std::fs::remove_dir_all(&to); return Err(e); }
        done += n;
    }
    Ok(p)
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Tried { ok: bool, code: i64, found: String, version: String, restart: bool, already: bool }

/// Installeert het programma echt op deze pc en kijkt wat er in de lijst met programma's bij kwam.
#[tauri::command]
pub async fn deploy_try(path: String, pack: Pack) -> Result<Tried, String> {
    #[cfg(not(windows))]
    { let _ = (path, pack); Err("ONLY_WINDOWS".into()) }
    #[cfg(windows)]
    {
        const SCRIPT: &str = r#"$ErrorActionPreference='SilentlyContinue'
function Get-Apps { $h=@{}; 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*','HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*','HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*' | ForEach-Object { Get-ItemProperty $_ } | Where-Object DisplayName | ForEach-Object { $h[$_.PSPath]=$_ }; $h }
$a=Get-Apps; $t=Get-Date
$i=New-Object Diagnostics.ProcessStartInfo; $i.FileName=$env:FD_EXE; $i.Arguments=$env:FD_ARGS; $i.WorkingDirectory=$env:FD_DIR; $i.UseShellExecute=$false
$p=[Diagnostics.Process]::Start($i); if(-not $p){ 'x'; exit 0 }
if(-not $p.WaitForExit(900000)){ taskkill /T /F /PID $p.Id | Out-Null; $code=-1 } else { $code=$p.ExitCode }
Start-Sleep 2; $b=Get-Apps
$n=@($b.Keys | Where-Object { -not $a.ContainsKey($_) -or $a[$_].DisplayVersion -ne $b[$_].DisplayVersion } | ForEach-Object { $b[$_] })
$had=0; if(-not $n){ $n=@($b.Values | Where-Object { $_.DisplayName -like "*$env:FD_NAME*" }); if($n){ $had=1 } }
$f=''; $v=''
foreach($x in $n){ $v=$x.DisplayVersion; $icon=("$($x.DisplayIcon)" -replace ',-?\d+$','').Trim('"'); $loc="$($x.InstallLocation)".Trim('"')
 foreach($c in $icon,$loc){ if($c -and $c -notmatch '\\Installer\\|unins|Package Cache' -and (Test-Path -LiteralPath $c)){ $f=$c; break } }; if($f){ break } }
foreach($e in 'LOCALAPPDATA','APPDATA','USERPROFILE'){ $r=[Environment]::GetEnvironmentVariable($e); if($f.StartsWith($r,'OrdinalIgnoreCase')){ $f="%$e%"+$f.Substring($r.Length) } }
"$code"; "$had"; "$f"; "$v"
"#;
        let (_, dir, _) = look(Path::new(&path))?;
        let file = dir.join(&pack.file);
        let log = std::env::temp_dir().join("flashr-deployer-try.log");
        let (exe, args) = if pack.kind == "MSI" { ("msiexec.exe".to_string(), format!("/i \"{}\" {} /l*v \"{}\"", file.display(), pack.args, log.display())) } else { (file.display().to_string(), pack.args.clone()) };
        let fut = tokio::process::Command::new("powershell.exe").args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", SCRIPT])
            .env("FD_EXE", exe).env("FD_ARGS", args).env("FD_DIR", dir).env("FD_NAME", &pack.name).creation_flags(crate::util::CREATE_NO_WINDOW).output();
        let out = tokio::time::timeout(std::time::Duration::from_secs(1000), fut).await.map_err(|_| "timeout".to_string())?.map_err(err)?;
        let text = String::from_utf8_lossy(&out.stdout).to_string(); let mut l = text.lines().map(str::trim);
        let code: i64 = l.next().and_then(|c| c.parse().ok()).ok_or("The installer could not be started.")?;
        let already = l.next() == Some("1"); let found = l.next().unwrap_or_default().to_string(); let version = l.next().unwrap_or_default().to_string();
        Ok(Tried { ok: [0, 1641, 3010].contains(&code), restart: [1641, 3010].contains(&code), code, found, version, already })
    }
}

/// Welke programma's staan er op deze pc? Namen uit de lijst van Windows, en de namen die winget er zelf bij kent.
#[derive(Serialize, Default)]
pub struct Installed { names: Vec<String>, ids: Vec<String> }

#[cfg(windows)]
const NAMES: &str = r#"[Console]::OutputEncoding=[Text.Encoding]::UTF8; $ErrorActionPreference='SilentlyContinue'
'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*','HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*','HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*' | ForEach-Object { Get-ItemProperty $_ } |
 Where-Object { $_.DisplayName -and $_.SystemComponent -ne 1 -and -not $_.ParentKeyName } | ForEach-Object { "$($_.DisplayName)".Trim() } | Sort-Object -Unique
exit 0"#;

#[tauri::command]
pub async fn deploy_installed() -> Result<Installed, String> {
    #[cfg(not(windows))]
    { Err("ONLY_WINDOWS".into()) }
    #[cfg(windows)]
    {
        // Winget is er niet altijd; dan blijven de namen over
        const IDS: &str = r#"[Console]::OutputEncoding=[Text.Encoding]::UTF8; $ErrorActionPreference='SilentlyContinue'
if (-not (Get-Command winget)) { exit 0 }
$f=Join-Path $env:TEMP "flashr-installed-$PID.json"
winget export -o $f --source winget --accept-source-agreements --disable-interactivity | Out-Null
if (Test-Path $f) { (Get-Content $f -Raw -Encoding UTF8 | ConvertFrom-Json).Sources.Packages.PackageIdentifier; Remove-Item $f }
exit 0"#;
        let (names, ids) = tokio::join!(crate::util::powershell_for(NAMES, 60), crate::util::powershell_for(IDS, 25));
        let lines = |s: String| s.lines().map(tidy).filter(|l| !l.is_empty()).collect::<Vec<_>>();
        Ok(Installed { names: lines(names?), ids: ids.map(lines).unwrap_or_default() })
    }
}

/// Wat staat er op deze stick? "" = niets, "same" = zoals op deze pc, "old" = iets anders.
#[tauri::command]
pub async fn deploy_status(app: AppHandle, disk_id: String, texts: HashMap<String, String>) -> Result<String, String> {
    let root = crate::builder::stick_root(&disk_id).await?;
    let d = read(&home(&app)?); let win = crate::unattend::load(&root);
    if !on_stick(&root) && win.is_empty() { return Ok(String::new()); }
    let progs = if d.client || d.list.iter().any(|p| !p.off) { std::fs::read_to_string(root.join(DIR).join("stamp")).is_ok_and(|s| s == stamp(&d, &texts)) && on_stick(&root) } else { !on_stick(&root) };
    Ok(if progs && win == d.win { "same" } else { "old" }.into())
}

/// Zet alles op de stick (`on`) of haalt het eraf.
#[tauri::command]
pub async fn deploy_put(app: AppHandle, disk_id: String, on: bool, texts: HashMap<String, String>) -> Result<Vec<Skipped>, String> {
    let _busy = crate::builder::BusyGuard::take(&disk_id)?;
    crate::tools::ensure_usb(&disk_id).await?;
    let root = crate::builder::stick_root(&disk_id).await?;
    let dir = home(&app)?; let d = if on { read(&dir) } else { Deploy::default() };
    crate::unattend::save(&root, &d.win)?;
    let c = client_for(&app, &d).await;
    let r = put(&dir, &root, &d, &texts, c, |p, m| { let _ = app.emit("deploy-progress", Step { progress: p, message: m.into() }); }).await;
    // Ook na een fout: het bootmenu hoort bij wat er echt op staat
    crate::builder::write_config(&root, &crate::catalog::load())?;
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn package_names_stay_inside_their_folder() {
        let p = Pack { id: "git-1".into(), name: "Git".into(), file: "git.exe".into(), ..Default::default() };
        assert!(check(&p).is_ok());
        for f in ["", "../x.exe", "/x.exe", "a/../../x.exe"] { assert!(check(&Pack { file: f.into(), ..p.clone() }).is_err(), "{f}"); }
        for i in ["", "..", "a/b", "A"] { assert!(check(&Pack { id: i.into(), ..p.clone() }).is_err(), "{i}"); }
        assert!(check(&Pack { args: "/S\r\n[2]".into(), ..p }).is_err());
    }

    #[test]
    fn reads_toolkit_scripts() {
        let v4 = "$adtSession = @{\n    AppVendor = 'X'\n    AppName = 'Microsoft 365 Apps'\n    AppVersion = '16.0'\n";
        assert_eq!(script_value(v4, "AppName"), "Microsoft 365 Apps");
        assert_eq!(script_value("[String]$appVersion = \"4.2\"\n", "AppVersion"), "4.2");
        assert_eq!(script_value("AppName = ''", "AppName"), "");
    }

    #[tokio::test]
    async fn puts_packages_on_a_stick_and_takes_them_off() {
        let base = std::env::temp_dir().join(format!("flashr-deploy-{}", std::process::id()));
        let (pc, stick) = (base.join("pc"), base.join("stick"));
        std::fs::create_dir_all(pc.join("packages/git-1/Files")).unwrap(); std::fs::create_dir_all(&stick).unwrap();
        std::fs::write(pc.join("packages/git-1/git.exe"), b"MZ").unwrap(); std::fs::write(pc.join("packages/git-1/Files/a.bin"), vec![7u8; 9_000_000]).unwrap();
        std::fs::create_dir_all(pc.join("packages/gone-1")).unwrap();
        let mut d = Deploy { list: vec![Pack { id: "git-1".into(), name: "Git".into(), file: "git.exe".into(), args: "/S \"x\"".into(), ..Default::default() }], ..Default::default() };
        write(&pc, &d).unwrap();
        assert!(!pc.join("packages/gone-1").exists() && read(&pc).list == d.list);
        let t = HashMap::from([("busy".to_string(), "Even geduld".to_string())]);
        put(&pc, &stick, &d, &t, None, |_, _| {}).await.unwrap();
        assert!(on_stick(&stick) && stick.join(DIR).join("packages/git-1/Files/a.bin").metadata().unwrap().len() == 9_000_000);
        let c = config(&d, &d.list.iter().collect::<Vec<_>>(), &t);
        assert!(c.contains("args=|/S \"x\"\r\n") && c.contains("busy=|Even geduld") && std::fs::read(stick.join(DIR).join(CONFIG)).unwrap() == utf16(&c));
        // Een bewaarde opstelling houdt zijn eigen installer
        let kept = Deploy { list: vec![], setups: vec![Setup { name: "Familie".into(), list: d.list.clone(), ..Default::default() }], ..Default::default() };
        write(&pc, &kept).unwrap();
        assert!(pc.join("packages/git-1/git.exe").exists() && read(&pc).setups == kept.setups);
        write(&pc, &d).unwrap();
        // De Flashr-Client gaat als laatste mee, ook zonder andere programma's
        d.list[0].off = true; std::fs::write(base.join("any.exe"), b"MZ client").unwrap();
        put(&pc, &stick, &d, &t, Some(Ok((base.join("any.exe"), "ab".repeat(32)))), |_, _| {}).await.unwrap();
        assert!(stick.join(DIR).join("packages/flashr-client/Flashr-Client.exe").exists() && !stick.join(DIR).join("packages/git-1").exists() && String::from_utf16_lossy(&std::fs::read(stick.join(DIR).join(CONFIG)).unwrap().chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()).contains("args=|--client-install abab"));
        put(&pc, &stick, &d, &t, None, |_, _| {}).await.unwrap();
        assert!(!stick.join(DIR).exists());
        std::fs::remove_dir_all(&base).unwrap();
    }

    /// Stick voor een proef op een echte Windows (tools/try_deployer.ps1): FLASHR_STICK=map, FLASHR_PICK=namen met komma's.
    #[tokio::test]
    async fn fills_a_real_stick() {
        let (Ok(to), Ok(pick)) = (std::env::var("FLASHR_STICK"), std::env::var("FLASHR_PICK")) else { return };
        let base = std::env::temp_dir().join("flashr-pc"); let own = base.join("packages/broken-1"); std::fs::create_dir_all(&own).unwrap(); std::fs::create_dir_all(&to).unwrap();
        // Een pakket dat altijd mislukt; de rest hoort gewoon door te gaan
        std::fs::copy(r"C:\Windows\System32\findstr.exe", own.join("broken.exe")).unwrap();
        let mut list = vec![Pack { id: "broken-1".into(), name: "Broken".into(), file: "broken.exe".into(), args: "x C:\\nothing".into(), kind: "EXE".into(), ..Default::default() }];
        list.extend(pick.split(',').map(|i| Pack { id: i.into(), name: i.rsplit('.').next().unwrap().into(), kind: READY.into(), ..Default::default() }));
        let d = Deploy { list, ..Default::default() };
        let t = std::fs::read_to_string(std::env::var("FLASHR_TEXTS").unwrap()).map(|s| serde_json::from_str(&s).unwrap()).unwrap();
        let c = std::env::var("FLASHR_CLIENT").ok().map(|e| Ok((e.into(), "ab".repeat(32))));
        println!("skipped {:?}", put(&base, Path::new(&to), &d, &t, c, |_, _| {}).await.unwrap());
    }

    /// Echte installers bekijken: FLASHR_LOOK=map met .exe en .msi.
    #[test]
    fn looks_at_real_installers() {
        let Ok(dir) = std::env::var("FLASHR_LOOK") else { return };
        for e in std::fs::read_dir(dir).unwrap().flatten() { println!("{:?} {:?}", e.file_name(), look(&e.path()).map(|p| (p.0, p.2.len()))); }
    }
}
