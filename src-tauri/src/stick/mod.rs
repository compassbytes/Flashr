//! Richt een stick in: partities, bestandssysteem en de ongewijzigde opstartbestanden van Ventoy (GPLv3).
//! De indeling is dezelfde als die van het installatieprogramma van Ventoy, zodat sticks van en naar
//! Ventoy gewoon bij te werken blijven:
//!   sector 0            opstartcode (boot.img) + partitietabel
//!   daarna tot 1 MB     tweede opstartdeel (core.img)
//!   vanaf 1 MB          partitie 1: de bestanden van de gebruiker
//!   direct daarachter   partitie 2 (32 MB, VTOYEFI): ventoy.disk.img
//!   daarna              partitie 3 (alleen met Secure Boot): startbestanden met een handtekening
//! Dit bestand kent geen besturingssysteem; het echte apparaat zit in linux.rs en windows.rs.

pub mod esp;
pub mod format;
#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(windows)]
pub mod windows;

use std::io::{Read, Seek, SeekFrom, Write};

pub const SECTOR: u64 = 512;
pub const MB: u64 = 1024 * 1024;
pub const PART1_START: u64 = 2048;
pub const PART2_BYTES: usize = 32 * 1024 * 1024;
pub const PART2_SECTORS: u64 = PART2_BYTES as u64 / SECTOR;
/// GPT-kenmerk van partitie 2: Windows geeft hem geen stationsletter.
const PART2_ATTR: u64 = 0x8000_0000_0000_0000;
/// Naam van het derde deel: ondertekende startbestanden, gevuld door secure.rs.
pub const START_NAME: &str = "FLASHR-SB";
/// Type "gewone data" (Windows weigert schrijven naar een echte EFI-partitie op een stick).
const BASIC_DATA: [u8; 16] = [0xa2, 0xa0, 0xd0, 0xeb, 0xe5, 0xb9, 0x33, 0x44, 0x87, 0xc0, 0x68, 0xb6, 0xb7, 0x26, 0x99, 0xc7];
/// Met Secure Boot staan er twee startdelen op, met het type van een los startdeel (Extended Boot Loader): dat krijgt in
/// Windows nooit een letter, en ook Linux laat het niet als schijf zien.
/// Verbergen met bit 62 en 63 lukt ook, maar dan stopt Windows Setup met fout 0x80070001 (getest met boot-engine/test/letters.py).
const BOOT_DATA: [u8; 16] = [0xff, 0xc2, 0x13, 0xbc, 0xe6, 0x59, 0x62, 0x42, 0xa3, 0x52, 0xb2, 0x75, 0xfd, 0x6f, 0x71, 0x72];
/// Sectoren vlak voor 1 MB waar Ventoy eigen gegevens bewaart; die blijven bij bijwerken staan.
const KEPT_AT: u64 = 2040 * SECTOR;
const KEPT_LEN: usize = 8 * 512;

/// Het apparaat (of een schijfbestand in de tests). Alles gaat in hele sectoren.
pub trait Disk: Read + Write + Seek {
    fn size(&self) -> u64;
    /// Alles naar de stick schrijven en de leescache leegmaken, zodat teruglezen echt van de stick komt.
    fn settle(&mut self) -> std::io::Result<()>;
}

fn io(e: std::io::Error) -> String { format!("Write failed: {e}") }

pub fn read_at(d: &mut impl Disk, at: u64, len: usize) -> Result<Vec<u8>, String> {
    let mut b = vec![0u8; len];
    d.seek(SeekFrom::Start(at)).and_then(|_| d.read_exact(&mut b)).map_err(|e| format!("The stick could not be read: {e}"))?;
    Ok(b)
}

pub fn write_at(d: &mut impl Disk, at: u64, data: &[u8]) -> Result<(), String> {
    d.seek(SeekFrom::Start(at)).map_err(io)?;
    for c in data.chunks(MB as usize) { d.write_all(c).map_err(io)?; }
    Ok(())
}

pub fn zero(d: &mut impl Disk, at: u64, len: u64) -> Result<(), String> {
    d.seek(SeekFrom::Start(at)).map_err(io)?;
    let z = vec![0u8; MB as usize];
    let mut left = len;
    while left > 0 { let n = left.min(MB); d.write_all(&z[..n as usize]).map_err(io)?; left -= n; }
    Ok(())
}

fn u32_at(b: &[u8], o: usize) -> u32 { u32::from_le_bytes(b[o..o + 4].try_into().unwrap()) }
fn u64_at(b: &[u8], o: usize) -> u64 { u64::from_le_bytes(b[o..o + 8].try_into().unwrap()) }
fn put(b: &mut [u8], o: usize, v: &[u8]) { b[o..o + v.len()].copy_from_slice(v); }
fn crc(b: &[u8]) -> u32 { let mut c = flate2::Crc::new(); c.update(b); c.sum() }

pub fn random<const N: usize>() -> [u8; N] {
    use ring::rand::SecureRandom;
    let mut b = [0u8; N];
    ring::rand::SystemRandom::new().fill(&mut b).expect("no random numbers");
    b
}
fn guid() -> [u8; 16] {
    let mut g: [u8; 16] = random();
    g[7] = g[7] & 0x0f | 0x40;
    g[8] = g[8] & 0x3f | 0x80;
    g
}

/// Wat er met welke stick moet gebeuren.
#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub struct Order {
    /// Windows: schijfnummer ("2"). Linux: "/dev/sdb".
    pub disk: String,
    pub archive: String,
    pub sha: String,
    /// "fresh" (alles wissen), "keep" (bestanden laten staan), "update" (alleen de opstartbestanden)
    /// of op Linux "start" (alleen het startdeel leegmaken)
    pub op: String,
    pub gpt: bool,
    pub secure_boot: bool,
    /// Bij "fresh": een startdeel voor Secure Boot erbij
    #[serde(default)]
    pub start: bool,
    /// "exfat", "ntfs" of "fat32"
    pub fs: String,
    pub reserve_mb: u32,
    pub label: String,
    /// Volumenummer; leeg = willekeurig, zodat twee sticks nooit hetzelfde nummer hebben
    #[serde(default)]
    pub serial: Option<u32>,
}
impl Order { fn serial(&self) -> u32 { self.serial.unwrap_or_else(|| u32::from_le_bytes(random())) } }

/// `flashr-app --stick`
pub fn main() -> i32 {
    #[cfg(target_os = "linux")]
    return linux::main();
    #[cfg(windows)]
    return windows::main();
    #[allow(unreachable_code)]
    2
}

// ---------------------------------------------------------------- opstartbestanden

/// De drie onderdelen uit de officiële Ventoy-download, uitgepakt in het geheugen.
pub struct Payload { boot: Vec<u8>, core: Vec<u8>, part: Vec<u8> }

const FILES: [&str; 3] = ["boot/boot.img", "boot/core.img.xz", "ventoy/ventoy.disk.img.xz"];

impl Payload {
    /// Controleert de download en pakt uit wat nodig is. Er komt niets op de pc te staan en er wordt niets uitgevoerd.
    pub fn open(archive: &std::path::Path, sha: &str) -> Result<Payload, String> {
        use sha2::{Digest, Sha256};
        let bytes = std::fs::read(archive).map_err(|e| e.to_string())?;
        if sha.len() != 64 || !hex::encode(Sha256::digest(&bytes)).eq_ignore_ascii_case(sha) {
            return Err("Flashr Core did not pass the checksum, so the stick was not changed. Try again.".into());
        }
        let [boot, core, part] = if bytes.starts_with(b"PK") { from_zip(&bytes)? } else { from_tar_gz(&bytes)? };
        Payload::new(boot, unxz(&core)?, unxz(&part)?)
    }

    fn new(boot: Vec<u8>, core: Vec<u8>, part: Vec<u8>) -> Result<Payload, String> {
        if boot.len() != 512 || core.len() as u64 != MB - 512 || part.len() != PART2_BYTES {
            return Err("Flashr Core has an unexpected layout, so the stick was not changed.".into());
        }
        Ok(Payload { boot, core, part })
    }

    /// core.img op zijn plek, vanaf de opgegeven sector tot 1 MB. Bij GPT schuift hij op tot achter de tabel.
    fn gap(&self, gpt: bool) -> (u64, Vec<u8>) {
        if !gpt { return (SECTOR, self.core.clone()); }
        let mut c = self.core[..(MB - 34 * SECTOR) as usize].to_vec();
        c[500] = 35;
        (34 * SECTOR, c)
    }

    /// De opstartcode van sector 0 (440 bytes), met het kenmerk van de stick erin.
    fn boot_code(&self, gpt: bool, id: &[u8]) -> Vec<u8> {
        let mut b = self.boot[..440].to_vec();
        put(&mut b, 0x180, id);
        if gpt { b[92] = 0x22; }
        b
    }
}

fn missing() -> String { "Flashr Core could not be unpacked.".into() }

fn from_zip(bytes: &[u8]) -> Result<[Vec<u8>; 3], String> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let mut out = [vec![], vec![], vec![]];
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|e| e.to_string())?;
        let name = f.name().map_err(|e| e.to_string())?.replace('\\', "/");
        if let Some(n) = wanted(&name) { f.read_to_end(&mut out[n]).map_err(|e| e.to_string())?; }
    }
    if out.iter().any(Vec::is_empty) { return Err(missing()); }
    Ok(out)
}

/// "ventoy-1.1.19/boot/boot.img" -> 0
fn wanted(name: &str) -> Option<usize> {
    let rest = name.trim_start_matches("./").split_once('/')?.1;
    FILES.iter().position(|f| *f == rest)
}

fn from_tar_gz(bytes: &[u8]) -> Result<[Vec<u8>; 3], String> {
    let mut r = flate2::read::GzDecoder::new(bytes);
    let mut out = [vec![], vec![], vec![]];
    let mut head = [0u8; 512];
    while out.iter().any(Vec::is_empty) {
        r.read_exact(&mut head).map_err(|_| missing())?;
        let text = |r: std::ops::Range<usize>| String::from_utf8_lossy(&head[r]).trim_matches(['\0', ' ']).to_string();
        let name = text(0..100);
        if name.is_empty() { return Err(missing()); }
        let size = u64::from_str_radix(&text(124..136), 8).map_err(|_| missing())?;
        let mut body = (&mut r).take(size.next_multiple_of(512));
        match wanted(&name).filter(|_| matches!(head[156], b'0' | 0)) {
            Some(n) => { body.read_to_end(&mut out[n]).map_err(|e| e.to_string())?; out[n].truncate(size as usize); }
            None => { std::io::copy(&mut body, &mut std::io::sink()).map_err(|e| e.to_string())?; }
        }
    }
    Ok(out)
}

fn unxz(data: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = vec![];
    // Nooit meer uitpakken dan er op de stick hoort
    lzma_rust2::XzReader::new(data, false).take(PART2_BYTES as u64 + 1).read_to_end(&mut out).map_err(|e| format!("Unpacking failed: {e}"))?;
    Ok(out)
}

// ---------------------------------------------------------------- partitietabellen

/// Oude cilinder/kop/sector-waarden, precies zoals Ventoy ze invult.
fn chs(disk: u64, lba: u64) -> [u8; 3] {
    let mut heads: u64 = 8;
    while heads < 256 && disk / 512 / 63 / heads > 1024 { heads *= 2; }
    if heads == 256 { heads = 255; }
    let word = ((lba % 63 + 1) as u16 & 0x3f) | ((lba / 63 / heads) as u16) << 6;
    let w = word.to_le_bytes();
    [(lba / 63 % heads) as u8, w[0], w[1]]
}

fn mbr_entry(disk: u64, active: bool, kind: u8, start: u64, count: u64) -> [u8; 16] {
    let mut e = [0u8; 16];
    e[0] = if active { 0x80 } else { 0 };
    put(&mut e, 1, &chs(disk, start));
    e[4] = kind;
    put(&mut e, 5, &chs(disk, start + count - 1));
    put(&mut e, 8, &(start as u32).to_le_bytes());
    put(&mut e, 12, &(count as u32).to_le_bytes());
    e
}

/// Type en kenmerken van de startdelen, zonder of met Secure Boot.
fn second(start: bool) -> (&'static [u8; 16], u64) { if start { (&BOOT_DATA, 0) } else { (&BASIC_DATA, PART2_ATTR) } }

fn gpt_entry(kind: &[u8; 16], start: u64, last: u64, attr: u64, name: &str) -> [u8; 128] {
    let mut e = [0u8; 128];
    put(&mut e, 0, kind);
    put(&mut e, 16, &guid());
    put(&mut e, 32, &start.to_le_bytes());
    put(&mut e, 40, &last.to_le_bytes());
    put(&mut e, 48, &attr.to_le_bytes());
    for (i, c) in name.encode_utf16().enumerate() { put(&mut e, 56 + i * 2, &c.to_le_bytes()); }
    e
}

/// Controlegetallen van een GPT (sector 0-33) opnieuw uitrekenen en de reservekopie (33 sectoren) erbij maken.
fn seal_gpt(g: &mut [u8]) -> Vec<u8> {
    let table = crc(&g[1024..34 * 512]);
    let sum = |h: &mut [u8]| { put(h, 88, &table.to_le_bytes()); put(h, 16, &[0; 4]); let c = crc(&h[..92]); put(h, 16, &c.to_le_bytes()); };
    sum(&mut g[512..1024]);
    let mut back = g[1024..34 * 512].to_vec();
    let mut h = g[512..1024].to_vec();
    let (own, other) = (u64_at(&h, 24), u64_at(&h, 32));
    put(&mut h, 24, &other.to_le_bytes());
    put(&mut h, 32, &own.to_le_bytes());
    put(&mut h, 72, &(other - 32).to_le_bytes());
    sum(&mut h);
    back.extend(h);
    back
}

fn is_gpt(head: &[u8]) -> bool { head[450] == 0xEE && head[512..520] == *b"EFI PART" }

/// Kan Flashr deze GPT veilig aanpassen? Alleen de gewone vorm (128 regels van 128 bytes), met de kopie op de stick zelf.
fn check_gpt(head: &[u8], sectors: u64) -> Result<(), String> {
    let h = &head[512..1024];
    let back = u64_at(h, 32);
    if u32_at(h, 12) != 92 || u64_at(h, 72) != 2 || u32_at(h, 80) != 128 || u32_at(h, 84) != 128 || back < 34 + 33 || back >= sectors {
        return Err("The partition table of this stick has an unusual form, so nothing was changed. Make the stick from scratch instead.".into());
    }
    Ok(())
}

// ---------------------------------------------------------------- inrichten

#[derive(Clone, Copy, PartialEq, Debug)]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum Fs {
    ExFat,
    Fat32,
    /// Partitie 1 leeg laten; het systeem formatteert hem daarna zelf
    Later { fat: bool },
}

/// `start`: ook een startdeel voor Secure Boot. Zo'n stick is altijd GPT, anders zijn de startdelen in Windows niet te verbergen.
pub struct Fresh<'a> { pub gpt: bool, pub secure_boot: bool, pub start: bool, pub fs: Fs, pub reserve_mb: u32, pub label: &'a str, pub serial: u32 }

/// Grootte van het startdeel voor Secure Boot in MB: kernels, initrds en de boot.wim van Windows moeten erin passen.
/// Ongeveer 1,5 GB: genoeg voor Windows en een eigen WinPE zoals OSDCloud samen, en van elk ander systeem de kernel. Een initrd die er niet meer bij past, leest GRUB
/// uit de ISO (extents.rs). Op een grote stick passen meer systemen, dus daar iets meer: 3 GB bij 256 GB.
/// Op Linux is niet altijd op te vragen waar een bestand staat. Daar moet alles op het startdeel passen: een zestiende van
/// de stick, en kleine sticks naar verhouding meer. De app rekent met dezelfde getallen (startMb in api.ts).
pub fn start_mb(disk: u64) -> u32 {
    let mb = disk / MB;
    if cfg!(any(windows, test)) { return ((1300 + mb / 160) as u32).next_multiple_of(256).clamp(1024, 4096); }
    ((mb / 16).max((mb / 8).min(2048)) as u32).next_multiple_of(256).clamp(1024, 4096)
}

/// Aantal sectoren van partitie 1. Partitie 2 komt daar direct achter, op een veelvoud van 4 KB.
pub fn part1_sectors(disk: u64, gpt: bool, reserve_mb: u32) -> Result<u64, String> {
    // Een MBR kan niet verder tellen dan 2 TB
    let sectors = if gpt { disk / SECTOR } else { (disk / SECTOR).min(u32::MAX as u64) };
    let lost = PART1_START + PART2_SECTORS + reserve_mb as u64 * 2048 + if gpt { 33 } else { 0 };
    let n = sectors.checked_sub(lost).unwrap_or(0) & !7;
    // Kleiner dan 32 MB is geen bruikbare stick
    if n < PART2_SECTORS { return Err("The stick is too small for this, also with the space you want to keep free.".into()); }
    Ok(n)
}

impl Fresh<'_> {
    /// Partitie 1 krijgt wat er overblijft na de startdelen en de ruimte die vrij moet blijven.
    pub fn part1(&self, disk: u64) -> Result<u64, String> {
        part1_sectors(disk, self.gpt || self.start, self.reserve_mb + if self.start { start_mb(disk) } else { 0 })
    }
}

/// Welke opstartbestanden partitie 2 krijgt.
#[derive(Clone, Copy, PartialEq)]
pub enum Look {
    /// Zonder ondersteuning voor Secure Boot
    Plain,
    /// Zoals Ventoy ze levert (sticks zonder startdeel, en sticks van Ventoy zelf)
    Ventoy,
    /// Ondertekende shim en GRUB vooraan; hoort bij een stick met startdeel
    Signed,
}

impl Look { fn of(secure_boot: bool) -> Look { if secure_boot { Look::Ventoy } else { Look::Plain } } }

/// Heeft deze stick een startdeel voor Secure Boot? `h` = sector 0-33.
fn has_start(h: &[u8]) -> bool {
    let name: Vec<u8> = START_NAME.encode_utf16().flat_map(u16::to_le_bytes).chain([0, 0]).collect();
    is_gpt(h) && h[1280 + 56..].starts_with(&name)
}

/// Schone stick. Dit WIST alles. De partitietabel komt als laatste, zodat een halve stick nooit goed lijkt.
pub fn fresh(d: &mut impl Disk, p: &Payload, o: &Fresh, on: &mut dyn FnMut(f64)) -> Result<(), String> {
    let disk = d.size();
    let n1 = o.part1(disk)?;
    let gpt = o.gpt || o.start;
    let p2 = PART1_START + n1;
    match o.fs {
        Fs::ExFat => format::exfat(d, disk, n1, o.label, o.serial)?,
        Fs::Fat32 => format::fat32(d, disk, PART1_START, n1, o.label, o.serial)?,
        Fs::Later { .. } => { zero(d, PART1_START * SECTOR, MB)?; zero(d, p2 * SECTOR - MB, MB)?; }
    }
    let (p3, n3) = (p2 + PART2_SECTORS, start_mb(disk) as u64 * 2048);
    if o.start { format::fat32(d, disk, p3, n3, START_NAME, o.serial ^ 0x5342_0001)?; }
    on(0.2);
    write_boot(d, p, None, p2, gpt, if o.start { Look::Signed } else { Look::of(o.secure_boot) }, false, on)?;

    let id = guid();
    let mut mbr = p.boot_code(gpt, &id);
    mbr.resize(512, 0);
    put(&mut mbr, 440, &id[..4]);
    put(&mut mbr, 510, &[0x55, 0xAA]);
    let sectors = disk / SECTOR;
    if !gpt {
        // Reservekopie van een oude GPT helemaal achteraan: anders ziet Linux twee tabellen
        let last = (sectors - 1) * SECTOR;
        if last >= (p2 + PART2_SECTORS) * SECTOR && read_at(d, last, 512)?.starts_with(b"EFI PART") { zero(d, last, 512)?; }
        let kind = if matches!(o.fs, Fs::Fat32 | Fs::Later { fat: true }) { 0x0C } else { 0x07 };
        put(&mut mbr, 446, &mbr_entry(disk, true, kind, PART1_START, n1));
        put(&mut mbr, 462, &mbr_entry(disk, false, 0xEF, p2, PART2_SECTORS));
        write_at(d, 0, &mbr)?;
    } else {
        put(&mut mbr, 446, &[0, 0, 1, 0, 0xEE, 254, 0xFF, 0xFF, 1, 0, 0, 0]);
        put(&mut mbr, 458, &((sectors - 1).min(u32::MAX as u64) as u32).to_le_bytes());
        let mut g = mbr;
        g.resize(34 * 512, 0);
        let h = &mut g[512..];
        put(h, 0, b"EFI PART\0\0\x01\0");
        put(h, 12, &92u32.to_le_bytes());
        put(h, 24, &1u64.to_le_bytes());
        put(h, 32, &(sectors - 1).to_le_bytes());
        put(h, 40, &34u64.to_le_bytes());
        put(h, 48, &(sectors - 34).to_le_bytes());
        put(h, 56, &guid());
        put(h, 72, &2u64.to_le_bytes());
        put(h, 80, &128u32.to_le_bytes());
        put(h, 84, &128u32.to_le_bytes());
        let (kind, attr) = second(o.start);
        put(&mut g, 1024, &gpt_entry(&BASIC_DATA, PART1_START, p2 - 1, 0, "Ventoy"));
        put(&mut g, 1152, &gpt_entry(kind, p2, p3 - 1, attr, "VTOYEFI"));
        if o.start { put(&mut g, 1280, &gpt_entry(kind, p3, p3 + n3 - 1, attr, START_NAME)); }
        write_gpt(d, &mut g)?;
    }
    d.settle().map_err(io)?;
    on(1.0);
    Ok(())
}

/// Eerst de reservekopie, dan de tabel zelf (sector 0-33).
fn write_gpt(d: &mut impl Disk, g: &mut [u8]) -> Result<(), String> {
    let back = seal_gpt(g);
    write_at(d, (u64_at(&g[512..], 32) - 32) * SECTOR, &back)?;
    write_at(d, 0, g)
}

/// Partitie 2 en core.img schrijven en van de stick teruglezen.
/// `vol2`: partitie 2 als los apparaat, voor Windows (een gekoppelde partitie is alleen zo te beschrijven).
#[allow(clippy::too_many_arguments)]
fn write_boot<D: Disk>(d: &mut D, p: &Payload, mut vol2: Option<&mut D>, p2: u64, gpt: bool, look: Look, keep: bool, on: &mut dyn FnMut(f64)) -> Result<(), String> {
    let mut img = p.part.clone();
    match look { Look::Plain => esp::without_secure_boot(&mut img)?, Look::Ventoy => {}, Look::Signed => esp::signed(&mut img)? }
    let at = p2 * SECTOR;
    for (i, c) in img.chunks(MB as usize).enumerate() {
        let o = i as u64 * MB;
        match vol2.as_deref_mut() { Some(v) => write_at(v, o, c)?, None => write_at(d, at + o, c)? }
        on(0.2 + 0.4 * (i + 1) as f64 / 32.0);
    }
    let (from, mut gap) = p.gap(gpt);
    if keep {
        let old = read_at(d, KEPT_AT, KEPT_LEN)?;
        put(&mut gap, (KEPT_AT - from) as usize, &old);
    }
    write_at(d, from, &gap)?;
    if let Some(v) = vol2.as_deref_mut() { v.settle().map_err(io)?; }
    d.settle().map_err(io)?;
    let bad = || "The stick does not give back what was written to it. It is probably worn out or fake; try another stick.".to_string();
    for (i, c) in img.chunks(MB as usize).enumerate() {
        let o = i as u64 * MB;
        let got = match vol2.as_deref_mut() { Some(v) => read_at(v, o, c.len())?, None => read_at(d, at + o, c.len())? };
        if got != c { return Err(bad()); }
        on(0.6 + 0.35 * (i + 1) as f64 / 32.0);
    }
    if read_at(d, from, gap.len())? != gap { return Err(bad()); }
    Ok(())
}

// ---------------------------------------------------------------- startdeel opnieuw

/// Een partitie, maar met de plekken geteld vanaf het begin van de schijf.
struct Shifted<D> { vol: D, from: u64 }
impl<D: Disk> Read for Shifted<D> { fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> { self.vol.read(b) } }
impl<D: Disk> Write for Shifted<D> {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { self.vol.write(b) }
    fn flush(&mut self) -> std::io::Result<()> { self.vol.flush() }
}
impl<D: Disk> Seek for Shifted<D> {
    fn seek(&mut self, p: SeekFrom) -> std::io::Result<u64> {
        let SeekFrom::Start(at) = p else { return Err(std::io::Error::other("only from the start")) };
        let at = at.checked_sub(self.from).filter(|a| *a < self.vol.size()).ok_or_else(|| std::io::Error::other("outside the partition"))?;
        self.vol.seek(SeekFrom::Start(at)).map(|a| a + self.from)
    }
}
impl<D: Disk> Disk for Shifted<D> {
    fn size(&self) -> u64 { self.vol.size() }
    fn settle(&mut self) -> std::io::Result<()> { self.vol.settle() }
}

/// Het startdeel (`vol`, begint op sector `start` van de stick) leeg formatteren. Er staan alleen kopieën op.
pub fn empty_start(vol: impl Disk, start: u64) -> Result<(), String> {
    let (disk, sectors) = (vol.size(), vol.size() / SECTOR);
    let mut d = Shifted { vol, from: start * SECTOR };
    format::fat32(&mut d, disk, start, sectors, START_NAME, u32::from_le_bytes(random()))?;
    d.settle().map_err(io)
}

// ---------------------------------------------------------------- bijwerken

/// Waar partitie 2 begint, als dit een stick met Ventoy-indeling is.
pub fn find(d: &mut impl Disk) -> Result<Option<u64>, String> {
    let h = read_at(d, 0, 34 * 512)?;
    let (s1, s2, n2) = if is_gpt(&h) {
        let e = |i: usize, o: usize| u64_at(&h, 1024 + i * 128 + o);
        (e(0, 32), e(1, 32), (e(1, 40) + 1).wrapping_sub(e(1, 32)))
    } else {
        (u32_at(&h, 454) as u64, u32_at(&h, 470) as u64, u32_at(&h, 474) as u64)
    };
    let ok = h[510..512] == [0x55, 0xAA] && s1 == PART1_START && n2 == PART2_SECTORS && s2 > s1 && (s2 + n2) * SECTOR <= d.size();
    Ok(ok.then_some(s2))
}

/// Alleen de opstartbestanden vernieuwen. Partitie 1 en de indeling blijven staan.
pub fn update<D: Disk>(d: &mut D, vol2: Option<&mut D>, p: &Payload, secure_boot: bool, on: &mut dyn FnMut(f64)) -> Result<(), String> {
    let p2 = find(d)?.ok_or("This is not a Flashr stick, or its layout is damaged. Make the stick again.")?;
    let mut h = read_at(d, 0, 34 * 512)?;
    let gpt = is_gpt(&h);
    let start = has_start(&h);
    write_boot(d, p, vol2, p2, gpt, if start { Look::Signed } else { Look::of(secure_boot) }, true, on)?;
    let code = p.boot_code(gpt, &h[0x180..0x190]);
    put(&mut h, 0, &code);
    let (kind, attr) = second(start);
    if gpt && (u64_at(&h, 1024 + 128 + 48) != attr || h[1024 + 128..1024 + 144] != kind[..]) && check_gpt(&h, d.size() / SECTOR).is_ok() {
        for at in [1024 + 128, 1024 + 256].into_iter().take(if start { 2 } else { 1 }) {
            put(&mut h, at, kind);
            put(&mut h, at + 48, &attr.to_le_bytes());
        }
        write_gpt(d, &mut h)?;
    } else {
        // Heel oude sticks: niet partitie 2 maar partitie 1 hoort actief te zijn
        if !gpt && h[446] == 0 && h[462] == 0x80 { h[446] = 0x80; h[462] = 0; }
        write_at(d, 0, &h[..512])?;
    }
    d.settle().map_err(io)?;
    on(1.0);
    Ok(())
}

// ---------------------------------------------------------------- installeren zonder wissen

/// Hoe partitie 1 er nu bij ligt en of er 32 MB achter vrij is.
#[derive(Debug, PartialEq)]
pub struct Room { pub part1: u64, pub free: bool }

pub fn room(d: &mut impl Disk) -> Result<Room, String> {
    if find(d)?.is_some() { return Err("This stick already has Flashr Core.".into()); }
    let h = read_at(d, 0, 34 * 512)?;
    let sectors = d.size() / SECTOR;
    // (begin, eerste sector erna) van elke partitie; de eerste regel moet partitie 1 zijn
    let (parts, max, mut next): (Vec<Option<(u64, u64)>>, usize, u64) = if is_gpt(&h) {
        check_gpt(&h, sectors)?;
        let e = |i: usize| &h[1024 + i * 128..1152 + i * 128];
        ((0..128).map(|i| (e(i)[16..32] != [0; 16]).then(|| (u64_at(e(i), 32), u64_at(e(i), 40).saturating_add(1)))).collect(), 128, u64_at(&h, 512 + 48).saturating_add(1))
    } else {
        if h[510..512] != [0x55, 0xAA] { return Err("This stick has no partition table. Make the stick from scratch instead.".into()); }
        ((0..4).map(|i| { let o = 446 + i * 16; let n = u32_at(&h, o + 12) as u64; (n > 0).then(|| (u32_at(&h, o + 8) as u64, u32_at(&h, o + 8) as u64 + n)) }).collect(), 4, sectors)
    };
    if parts.iter().flatten().count() >= max { return Err("There is no room for another partition on this stick. Make the stick from scratch instead.".into()); }
    let Some((start, end)) = parts[0] else { return Err("The first partition of this stick is not usable. Make the stick from scratch instead.".into()) };
    if start != PART1_START { return Err("The first partition does not start at 1 MB, so Flashr cannot be added without wiping. Make the stick from scratch instead.".into()); }
    for (s, _) in parts[1..].iter().flatten() { next = next.min(*s); }
    next = next.min(sectors);
    if end <= start || end > next { return Err("The partitions on this stick overlap. Make the stick from scratch instead.".into()); }
    Ok(Room { part1: end - start, free: next - end >= PART2_SECTORS })
}

/// Partitie 2 toevoegen achter partitie 1 (die eindigt op of voor `p2`). De bestanden blijven staan.
pub fn keep(d: &mut impl Disk, p: &Payload, p2: u64, secure_boot: bool, on: &mut dyn FnMut(f64)) -> Result<(), String> {
    let r = room(d)?;
    let end = PART1_START + r.part1;
    // Past partitie 2 tussen het (nieuwe) eind van partitie 1 en wat erna komt?
    if p2 <= PART1_START || p2 > end || (p2 + PART2_SECTORS > end && !r.free) { return Err("There is not enough free space behind the first partition.".into()); }
    let disk = d.size();
    let mut h = read_at(d, 0, 34 * 512)?;
    let gpt = is_gpt(&h);
    write_boot(d, p, None, p2, gpt, Look::of(secure_boot), false, on)?;
    let code = p.boot_code(gpt, &guid());
    put(&mut h, 0, &code);
    // Partitie 2 moet de tweede regel zijn: wat daar staat schuift op naar de eerste vrije regel
    if gpt {
        let used = |h: &[u8], i: usize| h[1024 + i * 128 + 16..1024 + i * 128 + 32] != [0; 16];
        let slot = (1..128).find(|&i| !used(&h, i)).ok_or("No free partition entry.")?;
        h.copy_within(1024 + 128..1024 + slot * 128, 1024 + 256);
        put(&mut h, 1024 + 40, &(p2 - 1).to_le_bytes());
        put(&mut h, 1152, &gpt_entry(&BASIC_DATA, p2, p2 + PART2_SECTORS - 1, PART2_ATTR, "VTOYEFI"));
        write_gpt(d, &mut h)?;
    } else {
        let slot = (1..4).find(|i| u32_at(&h, 446 + i * 16 + 12) == 0).ok_or("No free partition entry.")?;
        h.copy_within(462..446 + slot * 16, 478);
        h[446] = 0x80;
        put(&mut h, 458, &((p2 - PART1_START) as u32).to_le_bytes());
        put(&mut h, 462, &mbr_entry(disk, false, 0xEF, p2, PART2_SECTORS));
        write_at(d, 0, &h[..512])?;
    }
    d.settle().map_err(io)?;
    on(1.0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// Stick in het geheugen; alleen sectoren met inhoud kosten ruimte.
    struct Mem { s: HashMap<u64, [u8; 512]>, size: u64, at: u64 }
    impl Read for Mem {
        fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
            for c in b.chunks_mut(512) { c.copy_from_slice(self.s.get(&(self.at / 512)).unwrap_or(&[0; 512])); self.at += 512; }
            Ok(b.len())
        }
    }
    impl Write for Mem {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            assert!(self.at % 512 == 0 && b.len() % 512 == 0, "Windows schrijft alleen hele sectoren");
            assert!(self.at + b.len() as u64 <= self.size, "voorbij het eind van de stick");
            for c in b.chunks(512) {
                if c.iter().all(|x| *x == 0) { self.s.remove(&(self.at / 512)); } else { self.s.insert(self.at / 512, c.try_into().unwrap()); }
                self.at += 512;
            }
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
    }
    impl Seek for Mem { fn seek(&mut self, p: SeekFrom) -> std::io::Result<u64> { if let SeekFrom::Start(a) = p { self.at = a; } Ok(self.at) } }
    impl Disk for Mem { fn size(&self) -> u64 { self.size } fn settle(&mut self) -> std::io::Result<()> { Ok(()) } }

    fn stick(gb: u64) -> Mem { Mem { s: HashMap::new(), size: gb << 30, at: 0 } }
    fn payload(fill: u8) -> Payload {
        let mut part = vec![0u8; PART2_BYTES];
        part[..1024].fill(fill);
        Payload::new(vec![fill; 512], vec![fill; MB as usize - 512], part).unwrap()
    }
    fn opts(gpt: bool, fs: Fs, reserve_mb: u32) -> Fresh<'static> { Fresh { gpt, secure_boot: true, start: false, fs, reserve_mb, label: "Flashr", serial: 1 } }

    #[test]
    fn fresh_then_update_keeps_the_first_partition() {
        for gpt in [false, true] {
            for (gb, reserve) in [(4, 0), (64, 1000)] {
                let mut d = stick(gb);
                fresh(&mut d, &payload(1), &opts(gpt, Fs::ExFat, reserve), &mut |_| {}).unwrap();
                let p2 = find(&mut d).unwrap().expect("herkend als Flashr-stick");
                assert_eq!(p2 % 8, 0);
                assert!((p2 + PART2_SECTORS) * 512 + reserve as u64 * MB <= d.size);
                assert!(room(&mut d).is_err());
                write_at(&mut d, PART1_START * 512 + 40 * MB, &[7; 512]).unwrap();
                write_at(&mut d, KEPT_AT, &[9; 512]).unwrap();
                let before = d.s.clone();
                update(&mut d, None, &payload(2), true, &mut |_| {}).unwrap();
                let first = |s: &HashMap<u64, [u8; 512]>| { let mut v: Vec<_> = s.iter().filter(|(k, _)| (PART1_START..p2).contains(*k)).map(|(k, v)| (*k, *v)).collect(); v.sort(); v };
                assert!(first(&before) == first(&d.s));
                for r in [384..400, 440..512] { assert_eq!(before[&0][r.clone()], d.s[&0][r], "tabel en kenmerk blijven"); }
                assert_eq!(d.s[&2040], [9; 512]);
                assert_eq!(d.s[&p2], [2; 512]);
                assert_eq!(d.s[&0][0], 2);
            }
        }
    }

    #[test]
    fn start_partition_is_hidden_and_stays() {
        let image = |fill: u8| {
            let mut p = payload(fill);
            // Kleine FAT16 zoals die van Ventoy, met alleen EFI/BOOT/grubx64_real.efi
            p.part.fill(0);
            put(&mut p.part, 11, &[0, 2, 1, 1, 0, 2, 0, 2]);
            put(&mut p.part, 22, &254u16.to_le_bytes());
            esp::empty(&mut p.part);
            p
        };
        for gb in [8, 32, 256] {
            let mut d = stick(gb);
            let o = Fresh { start: true, ..opts(false, Fs::ExFat, 0) };
            fresh(&mut d, &image(1), &o, &mut |_| {}).unwrap();
            let h = read_at(&mut d, 0, 34 * 512).unwrap();
            assert!(is_gpt(&h) && has_start(&h));
            let e = |i: usize, o: usize| u64_at(&h, 1024 + i * 128 + o);
            let mb = start_mb(d.size) as u64;
            assert_eq!((e(1, 48), e(2, 48)), (0, 0));
            assert_eq!((e(1, 32), e(2, 32)), (e(0, 40) + 1, e(1, 40) + 1));
            assert_eq!((e(2, 40) + 1 - e(2, 32)) / 2048, mb);
            assert!(e(2, 40) <= u64_at(&h, 512 + 48));
            let p3 = e(2, 32);
            assert_eq!(&d.s[&p3][82..90], b"FAT32   ");
            let before = d.s[&p3];
            update(&mut d, None, &image(2), true, &mut |_| {}).unwrap();
            assert!(read_at(&mut d, 0, 34 * 512).unwrap()[446..] == h[446..], "indeling en verborgen blijven");
            assert_eq!(d.s[&p3], before);
        }
    }

    #[test]
    fn keep_puts_the_boot_partition_second() {
        // MBR: partitie 1 van 1 GB, dan 1 GB vrij, dan een andere partitie
        let mut d = stick(4);
        let gb = 1u64 << 21;
        let mut m = vec![0u8; 512];
        put(&mut m, 440, &[1, 2, 3, 4]);
        put(&mut m, 446, &mbr_entry(4 << 30, false, 0x0C, PART1_START, gb));
        put(&mut m, 462, &mbr_entry(4 << 30, false, 0x83, 2 * gb, gb));
        put(&mut m, 510, &[0x55, 0xAA]);
        write_at(&mut d, 0, &m).unwrap();
        assert_eq!(room(&mut d).unwrap(), Room { part1: gb, free: true });
        keep(&mut d, &payload(1), PART1_START + gb, true, &mut |_| {}).unwrap();
        assert_eq!(find(&mut d).unwrap(), Some(PART1_START + gb));
        assert_eq!(d.s[&0][440..444], [1, 2, 3, 4]);
        assert_eq!(d.s[&0][450], 0x0C, "soort van partitie 1 blijft");
        assert_eq!(d.s[&0][478..494], m[462..478], "de andere partitie schuift op");

        // Geen ruimte erachter: dan mag er niets veranderen
        let mut d = stick(4);
        let all = d.size / 512 - PART1_START;
        put(&mut m, 446, &mbr_entry(4 << 30, false, 0x0C, PART1_START, all));
        put(&mut m, 462, &[0; 16]);
        write_at(&mut d, 0, &m).unwrap();
        assert!(!room(&mut d).unwrap().free);
        let before = d.s.clone();
        assert!(keep(&mut d, &payload(1), PART1_START + all, true, &mut |_| {}).is_err());
        assert!(before == d.s);
    }

    #[test]
    fn refuses_what_does_not_fit() {
        assert!(part1_sectors(4 << 30, false, 4090).is_err());
        assert!(part1_sectors(32 << 20, true, 0).is_err());
        let mut d = stick(4);
        assert!(update(&mut d, None, &payload(1), true, &mut |_| {}).is_err());
        assert!(d.s.is_empty());
    }

    /// Een opdracht uitvoeren op een virtuele schijf in een echte Windows (tools/app_stick.py).
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn prepare_stick() {
        let o: Order = serde_json::from_slice(&std::fs::read(std::env::var("FLASHR_ORDER").unwrap()).unwrap()).unwrap();
        tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(windows::run(o, |_| {})).unwrap();
    }

    struct Img { f: std::fs::File, size: u64 }
    impl Read for Img { fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> { self.f.read(b) } }
    impl Write for Img { fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { self.f.write(b) } fn flush(&mut self) -> std::io::Result<()> { Ok(()) } }
    impl Seek for Img { fn seek(&mut self, p: SeekFrom) -> std::io::Result<u64> { self.f.seek(p) } }
    impl Disk for Img { fn size(&self) -> u64 { self.size } fn settle(&mut self) -> std::io::Result<()> { self.f.sync_all() } }

    /// Maakt een schijfbestand met de echte motor, om te vergelijken met Ventoy zelf (tools/compare_sticks.py):
    /// FLASHR_IMG="uit.img,GB,mbr|gpt,sb|nosb|start,exfat|fat32|later,reserve" FLASHR_ENGINE=ventoy-x.zip cargo test make_image -- --ignored
    #[test]
    #[ignore]
    fn make_image() {
        let v = std::env::var("FLASHR_IMG").unwrap();
        let a: Vec<&str> = v.split(',').collect();
        let archive = std::path::PathBuf::from(std::env::var("FLASHR_ENGINE").unwrap());
        let engine = crate::catalog::load().engine;
        let sha = if archive.extension().is_some_and(|e| e == "zip") { engine.windows.sha256 } else { engine.linux.sha256 };
        let p = Payload::open(&archive, &sha).unwrap();
        let f = std::fs::File::options().read(true).write(true).create(true).truncate(true).open(a[0]).unwrap();
        let size = a[1].parse::<u64>().unwrap() << 30;
        f.set_len(size).unwrap();
        let fs = match a[4] { "fat32" => Fs::Fat32, "later" => Fs::Later { fat: false }, _ => Fs::ExFat };
        let o = Fresh { gpt: a[2] == "gpt", secure_boot: a[3] == "sb", start: a[3] == "start", fs, reserve_mb: a[5].parse().unwrap(), label: "Ventoy", serial: 0x4E21_0000 };
        fresh(&mut Img { f, size }, &p, &o, &mut |_| {}).unwrap();
    }
}
