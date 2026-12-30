//! Eigen bestanden: de verkenner in de app, en een back-up in de vaste map Backup op de stick.

use crate::builder::{self, BusyGuard};
use crate::job::{self, Job};
use crate::lock::{self, Lock};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};

pub const DIR: &str = "Backup";
/// Staat in de map Backup: hieraan is te zien dat de stick Backup Ready is.
const STATE: &str = ".flashr-backup.json";
/// Met dit bestand slaat het bootmenu de map over, anders komt een ISO uit de back-up in het menu.
const IGNORE: &str = ".ventoyignore";
const PART: &str = ".flashr-part";
/// Van Flashr zelf, geen bestanden van de gebruiker.
const OWN: [&str; 4] = [STATE, IGNORE, lock::FILE, lock::KEY];
const JUNK: [&str; 4] = ["desktop.ini", "thumbs.db", ".ds_store", ".localized"];

const IMAGES: [&str; 6] = ["jpg", "jpeg", "png", "webp", "gif", "bmp"];
const PHOTOS: [&str; 6] = ["heic", "heif", "tif", "tiff", "dng", "cr2"];
const MEDIA: [&str; 14] = ["mp3", "wav", "flac", "ogg", "m4a", "aac", "wma", "mp4", "mov", "mkv", "avi", "webm", "wmv", "m4v"];
const DOCS: [&str; 12] = ["pdf", "txt", "doc", "docx", "odt", "rtf", "xls", "xlsx", "ods", "csv", "ppt", "pptx"];
const BOOT: [&str; 6] = ["iso", "img", "wim", "vhd", "vhdx", "efi"];

fn ext(p: &Path) -> String { p.extension().unwrap_or_default().to_string_lossy().to_lowercase() }
pub fn name_of(p: &Path) -> String { p.file_name().unwrap_or_default().to_string_lossy().to_string() }
fn kind(p: &Path) -> &'static str {
    let e = ext(p); let e = e.as_str();
    if IMAGES.contains(&e) || PHOTOS.contains(&e) { "image" } else if MEDIA.contains(&e) { "media" } else if DOCS.contains(&e) { "doc" } else if BOOT.contains(&e) { "boot" } else { "other" }
}
fn secs(m: &std::fs::Metadata) -> u64 { m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0) }
fn say(p: &Path, e: std::io::Error) -> String { format!("{}: {e}", name_of(p)) }

/// Werk met bestanden hoort niet op de draad van het venster.
async fn off<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

/* ---------- Verkenner ---------- */

#[derive(Serialize)]
pub struct Place { id: &'static str, name: String, path: PathBuf }
#[derive(Serialize)]
pub struct Places { pc: String, places: Vec<Place>, drives: Vec<Place> }

#[cfg(windows)]
fn drives() -> Vec<Place> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLogicalDrives() -> u32;
        fn GetDriveTypeW(root: *const u16) -> u32;
    }
    let bits = unsafe { GetLogicalDrives() };
    (0..26u8).filter(|i| bits >> i & 1 == 1).filter_map(|i| {
        let l = (b'A' + i) as char;
        let root: Vec<u16> = format!("{l}:\\").encode_utf16().chain(Some(0)).collect();
        // Verwisselbaar, vast en netwerk; geen cd-spelers of lege letters
        matches!(unsafe { GetDriveTypeW(root.as_ptr()) }, 2..=4).then(|| Place { id: "drive", name: format!("{l}:"), path: format!("{l}:\\").into() })
    }).collect()
}
#[cfg(not(windows))]
fn drives() -> Vec<Place> {
    let user = std::env::var("USER").unwrap_or_default();
    let mut out: Vec<Place> = [format!("/run/media/{user}"), format!("/media/{user}"), "/mnt".into(), "/Volumes".into()].iter()
        .filter_map(|d| std::fs::read_dir(d).ok()).flat_map(|r| r.flatten()).filter(|e| e.path().is_dir())
        .map(|e| Place { id: "drive", name: name_of(&e.path()), path: e.path() }).collect();
    out.push(Place { id: "drive", name: "/".into(), path: "/".into() });
    out
}

fn pc_name() -> String {
    let n = std::env::var("COMPUTERNAME").ok().or_else(|| std::fs::read_to_string("/etc/hostname").ok()).unwrap_or_default();
    clean(n.trim()).unwrap_or_else(|_| "PC".into())
}

#[tauri::command]
pub async fn fs_places(app: AppHandle) -> Result<Places, String> {
    off(move || {
        let p = app.path();
        let places = [("desk", p.desktop_dir()), ("docs", p.document_dir()), ("pics", p.picture_dir()), ("dl", p.download_dir()), ("music", p.audio_dir()), ("vids", p.video_dir())]
            .into_iter().filter_map(|(id, d)| d.ok().filter(|d| d.is_dir()).map(|path| Place { id, name: name_of(&path), path })).collect();
        Ok(Places { pc: pc_name(), places, drives: drives() })
    }).await
}

#[derive(Serialize)]
pub struct Entry { name: String, path: PathBuf, dir: bool, size: u64, date: u64, kind: &'static str, /** aantal onderdelen in een map */ count: Option<usize> }

fn hidden(name: &str, _m: &std::fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if _m.file_attributes() & 0x6 != 0 { return true; } // verborgen of systeem
    }
    name.starts_with('.') || name.starts_with('$') || JUNK.contains(&name.to_lowercase().as_str())
}
fn visible(dir: &Path) -> std::io::Result<Vec<(PathBuf, std::fs::Metadata)>> {
    Ok(std::fs::read_dir(dir)?.flatten().filter_map(|e| {
        let m = e.metadata().ok()?; // volgt geen koppelingen
        (!m.is_symlink() && !hidden(&e.file_name().to_string_lossy(), &m)).then(|| (e.path(), m))
    }).collect())
}

#[tauri::command]
pub async fn fs_list(path: PathBuf) -> Result<Vec<Entry>, String> {
    off(move || {
        let all = visible(&path).map_err(|e| say(&path, e))?;
        let count = all.iter().filter(|x| x.1.is_dir()).count() <= 300;
        // Versleutelde bestanden tonen met hun gewone naam
        let locked = lock::around(&path).is_some();
        Ok(all.into_iter().map(|(p, m)| (if locked && m.is_file() { lock::plain_path(&p) } else { p }, m)).map(|(p, m)| Entry {
            name: name_of(&p), dir: m.is_dir(), size: if m.is_dir() { 0 } else { m.len() }, date: secs(&m), kind: if m.is_dir() { "dir" } else { kind(&p) },
            count: if m.is_dir() && count { visible(&p).ok().map(|v| v.len()) } else { None }, path: p,
        }).collect())
    }).await
}

/// Alles in een map, ook onderliggende mappen. Koppelingen niet: die wijzen vaak naar iets anders of in een kringetje.
pub fn walk(p: &Path, out: &mut Vec<(PathBuf, u64, u64)>, dirs: &mut Vec<PathBuf>, bad: &mut Vec<String>) {
    let Ok(m) = std::fs::symlink_metadata(p) else { bad.push(name_of(p)); return };
    if m.is_symlink() { return; }
    if !m.is_dir() {
        let n = name_of(p);
        if m.is_file() && !JUNK.contains(&n.to_lowercase().as_str()) && !n.ends_with(PART) && !OWN.contains(&n.as_str()) { out.push((p.into(), m.len(), secs(&m))); }
        return;
    }
    dirs.push(p.into());
    match std::fs::read_dir(p) {
        Ok(rd) => rd.flatten().for_each(|e| walk(&e.path(), out, dirs, bad)),
        Err(_) => bad.push(name_of(p)),
    }
}

/// Halve kopieën van een afgebroken back-up.
pub fn sweep(dir: &Path) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let Ok(t) = e.file_type() else { continue };
        if t.is_dir() { sweep(&e.path()) } else if name_of(&e.path()).ends_with(PART) { let _ = std::fs::remove_file(e.path()); }
    }
}

#[derive(Serialize, Default)]
pub struct Info { files: usize, bytes: u64, image: usize, media: usize, doc: usize, boot: usize, /** nieuwste bestand */ date: u64 }

/// Grootte en soort inhoud van een map of bestand, voor de slimme plek.
#[tauri::command]
pub async fn fs_info(path: PathBuf) -> Result<Info, String> {
    off(move || {
        let (mut f, mut i) = (vec![], Info::default());
        walk(&lock::real(&path), &mut f, &mut vec![], &mut vec![]);
        for (p, size, date) in f {
            i.files += 1; i.bytes += size; i.date = i.date.max(date);
            match kind(&lock::plain_path(&p)) { "image" => i.image += 1, "media" => i.media += 1, "doc" => i.doc += 1, "boot" => i.boot += 1, _ => {} }
        }
        Ok(i)
    }).await
}

static THUMBS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(3);

/// Foto verkleind en rechtop, als JPEG.
#[tauri::command]
pub async fn fs_image(path: PathBuf, max: u32) -> Result<tauri::ipc::Response, String> {
    let _turn = THUMBS.acquire().await.map_err(|e| e.to_string())?;
    off(move || picture(&path, max.clamp(32, 2400)).map(tauri::ipc::Response::new)).await
}
fn picture(path: &Path, max: u32) -> Result<Vec<u8>, String> {
    use image::ImageDecoder;
    if !IMAGES.contains(&ext(path).as_str()) || std::fs::metadata(lock::real(path)).map_err(|e| say(path, e))?.len() > 80 << 20 { return Err("No preview".into()); }
    let mut b = vec![];
    lock::open(path)?.read_to_end(&mut b).map_err(|e| e.to_string())?;
    let mut d = image::ImageReader::new(std::io::Cursor::new(b)).with_guessed_format().map_err(|e| e.to_string())?.into_decoder().map_err(|e| e.to_string())?;
    let turn = d.orientation().map_err(|e| e.to_string())?;
    let mut img = image::DynamicImage::from_decoder(d).map_err(|e| e.to_string())?;
    if img.width().max(img.height()) > max { img = img.thumbnail(max, max); }
    img.apply_orientation(turn);
    // JPEG kent geen doorzichtig: op wit zetten
    let rgba = img.to_rgba8();
    let rgb = image::RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| { let p = rgba.get_pixel(x, y).0; let a = p[3] as u32; image::Rgb([0, 1, 2].map(|i| ((p[i] as u32 * a + 255 * (255 - a)) / 255) as u8)) });
    let mut out = vec![];
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 82).encode_image(&rgb).map_err(|e| e.to_string())?;
    Ok(out)
}

/// Begin van een tekstbestand.
#[tauri::command]
pub async fn fs_text(path: PathBuf) -> Result<String, String> {
    off(move || {
        let mut b = vec![];
        lock::open(&path)?.take(64 << 10).read_to_end(&mut b).map_err(|e| say(&path, e))?;
        if b.contains(&0) { return Err("No preview".into()); }
        Ok(String::from_utf8_lossy(&b).to_string())
    }).await
}

/// Openen met het programma van de pc. Alleen documenten, foto's en media: nooit een programma starten.
/// Een versleuteld bestand gaat open als tijdelijke kopie op de pc.
#[tauri::command]
pub async fn fs_open(app: AppHandle, path: PathBuf) -> Result<(), String> {
    let at = lock::real(&path);
    if !at.is_file() || !matches!(kind(&path), "image" | "media" | "doc") { return Err("Flashr only opens documents, photos, music and videos.".into()); }
    let path = if at == path { path } else { let dir = view_dir(&app)?; off(move || lock::view(&dir, &path)).await? };
    tauri_plugin_opener::open_path(&path, None::<&str>).map_err(|e| e.to_string())
}

pub fn view_dir(app: &AppHandle) -> Result<PathBuf, String> { Ok(app.path().app_cache_dir().map_err(|e| e.to_string())?.join("view")) }

/* ---------- Map Backup op de stick ---------- */

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(default)]
pub struct State {
    layout: String,
    /// Laatste back-up (seconden), 0 = nog geen
    made: u64,
    /// Plek in de map Backup → waar het vandaan komt. Zo wordt dezelfde map de volgende keer bijgewerkt.
    from: BTreeMap<String, String>,
}
#[derive(Serialize)]
pub struct Ready { #[serde(flatten)] state: State, path: PathBuf, /** wachtwoord: ontgrendeld of op slot */ lock: Option<&'static str>, /** omzetten niet afgemaakt */ half: bool }

fn load(root: &Path) -> Option<State> { serde_json::from_str(&std::fs::read_to_string(root.join(DIR).join(STATE)).ok()?).ok() }
fn store(root: &Path, s: &State) -> Result<(), String> {
    let p = root.join(DIR).join(STATE);
    std::fs::write(&p, serde_json::to_string_pretty(s).unwrap_or_default()).map_err(|e| say(&p, e))
}

/// Naam die op elk systeem en elk soort stick mag.
fn clean(n: &str) -> Result<String, String> {
    let n = n.trim();
    let stem = n.split('.').next().unwrap_or_default().to_uppercase();
    let device = ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str()) || stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.ends_with(|c: char| c.is_ascii_digit());
    if n.is_empty() || n.len() > 200 || n.starts_with('.') || n.ends_with('.') || device || n.chars().any(|c| c.is_control() || "/\\:*?\"<>|".contains(c)) { return Err(format!("This name can't be used: {n}")); }
    Ok(n.into())
}
/// Plek binnen de map Backup; nooit erbuiten.
fn inside(root: &Path, at: &[String]) -> Result<PathBuf, String> {
    let mut p = root.join(DIR);
    for n in at {
        if n.is_empty() || n == "." || n == ".." || OWN.contains(&n.as_str()) || n.ends_with(PART) || n.contains(['/', '\\', ':', '\0']) { return Err(format!("This name can't be used: {n}")); }
        p.push(n);
        if std::fs::symlink_metadata(&p).is_ok_and(|m| m.is_symlink()) { return Err(format!("This is a shortcut: {n}")); }
    }
    Ok(p)
}
/// Verplaatst of hernoemd: de herkomst verhuist mee. `None` = weggehaald.
fn rename_from(s: &mut State, old: &[String], new: Option<&[String]>) {
    let (old, new) = (old.join("/"), new.map(|n| n.join("/")));
    s.from = std::mem::take(&mut s.from).into_iter().filter_map(|(k, v)| match k.strip_prefix(&old) {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => new.as_ref().map(|n| (format!("{n}{rest}"), v)),
        _ => Some((k, v)),
    }).collect();
}
/// "Foto's (2)" als "Foto's" al bestaat.
fn free_name(dir: &Path, name: &str) -> String {
    let p = Path::new(name);
    let (stem, e) = match p.extension() { Some(e) if !dir.join(name).is_dir() => (p.file_stem().unwrap_or_default().to_string_lossy().to_string(), format!(".{}", e.to_string_lossy())), _ => (name.to_string(), String::new()) };
    if !lock::taken(&dir.join(name)) { return name.into(); }
    (2..).map(|i| format!("{stem} ({i}){e}")).find(|n| !lock::taken(&dir.join(n))).unwrap()
}

#[tauri::command]
pub async fn backup_state(disk_id: String) -> Result<Option<Ready>, String> {
    let Some(root) = builder::mount_of(&disk_id).await? else { return Ok(None) };
    let l = lock::active(&root);
    Ok(load(&root).map(|state| Ready { state, path: root.join(DIR), half: l.as_ref().is_some_and(|l| l.half), lock: l.map(|l| if l.identity().is_some() { "open" } else { "shut" }) }))
}

/// Stick klaarmaken: map Backup met de gekozen indeling. Wat er al staat blijft staan.
#[tauri::command]
pub async fn backup_setup(disk_id: String, layout: String, dirs: Vec<Vec<String>>) -> Result<(), String> {
    let _busy = BusyGuard::take(&disk_id)?;
    let root = builder::stick_root(&disk_id).await?;
    off(move || setup(&root, layout, dirs)).await
}
fn setup(root: &Path, layout: String, dirs: Vec<Vec<String>>) -> Result<(), String> {
    let mut all = vec![];
    for d in dirs { let d = d.iter().map(|n| clean(n)).collect::<Result<Vec<_>, _>>()?; all.push(inside(root, &d)?); }
    let base = root.join(DIR);
    std::fs::create_dir_all(&base).map_err(|e| say(&base, e))?;
    for d in all { std::fs::create_dir_all(&d).map_err(|e| say(&d, e))?; }
    std::fs::write(base.join(IGNORE), b"").map_err(|e| say(&base, e))?;
    store(root, &State { layout, ..load(root).unwrap_or_default() })
}

/// Kleine wijziging in de map Backup.
async fn change(disk_id: String, f: impl FnOnce(&Path, &mut State) -> Result<(), String> + Send + 'static) -> Result<(), String> {
    let _busy = BusyGuard::take(&disk_id)?;
    let root = builder::stick_root(&disk_id).await?;
    off(move || {
        let mut s = load(&root).ok_or("This stick is not Backup Ready.")?;
        let r = f(&root, &mut s);
        store(&root, &s)?;
        r
    }).await
}
#[tauri::command]
pub async fn backup_mkdir(disk_id: String, at: Vec<String>, name: String) -> Result<(), String> {
    change(disk_id, move |root, _| { let p = inside(root, &at)?.join(clean(&name)?); if lock::real(&p).is_file() { return Err(format!("There already is something called {name}.")); } std::fs::create_dir_all(&p).map_err(|e| say(&p, e)) }).await
}
#[tauri::command]
pub async fn backup_rename(disk_id: String, at: Vec<String>, name: String) -> Result<(), String> {
    change(disk_id, move |root, s| rename(root, s, &at, &name)).await
}
fn rename(root: &Path, s: &mut State, at: &[String], name: &str) -> Result<(), String> {
    let (seen, name) = (inside(root, at)?, clean(name)?);
    let old = lock::real(&seen);
    let mut to = at.to_vec();
    *to.last_mut().ok_or("The folder Backup itself keeps its name.")? = name.clone();
    let new = inside(root, &to)?;
    // Alleen andere hoofdletters mag wel
    if lock::taken(&new) && !name.eq_ignore_ascii_case(&name_of(&seen)) { return Err(format!("There already is something called {name}.")); }
    std::fs::rename(&old, if old == seen { new } else { lock::with_suf(&new) }).map_err(|e| say(&old, e))?;
    rename_from(s, at, Some(&to));
    Ok(())
}
#[tauri::command]
pub async fn backup_move(disk_id: String, items: Vec<Vec<String>>, to: Vec<String>) -> Result<(), String> {
    change(disk_id, move |root, s| relocate(root, s, &items, &to)).await
}
fn relocate(root: &Path, s: &mut State, items: &[Vec<String>], to: &[String]) -> Result<(), String> {
    let dir = inside(root, to)?;
    for at in items {
        let Some((name, parent)) = at.split_last() else { return Err("The folder Backup itself can't be moved.".into()) };
        if parent == to { continue; }
        if to.starts_with(at) { return Err(format!("{name} can't go into itself.")); }
        let seen = inside(root, at)?;
        let old = lock::real(&seen);
        std::fs::create_dir_all(&dir).map_err(|e| say(&dir, e))?;
        let name = free_name(&dir, name);
        let new = dir.join(&name);
        std::fs::rename(&old, if old == seen { new } else { lock::with_suf(&new) }).map_err(|e| say(&old, e))?;
        rename_from(s, at, Some(&[to, &[name]].concat()));
    }
    Ok(())
}
#[tauri::command]
pub async fn backup_delete(disk_id: String, items: Vec<Vec<String>>) -> Result<(), String> {
    change(disk_id, move |root, s| {
        for at in &items {
            if at.is_empty() { return Err("The folder Backup itself stays.".into()); }
            let p = lock::real(&inside(root, at)?);
            if p.is_dir() { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) }.map_err(|e| say(&p, e))?;
            rename_from(s, at, None);
        }
        Ok(())
    }).await
}

/* ---------- Kopiëren ---------- */

#[derive(Deserialize)]
pub struct Pick { from: PathBuf, to: Vec<String>, /** andere naam op de stick, zoals Documenten voor Documents */ #[serde(default)] name: Option<String> }
#[derive(Serialize, Default, Debug)]
pub struct Copied { copied: usize, same: usize, bytes: u64, /** niet gelukt, met reden */ failed: Vec<String>, folder: PathBuf }
#[derive(Serialize, Clone)]
struct Step<'a> { step: &'a str, progress: f64, name: &'a str }

/// Zelfde bestand als vorige keer? Oude sticks bewaren tijden per 2 seconden.
fn same(dest: &Path, len: u64, date: u64) -> bool { std::fs::metadata(dest).is_ok_and(|m| m.is_file() && secs(&m).abs_diff(date) <= 2 && if lock::is_enc(dest) { lock::plain_len(dest) == Some(len) } else { m.len() == len }) }

/// Gewoon kopiëren, versleutelen of ontsleutelen.
#[derive(Clone, Copy)]
pub enum Way<'a> { Plain, In(&'a age::pq::Recipient), Out(&'a age::pq::Identity) }
/// Schrijft en telt mee wat er precies op de schijf hoort te staan.
struct Summed { f: std::fs::File, h: Sha256 }
impl Write for Summed {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { let n = self.f.write(b)?; self.h.update(&b[..n]); Ok(n) }
    fn flush(&mut self) -> std::io::Result<()> { self.f.flush() }
}

pub fn copy_one(job: &Job, from: &Path, to: &Path, date: u64, buf: &mut [u8], way: Way, mut on: impl FnMut(u64)) -> Result<[u8; 32], String> {
    let part = to.with_file_name(format!("{}{PART}", name_of(to)));
    // Vol of losgetrokken: dan heeft doorgaan met de rest geen zin
    let lost = |e: std::io::Error| if matches!(e.kind(), std::io::ErrorKind::StorageFull | std::io::ErrorKind::NotFound) || !part.exists() { format!("Write failed: {e}") } else { e.to_string() };
    let mut run = || -> Result<[u8; 32], String> {
        let mut r: Box<dyn Read> = match way { Way::Out(id) => Box::new(lock::reader(from, id)?), _ => Box::new(std::fs::File::open(from).map_err(|e| e.to_string())?) };
        let file = Summed { f: std::fs::File::create(&part).map_err(|e| e.to_string())?, h: Sha256::new() };
        let (mut plain, mut enc) = match way { Way::In(to) => (None, Some(lock::writer(file, to)?)), _ => (Some(file), None) };
        loop {
            job.check()?;
            let n = r.read(buf).map_err(|e| e.to_string())?;
            if n == 0 { break; }
            if let Some(w) = &mut plain { w.write_all(&buf[..n]) } else { enc.as_mut().unwrap().write_all(&buf[..n]) }.map_err(lost)?;
            on(n as u64);
        }
        let w = match enc { Some(e) => e.finish().map_err(lost)?, None => plain.unwrap() };
        let _ = w.f.set_modified(UNIX_EPOCH + Duration::from_secs(date));
        drop(w.f);
        std::fs::rename(&part, to).map_err(|e| e.to_string())?;
        Ok(w.h.finalize().into())
    };
    run().inspect_err(|_| { let _ = std::fs::remove_file(&part); })
}

/// Kopieert elk paar (bron → doel), slaat over wat er al staat, en leest daarna alles terug van de schijf.
/// `l`: wachtwoord op de stick; `out_of` = van de stick af (ontsleutelen), anders ernaartoe (versleutelen).
fn copy_all(job: &Job, picks: &[(PathBuf, PathBuf)], l: Option<&Lock>, out_of: bool, place: impl Fn(&Path, PathBuf) -> PathBuf, room: impl FnOnce(u64, usize) -> Result<(), String>, mut on: impl FnMut(&str, f64, &str)) -> Result<Copied, String> {
    let to_key = l.filter(|_| !out_of).map(|l| l.recipient()).transpose()?;
    let my_key = l.filter(|_| out_of).map(|l| l.identity().ok_or(lock::LOCKED)).transpose()?;
    let mut out = Copied::default();
    let mut todo = vec![];
    for (from, to) in picks {
        let (mut files, mut dirs) = (vec![], vec![]);
        walk(from, &mut files, &mut dirs, &mut out.failed);
        job.check()?;
        for d in dirs { let p = to.join(d.strip_prefix(from).unwrap_or(Path::new(""))); std::fs::create_dir_all(&p).map_err(|e| format!("Write failed: {}", say(&p, e)))?; }
        for (f, len, date) in files {
            let rest = f.strip_prefix(from).unwrap_or(Path::new(""));
            let dest = if rest.as_os_str().is_empty() { to.clone() } else { to.join(rest) };
            let dest = place(&f, dest);
            let open = my_key.is_some() && lock::is_enc(&f);
            let dest = if open { lock::plain_path(&dest) } else if to_key.is_some() { lock::with_suf(&dest) } else { dest };
            let len = if open { lock::plain_len(&f).unwrap_or(len) } else { len };
            if same(&dest, len, date) { out.same += 1; } else { todo.push((f, dest, len, date)); }
        }
    }
    let total: u64 = todo.iter().map(|t| t.2).sum();
    room(total + if to_key.is_some() { total / 4000 } else { 0 }, todo.len())?;
    let mut buf = vec![0u8; 4 << 20];
    let (mut done, mut last) = (0u64, Instant::now() - Duration::from_secs(1));
    let mut check = vec![];
    for (f, dest, len, date) in &todo {
        let name = name_of(f);
        if let Some(d) = dest.parent() { std::fs::create_dir_all(d).map_err(|e| format!("Write failed: {}", say(d, e)))?; }
        let start = done;
        let way = match (&to_key, &my_key) { (Some(k), _) => Way::In(k), (_, Some(k)) if lock::is_enc(f) => Way::Out(k), _ => Way::Plain };
        let r = copy_one(job, f, dest, *date, &mut buf, way, |n| { done += n; if last.elapsed() > Duration::from_millis(120) { last = Instant::now(); on("copy", 0.6 * done as f64 / total.max(1) as f64, &name); } });
        done = start + len;
        match r {
            Ok(h) => check.push((dest, h, *len)),
            Err(e) if crate::util::stops_all(&e) => return Err(e),
            Err(e) => out.failed.push(format!("{name}: {e}")),
        }
    }
    // Pas goed als het echt op de stick staat
    let sum: u64 = check.iter().map(|c| c.2).sum();
    let mut read = 0u64;
    for (dest, want, len) in check {
        let name = name_of(&lock::plain_path(dest));
        let mut p = |f: f64| if last.elapsed() > Duration::from_millis(120) { last = Instant::now(); on("check", 0.6 + 0.4 * (read as f64 + f * len as f64) / sum.max(1) as f64, &name); };
        p(0.0);
        match crate::health::sha256_direct_now(dest, job, &mut p) {
            Ok(got) if got == hex::encode(want) => { out.copied += 1; out.bytes += len; }
            Err(e) if e == job::STOPPED => return Err(e),
            _ => { let _ = std::fs::remove_file(dest); out.failed.push(format!("{name}: did not arrive intact")); }
        }
        read += len;
    }
    Ok(out)
}

pub fn need_room(free: Option<u64>, bytes: u64, files: usize) -> Result<(), String> {
    // Elk bestand neemt hele blokken in
    let need = bytes + files as u64 * (128 << 10) + (16 << 20);
    match free { Some(f) if bytes > 0 && need > f => Err(format!("Not enough space: {:.1} GB needed, {:.1} GB free.", need as f64 / 1_073_741_824.0, f as f64 / 1_073_741_824.0)), _ => Ok(()) }
}
fn teller(app: AppHandle) -> impl FnMut(&str, f64, &str) { move |step, progress, name| { let _ = app.emit("backup-progress", Step { step, progress, name }); } }

/// "foto (2).jpg"
fn numbered(name: &str, n: usize, file: bool) -> String {
    let p = Path::new(name);
    match p.extension() { Some(e) if file => format!("{} ({n}).{}", p.file_stem().unwrap_or_default().to_string_lossy(), e.to_string_lossy()), _ => format!("{name} ({n})") }
}
/// Waar elk onderdeel komt. Dezelfde bron krijgt zijn oude plek; iets anders met dezelfde naam krijgt "(2)".
fn plan(root: &Path, s: &mut State, items: &[Pick]) -> Result<Vec<(PathBuf, PathBuf)>, String> {
    let base = root.join(DIR);
    items.iter().map(|i| {
        let src = i.from.to_string_lossy().to_string();
        if base.starts_with(&i.from) || i.from.starts_with(&base) { return Err(format!("{} is on this stick itself.", name_of(&i.from))); }
        let (dir, file) = (inside(root, &i.to)?, i.from.is_file());
        // Een hele schijf heeft geen mapnaam
        let name = match &i.name { Some(n) => clean(n)?, None => Some(name_of(&i.from)).filter(|n| !n.is_empty()).unwrap_or_else(|| format!("Drive {}", src.chars().find(|c| c.is_alphanumeric()).unwrap_or('1'))) };
        let key = |n: &str| [&i.to[..], &[n.to_string()]].concat().join("/");
        let empty = |p: &Path| !file && std::fs::read_dir(p).is_ok_and(|mut d| d.next().is_none());
        let old = s.from.iter().find(|(k, v)| **v == src && k.rsplit_once('/').map_or("", |x| x.0) == i.to.join("/")).map(|(k, _)| k.rsplit('/').next().unwrap_or(k).to_string());
        let name = old.unwrap_or_else(|| (1..).map(|n| if n == 1 { name.clone() } else { numbered(&name, n, file) }).find(|n| { let p = dir.join(n); !s.from.contains_key(&key(n)) && (!lock::taken(&p) || empty(&p)) }).unwrap());
        s.from.insert(key(&name), src);
        Ok((i.from.clone(), dir.join(name)))
    }).collect()
}
/// Staat hier al iets van een andere bron? Dan ernaast zetten, nooit eroverheen.
fn beside(base: &Path, s: &State, src: &Path, dest: PathBuf) -> PathBuf {
    let owner = |p: &Path| s.from.get(&p.strip_prefix(base).ok()?.iter().map(|x| x.to_string_lossy()).collect::<Vec<_>>().join("/")).filter(|v| Path::new(v.as_str()) != src).cloned();
    if owner(&dest).is_none() { return dest; }
    (2..).map(|n| dest.with_file_name(numbered(&name_of(&dest), n, true))).find(|p| owner(p).is_none()).unwrap()
}

#[tauri::command]
pub async fn backup_run(app: AppHandle, disk_id: String, items: Vec<Pick>) -> Result<Copied, String> {
    job::run("backup", async move {
        let _busy = BusyGuard::take(&disk_id)?;
        let root = builder::stick_root(&disk_id).await?;
        let (free, job) = (crate::util::free_bytes(&root).await, job::current());
        off(move || {
            let mut s = load(&root).ok_or("This stick is not Backup Ready.")?;
            let picks = plan(&root, &mut s, &items)?;
            // Vooraf opslaan: na annuleren gaat het de volgende keer op dezelfde plek verder
            store(&root, &s)?;
            let l = lock::active(&root);
            // Bestanden die er nog gewoon op staan eerst: onderbroken, of er zelf op gezet
            if l.is_some() { lock::run(&job, &root, true, free, calm(teller(app.clone())))?; }
            let mut r = copy_all(&job, &picks, l.as_ref(), false, |f, d| beside(&root.join(DIR), &s, f, d), |b, n| need_room(free, b, n), teller(app))?;
            s.made = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
            store(&root, &s)?;
            r.folder = root.join(DIR);
            Ok(r)
        }).await
    }).await
}

/// Niet op de stick zelf: een kopie van Backup of de herstelsleutel hoort daar niet.
fn off_stick(root: &Path, to: &Path) -> Result<(), String> {
    let real = |p: &Path| std::fs::canonicalize(p).map_err(|e| say(p, e));
    if real(to)?.starts_with(real(root)?) { return Err("Choose a place on this PC, not on the stick itself.".into()); }
    Ok(())
}

/// Terugzetten in een nieuwe map in `to`, de map die de gebruiker koos; bestaande bestanden blijven zoals ze zijn.
#[tauri::command]
pub async fn backup_restore(app: AppHandle, disk_id: String, items: Vec<Vec<String>>, name: String, to: PathBuf) -> Result<Copied, String> {
    job::run("backup", async move {
        let _busy = BusyGuard::take(&disk_id)?;
        let root = builder::stick_root(&disk_id).await?;
        off_stick(&root, &to)?;
        let (free, job) = (crate::util::free_bytes(&to).await, job::current());
        off(move || {
            let to = to.join(free_name(&to, &clean(&name)?));
            let picks = if items.is_empty() { vec![(root.join(DIR), to.clone())] } else {
                let mut v: Vec<(PathBuf, PathBuf)> = vec![];
                for at in &items { let p = inside(&root, at)?; let mut n = name_of(&p); while v.iter().any(|x| x.1 == to.join(&n)) { n = format!("{n} (2)"); } v.push((lock::real(&p), to.join(n))); }
                v
            };
            let mut r = copy_all(&job, &picks, lock::active(&root).as_ref(), true, |_, d| d, |b, n| need_room(free, b, n), teller(app))?;
            r.folder = to;
            Ok(r)
        }).await
    }).await
}

/* ---------- Wachtwoord ---------- */

async fn locked<T: Send + 'static>(disk_id: String, f: impl FnOnce(&Path) -> Result<T, String> + Send + 'static) -> Result<T, String> {
    let _busy = BusyGuard::take(&disk_id)?;
    let root = builder::stick_root(&disk_id).await?;
    off(move || { load(&root).ok_or("This stick is not Backup Ready.")?; f(&root) }).await
}
#[tauri::command]
pub async fn backup_lock_key(disk_id: String, password: String) -> Result<String, String> { locked(disk_id, move |r| lock::create(r, &password)).await }
#[tauri::command]
pub async fn backup_lock_password(disk_id: String, secret: String, is_key: bool, password: String) -> Result<(), String> { locked(disk_id, move |r| lock::password(r, &secret, is_key, &password)).await }
#[tauri::command]
pub async fn backup_unlock(disk_id: String, secret: String, is_key: bool) -> Result<bool, String> { locked(disk_id, move |r| lock::unlock(r, &secret, is_key)).await }
#[tauri::command]
pub async fn backup_shut(app: AppHandle, disk_id: String) -> Result<(), String> {
    let dir = view_dir(&app)?;
    locked(disk_id, move |r| { if let Some(l) = lock::load(r) { l.forget(); } lock::clear(&dir); Ok(()) }).await
}
#[tauri::command]
pub async fn backup_lock_run(app: AppHandle, disk_id: String, on: bool, password: Option<String>) -> Result<(), String> {
    job::run("backup", async move {
        let _busy = BusyGuard::take(&disk_id)?;
        let root = builder::stick_root(&disk_id).await?;
        let (free, job) = (crate::util::free_bytes(&root).await, job::current());
        off(move || {
            let step = calm(teller(app));
            if on { lock::run(&job, &root, true, free, step) } else { lock::remove(&job, &root, &password.unwrap_or_default(), free, step) }
        }).await
    }).await
}
/// Herstelsleutel als tekstbestand op de plek die de gebruiker koos.
#[tauri::command]
pub async fn backup_lock_save(disk_id: String, path: PathBuf) -> Result<(), String> {
    locked(disk_id, move |r| {
        let p = crate::util::save_paths(&path, "txt", 1).remove(0);
        off_stick(r, p.parent().unwrap_or(&p))?;
        let text = format!("Flashr recovery key\r\n\r\n{}\r\n\r\nThis key opens the encrypted Backup folder on your stick when you forgot the password.\r\nIn Flashr: Backup, Unlock, Forgot your password?\r\nAnyone with this key can open the files. Do not keep it on the stick.\r\n", lock::secret(r)?);
        let mut o = std::fs::OpenOptions::new();
        o.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
        o.open(&p).and_then(|mut f| f.write_all(text.as_bytes())).map_err(|e| say(&p, e))
    }).await
}
/// Niet bij elk klein bestand een melding naar het venster.
fn calm(mut on: impl FnMut(&str, f64, &str)) -> impl FnMut(&str, f64, &str) {
    let mut last = Instant::now() - Duration::from_secs(1);
    move |s, p, n| if p >= 1.0 || last.elapsed() > Duration::from_millis(120) { last = Instant::now(); on(s, p, n); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use age::secrecy::ExposeSecret;

    fn temp(name: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("flashr-files-{name}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d }
    fn put(p: &Path, b: &[u8]) { std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, b).unwrap(); }
    fn s(a: &[&str]) -> Vec<String> { a.iter().map(|x| x.to_string()).collect() }
    fn go(root: &Path, items: &[Pick]) -> Copied {
        let mut st = load(root).unwrap();
        let picks = plan(root, &mut st, items).unwrap();
        store(root, &st).unwrap();
        copy_all(&Job::default(), &picks, lock::active(root).as_ref(), false, |f, d| beside(&root.join(DIR), &st, f, d), |_, _| Ok(()), |_, _, _| {}).unwrap()
    }

    #[test]
    fn backs_up_only_what_changed() {
        let t = temp("run"); let (pc, stick) = (t.join("pc"), t.join("stick"));
        put(&pc.join("Foto/a.jpg"), b"een"); put(&pc.join("Foto/sub/b.jpg"), &vec![7u8; 5 << 20]); put(&pc.join("Foto/Thumbs.db"), b"x"); std::fs::create_dir_all(pc.join("Foto/leeg")).unwrap();
        put(&pc.join("Ander/Foto/c.jpg"), b"drie");
        setup(&stick, "kind".into(), vec![s(&["Foto's", "2026"])]).unwrap();
        assert!(stick.join("Backup/.ventoyignore").exists());
        let item = || Pick { from: pc.join("Foto"), to: s(&["Foto's", "2026"]), name: None };
        let r = go(&stick, &[item()]);
        assert_eq!((r.copied, r.same, r.failed.len()), (2, 0, 0));
        let to = stick.join("Backup/Foto's/2026/Foto");
        assert!(to.join("leeg").is_dir() && !to.join("Thumbs.db").exists());
        assert_eq!(std::fs::read(to.join("sub/b.jpg")).unwrap().len(), 5 << 20);
        put(&pc.join("Foto/a.jpg"), b"anders");
        let r = go(&stick, &[item()]);
        assert_eq!((r.copied, r.same), (1, 1));
        assert_eq!(std::fs::read(to.join("a.jpg")).unwrap(), b"anders");
        // Een andere map met dezelfde naam mag de eerste niet overschrijven
        go(&stick, &[Pick { from: pc.join("Ander/Foto"), to: s(&["Foto's", "2026"]), name: None }]);
        assert!(stick.join("Backup/Foto's/2026/Foto (2)/c.jpg").exists() && !to.join("c.jpg").exists());
        // De stick zelf hoort niet in zijn eigen back-up
        assert!(plan(&stick, &mut State::default(), &[Pick { from: stick.clone(), to: vec![], name: None }]).is_err());
        std::fs::remove_dir_all(t).unwrap();
    }

    #[test]
    fn follows_moved_folders() {
        let t = temp("move"); let (pc, stick) = (t.join("pc"), t.join("stick"));
        put(&pc.join("Werk/a.txt"), b"1");
        setup(&stick, "empty".into(), vec![s(&["Oud"]), s(&["Nieuw", "Werk"])]).unwrap();
        go(&stick, &[Pick { from: pc.join("Werk"), to: s(&["Oud"]), name: None }]);
        let mut st = load(&stick).unwrap();
        // Bestaat de naam daar al, dan ernaast
        relocate(&stick, &mut st, &[s(&["Oud", "Werk"])], &s(&["Nieuw"])).unwrap();
        assert!(stick.join("Backup/Nieuw/Werk (2)/a.txt").exists() && st.from.contains_key("Nieuw/Werk (2)"));
        rename(&stick, &mut st, &s(&["Nieuw"]), "Klaar").unwrap();
        assert!(st.from.contains_key("Klaar/Werk (2)"));
        assert!(relocate(&stick, &mut st, &[s(&["Klaar"])], &s(&["Klaar", "Werk"])).is_err());
        assert!(rename(&stick, &mut st, &s(&["Klaar"]), "Oud").is_err());
        store(&stick, &st).unwrap();
        assert_eq!(go(&stick, &[Pick { from: pc.join("Werk"), to: s(&["Klaar"]), name: None }]).same, 1);
        std::fs::remove_dir_all(t).unwrap();
    }

    #[test]
    fn never_overwrites_another_source() {
        let t = temp("own"); let (pc, stick) = (t.join("pc"), t.join("stick"));
        put(&pc.join("Documents/cv.txt"), b"nieuw"); put(&pc.join("D/cv.txt"), b"ander"); put(&pc.join("E/cv.txt"), b"derde");
        setup(&stick, "kind".into(), vec![s(&["Documenten"])]).unwrap();
        let docs = || Pick { from: pc.join("Documents"), to: vec![], name: Some("Documenten".into()) };
        let one = |d: &str| Pick { from: pc.join(d).join("cv.txt"), to: s(&["Documenten"]), name: None };
        go(&stick, &[one("D")]);
        go(&stick, &[one("E")]);
        // De map is niet meer leeg: de hele map Documents komt ernaast
        go(&stick, &[docs()]);
        let to = stick.join("Backup");
        assert_eq!(std::fs::read(to.join("Documenten/cv.txt")).unwrap(), b"ander");
        assert_eq!(std::fs::read(to.join("Documenten/cv (2).txt")).unwrap(), b"derde");
        assert_eq!(std::fs::read(to.join("Documenten (2)/cv.txt")).unwrap(), b"nieuw");
        assert_eq!(go(&stick, &[one("D"), one("E"), docs()]).same, 3);
        std::fs::remove_dir_all(t).unwrap();
    }

    #[test]
    fn locks_and_unlocks() {
        let t = temp("lock"); let (pc, stick) = (t.join("pc"), t.join("stick"));
        let big = vec![9u8; (5 << 20) + 17];
        put(&pc.join("Werk/a.txt"), b"geheim"); put(&pc.join("Werk/leeg.txt"), b""); put(&pc.join("Werk/sub/b.bin"), &big); put(&pc.join("Werk/rond.bin"), &vec![1u8; 131072]);
        image::RgbImage::from_pixel(40, 20, image::Rgb([200, 0, 0])).save(pc.join("Werk/foto.png")).unwrap();
        setup(&stick, "kind".into(), vec![]).unwrap();
        let item = || Pick { from: pc.join("Werk"), to: vec![], name: None };
        go(&stick, &[item()]);
        let base = stick.join("Backup/Werk");
        let all = |r: &Path| { let mut v = vec![]; walk(r, &mut v, &mut vec![], &mut vec![]); v };
        let run = |on: bool| lock::run(&Job::default(), &stick, on, None, |_, _, _| {});

        assert!(lock::create(&stick, "te kort").is_err());
        let key = lock::create(&stick, "vier losse woorden").unwrap();
        assert!(lock::active(&stick).is_none() && base.join("a.txt").exists(), "nog niets versleuteld");
        // Halverwege gestopt: alles blijft leesbaar en de volgende keer gaat het verder
        let stop = Job::default(); stop.halt();
        assert!(lock::run(&stop, &stick, true, None, |_, _, _| {}).is_err());
        assert!(lock::active(&stick).unwrap().half && base.join("a.txt").exists());
        put(&base.join("oud.bin.flashr-part"), b"half");
        run(true).unwrap();
        assert!(!lock::active(&stick).unwrap().half && !base.join("oud.bin.flashr-part").exists());
        assert_eq!(all(&stick).len(), 5);
        for (p, ..) in all(&stick) { assert!(lock::is_enc(&p)); assert!(!std::fs::read(&p).unwrap().windows(6).any(|w| w == b"geheim")); }
        assert_eq!(lock::plain_len(&lock::with_suf(&base.join("sub/b.bin"))), Some(big.len() as u64));
        assert_eq!(lock::plain_len(&lock::with_suf(&base.join("leeg.txt"))), Some(0));
        assert_eq!(lock::plain_len(&lock::with_suf(&base.join("rond.bin"))), Some(131072));

        // Op slot: niet te bekijken, wel een back-up te maken
        lock::active(&stick).unwrap().forget();
        assert!(lock::open(&base.join("a.txt")).is_err() && picture(&base.join("foto.png"), 40).is_err() && run(false).is_err() && lock::password(&stick, "vier andere woorden", false, "nieuw wachtwoord").is_err());
        let r = go(&stick, &[item()]);
        assert_eq!((r.copied, r.same, r.failed.len()), (0, 5, 0));
        put(&pc.join("Werk/a.txt"), b"veranderd");
        assert_eq!(go(&stick, &[item()]).copied, 1);
        assert!(!base.join("a.txt").exists());

        assert!(!lock::unlock(&stick, "vier andere woorden", false).unwrap() && !lock::unlock(&stick, "AGE-SECRET-KEY-PQ-1ABC", true).unwrap());
        assert!(!lock::unlock(&stick, age::pq::Identity::generate().to_string().expose_secret(), true).unwrap(), "vreemde sleutel");
        assert!(lock::unlock(&stick, "vier losse woorden", false).unwrap());
        let read = |p: &Path| { let mut b = vec![]; lock::open(p).unwrap().read_to_end(&mut b).unwrap(); b };
        assert_eq!(read(&base.join("a.txt")), b"veranderd");
        assert!(picture(&base.join("foto.png"), 40).is_ok());
        let seen = lock::view(&t.join("view"), &base.join("a.txt")).unwrap();
        assert!(name_of(&seen) == "a.txt" && std::fs::read(&seen).unwrap() == b"veranderd");
        lock::clear(&t.join("view")); assert!(!seen.exists());

        // Namen en plekken blijven werken alsof er geen versleuteling is
        let mut st = load(&stick).unwrap();
        rename(&stick, &mut st, &s(&["Werk", "a.txt"]), "b.txt").unwrap();
        assert!(rename(&stick, &mut st, &s(&["Werk", "b.txt"]), "leeg.txt").is_err());
        relocate(&stick, &mut st, &[s(&["Werk", "b.txt"])], &s(&["Werk", "sub"])).unwrap();
        assert_eq!(read(&base.join("sub/b.txt")), b"veranderd");
        assert_eq!(free_name(&base, "leeg.txt"), "leeg (2).txt");

        // Wachtwoord vergeten: met de herstelsleutel een nieuw kiezen
        lock::active(&stick).unwrap().forget();
        assert!(lock::unlock(&stick, &key.to_lowercase(), true).unwrap());
        // Ontgrendeld, maar zonder het wachtwoord gaat het slot er niet af en verandert het niet
        for wrong in ["", "vier andere woorden"] {
            assert_eq!(lock::remove(&Job::default(), &stick, wrong, None, |_, _, _| {}).unwrap_err(), lock::WRONG);
            assert_eq!(lock::password(&stick, wrong, false, "nieuw wachtwoord").unwrap_err(), lock::WRONG);
        }
        assert!(lock::secret(&stick).is_err() && lock::active(&stick).is_some_and(|l| !l.half));
        lock::password(&stick, &key, true, "nieuw wachtwoord").unwrap();
        lock::active(&stick).unwrap().forget();
        assert!(!lock::unlock(&stick, "vier losse woorden", false).unwrap() && lock::unlock(&stick, "nieuw wachtwoord", false).unwrap());

        // Terugzetten geeft de gewone bestanden, en een beschadigd bestand wordt gemeld
        let back = |to: &str| copy_all(&Job::default(), &[(stick.join(DIR), t.join(to))], lock::active(&stick).as_ref(), true, |_, d| d, |_, _| Ok(()), |_, _, _| {}).unwrap();
        let r = back("terug");
        assert_eq!((r.copied, r.failed.len(), all(&t.join("terug")).len()), (5, 0, 5));
        assert_eq!(std::fs::read(t.join("terug/Werk/sub/b.bin")).unwrap(), big);
        assert!(std::fs::read(t.join("terug/Werk/leeg.txt")).unwrap().is_empty());
        let hurt = lock::with_suf(&base.join("rond.bin")); let good = std::fs::read(&hurt).unwrap();
        let mut b = good.clone(); let n = b.len(); b[n - 100] ^= 1; std::fs::write(&hurt, &b).unwrap();
        let r = back("stuk");
        assert!(r.copied == 4 && r.failed.len() == 1 && !t.join("stuk/Werk/rond.bin").exists());
        assert!(run(false).is_err() && hurt.exists() && lock::active(&stick).is_some(), "kapot bestand: sleutel blijft");
        std::fs::write(&hurt, &good).unwrap();

        run(false).unwrap();
        assert!(lock::load(&stick).is_none() && !stick.join(DIR).join(lock::KEY).exists());
        assert_eq!((all(&stick).len(), std::fs::read(base.join("sub/b.bin")).unwrap() == big), (5, true));
        std::fs::remove_dir_all(t).unwrap();
    }

    #[test]
    fn stays_inside_backup() {
        let r = Path::new("/x");
        for bad in [&["..", "a"][..], &["a/b"], &["C:"], &[""], &[STATE], &[lock::KEY], &[lock::FILE]] { assert!(inside(r, &s(bad)).is_err(), "{bad:?}"); }
        for bad in ["", "..", "a/b", "CON", "com1.txt", "x.", ".geheim", "a?"] { assert!(clean(bad).is_err(), "{bad}"); }
        assert_eq!(clean(" Foto's 2026 ").unwrap(), "Foto's 2026");
    }

    #[test]
    fn stops_without_half_files() {
        let t = temp("stop"); put(&t.join("a.bin"), &[1u8; 100]);
        let job = Job::default(); job.halt();
        assert_eq!(copy_one(&job, &t.join("a.bin"), &t.join("b.bin"), 0, &mut [0u8; 64], Way::Plain, |_| {}).unwrap_err(), job::STOPPED);
        assert_eq!(std::fs::read_dir(&t).unwrap().count(), 1);
        std::fs::remove_dir_all(t).unwrap();
    }

    #[test]
    fn makes_small_pictures() {
        let t = temp("pic"); let p = t.join("a.png");
        image::RgbaImage::from_pixel(800, 400, image::Rgba([0, 0, 0, 0])).save(&p).unwrap();
        let img = image::load_from_memory(&picture(&p, 200).unwrap()).unwrap().to_rgb8();
        assert_eq!((img.width(), img.height()), (200, 100));
        assert!(img.get_pixel(5, 5).0[0] > 250, "doorzichtig wordt wit");
        std::fs::remove_dir_all(t).unwrap();
    }
}
