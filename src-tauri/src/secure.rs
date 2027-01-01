//! Startbestanden voor Secure Boot, zonder dat er in de pc een sleutel ingesteld hoeft te worden.
//! De ondertekende GRUB van Ubuntu leest geen NTFS of exFAT. Daarom staan van elk systeem dat het kan de kernel en initrd
//! (of de boot.wim van Windows) op een klein FAT32-deel achter de motor, met een eigen menu. De ISO zelf blijft gewoon op
//! deel 1 staan en wordt niet aangepast. Elke distributie start via haar eigen ondertekende shim en GRUB.
//! `sync` loopt na elke wijziging op de stick en doet alleen wat er veranderd is.

use crate::netd::{iso_index, own_start, IsoIdx};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// Verhoog dit als de startbestanden anders worden; sticks met een ander getal worden dan helemaal opnieuw gevuld.
const VERSION: u32 = 3;
/// Dit getal krijgt een stick met een systeem dat rechtstreeks uit de ISO start: Flashr 0.2.24 kent dat niet en vult hem dan opnieuw.
const DIRECT: u32 = 4;
const STATE: &str = "flashr.json";
static HELPER: &[u8] = include_bytes!("../secureboot/flashrwin.exe");
use crate::stick::esp::SHIM as DEBIAN_SHIM;
/// Ongewijzigd uit Ubuntu 24.04; start alles waarvan de kernel door Canonical is ondertekend.
static UBUNTU: [(&str, &[u8]); 2] = [("shimx64.efi", include_bytes!("../secureboot/ubuntu/shimx64.efi")), ("grubx64.efi", include_bytes!("../secureboot/ubuntu/grubx64.efi"))];
static FIND_ISO: &[u8] = include_bytes!("../secureboot/find-iso.sh");

/// Een systeem op de stick, zoals het in het menu hoort te staan.
#[derive(Clone)]
pub struct Item { pub image: String, pub name: String, pub class: String, pub answer: Option<String>, /** Map Updates: de Windows-ISO waar deze mee start. Anders leeg. */ pub of: String }

/// Uitkomst voor in flashr.json en in de melding aan het eind.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Report { pub ready: Vec<String>, pub not: Vec<(String, &'static str)> }

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
struct Made { size: u64, time: u64, start: Start }

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
enum Start {
    /// `shim`: map met de shim en GRUB van de distributie
    /// `direct`: alleen de kernel is gekopieerd, GRUB leest de initrd uit de ISO op deel 1
    Linux { initrds: usize, args: String, find: bool, shim: String, #[serde(default, skip_serializing_if = "Option::is_none")] direct: Option<Direct> },
    Windows { build: u32 },
    /// Een eigen WinPE, zoals OSDCloud: heeft een eigen boot.wim en start met wimboot, ondertekend door Microsoft.
    /// `first`: staat vooraan op het startdeel. Elke volgende staat in een eigen map en start via iPXE
    Pe { first: bool },
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
struct Direct { /** Waar de ISO op deel 1 staat */ parts: crate::extents::Parts, /** Waar elke initrd in de ISO staat, in bytes */ initrds: Vec<Vec<(u64, u64)>> }

#[derive(Serialize, Deserialize, Default)]
struct State { version: u32, items: BTreeMap<String, Made>, windows: Option<String>, look: String,
    /// Paste er niet meer bij; pas opnieuw proberen als er iets weg is
    #[serde(default)]
    full: Vec<String> }

const UNSIGNED: &str = "its maker has not signed it for Secure Boot";
const UNKNOWN: &str = "it cannot start this way yet";
const FULL: &str = "the start partition is full";
const NAME: &str = "its file name has spaces or special characters";
const DAMAGED: &str = "the file could not be read";

/// Onder welke melding op het eindscherm deze reden valt.
pub fn step(why: &str) -> &'static str { match why { FULL => "sbfull", NAME | DAMAGED => "sbbad", _ => "unsigned" } }

/// Zet alles klaar. None = deze stick heeft geen startdeel.
pub fn sync(root: &Path, items: &[Item], look: &crate::builder::Look) -> Result<Option<Report>, String> {
    let Some(p) = place::Mount::open(root) else { return Ok(None) };
    let r = fill(root, &p.path, items, look);
    // Kapot, bijvoorbeeld omdat de stick er tijdens het schrijven uit is getrokken: leegmaken en nog één keer vullen
    let (p, r) = match r {
        Err(e) => match p.renew(root) { Some(p) => { let r = fill(root, &p.path, items, look); (p, r) } None => return Err(e) },
        r => (p, r),
    };
    p.close();
    r.map(Some)
}

fn text(e: std::io::Error) -> String { format!("The start files for Secure Boot could not be written: {e}") }

/// Naam van een systeem op het startdeel: kort en zonder rare tekens, en altijd hetzelfde voor dezelfde plek.
fn id(image: &str) -> String {
    use sha2::{Digest, Sha256};
    hex::encode(&Sha256::digest(image.to_lowercase().as_bytes())[..6])
}

pub(crate) fn fill(root: &Path, p: &Path, items: &[Item], look: &crate::builder::Look) -> Result<Report, String> {
    let (items, updates): (Vec<Item>, Vec<Item>) = items.iter().cloned().partition(|i| i.of.is_empty()); let items = &items[..];
    let mut st: State = std::fs::read(p.join(STATE)).ok().and_then(|t| serde_json::from_slice(&t).ok()).unwrap_or_default();
    if st.version != VERSION && st.version != DIRECT {
        for e in std::fs::read_dir(p).map_err(text)?.flatten() {
            let _ = if e.path().is_dir() { std::fs::remove_dir_all(e.path()) } else { std::fs::remove_file(e.path()) };
        }
        st = State { version: VERSION, ..Default::default() };
        save(p, &mut st)?;
    }
    for d in ["v", "s", "flashr/icons"] { std::fs::create_dir_all(p.join(d)).map_err(text)?; }
    let mut not = vec![];

    // 1. Wat weg is of veranderd is, eerst opruimen: dat geeft ruimte
    let info = |i: &Item| std::fs::metadata(root.join(i.image.trim_start_matches('/'))).ok().map(|m| {
        let t = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
        (m.len(), t)
    });
    let mut todo = vec![];
    let mut keep = BTreeMap::new();
    for i in items {
        let Some((size, time)) = info(i) else { continue };
        // Sommige bestandssystemen bewaren de tijd per twee seconden, en bij FAT schuift hij met de zomertijd een uur op
        let same = |m: &Made| m.size == size && { let d = m.time.abs_diff(time) % 3600; d <= 2 || d >= 3598 };
        match st.items.get(&id(&i.image)) {
            Some(m) if same(m) => {
                let mut m = m.clone();
                // Staat de ISO nog op dezelfde plek op de stick?
                if let Start::Linux { direct: Some(d), .. } = &mut m.start {
                    match crate::extents::of(&root.join(i.image.trim_start_matches('/'))) { Some(p) => d.parts = p, None => { todo.push((i, size, time)); continue } }
                }
                keep.insert(id(&i.image), m);
            }
            _ => todo.push((i, size, time)),
        }
    }
    let gone: Vec<String> = st.items.keys().filter(|k| !keep.contains_key(*k)).cloned().collect();
    let freed = !gone.is_empty();
    let windows_gone = st.windows.as_ref().is_some_and(|w| !keep.contains_key(w));
    st.items = keep;
    if windows_gone { st.windows = None; }
    save(p, &mut st)?;
    for k in gone { clear(p, &k); }
    // Resten van een keer dat halverwege is gestopt
    for e in std::fs::read_dir(p.join("v")).map_err(text)?.flatten() {
        let n = e.file_name().to_string_lossy().to_string();
        if n.len() >= 12 && n.as_bytes()[..12].iter().all(u8::is_ascii_hexdigit) && !st.items.contains_key(&n[..12]) { clear(p, &n[..12]); }
    }
    if windows_gone { drop_windows(p); }
    if !st.items.values().any(|m| m.start == Start::Pe { first: true }) { drop_pe(p); }

    // 2. Nieuwe systemen klaarzetten
    if freed { st.full.clear(); }
    let mut index: BTreeMap<String, (String, IsoIdx)> = BTreeMap::new();
    // Eerst Windows: dat neemt in één keer de meeste plek in, en Linux past daarna nog wel ergens
    let (first, mut rest): (Vec<_>, Vec<_>) = todo.into_iter().partition(|t| t.0.image.to_lowercase().ends_with(".iso") && wim_index(&root.join(t.0.image.trim_start_matches('/')).to_string_lossy()).is_some());
    // Stond er al Linux met een gekopieerde initrd? Die kan ook uit de ISO zelf komen, dus die wijkt als Windows er niet bij past
    let large: u64 = first.iter().filter_map(|t| wim_index(&root.join(t.0.image.trim_start_matches('/')).to_string_lossy())?.ext(WIM).map(|e| e.iter().map(|x| x.1).sum::<u64>())).sum();
    if large > 0 && space(p).is_some_and(|s| s < large + SPARE) {
        for i in items {
            let k = id(&i.image);
            if !st.items.get(&k).is_some_and(|m| matches!(m.start, Start::Linux { direct: None, .. })) { continue; }
            if let Some((size, time)) = info(i) { st.items.remove(&k); clear(p, &k); rest.push((i, size, time)); }
        }
        save(p, &mut st)?;
    }
    for list in [first, rest] {
        for (i, size, time) in list {
            let file = root.join(i.image.trim_start_matches('/')).to_string_lossy().to_string();
            let k = id(&i.image);
            if st.full.contains(&k) { not.push((i.name.clone(), FULL)); continue; }
            let pe_first = !st.items.values().any(|m| m.start == Start::Pe { first: true });
            match prepare(p, &k, &file, &i.image, st.windows.is_some(), pe_first) {
                Ok((start, ix)) => {
                    if matches!(start, Start::Windows { .. }) { index.insert(k.clone(), (file, ix)); }
                    st.items.insert(k, Made { size, time, start });
                    save(p, &mut st)?;
                }
                Err(Fail::Not(why)) => { clear(p, &k); if pe_first { drop_pe(p); } not.push((i.name.clone(), why)); }
                Err(Fail::Io(e)) if e.kind() == std::io::ErrorKind::StorageFull => { clear(p, &k); if pe_first { drop_pe(p); } st.full.push(k); not.push((i.name.clone(), FULL)); }
                Err(Fail::Io(e)) => return Err(text(e)),
            }
        }

        // 3. Eén Windows-start voor alle Windows-ISO's: die van de nieuwste versie
        let best = st.items.iter().filter_map(|(k, m)| match m.start { Start::Windows { build } => Some((build, k.clone())), _ => None }).max();
        if let Some((_, k)) = best.filter(|b| st.windows.as_ref() != Some(&b.1)) {
            let item = items.iter().find(|i| id(&i.image) == k).ok_or("Windows start files: internal error")?;
            let file = root.join(item.image.trim_start_matches('/')).to_string_lossy().to_string();
            let ix = match index.remove(&k) { Some(x) => Some(x.1), None => crate::udf::index(&file) };
            st.windows = None;
            save(p, &mut st)?;
            drop_windows(p);
            match ix.ok_or(Fail::Not(DAMAGED)).and_then(|ix| windows(p, &file, &ix)) {
                Ok(()) => st.windows = Some(k),
                Err(e) => {
                    let why = match e { Fail::Io(e) if e.kind() != std::io::ErrorKind::StorageFull => return Err(text(e)), Fail::Io(_) => FULL, Fail::Not(w) => w };
                    drop_windows(p);
                    for i in items { if st.items.get(&id(&i.image)).is_some_and(|m| matches!(m.start, Start::Windows { .. })) { not.push((i.name.clone(), why)); st.items.remove(&id(&i.image)); } }
                }
            }
            save(p, &mut st)?;
        }
    }

    // 4. Shims die niemand meer gebruikt weg
    let used: Vec<&String> = st.items.values().filter_map(|m| match &m.start { Start::Linux { shim: s, .. } => Some(s), _ => None }).collect();
    for e in std::fs::read_dir(p.join("s")).map_err(text)?.flatten() {
        if !used.iter().any(|u| e.file_name().to_string_lossy() == u.as_str()) { let _ = std::fs::remove_dir_all(e.path()); }
    }

    // 5. Het menu
    let mut ready: Vec<(&Item, String, Made)> = items.iter().filter_map(|i| { let k = id(&i.image); st.items.get(&k).map(|m| (i, k.clone(), m.clone())) }).collect();
    let names = ready.iter().map(|r| r.0.name.clone()).collect();
    for u in &updates { if let Some(m) = st.items.get(&id(&u.of)).filter(|m| matches!(m.start, Start::Windows { .. })) { ready.push((u, id(&u.image), m.clone())); } }
    menu(p, &ready).map_err(text)?;
    let mut rows: Vec<(String, String)> = ready.iter().map(|(i, ..)| (i.class.clone(), i.name.clone())).collect();
    if rows.is_empty() { rows.push(("flashr-own".into(), "No system for Secure Boot on this stick yet".into())); }
    rows.push(("folder-tools".into(), "UEFI settings".into()));
    rows.push(("vtoyret".into(), "Restart".into()));
    let sig = { use sha2::{Digest, Sha256}; hex::encode(Sha256::digest(format!("{rows:?}{}{}", env!("CARGO_PKG_VERSION"), look.sum()).as_bytes())) };
    if st.look != sig {
        crate::securetheme::write(look, &p.join("flashr"), &rows)?;
        st.look = sig;
    }
    save(p, &mut st)?;
    Ok(Report { ready: names, not })
}

fn save(p: &Path, st: &mut State) -> Result<(), String> {
    let direct = st.items.values().any(|m| matches!(&m.start, Start::Linux { direct: Some(_), .. }));
    st.version = if direct { DIRECT } else { VERSION };
    put(&p.join(STATE), &serde_json::to_vec(st).unwrap_or_default()).map_err(text) }

/// Eerst ernaast schrijven, dan omwisselen: de stick mag er op elk moment uit.
fn put(to: &Path, data: &[u8]) -> std::io::Result<()> {
    if std::fs::read(to).is_ok_and(|old| old == data) { return Ok(()); }
    let new = to.with_extension("new");
    let mut f = File::create(&new)?;
    f.write_all(data)?;
    f.sync_all()?;
    drop(f);
    std::fs::rename(&new, to)
}

fn clear(p: &Path, k: &str) {
    let _ = std::fs::remove_dir_all(p.join("v").join(k));
    for x in ["cfg", "win"] { let _ = std::fs::remove_file(p.join("v").join(format!("{k}.{x}"))); }
}

const WINDOWS_DIRS: [&str; 3] = ["efi/microsoft", "boot", "sources"];
fn drop_windows(p: &Path) {
    for d in WINDOWS_DIRS { let _ = std::fs::remove_dir_all(p.join(d)); }
}

enum Fail { Not(&'static str), Io(std::io::Error) }
impl From<std::io::Error> for Fail { fn from(e: std::io::Error) -> Self { Fail::Io(e) } }

// ---------------------------------------------------------------- een systeem klaarzetten

fn prepare(p: &Path, k: &str, file: &str, image: &str, windows: bool, pe_first: bool) -> Result<(Start, IsoIdx), Fail> {
    if !image.to_lowercase().ends_with(".iso") { return Err(Fail::Not(UNKNOWN)); }
    if let Some(ix) = wim_index(file) {
        let setup = ["sources/install.wim", "sources/install.esd", "sources/install.swm"].iter().any(|f| ix.has(f));
        if ![BCD, SDI, "efi/boot/bootx64.efi"].iter().all(|f| ix.has(f)) { return Err(Fail::Not(UNKNOWN)); }
        let mut w = File::open(file).ok().and_then(|f| crate::wim::Wim::open(f, ix.ext("sources/boot.wim")?.clone())).ok_or(Fail::Not(DAMAGED))?;
        let build = crate::wimedit::build(&mut w).ok_or(Fail::Not(DAMAGED))?;
        // Windows 7 kent geen Secure Boot
        if build < 9200 { return Err(Fail::Not(UNSIGNED)); }
        if !setup || !ix.has("setup.exe") { return pe(p, k, file, image, &ix, &mut w, pe_first).map(|_| (Start::Pe { first: pe_first }, ix)); }
        return Ok((Start::Windows { build }, ix));
    }
    let ix = iso_index(file).ok_or(Fail::Not(DAMAGED))?;
    let s = linux(p, k, file, image, &ix, windows)?;
    Ok((s, ix))
}

/// De inhoud van een ISO met een boot.wim, dus van Windows.
fn wim_index(file: &str) -> Option<IsoIdx> {
    crate::udf::index(file).filter(|ix| ix.has(WIM)).or_else(|| iso_index(file).filter(|ix| ix.has(WIM)))
}

const WIM: &str = "sources/boot.wim";
const BCD: &str = "efi/microsoft/boot/bcd";
const SDI: &str = "boot/boot.sdi";
/// iPXE leest de hele boot.wim eerst in het geheugen, en het startdeel moet niet vol raken met één systeem.
const PE_MAX: u64 = 1200 << 20;
/// Wat er van een WinPE vooraan op het startdeel staat.
const PE_FILES: [&str; 7] = ["bcd", "boot.sdi", "boot.wim", "winpeshl.ini", "flashr.cmd", "flashrwin.exe", "flashr.pe"];

/// WinPE met een eigen boot.wim. Windows kent maar één plek voor zijn startbestanden, en die is voor Windows Setup. Daarom
/// start GRUB hier wimboot. Die neemt alle losse bestanden vooraan op het startdeel mee en leest de boot.wim terwijl Windows
/// start. De boot.wim blijft zoals hij is: wimboot legt er een paar bestanden naast, waarmee eerst de ISO als dvd-station
/// verschijnt. Vooraan past er maar één. Een tweede krijgt een eigen map, en daar geeft de ondertekende iPXE ze door.
fn pe(p: &Path, k: &str, file: &str, image: &str, ix: &IsoIdx, w: &mut crate::wim::Wim, first: bool) -> Result<(), Fail> {
    use crate::netd::{SB_IPXE, SB_SHIM, WIMBOOT};
    let need: u64 = [BCD, SDI, WIM].iter().filter_map(|x| ix.ext(x)).flatten().map(|x| x.1).sum();
    if need > PE_MAX || crate::wim::old32(w) { return Err(Fail::Not(UNKNOWN)); }
    let own = w.file("Windows/System32/winpeshl.ini").map_err(|_| Fail::Not(DAMAGED))?;
    let dir = if first { p.to_path_buf() } else { p.join("v").join(k) };
    if first { drop_pe(p); } else { let _ = std::fs::remove_dir_all(&dir); }
    if space(p).is_some_and(|s| s < need + SPARE) { return Err(Fail::Io(std::io::ErrorKind::StorageFull.into())); }
    std::fs::create_dir_all(&dir)?;
    let shell = crate::wim::shell_with(own.as_deref(), "flashr.cmd");
    let place = format!("{}\r\n{}\r\n", image.rsplit('/').next().unwrap_or_default(), image.replace('/', "\\"));
    let files: [(&str, &[u8]); 4] = [("winpeshl.ini", shell.as_bytes()), ("flashr.cmd", b"@\"%SYSTEMROOT%\\System32\\flashrwin.exe\"\r\n"), ("flashrwin.exe", HELPER), ("flashr.pe", place.as_bytes())];
    for (n, d) in files { put(&dir.join(n), d)?; }
    if first { put(&p.join("v/wimboot"), WIMBOOT)?; } else {
        let at = format!("file:/v/{k}");
        let mut run = format!("#!ipxe\necho Starting Windows PE from the stick...\nkernel {at}/wimboot gui || goto failed\n");
        for n in PE_FILES { run += &format!("initrd --name {n} {at}/{n} {n} || goto failed\n"); }
        run += "boot ||\n:failed\necho This system could not be started.\nprompt Press a key to restart.\nreboot\n";
        // Vanaf een schijf start deze shim altijd ipxe.efi uit dezelfde map
        for (n, d) in [("shimx64.efi", SB_SHIM), ("ipxe.efi", SB_IPXE), ("wimboot", WIMBOOT), ("autoexec.ipxe", run.as_bytes())] { put(&dir.join(n), d)?; }
    }
    for (from, to) in [(BCD, "bcd"), (SDI, "boot.sdi"), (WIM, "boot.wim")] { copy(file, ix, from, &dir.join(to))?; }
    Ok(())
}

fn drop_pe(p: &Path) { for f in PE_FILES { let _ = std::fs::remove_file(p.join(f)); } }

fn linux(p: &Path, k: &str, file: &str, image: &str, ix: &IsoIdx, windows: bool) -> Result<Start, Fail> {
    let own = own_start(ix, file);
    let first = |v: &[&str]| v.iter().find(|x| ix.has(x)).map(|x| x.to_string());
    // Deze plek staat straks op de opdrachtregel van de kernel, en die kent geen aanhalingstekens
    let plain = image.chars().all(|c| c.is_ascii_alphanumeric() || "/._-+~()@,".contains(c));
    // Tekens die voor GRUB iets betekenen, tussen aanhalingstekens
    let safe = |x: &str| if x.contains([';', '|', '&', '<', '>', '{', '}']) && !x.contains(['"', '\'']) { format!(" '{x}'") } else { format!(" {x}") };
    let strip = |a: &str, w: &[&str]| a.split(' ').filter(|x| !x.is_empty() && !w.contains(x)).map(safe).collect::<String>();
    let args = own.as_ref().map(|o| o.2.clone()).unwrap_or_default();
    let (kernels, initrds, args, find): (&[&str], &[&str], String, bool) = if ix.has("casper") {
        (&["casper/vmlinuz", "casper/vmlinuz.efi"], &["casper/initrd", "casper/initrd.lz", "casper/initrd.gz", "casper/initrd.img"],
            format!("boot=casper iso-scan/filename={image} noprompt noeject{}", strip(&args, &["boot=casper", "noprompt", "noeject"])), false)
    } else if ix.has("live") && !ix.has("live/filesystem.module") {
        (&["live/vmlinuz"], &["live/initrd.img", "live/initrd"], format!("boot=live findiso={image}{}", strip(&args, &["boot=live"])), true)
    } else if ix.has("LiveOS/squashfs.img") && !ix.has("images/install.img") {
        let label = label(file).ok_or(Fail::Not(DAMAGED))?;
        (&["images/pxeboot/vmlinuz", "boot/x86_64/loader/linux"], &["images/pxeboot/initrd.img", "boot/x86_64/loader/initrd"],
            format!("root=live:CDLABEL={label} rd.live.image iso-scan/filename={image}{}", strip(&args, &["rd.live.image"])), false)
    } else { return Err(Fail::Not(UNKNOWN)) };
    if !plain { return Err(Fail::Not(NAME)); }
    let kernel = own.as_ref().map(|o| o.0.clone()).filter(|x| ix.has(x)).or_else(|| first(kernels)).ok_or(Fail::Not(UNKNOWN))?;
    let list = own.map(|o| o.1).filter(|l| !l.is_empty()).or_else(|| first(initrds).map(|x| vec![x])).ok_or(Fail::Not(UNKNOWN))?;
    let signed = signature(file, ix, &kernel).ok_or(Fail::Not(UNSIGNED))?;
    let shim = if signed.iter().any(|s| has(s, b"Canonical Ltd. Secure Boot")) { ubuntu_shim(p)? } else { own_shim(p, file, ix, &signed)? };
    let dir = p.join("v").join(k);
    let _ = std::fs::remove_dir_all(&dir);
    let direct = || Some(Direct { parts: crate::extents::of(Path::new(file))?, initrds: list.iter().map(|x| ix.ext(x).cloned()).collect::<Option<_>>()? });
    let made = |direct| Start::Linux { initrds: list.len(), args: args.clone(), find, shim: shim.clone(), direct };
    // Ruimte openhouden voor Windows (boot.wim), ook als dat er later pas bij komt
    let need: u64 = list.iter().chain([&kernel]).filter_map(|x| ix.ext(x)).flatten().map(|x| x.1).sum();
    let spare = if windows { SPARE } else { SPARE + WINDOWS };
    let tight = space(p).is_none_or(|s| s < need + spare) || cfg!(test) && std::env::var_os("FLASHR_TEST_DIRECT").is_some();
    std::fs::create_dir_all(&dir)?;
    copy(file, ix, &kernel, &dir.join("vmlinuz"))?;
    if tight { if let Some(d) = direct() { return Ok(made(Some(d))); } }
    let copied = list.iter().enumerate().try_for_each(|(n, i)| copy(file, ix, i, &dir.join(format!("initrd{n}"))));
    match copied {
        Ok(()) => Ok(made(None)),
        Err(Fail::Io(e)) if e.kind() == std::io::ErrorKind::StorageFull => {
            for n in 0..list.len() { let _ = std::fs::remove_file(dir.join(format!("initrd{n}"))); }
            direct().map(|d| made(Some(d))).ok_or(Fail::Io(e))
        }
        Err(e) => Err(e),
    }
}

const SPARE: u64 = 60 << 20;
const WINDOWS: u64 = 750 << 20;

/// Vrije ruimte op het startdeel.
#[cfg(windows)]
fn space(p: &Path) -> Option<u64> {
    unsafe extern "system" { fn GetDiskFreeSpaceExW(dir: *const u16, free: *mut u64, total: *mut u64, all: *mut u64) -> i32; }
    let w: Vec<u16> = p.to_str()?.encode_utf16().chain([0]).collect();
    let mut n = 0u64;
    (unsafe { GetDiskFreeSpaceExW(w.as_ptr(), &mut n, std::ptr::null_mut(), std::ptr::null_mut()) } != 0).then_some(n)
}
#[cfg(target_os = "linux")]
fn space(p: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(p.as_os_str().as_bytes()).ok()?;
    let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
    (unsafe { libc::statvfs(c.as_ptr(), &mut s) } == 0).then(|| s.f_bavail as u64 * s.f_frsize as u64)
}
#[cfg(not(any(windows, target_os = "linux")))]
fn space(_: &Path) -> Option<u64> { Some(u64::MAX) }

/// Naam van de ISO als schijf, zoals Linux hem in /dev/disk/by-label zet.
fn label(file: &str) -> Option<String> {
    let mut b = [0u8; 32];
    let mut f = File::open(file).ok()?;
    f.seek(SeekFrom::Start(16 * 2048 + 40)).ok()?;
    f.read_exact(&mut b).ok()?;
    Some(String::from_utf8_lossy(&b).trim_end_matches([' ', '\0']).replace(' ', "\\x20"))
}

/// Handtekeningen onder deze kernel. None = geen, dan weigert Secure Boot hem altijd.
fn signature(file: &str, ix: &IsoIdx, path: &str) -> Option<Vec<Vec<u8>>> {
    let parts = ix.ext(path)?;
    let mut f = File::open(file).ok()?;
    signatures(|at, len| {
        // Een kernel staat altijd in één stuk
        if parts.len() != 1 || at + len as u64 > parts[0].1 { return None; }
        let mut b = vec![0; len];
        f.seek(SeekFrom::Start(parts[0].0 + at)).ok()?;
        f.read_exact(&mut b).ok()?;
        Some(b)
    })
}

/// De handtekeningen achter een startbestand (PKCS#7).
fn signatures(mut read: impl FnMut(u64, usize) -> Option<Vec<u8>>) -> Option<Vec<Vec<u8>>> {
    let head = read(0, 4096)?;
    let pe = u32::from_le_bytes(head.get(60..64)?.try_into().ok()?) as usize;
    if !head.starts_with(b"MZ") || !head.get(pe..)?.starts_with(b"PE\0\0") || head.get(pe + 24..pe + 26)? != [0x0B, 0x02] { return None; }
    let n = |o: usize| Some(u32::from_le_bytes(head.get(o..o + 4)?.try_into().ok()?));
    let (at, len) = (n(pe + 24 + 144)?, n(pe + 24 + 148)?);
    if at == 0 || !(16..1 << 20).contains(&len) { return None; }
    let all = read(at as u64, len as usize)?;
    let (mut v, mut i) = (vec![], 0);
    while let Some(l) = all.get(i..i + 4).map(|x| u32::from_le_bytes(x.try_into().unwrap()) as usize).filter(|l| *l > 8) {
        v.push(all.get(i + 8..i + l)?.to_vec());
        i += l.next_multiple_of(8);
    }
    Some(v).filter(|v| !v.is_empty())
}

/// Een stuk DER: soort, inhoud en wat erna komt.
fn der(b: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    let (kind, first) = (*b.first()?, *b.get(1)? as usize);
    let (len, at) = if first < 128 { (first, 2) } else { let n = first & 127; if n > 4 { return None; } (b.get(2..2 + n)?.iter().fold(0, |a, x| a << 8 | *x as usize), 2 + n) };
    Some((kind, b.get(at..at.checked_add(len)?)?, &b[at + len..]))
}

/// Naam van de sleutel waarmee getekend is, precies zoals hij ook in de shim staat.
fn issuer(sig: &[u8]) -> Option<&[u8]> {
    let (_, info, _) = der(sig)?;
    let (_, body, _) = der(der(info)?.2)?;
    let (_, mut rest, _) = der(body)?;
    // Het laatste onderdeel is de lijst met ondertekenaars
    let mut last = rest;
    while !rest.is_empty() { let (_, inner, next) = der(rest)?; last = inner; rest = next; }
    let (_, signer, _) = der(last)?;
    let (_, id, _) = der(der(signer)?.2)?;
    let after = der(id)?.2;
    Some(&id[..id.len() - after.len()])
}

fn has(b: &[u8], t: &[u8]) -> bool { !t.is_empty() && b.windows(t.len()).any(|w| w == t) }

/// Vertrouwt deze shim een van de handtekeningen? Zo niet, dan komt er een blauw scherm met "Access Denied"
/// (Nobara tekent bijvoorbeeld met een eigen sleutel, die op elke pc eerst toegevoegd moet worden).
fn trusts(shim: &[u8], sigs: &[Vec<u8>]) -> bool { sigs.iter().any(|s| issuer(s).is_some_and(|n| has(shim, n))) }

/// Start deze kernel via de shim uit dezelfde ISO, op een pc met alleen de sleutels van Microsoft?
pub(crate) fn kernel_starts(file: &str, ix: &IsoIdx, kernel: &str) -> bool {
    let Some(shim) = ix.read_small(file, "EFI/BOOT/BOOTX64.EFI") else { return false };
    by_microsoft(&shim) == Some(true) && signature(file, ix, kernel).is_some_and(|s| trusts(&shim, &s))
}

/// Is dit UEFI-programma door Microsoft ondertekend? Alleen dat vertrouwt elke pc. None = geen programma voor 64-bits pc's.
pub(crate) fn by_microsoft(b: &[u8]) -> Option<bool> {
    let pe = u32::from_le_bytes(b.get(60..64)?.try_into().ok()?) as usize;
    if !b.starts_with(b"MZ") || b.get(pe..pe.checked_add(6)?)? != b"PE\0\0\x64\x86" || b.get(pe + 24..pe + 26)? != [0x0B, 0x02] { return None; }
    let sigs = signatures(|at, len| b.get(at as usize..at as usize + len).map(<[u8]>::to_vec)).unwrap_or_default();
    Some(sigs.iter().any(|s| ["Microsoft Corporation UEFI CA", "Microsoft UEFI CA", "Microsoft Windows Production", "Windows UEFI CA"].iter().any(|n| has(s, n.as_bytes()))))
}

/// Een GRUB met een lager nummer in de versieregel is ingetrokken; elke shim van nu weigert hem.
fn revoked(grub: &[u8]) -> bool {
    let at = grub.windows(6).position(|w| w == b"\ngrub,").map(|i| i + 6);
    at.and_then(|i| String::from_utf8_lossy(&grub[i..grub.len().min(i + 4)]).split(',').next()?.parse::<u32>().ok()).is_none_or(|v| v < 5)
}

/// Hoofdversie uit de versieregel (SBAT) van een shim: "shim.debian,1,Debian,shim,16.1,https://...".
fn shim_version(b: &[u8]) -> Option<u32> {
    let at = b.windows(6).enumerate().filter(|(_, w)| *w == b",shim,").map(|(i, _)| i + 6);
    at.filter_map(|i| String::from_utf8_lossy(&b[i..b.len().min(i + 8)]).split('.').next()?.parse().ok()).find(|v| *v > 9)
}

fn ubuntu_shim(p: &Path) -> Result<String, Fail> {
    let dir = p.join("s/ubuntu");
    std::fs::create_dir_all(&dir)?;
    for (n, d) in UBUNTU { put(&dir.join(n), d)?; }
    Ok("ubuntu".into())
}

/// De shim en GRUB van de ISO zelf. Systemen van dezelfde makers delen ze.
fn own_shim(p: &Path, file: &str, ix: &IsoIdx, kernel: &[Vec<u8>]) -> Result<String, Fail> {
    let get = |n: &str| ix.read_small(file, &format!("EFI/BOOT/{n}"));
    let (Some(mut shim), Some(grub)) = (get("bootx64.efi"), get("grubx64.efi")) else { return Err(Fail::Not(UNSIGNED)) };
    if !has(&shim, b"Microsoft Corporation UEFI CA") && !has(&shim, b"Microsoft UEFI CA") { return Err(Fail::Not(UNSIGNED)); }
    // Een oude shim van Debian kent alleen de sleutel van 2011. De GRUB van Debian start net zo goed met een nieuwere.
    if shim_version(&shim).is_none_or(|v| v < 16) && has(&grub, b"Debian Secure Boot Signer") { shim = DEBIAN_SHIM.to_vec(); }
    let loader = signatures(|at, len| grub.get(at as usize..at as usize + len).map(<[u8]>::to_vec)).unwrap_or_default();
    if revoked(&grub) || !trusts(&shim, &loader) || !trusts(&shim, kernel) { return Err(Fail::Not(UNSIGNED)); }
    let name = { use sha2::{Digest, Sha256}; let mut h = Sha256::new(); h.update(&shim); h.update(&grub); hex::encode(&h.finalize()[..6]) };
    let dir = p.join("s").join(&name);
    std::fs::create_dir_all(&dir)?;
    for (n, d) in [("shimx64.efi", Some(shim)), ("grubx64.efi", Some(grub)), ("mmx64.efi", get("mmx64.efi"))] {
        if let Some(d) = d { put(&dir.join(n), &d)?; }
    }
    Ok(name)
}

/// Eén bestand uit de ISO naar het startdeel.
fn copy(file: &str, ix: &IsoIdx, from: &str, to: &Path) -> Result<(), Fail> {
    let parts = ix.ext(from).ok_or(Fail::Not(DAMAGED))?;
    // Alleen fouten van het startdeel tellen als schrijffout: daarna maakt sync het opnieuw
    let mut f = File::open(file).map_err(|_| Fail::Not(DAMAGED))?;
    let mut o = File::create(to)?;
    let mut buf = vec![0u8; 4 << 20];
    for (at, len) in parts {
        f.seek(SeekFrom::Start(*at)).map_err(|_| Fail::Not(DAMAGED))?;
        let mut left = *len;
        while left > 0 {
            let n = left.min(buf.len() as u64) as usize;
            f.read_exact(&mut buf[..n]).map_err(|_| Fail::Not(DAMAGED))?;
            o.write_all(&buf[..n])?;
            left -= n as u64;
        }
    }
    o.sync_all()?;
    Ok(())
}

/// Microsofts eigen, ondertekende start. Alleen in de boot.wim komt een hulpje dat de gekozen ISO als dvd-station aankoppelt;
/// dat valt niet onder de handtekening.
fn windows(p: &Path, file: &str, ix: &IsoIdx) -> Result<(), Fail> {
    // De hele map mee: zonder de beleidsbestanden weigert Windows met Secure Boot
    const SKIP: [&str; 5] = ["cdboot", "efisys", "memtest", "bootfix", "etfsboot"];
    for f in ix.files.keys().filter(|f| f.starts_with("efi/microsoft/")) {
        let name = f.rsplit('/').next().unwrap_or_default();
        if SKIP.iter().any(|s| name.starts_with(s)) { continue; }
        let to = p.join(f);
        if let Some(d) = to.parent() { std::fs::create_dir_all(d)?; }
        copy(file, ix, f, &to)?;
    }
    for d in ["boot", "sources"] { std::fs::create_dir_all(p.join(d))?; }
    copy(file, ix, "efi/boot/bootx64.efi", &p.join("efi/microsoft/boot/bootmgfw.efi"))?;
    copy(file, ix, "boot/boot.sdi", &p.join("boot/boot.sdi"))?;
    let to = p.join("sources/boot.wim");
    copy(file, ix, "sources/boot.wim", &to)?;
    let mut w = crate::wim::Wim::open(File::open(file).map_err(|_| Fail::Not(DAMAGED))?, ix.ext("sources/boot.wim").ok_or(Fail::Not(DAMAGED))?.clone()).ok_or(Fail::Not(DAMAGED))?;
    let mut out = File::options().read(true).write(true).open(&to)?;
    let shell: &[u8] = b"[LaunchApps]\r\n%SYSTEMDRIVE%\\flashrwin.exe\r\n";
    crate::wimedit::add(&mut w, &mut out, &[("flashrwin.exe", HELPER), ("Windows/System32/winpeshl.ini", shell)]).map_err(|_| Fail::Not(DAMAGED))?;
    out.sync_all()?;
    Ok(())
}

// ---------------------------------------------------------------- menu

/// GRUB kent binnen aanhalingstekens alleen \ " en $ als bijzonder.
fn quoted(s: &str) -> String { s.chars().filter(|c| !c.is_control()).flat_map(|c| if "\\\"$".contains(c) { vec!['\\', c] } else { vec![c] }).collect() }

/// De initrd uit de ISO op deel 1. GRUB mag NTFS niet lezen, maar een lijst met sectoren wel. Deel 1 staat op dezelfde stick
/// als dit menu ($root). Niet de hele ISO openen (loopback): op een pc met TPM leest GRUB die dan eerst helemaal in.
/// De nullen achter de initrd, tot het eind van de sector, slaat de kernel over.
fn from_iso(k: &str, d: &Direct, args: &str, find: bool) -> String {
    let initrds: String = d.initrds.iter().map(|x| format!(" ($one){}", sectors(&d.parts, x))).collect();
    let disks: String = (0..32).map(|n| format!(" hd{n}")).collect();
    format!(" set one=\n for d in{disks}; do if [ \"$root\" = \"$d,gpt3\" ]; then set one=\"$d,gpt1\"; fi; done\n \
linux /v/{k}/vmlinuz {args}\n initrd{initrds}{}\n", if find { " /v/find-iso.img" } else { "" })
}

/// Stukken van een bestand in de ISO, als sectoren van deel 1 in de schrijfwijze van GRUB: "2048+16,9000+8".
fn sectors(iso: &crate::extents::Parts, file: &[(u64, u64)]) -> String {
    let mut out = vec![];
    for (at, len) in file {
        let (mut from, end) = (at / 512, at / 512 + len.div_ceil(512));
        let mut here = 0;
        for (s, n) in iso {
            if from < end && from < here + n {
                let l = (here + n).min(end) - from;
                out.push(format!("{}+{l}", s + from - here));
                from += l;
            }
            here += n;
        }
    }
    out.join(",")
}

fn menu(p: &Path, ready: &[(&Item, String, Made)]) -> std::io::Result<()> {
    let find = "search --no-floppy --set=root --file /sb.cfg\n";
    let mut main = format!("# Made by Flashr\n{find}set timeout=-1\nloadfont unicode\nset gfxmode=1920x1080,1280x800,1024x768,auto\nterminal_output gfxterm\nset theme=/flashr/theme.txt\n");
    let mut all = format!("{find}set timeout=-1\n");
    // Scherm leeg voor het volgende programma start: dat tekent anders een zwart vak over het menu heen
    let clean = " terminal_output console\n clear\n";
    for (n, (i, k, m)) in ready.iter().enumerate() {
        let name = quoted(&i.name);
        let choose = format!(" set pick={k}\n save_env -f /v/grubenv pick\n");
        let body = match &m.start {
            Start::Linux { args, find, shim, direct: Some(d), .. } => {
                let run = from_iso(k, d, args, *find);
                put(&p.join("v").join(format!("{k}.cfg")), format!("set timeout=0\nmenuentry \"{name}\" {{\n{run}}}\n").as_bytes())?;
                all += &format!("menuentry \"{name}\" {{\n{run}}}\n");
                format!("{choose}{clean} chainloader /s/{shim}/shimx64.efi\n")
            }
            Start::Linux { initrds, args, find, shim, .. } => {
                let list: String = (0..*initrds).map(|x| format!(" /v/{k}/initrd{x}")).collect();
                let run = format!(" linux /v/{k}/vmlinuz {args}\n initrd{list}{}\n", if *find { " /v/find-iso.img" } else { "" });
                put(&p.join("v").join(format!("{k}.cfg")), format!("set timeout=0\nmenuentry \"{name}\" {{\n{run}}}\n").as_bytes())?;
                all += &format!("menuentry \"{name}\" {{\n{run}}}\n");
                format!("{choose}{clean} chainloader /s/{shim}/shimx64.efi\n")
            }
            Start::Windows { .. } => {
                put(&p.join("v").join(format!("{k}.win")), format!("{}\r\n{}\r\n{}\r\n", i.name, if i.of.is_empty() { &i.image } else { &i.of }.replace('/', "\\"), i.answer.clone().unwrap_or_default().replace('/', "\\")).as_bytes())?;
                format!("{choose}{clean} chainloader /efi/microsoft/boot/bootmgfw.efi\n")
            }
            Start::Pe { first: true } => format!("{choose}{clean} chainloader /v/wimboot gui\n"),
            Start::Pe { .. } => format!("{choose}{clean} chainloader /v/{k}/shimx64.efi\n"),
        };
        main += &format!("menuentry \"{name}\" --class=r{n} {{\n{body}}}\n");
    }
    let mut n = ready.len();
    if n == 0 { main += "menuentry \"No system for Secure Boot on this stick yet\" --class=r0 { true }\n"; n = 1; }
    main += &format!("menuentry \"UEFI settings\" --class=r{n} {{ fwsetup }}\nmenuentry \"Restart\" --class=r{} {{ reboot }}\n", n + 1);

    put(&p.join("v/find-iso.img"), &cpio(&[("scripts", None), ("scripts/live-premount", None), ("scripts/live-premount/ORDER", Some(b"/scripts/live-premount/flashr\n")), ("scripts/live-premount/flashr", Some(FIND_ISO))]))?;
    // Leeg keuzebestand van GRUB: precies 1024 tekens. GRUB schrijft er bij het kiezen zelf in, dus alleen maken als het er niet is.
    let env = p.join("v/grubenv");
    if std::fs::metadata(&env).map_or(true, |m| m.len() != 1024) { put(&env, format!("{:#<1024}", "# GRUB Environment Block\n").as_bytes())?; }
    put(&p.join("v/all.cfg"), all.as_bytes())?;
    // De GRUB van elke distributie zoekt zijn instellingen in een eigen map
    let stub = format!("{find}load_env -f /v/grubenv pick\nif [ -n \"$pick\" -a -f /v/$pick.cfg ]; then configfile /v/$pick.cfg; else configfile /v/all.cfg; fi\n");
    for d in ["boot/grub", "boot/grub2", "efi/ubuntu", "efi/debian", "efi/fedora", "efi/boot", "efi/kali", "efi/parrot", "efi/opensuse"] {
        std::fs::create_dir_all(p.join(d))?;
        put(&p.join(d).join("grub.cfg"), stub.as_bytes())?;
    }
    put(&p.join("sb.cfg"), main.as_bytes())
}

/// Klein archief (cpio, "newc") dat de kernel over de initrd heen uitpakt.
fn cpio(files: &[(&str, Option<&[u8]>)]) -> Vec<u8> {
    let mut o: Vec<u8> = vec![];
    let mut one = |n: usize, name: &str, mode: u32, data: &[u8]| {
        o.extend(format!("070701{:08X}{mode:08X}{:08X}{:08X}{:08X}{:08X}{:08X}{:08X}{:08X}{:08X}{:08X}{:08X}{:08X}", n, 0, 0, 1, 0, data.len(), 0, 0, 0, 0, name.len() + 1, 0).bytes());
        o.extend(name.bytes());
        o.push(0);
        o.resize(o.len().next_multiple_of(4), 0);
        o.extend(data);
        o.resize(o.len().next_multiple_of(4), 0);
    };
    for (n, (name, data)) in files.iter().enumerate() { one(n + 1, name, if data.is_some() { 0o100755 } else { 0o40755 }, data.unwrap_or(&[])); }
    one(0, "TRAILER!!!", 0, &[]);
    o.resize(o.len().next_multiple_of(512), 0);
    o
}

// ---------------------------------------------------------------- het startdeel vinden

/// Het verborgen deel heeft geen stationsletter en staat niet in de bestandsbeheerder; Flashr opent het zelf.
mod place {
    use super::*;
    #[cfg(target_os = "linux")]
    use crate::stick::START_NAME;

    #[cfg(windows)]
    pub struct Mount { pub path: PathBuf }
    #[cfg(windows)]
    impl Mount {
        pub fn open(root: &Path) -> Option<Mount> { crate::stick::windows::start_of(root).map(|path| Mount { path }) }
        pub fn renew(self, root: &Path) -> Option<Mount> { crate::stick::windows::renew_start(root).ok().map(|_| self) }
        pub fn close(self) {}
    }

    #[cfg(target_os = "linux")]
    pub struct Mount { pub path: PathBuf, dev: String, own: bool }
    #[cfg(target_os = "linux")]
    impl Mount {
        pub fn open(root: &Path) -> Option<Mount> {
            use std::process::Command;
            #[cfg(test)]
            if let Some(p) = std::env::var_os("FLASHR_TEST_START") { return Some(Mount { path: p.into(), dev: String::new(), own: false }); }
            let mounts = || std::fs::read_to_string("/proc/mounts").unwrap_or_default().lines().filter_map(|l| {
                let mut w = l.split(' ');
                Some((w.next()?.to_string(), w.next()?.replace("\\040", " ")))
            }).collect::<Vec<_>>();
            let (p1, _) = mounts().into_iter().rfind(|m| Path::new(&m.1) == root)?;
            let dev = format!("{}3", p1.strip_suffix('1').filter(|d| d.starts_with("/dev/"))?);
            let o = Command::new("lsblk").args(["-dno", "PARTLABEL", &dev]).output().ok()?;
            if String::from_utf8_lossy(&o.stdout).trim() != START_NAME { return None; }
            let at = || mounts().into_iter().find(|m| m.0 == dev).map(|m| PathBuf::from(m.1));
            if let Some(path) = at() { return Some(Mount { path, dev, own: false }); }
            if let Some(m) = Self::mount(&dev) { return Some(m); }
            // Niet eens een bestandssysteem meer
            let o = Command::new("lsblk").args(["-dno", "FSTYPE", &dev]).output().ok()?;
            if o.status.success() && String::from_utf8_lossy(&o.stdout).trim().is_empty() { Mount { path: PathBuf::new(), dev, own: false }.renew(root) } else { None }
        }
        fn mount(dev: &str) -> Option<Mount> {
            use std::process::Command;
            for ask in [false, true] {
                let mut c = Command::new("udisksctl");
                c.arg("mount");
                if !ask { c.arg("--no-user-interaction"); }
                let _ = c.args(["-b", dev]).output();
                let txt = std::fs::read_to_string("/proc/mounts").unwrap_or_default();
                let at = txt.lines().map(|l| l.split(' ').collect::<Vec<_>>()).find(|w| w.len() > 1 && w[0] == dev);
                if let Some(w) = at { return Some(Mount { path: w[1].replace("\\040", " ").into(), dev: dev.into(), own: true }); }
            }
            None
        }
        /// Formatteren kan alleen als beheerder, dus dan vraagt Linux om het wachtwoord.
        pub fn renew(self, _: &Path) -> Option<Mount> {
            use std::process::{Command, Stdio};
            #[cfg(test)]
            if let Ok(dev) = std::env::var("FLASHR_TEST_RENEW") {
                crate::stick::linux::renew(&dev, 4096).unwrap();
                println!("start partition made again");
                assert!(Command::new("mount").args(["-t", "vfat", &dev]).arg(&self.path).status().unwrap().success());
                return Some(self);
            }
            // Stick er al uit: dan niet om een wachtwoord vragen
            let size = std::fs::read_to_string(format!("/sys/class/block/{}/size", self.dev.strip_prefix("/dev/")?)).ok()?;
            if size.trim() == "0" { return None; }
            let disk = self.dev.strip_suffix('3')?;
            let disk = disk.strip_suffix('p').filter(|d| d.ends_with(|c: char| c.is_ascii_digit())).unwrap_or(disk).to_string();
            let exe = std::env::var_os("APPIMAGE").map(PathBuf::from).or_else(|| std::env::current_exe().ok())?;
            let mut c = Command::new("pkexec").arg(exe).arg("--stick").stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok()?;
            let o = serde_json::json!({ "disk": disk, "op": "start", "archive": "", "sha": "", "gpt": true, "secure_boot": true, "fs": "", "reserve_mb": 0, "label": "" });
            { use std::io::Write; writeln!(c.stdin.take()?, "{o}").ok()?; }
            if !c.wait().ok()?.success() { return None; }
            Self::mount(&self.dev)
        }
        pub fn close(self) {
            if self.own { let _ = std::process::Command::new("udisksctl").args(["unmount", "--no-user-interaction", "-b", &self.dev]).output(); }
        }
    }

    #[cfg(not(any(windows, target_os = "linux")))]
    pub struct Mount { pub path: PathBuf }
    #[cfg(not(any(windows, target_os = "linux")))]
    impl Mount { pub fn open(_: &Path) -> Option<Mount> { None } pub fn renew(self, _: &Path) -> Option<Mount> { None } pub fn close(self) {} }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_of_a_shim() {
        assert_eq!(shim_version(DEBIAN_SHIM), Some(16));
        assert_eq!(shim_version(UBUNTU[0].1), Some(15));
        assert_eq!(shim_version(b"no version"), None);
    }

    #[test]
    fn knows_who_is_trusted() {
        use crate::stick::esp::GRUB as DEBIAN_GRUB;
        let sigs = |b: &[u8]| signatures(|at, len| b.get(at as usize..at as usize + len).map(<[u8]>::to_vec)).unwrap();
        assert!(trusts(DEBIAN_SHIM, &sigs(DEBIAN_GRUB)) && trusts(UBUNTU[0].1, &sigs(UBUNTU[1].1)));
        assert!(!trusts(UBUNTU[0].1, &sigs(DEBIAN_GRUB)) && !trusts(DEBIAN_SHIM, &sigs(UBUNTU[1].1)));
        assert!(!revoked(DEBIAN_GRUB) && !revoked(UBUNTU[1].1));
        assert!(revoked(b"x\ngrub,1,Free Software") && revoked(b"nothing"));
    }

    #[test]
    fn starts_from_the_iso_itself() {
        // De ISO staat in twee stukken; de initrd begint op sector 90 en loopt door in het tweede stuk
        let d = Direct { parts: vec![(2048, 100), (9000, 800)], initrds: vec![vec![(90 * 512, 20 * 512 + 1)], vec![(200 * 512, 512)]] };
        assert_eq!(sectors(&d.parts, &d.initrds[0]), "2138+10,9000+11");
        let t = from_iso("k", &d, "boot=casper", false);
        assert!(t.contains(" linux /v/k/vmlinuz boot=casper\n initrd ($one)2138+10,9000+11 ($one)9100+1\n"));
        // Wat 0.2.24 heeft weggeschreven, blijft leesbaar
        let m: Made = serde_json::from_str(r#"{"size":1,"time":2,"start":{"linux":{"initrds":1,"args":"","find":false,"shim":"ubuntu"}}}"#).unwrap();
        assert!(matches!(m.start, Start::Linux { direct: None, .. }));
    }

    #[test]
    fn menu_text_and_archive() {
        assert_eq!(quoted("a\"b$c\\d\n"), "a\\\"b\\$c\\\\d");
        assert_eq!(id("/Linux/A.iso"), id("/linux/a.ISO"));
        let c = cpio(&[("scripts", None), ("scripts/x", Some(b"hello"))]);
        assert_eq!(c.len() % 512, 0);
        assert!(c.starts_with(b"070701") && c.windows(5).any(|w| w == b"hello"));
        assert_eq!(&c[110..118], b"scripts\0");
    }

    /// Een echte stick (of een map) vullen zoals de app dat doet:
    /// FLASHR_ROOT=deel1 FLASHR_TEST_START=deel3 cargo test fill_stick -- --ignored --nocapture
    #[test]
    #[ignore]
    fn fill_stick() {
        let root = PathBuf::from(std::env::var("FLASHR_ROOT").unwrap());
        let t = std::time::Instant::now();
        crate::builder::write_config(&root, &crate::catalog::load()).unwrap();
        let m: serde_json::Value = serde_json::from_slice(&std::fs::read(root.join("flashr.json")).unwrap()).unwrap();
        println!("{} in {:?}", serde_json::to_string_pretty(&m["secureBoot"]).unwrap(), t.elapsed());
        // Wat rechtstreeks uit de ISO start
        if let Some(p) = place::Mount::open(&root) {
            let st: State = serde_json::from_slice(&std::fs::read(p.path.join(STATE)).unwrap()).unwrap();
            for (k, m) in &st.items { if let Start::Linux { direct, .. } = &m.start { println!("{k}: {}", direct.as_ref().map_or("copied".into(), |d| format!("direct, {} pieces", d.parts.len()))); } }
            if std::env::var_os("FLASHR_TEST_DIRECT").is_some() { assert!(st.items.values().any(|m| matches!(m.start, Start::Linux { direct: Some(_), .. }))); }
            p.close();
        }
    }
}
