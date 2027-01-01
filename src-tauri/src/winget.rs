//! Kant-en-klare programma's: zoekt in de openbare lijst van Microsoft (winget) de nieuwste versie, de download van de maker,
//! het controlegetal en de stille opties. De lijst is een SQLite-bestand; hier wordt alleen de ene tabel gelezen die nodig is.
use crate::deploy::Pack;
use serde_yaml_ng::Value;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const BASE: &str = "https://cdn.winget.microsoft.com/cache/";
fn err(e: impl std::fmt::Display) -> String { e.to_string() }

/// id -> (versie, eerste acht tekens van het kenmerk)
type Index = HashMap<String, (String, String)>;
static INDEX: Mutex<Option<(Instant, Arc<Index>)>> = Mutex::new(None);

async fn get(url: &str) -> Result<Vec<u8>, String> {
    static WEB: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    let web = match WEB.get() {
        Some(w) => w,
        None => { let w = reqwest::Client::builder().referer(false).user_agent(concat!("Flashr/", env!("CARGO_PKG_VERSION"))).connect_timeout(Duration::from_secs(15)).timeout(Duration::from_secs(90)).build().map_err(err)?; WEB.get_or_init(|| w) }
    };
    let mut last = String::new();
    for wait in [0u64, 2, 5] {
        tokio::time::sleep(Duration::from_secs(wait)).await;
        match web.get(url).send().await.and_then(|r| r.error_for_status()) {
            Ok(r) => match r.bytes().await { Ok(b) => return Ok(b.to_vec()), Err(e) => last = err(e) },
            Err(e) => { last = err(&e); if e.status().is_some_and(|s| s.is_client_error()) { break; } }
        }
    }
    Err(last)
}

// ---------- De lijst ----------

struct Db<'a> { b: &'a [u8], page: usize }
fn varint(b: &[u8], at: &mut usize) -> Option<u64> {
    let mut v = 0u64;
    for i in 0..9 { let x = *b.get(*at)?; *at += 1; if i == 8 { return Some(v << 8 | x as u64); } v = v << 7 | (x & 127) as u64; if x < 128 { return Some(v); } }
    None
}
fn be(b: &[u8], at: usize, n: usize) -> Option<usize> { Some(b.get(at..at + n)?.iter().fold(0, |a, x| a << 8 | *x as usize)) }

impl Db<'_> {
    /// Alle rijen van een tabel, elk als lijst van ruwe kolommen.
    fn rows(&self, root: usize, deep: usize, row: &mut dyn FnMut(Vec<&[u8]>)) -> Option<()> {
        if deep > 12 || root == 0 { return None; }
        let start = (root - 1) * self.page; let p = self.b.get(start..start + self.page)?;
        let h = if root == 1 { 100 } else { 0 };
        let (kind, n) = (p[h], be(p, h + 3, 2)?);
        let cells = h + if kind == 5 { 12 } else { 8 };
        for i in 0..n {
            let mut at = be(p, cells + i * 2, 2)?;
            if kind == 5 { self.rows(be(p, at, 4)?, deep + 1, row)?; continue; }
            if kind != 13 { return None; }
            let len = varint(p, &mut at)? as usize; varint(p, &mut at)?;
            // Wat niet op de bladzijde past staat op andere bladzijden
            let most = self.page - 35; let mut data;
            let body: &[u8] = if len <= most { p.get(at..at + len)? } else {
                if len > 1 << 20 { return None; }
                let least = (self.page - 12) * 32 / 255 - 23; let k = least + (len - least) % (self.page - 4); let here = if k <= most { k } else { least };
                data = p.get(at..at + here)?.to_vec(); let mut next = be(p, at + here, 4)?;
                while data.len() < len { if next == 0 { return None; } let s = (next - 1) * self.page; let o = self.b.get(s..s + self.page)?; let take = (len - data.len()).min(self.page - 4); data.extend_from_slice(&o[4..4 + take]); next = be(o, 0, 4)?; }
                &data
            };
            let mut t = 0; let head = varint(body, &mut t)? as usize; let mut v = head; let mut cols = vec![];
            while t < head { let s = varint(body, &mut t)? as usize; let n = match s { 0 | 8 | 9 => 0, 1..=4 => s, 5 => 6, 6 | 7 => 8, s => (s - 12) / 2 }; cols.push(body.get(v..v + n)?); v += n; }
            row(cols);
        }
        if kind == 5 { self.rows(be(p, h + 8, 4)?, deep + 1, row)?; }
        Some(())
    }
}

fn read_index(b: &[u8]) -> Option<Index> {
    if !b.starts_with(b"SQLite format 3\0") { return None; }
    let page = match be(b, 16, 2)? { 1 => 65536, n if n >= 512 => n, _ => return None };
    let db = Db { b, page }; let mut root = 0; let mut out = Index::new();
    db.rows(1, 0, &mut |c| if c.len() > 3 && c[0] == b"table" && c[1] == b"packages" { root = be(c[3], 0, c[3].len()).unwrap_or(0); })?;
    db.rows(root, 0, &mut |c| if c.len() > 7 && c[7].len() >= 4 {
        let s = |b: &[u8]| String::from_utf8_lossy(b).to_string();
        out.insert(s(c[1]), (s(c[4]), hex::encode(&c[7][..4])));
    })?;
    (out.len() > 1000).then_some(out)
}

async fn index() -> Result<Arc<Index>, String> {
    if let Some((t, i)) = INDEX.lock().unwrap().as_ref() { if t.elapsed() < Duration::from_secs(3 * 3600) { return Ok(i.clone()); } }
    let b = get(&format!("{BASE}source2.msix")).await?;
    let i = tokio::task::spawn_blocking(move || -> Option<Index> {
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(b)).ok()?; let mut o = vec![];
        z.by_name("Public/index.db").ok()?.take(200 << 20).read_to_end(&mut o).ok()?; read_index(&o)
    }).await.map_err(err)?.ok_or("The list of Microsoft could not be read.")?;
    let i = Arc::new(i); *INDEX.lock().unwrap() = Some((Instant::now(), i.clone())); Ok(i)
}

/// MSZIP: blokken "CK" + deflate, waarbij elk blok verder leest in wat er al uitgepakt is.
fn mszip(b: &[u8]) -> Option<Vec<u8>> {
    use miniz_oxide::inflate::{core::{decompress, inflate_flags, DecompressorOxide}, TINFLStatus};
    let mut i = b.windows(2).position(|w| w == b"CK")?; let mut out = vec![0u8; 0]; let mut at = 0;
    while b.get(i..i + 2) == Some(b"CK") && at < 32 << 20 {
        i += 2; out.resize(at + 65536, 0);
        let mut d = DecompressorOxide::new();
        let (s, used, made) = decompress(&mut d, &b[i..], &mut out, at, inflate_flags::TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF);
        if s != TINFLStatus::Done { return None; }
        at += made; i += used;
        // Vanaf het tweede blok staat er een lengte voor
        if b.get(i..i + 2) != Some(b"CK") { match b.get(i..).and_then(|r| r.windows(2).take(16).position(|w| w == b"CK")) { Some(n) => i += n, None => break } }
    }
    out.truncate(at); Some(out)
}

fn yaml(b: &[u8]) -> Result<Value, String> { serde_yaml_ng::from_slice(b).map_err(err) }
fn text<'a>(v: &'a Value, k: &str) -> &'a str { v.get(k).and_then(Value::as_str).unwrap_or("") }

/// Haalt iets op dat een vast controlegetal heeft.
async fn manifest(id: &str) -> Result<(String, Value), String> {
    let list = index().await?;
    let (_, hash) = list.get(id).ok_or("NOT_LISTED")?;
    let v = yaml(&mszip(&get(&format!("{BASE}packages/{id}/{hash}/versionData.mszyml")).await?).ok_or("The list of Microsoft could not be read.")?)?;
    let top = v.get("vD").and_then(|d| d.get(0)).ok_or("NOT_LISTED")?;
    let (path, sha) = (text(top, "rP").to_string(), text(top, "s256H").to_lowercase());
    if path.contains("..") || path.contains(':') { return Err("NOT_LISTED".into()); }
    let b = get(&format!("{BASE}{path}")).await?;
    if sha.len() == 64 { use sha2::Digest; if hex::encode(sha2::Sha256::digest(&b)) != sha { return Err("The list of Microsoft could not be read.".into()); } }
    let m = yaml(&b)?; let ver = match m.get("PackageVersion") { Some(Value::String(s)) => s.clone(), Some(Value::Number(n)) => n.to_string(), _ => String::new() };
    Ok((ver, m))
}

// ---------- De juiste installer kiezen ----------

/// Wat de maker opgeeft klopt niet altijd voor een pc waar niemand achter zit.
fn fixed_args(id: &str) -> Option<&'static str> {
    Some(match id {
        "Opera.Opera" | "Opera.OperaGX" => "/silent /allusers=1 /launchopera=0 /setdefaultbrowser=0",
        "Vivaldi.Vivaldi" => "--vivaldi-silent --do-not-launch-chrome --system-level",
        "Cygwin.Cygwin" => "--quiet-mode --wait",
        "MiKTeX.MiKTeX" => "--unattended --shared",
        _ => return None,
    })
}

#[derive(Debug, Clone, Default)]
pub struct Plan { pub id: String, pub version: String, pub name: String, pub url: String, pub sha: String, pub kind: String, pub args: String, pub codes: String, pub user: bool, pub nested: Vec<String>, pub unzip: bool, pub needs: Vec<String>,
    /// Hieraan is het te herkennen als het op een pc staat: productcodes, namen in Windows, en het versienummer daar.
    pub products: Vec<String>, pub titles: Vec<String>, pub shown: String }

/// Waarde van de installer, of anders die voor het hele programma.
fn pick<'a>(m: &'a Value, i: &'a Value, k: &str) -> Option<&'a Value> { i.get(k).filter(|v| !v.is_null()).or_else(|| m.get(k)).filter(|v| !v.is_null()) }
fn word<'a>(m: &'a Value, i: &'a Value, k: &str) -> &'a str { pick(m, i, k).and_then(Value::as_str).unwrap_or("") }

pub fn plan(id: &str, version: &str, m: &Value) -> Result<Plan, String> {
    let all = m.get("Installers").and_then(Value::as_sequence).ok_or("NOT_LISTED")?;
    // Voorkeur: 64-bit, voor iedereen op de pc, een gewone installer
    let score = |i: &Value| -> i32 {
        let arch = match word(m, i, "Architecture") { "x64" => 0, "neutral" => 10, "x86" => 20, _ => 1000 };
        let scope = match word(m, i, "Scope") { "machine" => 0, "user" => 4, _ => 2 };
        let kind = match word(m, i, "InstallerType") { "msix" | "appx" | "msstore" => 6, "portable" => 5, "zip" => if word(m, i, "NestedInstallerType") == "portable" { 5 } else { 3 }, _ => 0 };
        let lang = match word(m, i, "InstallerLocale").to_lowercase().as_str() { "" | "en-us" | "en" => 0, _ => 50 };
        arch + scope + kind + lang
    };
    let i = all.iter().filter(|i| score(i) < 900 && text(i, "InstallerUrl").starts_with("http") && text(i, "InstallerSha256").len() == 64).min_by_key(|i| score(i)).ok_or("NO_INSTALLER")?;
    let outer = word(m, i, "InstallerType"); let unzip = outer == "zip";
    let t = if unzip { word(m, i, "NestedInstallerType") } else { outer };
    let sw = |k: &str| i.get("InstallerSwitches").and_then(|s| s.get(k)).or_else(|| m.get("InstallerSwitches").and_then(|s| s.get(k))).and_then(Value::as_str).unwrap_or("").trim().to_string();
    let (kind, usual) = match t {
        "msi" | "wix" => ("MSI", "/qn /norestart"), "burn" => ("WiX", "/quiet /norestart"), "nullsoft" => ("NSIS", "/S"),
        "inno" => ("Inno Setup", "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART"), "msix" | "appx" => ("MSIX", ""), "portable" => ("Portable", ""), "exe" => ("EXE", ""),
        _ => return Err("NO_INSTALLER".into()),
    };
    let mut args = sw("Silent"); if args.is_empty() { args = sw("SilentWithProgress"); } if args.is_empty() { args = usual.into(); }
    // Een .msi altijd zonder venster en zonder zelf te herstarten
    if kind == "MSI" { let low = args.to_lowercase(); if !low.contains("/q") && !low.contains("-q") { args = format!("/qn {args}"); } if !low.contains("norestart") && !low.contains("reallysuppress") { args += " /norestart"; } }
    let more = sw("Custom"); if !more.is_empty() && !args.contains(&more) { args = format!("{args} {more}"); }
    if let Some(f) = fixed_args(id) { args = f.into(); }
    let args = if kind == "MSIX" || kind == "Portable" { String::new() } else { args.replace(['\r', '\n'], " ").trim().to_string() };
    let mut codes: Vec<i64> = pick(m, i, "InstallerSuccessCodes").and_then(Value::as_sequence).into_iter().flatten().filter_map(Value::as_i64).collect();
    for c in pick(m, i, "ExpectedReturnCodes").and_then(Value::as_sequence).into_iter().flatten() {
        if matches!(text(c, "ReturnResponse"), "alreadyInstalled" | "downgrade") { codes.extend(c.get("InstallerReturnCode").and_then(Value::as_i64)); }
    }
    let nested = pick(m, i, "NestedInstallerFiles").and_then(Value::as_sequence).into_iter().flatten().map(|f| text(f, "RelativeFilePath").replace('\\', "/")).filter(|f| !f.is_empty()).collect::<Vec<_>>();
    if unzip && nested.is_empty() { return Err("NO_INSTALLER".into()); }
    let needs = pick(m, i, "Dependencies").and_then(|d| d.get("PackageDependencies")).and_then(Value::as_sequence).into_iter().flatten().map(|d| text(d, "PackageIdentifier").to_string()).filter(|d| !d.is_empty()).collect();
    let entries: Vec<&Value> = pick(m, i, "AppsAndFeaturesEntries").and_then(Value::as_sequence).into_iter().flatten().collect();
    let list = |own: &[&str], k: &str| own.iter().map(|x| x.to_string()).chain(entries.iter().map(|e| text(e, k).to_string())).filter(|x| !x.is_empty()).collect::<Vec<_>>();
    let (products, titles) = (list(&[word(m, i, "ProductCode"), word(m, i, "PackageFamilyName")], "ProductCode"), list(&[], "DisplayName"));
    let shown = entries.iter().map(|e| text(e, "DisplayVersion")).find(|v| !v.is_empty()).unwrap_or("").to_string();
    Ok(Plan { products, titles, shown, id: id.into(), version: version.into(), name: text(m, "PackageName").into(), url: text(i, "InstallerUrl").into(), sha: text(i, "InstallerSha256").to_lowercase(), kind: kind.into(), args,
        codes: codes.iter().map(i64::to_string).collect::<Vec<_>>().join(","), user: word(m, i, "ElevationRequirement") == "elevationProhibited", nested, unzip, needs })
}

pub async fn find(id: &str) -> Result<Plan, String> { let (v, m) = manifest(id).await?; plan(id, &v, &m) }

/// Mapnaam voor een programma uit de lijst.
pub fn slug(id: &str) -> String { id.to_lowercase().chars().map(|c| if c.is_ascii_lowercase() || c.is_ascii_digit() { c } else { '-' }).take(60).collect() }

/// Naam voor het gedownloade bestand; de soort bepaalt hoe het straks gestart wordt.
fn file_name(p: &Plan) -> String {
    let url = p.url.split(['?', '#']).next().unwrap_or(""); let raw = crate::netd::pct_decode(url.rsplit('/').next().unwrap_or(""));
    let clean: String = raw.chars().map(|c| if c.is_ascii_alphanumeric() || "._-+ ()".contains(c) { c } else { '-' }).collect::<String>().trim_matches(['.', ' ']).chars().rev().take(90).collect::<Vec<_>>().into_iter().rev().collect();
    let ends: &[&str] = if p.unzip { &["zip"] } else { match p.kind.as_str() { "MSI" => &["msi"], "MSIX" => &["msix", "msixbundle", "appx", "appxbundle"], _ => &["exe"] } };
    if ends.iter().any(|e| clean.to_lowercase().ends_with(&format!(".{e}")) && clean.len() > e.len() + 1) { clean } else { format!("setup.{}", ends[0]) }
}

fn inside(f: &str) -> bool { !f.is_empty() && Path::new(f).components().all(|c| matches!(c, Component::Normal(_))) && !f.contains(':') }

fn unpack(zip: &Path, to: &Path) -> Result<(), String> {
    let mut z = zip::ZipArchive::new(std::fs::File::open(zip).map_err(err)?).map_err(err)?; let mut total = 0u64;
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(err)?; let name = f.name().map_err(err)?.replace('\\', "/");
        let name = name.trim_start_matches("./");
        if name.ends_with('/') || name.is_empty() { continue; }
        if !inside(name) { return Err("This archive holds a path that is not allowed.".into()); }
        let dest = to.join(name); std::fs::create_dir_all(dest.parent().unwrap_or(to)).map_err(err)?;
        let mut o = std::fs::File::create(&dest).map_err(err)?; total += std::io::copy(&mut f.by_ref().take(20 << 30), &mut o).map_err(err)?; o.flush().map_err(err)?;
        if total > 20 << 30 { return Err("This archive is too large.".into()); }
    }
    Ok(())
}

/// Heeft dit programma een eigen venster? Anders hoort het bij de opdrachtregel.
fn has_window(exe: &Path) -> bool {
    let mut b = vec![]; let _ = std::fs::File::open(exe).map(|f| f.take(4096).read_to_end(&mut b));
    let at = |i: usize, n: usize| b.get(i..i + n).map(|x| x.iter().rev().fold(0usize, |a, v| a << 8 | *v as usize)).unwrap_or(0);
    let pe = at(0x3c, 4); at(pe + 24 + 68, 2) == 2
}

/// Haalt één programma op en zet het klaar in `dir`. Staat deze versie er al, dan blijft het zo.
pub async fn fetch(dir: &Path, p: &Plan, on: impl FnMut(u64, u64)) -> Result<Pack, String> {
    let to = dir.join(slug(&p.id)); let mark = to.join("flashr.json"); let key = format!("{} {} {} 2", p.sha, p.args, p.codes);
    if let Some((k, pack)) = std::fs::read_to_string(&mark).ok().and_then(|t| serde_json::from_str::<(String, Pack)>(&t).ok()) { if k == key && to.join("files").join(&pack.file).is_file() { return Ok(pack); } }
    let _ = std::fs::remove_dir_all(&to); let files = to.join("files"); std::fs::create_dir_all(&files).map_err(err)?;
    let name = file_name(p); let got = if p.unzip { to.join("download.zip") } else { files.join(&name) };
    crate::util::download_verified(&p.url, &p.sha, &got, on).await?;
    let mut file = name;
    if p.unzip {
        let (a, b) = (got.clone(), files.clone()); tokio::task::spawn_blocking(move || unpack(&a, &b)).await.map_err(err)??;
        let _ = std::fs::remove_file(&got); let first = &p.nested[0];
        // Namen in een zip mogen in hoofdletters verschillen van wat de lijst zegt
        file = find_file(&files, first).ok_or("NO_INSTALLER")?;
        // Van een Store-pakket in een zip telt alleen het pakket zelf; Windows struikelt over de rest
        if p.kind == "MSIX" {
            let base = Path::new(&file).file_name().unwrap_or_default().to_owned(); let keep = to.join(&base);
            std::fs::rename(files.join(&file), &keep).map_err(err)?; std::fs::remove_dir_all(&files).map_err(err)?; std::fs::create_dir_all(&files).map_err(err)?;
            std::fs::rename(&keep, files.join(&base)).map_err(err)?; file = base.to_string_lossy().to_string();
        }
    }
    for e in std::fs::read_dir(&files).map_err(err)?.flatten() { if e.file_name().to_string_lossy().ends_with(".sha256") { let _ = std::fs::remove_file(e.path()); } }
    let mut args = p.args.clone();
    if p.kind == "Portable" { args = if has_window(&files.join(&file)) { "window".into() } else { "console".into() }; }
    let pack = Pack { id: slug(&p.id), name: p.name.clone(), version: p.version.clone(), file, kind: p.kind.clone(), args, codes: p.codes.clone(), user: p.user, bytes: size(&files), ..Default::default() };
    std::fs::write(&mark, serde_json::to_string(&(key, &pack)).map_err(err)?).map_err(err)?;
    Ok(pack)
}

fn find_file(dir: &Path, want: &str) -> Option<String> {
    if !inside(want) { return None; }
    if dir.join(want).is_file() { return Some(want.to_string()); }
    let mut at = PathBuf::new();
    for c in want.split('/') { let n = std::fs::read_dir(dir.join(&at)).ok()?.flatten().map(|e| e.file_name().to_string_lossy().to_string()).find(|n| n.eq_ignore_ascii_case(c))?; at.push(n); }
    dir.join(&at).is_file().then(|| at.to_string_lossy().replace('\\', "/"))
}
fn size(d: &Path) -> u64 { std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| if e.path().is_dir() { size(&e.path()) } else { e.metadata().map(|m| m.len()).unwrap_or(0) }).sum() }

/// Alles wat nodig is, op volgorde: eerst wat een programma nodig heeft, dan het programma zelf.
/// Bij een MSIX gaan de onderdelen mee in dezelfde map, want Windows wil ze tegelijk hebben.
pub async fn plans(ids: &[String]) -> (Vec<(Plan, Vec<Plan>)>, Vec<(String, String)>) {
    let mut out: Vec<(Plan, Vec<Plan>)> = vec![]; let mut bad = vec![];
    for id in ids {
        if out.iter().any(|p| &p.0.id == id) { continue; }
        let p = match find(id).await { Ok(p) => p, Err(e) => { bad.push((id.clone(), e)); continue; } };
        let mut needs = vec![]; let mut todo = p.needs.clone(); let mut seen = vec![id.clone()]; let mut fail = None;
        while let Some(n) = todo.pop() {
            if seen.contains(&n) || seen.len() > 12 { continue; }
            seen.push(n.clone());
            match find(&n).await { Ok(d) => { todo.extend(d.needs.clone()); needs.insert(0, d); } Err(e) => { fail = Some(e); break; } }
        }
        if let Some(e) = fail { bad.push((id.clone(), e)); continue; }
        let (with, before): (Vec<_>, Vec<_>) = needs.into_iter().partition(|d| p.kind == "MSIX" && d.kind == "MSIX");
        for d in before { if !out.iter().any(|x| x.0.id == d.id) && !ids.contains(&d.id) { out.push((d, vec![])); } else if ids.contains(&d.id) && !out.iter().any(|x| x.0.id == d.id) { out.push((d, vec![])); } }
        out.push((p, with));
    }
    (out, bad)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_right_installer() {
        let m = yaml(b"PackageName: X\nInstallerType: exe\nInstallerSwitches:\n  Custom: /noicons\nInstallers:\n- Architecture: x86\n  InstallerUrl: https://a/x86.exe\n  InstallerSha256: '0000000000000000000000000000000000000000000000000000000000000000'\n- Architecture: x64\n  Scope: user\n  InstallerType: inno\n  InstallerUrl: https://a/u%20ser.exe\n  InstallerSha256: '1111111111111111111111111111111111111111111111111111111111111111'\n- Architecture: x64\n  Scope: machine\n  InstallerType: wix\n  InstallerUrl: https://a/get?file=1\n  InstallerSha256: '2222222222222222222222222222222222222222222222222222222222222222'\n- Architecture: arm64\n  InstallerUrl: https://a/arm.exe\n  InstallerSha256: '3333333333333333333333333333333333333333333333333333333333333333'\n").unwrap();
        let p = plan("A.X", "1", &m).unwrap();
        assert_eq!((p.kind.as_str(), p.args.as_str(), file_name(&p).as_str()), ("MSI", "/qn /norestart /noicons", "setup.msi"));
        assert!(p.sha.starts_with('2'));
        assert_eq!(slug("Notepad++.Notepad++"), "notepad---notepad--");
        assert!(!inside("../x") && !inside("/x") && !inside("c:/x") && inside("a/b.exe"));
    }

    /// Echte lijst van Microsoft: FLASHR_WINGET=bestand met één id per regel. Met FLASHR_WINGET_GET ook echt downloaden.
    #[tokio::test]
    async fn reads_the_real_list() {
        let Ok(f) = std::env::var("FLASHR_WINGET") else { return };
        let ids: Vec<String> = std::fs::read_to_string(f).unwrap().lines().map(str::to_string).collect();
        let sem = Arc::new(tokio::sync::Semaphore::new(12)); index().await.unwrap();
        let mut jobs = vec![];
        for id in ids { let s = sem.clone(); jobs.push(tokio::spawn(async move { let _p = s.acquire().await; let r = find(&id).await; (id, r) })); }
        let mut bad = 0;
        for j in jobs { let (id, r) = j.await.unwrap(); match r { Ok(p) => {
                println!("ok {id} {} {} [{}] {} {} {:?} {}", p.version, p.kind, p.args, if p.user { "user" } else { "" }, p.codes, p.needs, file_name(&p));
                if std::env::var("FLASHR_WINGET_GET").is_ok() { let d = std::env::temp_dir().join("flashr-winget"); println!("   {:?}", fetch(&d, &p, |_, _| {}).await); }
            } Err(e) => { bad += 1; println!("BAD {id} {e}"); } } }
        println!("bad {bad}");
    }
}
