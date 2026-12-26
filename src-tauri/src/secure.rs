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
const STATE: &str = "flashr.json";
static HELPER: &[u8] = include_bytes!("../secureboot/flashrwin.exe");
use crate::stick::esp::{GRUB as DEBIAN_GRUB, SHIM as DEBIAN_SHIM};
/// Ongewijzigd uit Ubuntu 24.04; start alles waarvan de kernel door Canonical is ondertekend.
static UBUNTU: [(&str, &[u8]); 2] = [("shimx64.efi", include_bytes!("../secureboot/ubuntu/shimx64.efi")), ("grubx64.efi", include_bytes!("../secureboot/ubuntu/grubx64.efi"))];
static FIND_ISO: &[u8] = include_bytes!("../secureboot/find-iso.sh");

/// Een systeem op de stick, zoals het in het menu hoort te staan.
pub struct Item { pub image: String, pub name: String, pub class: String, pub answer: Option<String> }

/// Uitkomst voor in flashr.json en in de melding aan het eind.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Report { pub ready: Vec<String>, pub not: Vec<(String, &'static str)> }

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
struct Made { size: u64, time: u64, start: Start }

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(rename_all = "camelCase")]
enum Start {
    /// `shim`: map met de shim en GRUB van de distributie
    Linux { initrds: usize, args: String, find: bool, shim: String },
    Windows { build: u32 },
}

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
    let mut st: State = std::fs::read(p.join(STATE)).ok().and_then(|t| serde_json::from_slice(&t).ok()).unwrap_or_default();
    if st.version != VERSION {
        for e in std::fs::read_dir(p).map_err(text)?.flatten() {
            let _ = if e.path().is_dir() { std::fs::remove_dir_all(e.path()) } else { std::fs::remove_file(e.path()) };
        }
        st = State { version: VERSION, ..Default::default() };
        save(p, &st)?;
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
            Some(m) if same(m) => { keep.insert(id(&i.image), m.clone()); }
            _ => todo.push((i, size, time)),
        }
    }
    let gone: Vec<String> = st.items.keys().filter(|k| !keep.contains_key(*k)).cloned().collect();
    let freed = !gone.is_empty();
    let windows_gone = st.windows.as_ref().is_some_and(|w| !keep.contains_key(w));
    st.items = keep;
    if windows_gone { st.windows = None; }
    save(p, &st)?;
    for k in gone { clear(p, &k); }
    // Resten van een keer dat halverwege is gestopt
    for e in std::fs::read_dir(p.join("v")).map_err(text)?.flatten() {
        let n = e.file_name().to_string_lossy().to_string();
        if n.len() >= 12 && n.as_bytes()[..12].iter().all(u8::is_ascii_hexdigit) && !st.items.contains_key(&n[..12]) { clear(p, &n[..12]); }
    }
    if windows_gone { drop_windows(p); }

    // 2. Nieuwe systemen klaarzetten
    if freed { st.full.clear(); }
    let mut index: BTreeMap<String, (String, IsoIdx)> = BTreeMap::new();
    // Eerst Windows: dat neemt in één keer de meeste plek in, en Linux past daarna nog wel ergens
    let (first, rest): (Vec<_>, Vec<_>) = todo.into_iter().partition(|t| t.0.image.to_lowercase().contains("win"));
    for list in [first, rest] {
        for (i, size, time) in list {
            let file = root.join(i.image.trim_start_matches('/')).to_string_lossy().to_string();
            let k = id(&i.image);
            if st.full.contains(&k) { not.push((i.name.clone(), FULL)); continue; }
            match prepare(p, &k, &file, &i.image) {
                Ok((start, ix)) => {
                    if matches!(start, Start::Windows { .. }) { index.insert(k.clone(), (file, ix)); }
                    st.items.insert(k, Made { size, time, start });
                    save(p, &st)?;
                }
                Err(Fail::Not(why)) => { clear(p, &k); not.push((i.name.clone(), why)); }
                Err(Fail::Io(e)) if e.kind() == std::io::ErrorKind::StorageFull => { clear(p, &k); st.full.push(k); not.push((i.name.clone(), FULL)); }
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
            save(p, &st)?;
            drop_windows(p);
            match ix.ok_or(Fail::Not(DAMAGED)).and_then(|ix| windows(p, &file, &ix)) {
                Ok(()) => st.windows = Some(k),
                Err(e) => {
                    let why = match e { Fail::Io(e) if e.kind() != std::io::ErrorKind::StorageFull => return Err(text(e)), Fail::Io(_) => FULL, Fail::Not(w) => w };
                    drop_windows(p);
                    for i in items { if st.items.get(&id(&i.image)).is_some_and(|m| matches!(m.start, Start::Windows { .. })) { not.push((i.name.clone(), why)); st.items.remove(&id(&i.image)); } }
                }
            }
            save(p, &st)?;
        }
    }

    // 4. Shims die niemand meer gebruikt weg
    let used: Vec<&String> = st.items.values().filter_map(|m| match &m.start { Start::Linux { shim: s, .. } => Some(s), _ => None }).collect();
    for e in std::fs::read_dir(p.join("s")).map_err(text)?.flatten() {
        if !used.iter().any(|u| e.file_name().to_string_lossy() == u.as_str()) { let _ = std::fs::remove_dir_all(e.path()); }
    }

    // 5. Het menu
    let ready: Vec<(&Item, String, &Made)> = items.iter().filter_map(|i| { let k = id(&i.image); st.items.get(&k).map(|m| (i, k.clone(), m)) }).collect();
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
    save(p, &st)?;
    Ok(Report { ready: ready.iter().map(|r| r.0.name.clone()).collect(), not })
}

fn save(p: &Path, st: &State) -> Result<(), String> { put(&p.join(STATE), &serde_json::to_vec(st).unwrap_or_default()).map_err(text) }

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

fn prepare(p: &Path, k: &str, file: &str, image: &str) -> Result<(Start, IsoIdx), Fail> {
    if !image.to_lowercase().ends_with(".iso") { return Err(Fail::Not(UNKNOWN)); }
    if let Some(ix) = crate::udf::index(file).filter(|ix| ix.has("sources/boot.wim")) {
        let setup = ["sources/install.wim", "sources/install.esd", "sources/install.swm"].iter().any(|f| ix.has(f));
        if !setup || !ix.has("setup.exe") || !ix.has("efi/microsoft/boot/bcd") || !ix.has("boot/boot.sdi") || !ix.has("efi/boot/bootx64.efi") { return Err(Fail::Not(UNKNOWN)); }
        let mut w = File::open(file).ok().and_then(|f| crate::wim::Wim::open(f, ix.ext("sources/boot.wim")?.clone())).ok_or(Fail::Not(DAMAGED))?;
        let build = crate::wimedit::build(&mut w).ok_or(Fail::Not(DAMAGED))?;
        // Windows 7 kent geen Secure Boot
        if build < 9200 { return Err(Fail::Not(UNSIGNED)); }
        return Ok((Start::Windows { build }, ix));
    }
    let ix = iso_index(file).ok_or(Fail::Not(DAMAGED))?;
    let s = linux(p, k, file, image, &ix)?;
    Ok((s, ix))
}

fn linux(p: &Path, k: &str, file: &str, image: &str, ix: &IsoIdx) -> Result<Start, Fail> {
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
    std::fs::create_dir_all(&dir)?;
    copy(file, ix, &kernel, &dir.join("vmlinuz"))?;
    for (n, i) in list.iter().enumerate() { copy(file, ix, i, &dir.join(format!("initrd{n}")))?; }
    Ok(Start::Linux { initrds: list.len(), args, find, shim })
}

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
    let (Some(mut shim), Some(mut grub)) = (get("bootx64.efi"), get("grubx64.efi")) else { return Err(Fail::Not(UNSIGNED)) };
    if !has(&shim, b"Microsoft Corporation UEFI CA") && !has(&shim, b"Microsoft UEFI CA") { return Err(Fail::Not(UNSIGNED)); }
    // Een oude shim van Debian kent alleen de sleutel van 2011. De GRUB van Debian start net zo goed met een nieuwere.
    if has(&grub, b"Debian Secure Boot Signer") {
        if shim_version(&shim).is_none_or(|v| v < 16) { shim = DEBIAN_SHIM.to_vec(); }
        if revoked(&grub) { grub = DEBIAN_GRUB.to_vec(); }
    }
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
    let mut f = File::open(file)?;
    let mut o = File::create(to)?;
    let mut buf = vec![0u8; 4 << 20];
    for (at, len) in parts {
        f.seek(SeekFrom::Start(*at))?;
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
    let mut w = crate::wim::Wim::open(File::open(file)?, ix.ext("sources/boot.wim").ok_or(Fail::Not(DAMAGED))?.clone()).ok_or(Fail::Not(DAMAGED))?;
    let mut out = File::options().read(true).write(true).open(&to)?;
    let shell: &[u8] = b"[LaunchApps]\r\n%SYSTEMDRIVE%\\flashrwin.exe\r\n";
    crate::wimedit::add(&mut w, &mut out, &[("flashrwin.exe", HELPER), ("Windows/System32/winpeshl.ini", shell)]).map_err(|_| Fail::Not(DAMAGED))?;
    out.sync_all()?;
    Ok(())
}

// ---------------------------------------------------------------- menu

/// GRUB kent binnen aanhalingstekens alleen \ " en $ als bijzonder.
fn quoted(s: &str) -> String { s.chars().filter(|c| !c.is_control()).flat_map(|c| if "\\\"$".contains(c) { vec!['\\', c] } else { vec![c] }).collect() }

fn menu(p: &Path, ready: &[(&Item, String, &Made)]) -> std::io::Result<()> {
    let find = "search --no-floppy --set=root --file /sb.cfg\n";
    let mut main = format!("# Made by Flashr\n{find}set timeout=-1\nloadfont unicode\nset gfxmode=1920x1080,1280x800,1024x768,auto\nterminal_output gfxterm\nset theme=/flashr/theme.txt\n");
    let mut all = format!("{find}set timeout=-1\n");
    for (n, (i, k, m)) in ready.iter().enumerate() {
        let name = quoted(&i.name);
        let choose = format!(" set pick={k}\n save_env -f /v/grubenv pick\n");
        let body = match &m.start {
            Start::Linux { initrds, args, find, shim } => {
                let list: String = (0..*initrds).map(|x| format!(" /v/{k}/initrd{x}")).collect();
                let run = format!(" linux /v/{k}/vmlinuz {args}\n initrd{list}{}\n", if *find { " /v/find-iso.img" } else { "" });
                put(&p.join("v").join(format!("{k}.cfg")), format!("set timeout=0\nmenuentry \"{name}\" {{\n{run}}}\n").as_bytes())?;
                all += &format!("menuentry \"{name}\" {{\n{run}}}\n");
                format!("{choose} chainloader /s/{shim}/shimx64.efi\n")
            }
            Start::Windows { .. } => {
                put(&p.join("v").join(format!("{k}.win")), format!("{}\r\n{}\r\n{}\r\n", i.name, i.image.replace('/', "\\"), i.answer.clone().unwrap_or_default().replace('/', "\\")).as_bytes())?;
                format!("{choose} chainloader /efi/microsoft/boot/bootmgfw.efi\n")
            }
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
            for ask in [false, true] {
                let mut c = Command::new("udisksctl");
                c.arg("mount");
                if !ask { c.arg("--no-user-interaction"); }
                let _ = c.args(["-b", &dev]).output();
                if let Some(path) = at() { return Some(Mount { path, dev, own: true }); }
            }
            None
        }
        pub fn close(self) {
            if self.own { let _ = std::process::Command::new("udisksctl").args(["unmount", "--no-user-interaction", "-b", &self.dev]).output(); }
        }
    }

    #[cfg(not(any(windows, target_os = "linux")))]
    pub struct Mount { pub path: PathBuf }
    #[cfg(not(any(windows, target_os = "linux")))]
    impl Mount { pub fn open(_: &Path) -> Option<Mount> { None } pub fn close(self) {} }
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
        let sigs = |b: &[u8]| signatures(|at, len| b.get(at as usize..at as usize + len).map(<[u8]>::to_vec)).unwrap();
        assert!(trusts(DEBIAN_SHIM, &sigs(DEBIAN_GRUB)) && trusts(UBUNTU[0].1, &sigs(UBUNTU[1].1)));
        assert!(!trusts(UBUNTU[0].1, &sigs(DEBIAN_GRUB)) && !trusts(DEBIAN_SHIM, &sigs(UBUNTU[1].1)));
        assert!(!revoked(DEBIAN_GRUB) && !revoked(UBUNTU[1].1));
        assert!(revoked(b"x\ngrub,1,Free Software") && revoked(b"nothing"));
        if let Ok(d) = std::env::var("FLASHR_SB") {
            let f = |n: &str| std::fs::read(format!("{d}/{n}")).unwrap();
            println!("nobara grub {} kernel {} / {}", trusts(&f("nobara-bootx64.efi"), &sigs(&f("nobara-grubx64.efi"))), trusts(&f("nobara-bootx64.efi"), &sigs(&f("nobara-vmlinuz"))), revoked(&f("nobara-grubx64.efi")));
            println!("rescatux grub {} / {}", trusts(DEBIAN_SHIM, &sigs(&f("rescatux-grubx64.efi"))), revoked(&f("rescatux-grubx64.efi")));
        }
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
    }
}
