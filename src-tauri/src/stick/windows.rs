//! De stick zelf openen op Windows. Flashr draait daar al als beheerder.

use super::{keep, room, Disk, Fresh, Fs, Order, Payload, MB, PART1_START, PART2_BYTES, SECTOR};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
use std::time::Duration;
use windows_sys::Win32::System::IO::DeviceIoControl;

const LAYOUT: u32 = 0x0007_0050;
const LENGTH: u32 = 0x0007_405C;
const GEOMETRY: u32 = 0x0007_00A0;
const REFRESH: u32 = 0x0007_0140;
const DELETE_LAYOUT: u32 = 0x0007_C100;
const QUERY: u32 = 0x002D_1400;
const LOCK: u32 = 0x0009_0018;
const DISMOUNT: u32 = 0x0009_0020;
const WHOLE_VOLUME: u32 = 0x0009_0083;
const WRITE_THROUGH: u32 = 0x8000_0000;
const BUS_USB: u32 = 7;

struct Dev { f: File, size: u64 }

impl Read for Dev { fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> { self.f.read(b) } }
impl Write for Dev {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { self.f.write(b) }
    fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
}
impl Seek for Dev { fn seek(&mut self, p: SeekFrom) -> std::io::Result<u64> { self.f.seek(p) } }
impl Disk for Dev {
    fn size(&self) -> u64 { self.size }
    // Geopend zonder tussenopslag (WRITE_THROUGH), dus er valt niets weg te schrijven
    fn settle(&mut self) -> std::io::Result<()> { Ok(()) }
}

fn control(f: &File, code: u32, input: &[u8], out: &mut [u8]) -> std::io::Result<usize> {
    let mut n = 0u32;
    let ok = unsafe {
        DeviceIoControl(f.as_raw_handle(), code, input.as_ptr().cast(), input.len() as u32, out.as_mut_ptr().cast(), out.len() as u32, &mut n, std::ptr::null_mut())
    };
    if ok == 0 { Err(std::io::Error::last_os_error()) } else { Ok(n as usize) }
}

fn open(path: &str) -> std::io::Result<File> {
    // Delen mag: Windows zelf heeft de stick ook open. Tegen meeschrijven helpt het slot op de volumes.
    File::options().read(true).write(true).share_mode(3).custom_flags(WRITE_THROUGH).open(path)
}

struct Part { number: u32, start: u64 }

impl Dev {
    fn disk(n: u32) -> Result<Dev, String> {
        let err = |e: std::io::Error| format!("The stick could not be opened: {e}");
        let f = open(&format!(r"\\.\PhysicalDrive{n}")).map_err(err)?;
        let mut b = [0u8; 1024];
        control(&f, LENGTH, &[], &mut b[..8]).map_err(err)?;
        let size = u64::from_le_bytes(b[..8].try_into().unwrap());
        control(&f, GEOMETRY, &[], &mut b).map_err(err)?;
        if super::u32_at(&b, 20) != 512 { return Err("This stick uses 4K sectors, which the boot engine does not support.".into()); }
        control(&f, QUERY, &[0u8; 12], &mut b).map_err(err)?;
        if super::u32_at(&b, 28) != BUS_USB && !std::env::var("FLASHR_TEST_DISK").is_ok_and(|d| d == n.to_string()) {
            return Err("For safety Flashr only works on USB sticks.".into());
        }
        Ok(Dev { f, size })
    }

    fn parts(&self) -> Vec<Part> {
        let mut b = vec![0u8; 48 + 144 * 132];
        if control(&self.f, LAYOUT, &[], &mut b).is_err() { return vec![]; }
        (0..(super::u32_at(&b, 4) as usize).min(132)).map(|i| 48 + i * 144)
            .map(|o| Part { number: super::u32_at(&b, o + 24), start: super::u64_at(&b, o + 8) })
            .filter(|p| p.number > 0).collect()
    }

    fn refresh(&self) { let _ = control(&self.f, REFRESH, &[], &mut []); }
}

/// Het startdeel voor Secure Boot van de stick waar dit pad ("E:\\") op staat.
pub fn start_of(root: &std::path::Path) -> Option<std::path::PathBuf> {
    const DEVICE_NUMBER: u32 = 0x002D_1080;
    let letter = root.to_str()?.chars().next().filter(char::is_ascii_alphabetic)?;
    let f = File::options().access_mode(0).share_mode(3).open(format!(r"\\.\{letter}:")).ok()?;
    let mut b = [0u8; 12];
    control(&f, DEVICE_NUMBER, &[], &mut b).ok()?;
    let n = super::u32_at(&b, 4);
    let d = File::options().read(true).share_mode(3).open(format!(r"\\.\PhysicalDrive{n}")).ok()?;
    let mut b = vec![0u8; 48 + 144 * 132];
    control(&d, LAYOUT, &[], &mut b).ok()?;
    let name: Vec<u8> = super::START_NAME.encode_utf16().flat_map(u16::to_le_bytes).chain([0, 0]).collect();
    // Derde regel van een GPT (soort 1); de naam staat achter het type, het nummer en de kenmerken
    let ours = super::u32_at(&b, 0) == 1 && (0..(super::u32_at(&b, 4) as usize).min(132)).map(|i| &b[48 + i * 144..192 + i * 144])
        .any(|e| super::u32_at(e, 24) == 3 && e[72..].starts_with(&name));
    ours.then(|| format!(r"\\?\GLOBALROOT\Device\Harddisk{n}\Partition3\").into())
}

/// Het startdeel leeg en opnieuw geformatteerd. Er staan alleen kopieën op, dus er gaat niets verloren.
/// Nodig als de stick er tijdens het schrijven uit is getrokken en de mappen daardoor kapot zijn.
pub fn renew_start(root: &std::path::Path) -> Result<(), String> {
    let part = start_of(root).ok_or("no start partition")?;
    let n: u32 = part.to_str().and_then(|p| p.split("Harddisk").nth(1)).and_then(|p| p.split('\\').next()).and_then(|p| p.parse().ok()).ok_or("Unknown disk.")?;
    let d = Dev::disk(n)?;
    let from = d.parts().iter().find(|p| p.number == 3).map(|p| p.start).ok_or("no start partition")?;
    let mut vol = lock(n, 3, 0)?;
    let mut l = [0u8; 8];
    control(&vol.f, LENGTH, &[], &mut l).map_err(|e| e.to_string())?;
    vol.size = u64::from_le_bytes(l);
    super::empty_start(vol, from / SECTOR)
}

fn letter(p: &std::path::Path) -> std::io::Result<char> {
    p.to_str().map(|s| s.strip_prefix(r"\\?\").unwrap_or(s)).and_then(|s| s.chars().next()).filter(char::is_ascii_alphabetic)
        .ok_or_else(|| std::io::Error::other("no drive letter"))
}

/// De hele partitie waar dit bestand op staat, om uit te lezen.
pub fn volume(file: &std::path::Path) -> std::io::Result<File> {
    File::options().read(true).share_mode(3).open(format!(r"\\.\{}:", letter(file)?))
}

/// Stukken van een bestand: (plek in het bestand, plek op de partitie, lengte), in bytes.
pub fn clusters(file: &std::path::Path) -> Option<Vec<(u64, u64, u64)>> {
    const POINTERS: u32 = 0x0009_0073;
    const NTFS: u32 = 0x0009_0064;
    let v = volume(file).ok()?;
    let mut b = [0u8; 96];
    // Alleen NTFS: daar telt Windows vanaf het begin van de partitie
    control(&v, NTFS, &[], &mut b).ok()?;
    let size = super::u32_at(&b, 44) as u64;
    if size == 0 { return None; }
    let f = File::open(file).ok()?;
    let mut out = vec![];
    let mut from = 0u64;
    loop {
        let mut b = vec![0u8; 16 + 16 * 512];
        let more = match control(&f, POINTERS, &from.to_le_bytes(), &mut b) {
            Ok(_) => false,
            Err(e) if e.raw_os_error() == Some(234) => true,
            Err(_) => return None,
        };
        let mut at = super::u64_at(&b, 8);
        if at != from { return None; }
        for i in 0..(super::u32_at(&b, 0) as usize).min(512) {
            let (next, lcn) = (super::u64_at(&b, 16 + i * 16), super::u64_at(&b, 24 + i * 16));
            // Alles 1 = gat of ingepakt
            if lcn >> 63 != 0 || next <= at { return None; }
            out.push((at * size, lcn * size, (next - at) * size));
            at = next;
        }
        if !more { return Some(out); }
        if at == from { return None; }
        from = at;
    }
}

/// Een partitie voor Flashr alleen. Lukt het slot niet (er staat nog iets open), dan koppelt Windows hem
/// toch los; open vensters op de stick verliezen dan hun toegang.
fn lock(disk: u32, part: u32, size: u64) -> Result<Dev, String> {
    let path = format!(r"\\?\GLOBALROOT\Device\Harddisk{disk}\Partition{part}");
    let f = open(&path).map_err(|e| format!("The stick is still in use. Close open files and windows on it and try again.\n{e}"))?;
    let _ = control(&f, WHOLE_VOLUME, &[], &mut []);
    let mut locked = false;
    for i in 0..20 {
        locked = control(&f, LOCK, &[], &mut []).is_ok();
        if locked { break; }
        if i == 10 { let _ = control(&f, DISMOUNT, &[], &mut []); }
        std::thread::sleep(Duration::from_millis(300));
    }
    let gone = control(&f, DISMOUNT, &[], &mut []);
    if !locked { gone.map_err(|e| format!("The stick is still in use. Close open files and windows on it and try again.\n{e}"))?; }
    Ok(Dev { f, size })
}

/// Het schrijfwerk zelf. Geeft terug waar partitie 2 begint.
fn work(n: u32, o: &Order, p: &Payload, on: &mut dyn FnMut(f64)) -> Result<u64, String> {
    let mut d = Dev::disk(n)?;
    let p2 = match o.op.as_str() {
        "fresh" => {
            let mut f = Fresh { gpt: o.gpt, secure_boot: o.secure_boot, start: o.start, fs: Fs::ExFat, reserve_mb: o.reserve_mb, label: &o.label, serial: o.serial() };
            let n1 = f.part1(d.size)?;
            f.fs = match o.fs.as_str() {
                "ntfs" => Fs::Later { fat: false },
                // Tot 32 GB formatteert Windows FAT32 zelf, daarboven weigert het
                "fat32" if n1 * SECTOR < 32 << 30 => Fs::Later { fat: true },
                "fat32" => Fs::Fat32,
                _ => Fs::ExFat,
            };
            let locks = d.parts().iter().map(|x| lock(n, x.number, 0)).collect::<Result<Vec<_>, _>>()?;
            // Eerst de oude indeling weg; daarna is er geen volume meer dat het schrijven tegenhoudt
            super::zero(&mut d, 0, MB)?;
            let _ = control(&d.f, DELETE_LAYOUT, &[], &mut []);
            drop(locks);
            d.refresh();
            std::thread::sleep(Duration::from_secs(1));
            super::fresh(&mut d, p, &f, on)?;
            PART1_START + n1
        }
        "keep" => {
            let r = room(&mut d)?;
            if !r.free { return Err("There is not enough free space behind the first partition.".into()); }
            let p2 = PART1_START + r.part1;
            keep(&mut d, p, p2, o.secure_boot, on)?;
            p2
        }
        "update" => {
            let p2 = super::find(&mut d)?.ok_or("This is not a Flashr stick, or its layout is damaged. Make the stick again.")?;
            let mut vol = match d.parts().iter().find(|x| x.start == p2 * SECTOR) { Some(x) => Some(lock(n, x.number, PART2_BYTES as u64)?), None => None };
            super::update(&mut d, vol.as_mut(), p, o.secure_boot, on)?;
            p2
        }
        _ => return Err("Unknown task.".into()),
    };
    d.refresh();
    Ok(p2)
}

pub async fn run(o: Order, mut on: impl FnMut(f64)) -> Result<(), String> {
    let n: u32 = o.disk.parse().map_err(|_| "Unknown disk.")?;
    let (archive, sha) = (o.archive.clone(), o.sha.clone());
    let payload = tokio::task::spawn_blocking(move || Payload::open(std::path::Path::new(&archive), &sha)).await.map_err(|e| e.to_string())??;

    // De letter die de stick nu heeft, houdt hij straks
    let letter = tokio::task::spawn_blocking(usb_sticks).await.map_err(|e| e.to_string())?.ok()
        .and_then(|l| l.into_iter().find(|d| d.id == n.to_string())).and_then(|d| d.mount).and_then(|m| m.chars().next());
    if o.op == "keep" {
        let shrink = tokio::task::spawn_blocking(move || room(&mut Dev::disk(n)?)).await.map_err(|e| e.to_string())??;
        if !shrink.free { shrink_part1(n).await?; }
    }

    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let order = o.clone();
    let job = tokio::task::spawn_blocking(move || work(n, &order, &payload, &mut |p| { let _ = tx.send(p); }));
    while let Some(p) = rx.recv().await { on(p * 0.95); }
    let p2 = job.await.map_err(|e| e.to_string())??;

    let format = match (o.op.as_str(), o.fs.as_str()) { ("fresh", "ntfs") => "NTFS", ("fresh", "fat32") => "FAT32", _ => "" };
    let label: String = o.label.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    let want = letter.map(String::from).unwrap_or_default();
    let script = format!(r#"
$ErrorActionPreference = 'Stop'
$p = $null
for ($i = 0; $i -lt 40 -and -not $p; $i++) {{
  if ($i % 5 -eq 0) {{ Update-HostStorageCache -ErrorAction SilentlyContinue }}
  $p = Get-Partition -DiskNumber {n} -ErrorAction SilentlyContinue | Where-Object {{ $_.Offset -eq {start} }}
  if (-not $p) {{ Start-Sleep -Milliseconds 500 }}
}}
if (-not $p) {{ throw 'Windows does not see the new partition. Unplug the stick, plug it back in and try again.' }}
$v = Get-Volume -Partition $p -ErrorAction SilentlyContinue
# Een stick boven 32 GB met FAT32 is al geformatteerd
if ('{format}' -and "$($v.FileSystem)" -ne '{format}') {{ Format-Volume -Partition $p -FileSystem {format} -NewFileSystemLabel '{label}' -Force -Confirm:$false | Out-Null }}
if ('{want}' -and "$($p.DriveLetter)" -ne '{want}' -and -not (Test-Path '{want}:\')) {{ try {{ Set-Partition -DiskNumber {n} -PartitionNumber $p.PartitionNumber -NewDriveLetter '{want}' }} catch {{}} }}
$p = Get-Partition -DiskNumber {n} -PartitionNumber $p.PartitionNumber
if (-not [int]$p.DriveLetter) {{ Add-PartitionAccessPath -DiskNumber {n} -PartitionNumber $p.PartitionNumber -AssignDriveLetter }}
# De startdelen horen geen stationsletter te hebben
Get-Partition -DiskNumber {n} | Where-Object {{ $_.Offset -ge {boot} -and [int]$_.DriveLetter }} | ForEach-Object {{ Remove-PartitionAccessPath -DiskNumber {n} -PartitionNumber $_.PartitionNumber -AccessPath "$($_.DriveLetter):\" }}
'ok'
"#, start = PART1_START * SECTOR, boot = p2 * SECTOR);
    let out = crate::util::powershell_for(&script, 300).await?;
    if !out.trim().ends_with("ok") { return Err(format!("The stick could not be prepared.\n{}", out.trim())); }
    on(1.0);
    Ok(())
}

/// Partitie 1 32 MB kleiner maken; Windows kan dat alleen bij NTFS.
async fn shrink_part1(n: u32) -> Result<(), String> {
    let out = crate::util::powershell_for(&format!(r#"
$ErrorActionPreference = 'Stop'
$p = Get-Partition -DiskNumber {n} | Where-Object {{ $_.Offset -eq {start} }}
$v = Get-Volume -Partition $p
if ($v.FileSystem -ne 'NTFS') {{ 'fs'; exit }}
if ($v.SizeRemaining -lt 64MB) {{ 'full'; exit }}
Resize-Partition -DiskNumber {n} -PartitionNumber $p.PartitionNumber -Size ($p.Size - 32MB)
'ok'
"#, start = PART1_START * SECTOR), 600).await?;
    match out.trim().lines().last().unwrap_or_default().trim() {
        "ok" => Ok(()),
        "fs" => Err("There is no free space behind the first partition, and this file system cannot be made smaller. Make the stick from scratch instead.".into()),
        "full" => Err("There is less than 64 MB free on the stick. Remove a file and try again.".into()),
        _ => Err(format!("The first partition could not be made smaller.\n{}", out.trim())),
    }
}

fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

/// Vrije ruimte bij deze map: (voor deze gebruiker, in totaal).
pub fn free(dir: &str) -> Option<(u64, u64)> {
    let (mut mine, mut all, mut free) = (0u64, 0u64, 0u64);
    let ok = unsafe { windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(wide(dir).as_ptr(), &mut mine, &mut all, &mut free) };
    (ok != 0).then_some((mine, free))
}

/// Een deel van een schijf zoals Windows het ziet.
struct Volume { label: String, fs: String, letter: Option<char> }

/// Alle USB-sticks, rechtstreeks aan Windows gevraagd. Dat duurt milliseconden; dezelfde vraag via PowerShell een seconde of meer.
pub fn usb_sticks() -> std::io::Result<Vec<crate::disks::UsbDisk>> {
    use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW};
    const DEVICE_NUMBER: u32 = 0x002D_1080;
    const PREDICT_FAILURE: u32 = 0x002D_1100;
    let narrow = |b: &[u16]| String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())]);
    let found = unsafe { GetLogicalDrives() };
    if found == 0 { return Err(std::io::Error::last_os_error()); }
    // Welke letter hoort bij welk deel van welke schijf
    let letters: Vec<(char, u32, u32)> = ('A'..='Z').enumerate().filter(|(i, _)| found >> i & 1 == 1).filter_map(|(_, c)| {
        // Alleen gewone schijven en sticks, geen netwerk of dvd
        if !matches!(unsafe { GetDriveTypeW(wide(&format!("{c}:\\")).as_ptr()) }, 2 | 3) { return None; }
        let f = File::options().access_mode(0).share_mode(3).open(format!(r"\\.\{c}:")).ok()?;
        let mut b = [0u8; 12];
        control(&f, DEVICE_NUMBER, &[], &mut b).ok()?;
        Some((c, super::u32_at(&b, 4), super::u32_at(&b, 8)))
    }).collect();
    let mut out = vec![];
    for n in 0..64u32 {
        let Ok(f) = File::options().access_mode(0).share_mode(3).open(format!(r"\\.\PhysicalDrive{n}")) else { continue };
        let mut b = [0u8; 1024];
        if control(&f, QUERY, &[0u8; 12], &mut b).is_err() || super::u32_at(&b, 28) != BUS_USB { continue; }
        let text = |at: usize| {
            let from = super::u32_at(&b, at) as usize;
            if from == 0 || from >= b.len() { return String::new(); }
            String::from_utf8_lossy(b[from..].split(|c| *c == 0).next().unwrap_or_default()).trim().to_string()
        };
        let (vendor, model, serial) = (text(12), text(16), text(24));
        // Kaartlezer zonder kaart: geen grootte
        let Ok(d) = File::options().read(true).share_mode(3).open(format!(r"\\.\PhysicalDrive{n}")) else { continue };
        let mut l = [0u8; 8];
        if control(&d, LENGTH, &[], &mut l).is_err() { continue; }
        let size = u64::from_le_bytes(l);
        if size == 0 { continue; }
        let mut parts = Dev { f: d, size }.parts();
        parts.sort_by_key(|p| p.start);
        let vols: Vec<(u32, Volume)> = parts.iter().map(|p| {
            let letter = letters.iter().find(|x| x.1 == n && x.2 == p.number).map(|x| x.0);
            let path = letter.map_or(format!(r"\\?\GLOBALROOT\Device\Harddisk{n}\Partition{}\", p.number), |c| format!("{c}:\\"));
            let (mut label, mut fs) = ([0u16; 64], [0u16; 64]);
            let none = std::ptr::null_mut();
            let ok = unsafe { GetVolumeInformationW(wide(&path).as_ptr(), label.as_mut_ptr(), 64, none, none, none, fs.as_mut_ptr(), 64) };
            let (label, fs) = if ok == 0 { Default::default() } else { (narrow(&label), narrow(&fs)) };
            (p.number, Volume { label, fs, letter })
        }).collect();
        // Flashr-stick: het deel met de bestanden heet "Flashr" (of "Ventoy" bij oudere sticks), of er is een deel VTOYEFI
        let ours = vols.iter().find(|v| ["Flashr", "Ventoy"].iter().any(|x| v.1.label.eq_ignore_ascii_case(x)))
            .or_else(|| vols.iter().any(|v| v.1.label.eq_ignore_ascii_case("VTOYEFI")).then(|| vols.iter().find(|v| v.0 == 1)).flatten());
        let data = ours.or_else(|| vols.iter().find(|v| v.1.letter.is_some())).map(|v| &v.1);
        let mount = data.and_then(|v| v.letter).map(|c| format!("{c}:\\"));
        let free_bytes = mount.as_ref().and_then(|m| free(m)).map(|f| f.1);
        let mut fail = [0u8; 516];
        let warned = control(&f, PREDICT_FAILURE, &[], &mut fail).is_ok() && super::u32_at(&fail, 0) != 0;
        let some = |s: &str| (!s.is_empty()).then(|| s.to_string());
        out.push(crate::disks::UsbDisk {
            id: n.to_string(), name: some(format!("{vendor} {model}").trim()).unwrap_or_else(|| "USB-stick".into()), size_bytes: size, has_engine: ours.is_some(), mount,
            vendor: some(&vendor), model: some(&model), serial: some(&serial), free_bytes, health: Some(if warned { "Warning" } else { "Healthy" }.into()),
            filesystem: data.and_then(|v| some(&v.fs)), usb_mbps: None,
        });
    }
    Ok(out)
}

/// Alleen voor de tests in GitHub Actions: zelfde opdracht als op Linux, uitkomst in een bestand.
pub fn main() -> i32 {
    let mut args = std::env::args().skip(2);
    let (Some(order), Some(result)) = (args.next(), args.next()) else { return 2 };
    let res = std::fs::read_to_string(order).map_err(|e| e.to_string())
        .and_then(|t| serde_json::from_str::<Order>(&t).map_err(|e| e.to_string()))
        .and_then(|o| tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?.block_on(run(o, |_| {})));
    let _ = std::fs::write(result, res.as_ref().err().map(String::as_str).unwrap_or("ok"));
    res.is_err() as i32
}
