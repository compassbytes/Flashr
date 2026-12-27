//! De stick zelf openen op Linux. Draait als root: `pkexec flashr-app --stick`, opdracht als JSON op stdin.

use super::{keep, room, Disk, Fresh, Fs, Order, Payload, MB, PART1_START};
use std::fs::File;
use std::io::{BufRead, Read, Seek, SeekFrom, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{FileTypeExt, OpenOptionsExt};
use std::process::{Command, Stdio};
use std::time::Duration;

unsafe extern "C" { fn ioctl(fd: i32, request: std::ffi::c_ulong, ...) -> i32; }
const O_EXCL: i32 = 0x80;
const BLKRRPART: std::ffi::c_ulong = 0x125F;
const BLKFLSBUF: std::ffi::c_ulong = 0x1261;
const BLKSSZGET: std::ffi::c_ulong = 0x1268;

struct Dev { f: File, size: u64 }

impl Read for Dev { fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> { self.f.read(b) } }
impl Write for Dev {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { self.f.write(b) }
    fn flush(&mut self) -> std::io::Result<()> { self.f.flush() }
}
impl Seek for Dev { fn seek(&mut self, p: SeekFrom) -> std::io::Result<u64> { self.f.seek(p) } }
impl Disk for Dev {
    fn size(&self) -> u64 { self.size }
    fn settle(&mut self) -> std::io::Result<()> {
        self.f.sync_all()?;
        unsafe { ioctl(self.f.as_raw_fd(), BLKFLSBUF, 0) };
        Ok(())
    }
}

impl Dev {
    /// `alone`: niemand anders mag de stick gebruiken. Linux weigert dat zolang er een partitie gekoppeld is,
    /// en koppelt hem dan ook niet vanzelf terwijl Flashr schrijft.
    fn open(path: &str, alone: bool) -> Result<Dev, String> {
        let mut last = String::new();
        for _ in 0..20 {
            if alone { unmount(path); }
            let mut o = File::options();
            o.read(true).write(alone);
            if alone { o.custom_flags(O_EXCL); }
            match o.open(path) {
                Ok(mut f) => {
                    let size = f.seek(SeekFrom::End(0)).map_err(|e| e.to_string())?;
                    let mut sector = 0i32;
                    if unsafe { ioctl(f.as_raw_fd(), BLKSSZGET, &mut sector) } == 0 && sector != 512 {
                        return Err("This stick uses 4K sectors, which the boot engine does not support.".into());
                    }
                    return Ok(Dev { f, size });
                }
                Err(e) => last = e.to_string(),
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        Err(format!("The stick is still in use. Close open files and windows on it and try again.\n{last}"))
    }

    /// Linux de partitietabel opnieuw laten lezen.
    fn reread(&self) -> bool {
        (0..20).any(|_| {
            let ok = unsafe { ioctl(self.f.as_raw_fd(), BLKRRPART, 0) } == 0;
            if !ok { std::thread::sleep(Duration::from_millis(250)); }
            ok
        })
    }
}

/// /dev/sdb -> /dev/sdb1, /dev/mmcblk0 -> /dev/mmcblk0p1
fn part(disk: &str, n: u32) -> String {
    if disk.ends_with(|c: char| c.is_ascii_digit()) { format!("{disk}p{n}") } else { format!("{disk}{n}") }
}

fn is_part_of(dev: &str, disk: &str) -> bool {
    dev.strip_prefix(disk).is_some_and(|r| !r.is_empty() && r.trim_start_matches('p').chars().all(|c| c.is_ascii_digit()))
}

fn unmount(disk: &str) {
    let txt = std::fs::read_to_string("/proc/mounts").unwrap_or_default();
    for dev in txt.lines().filter_map(|l| l.split_whitespace().next()).filter(|d| is_part_of(d, disk)) {
        let _ = Command::new("umount").arg(dev).stdout(Stdio::null()).stderr(Stdio::null()).status();
    }
}

/// Alleen een hele USB-schijf. Een ander apparaat kan alleen in een test, en pkexec geeft die instelling niet door.
fn check(path: &str) -> Result<(), String> {
    let name = path.strip_prefix("/dev/").filter(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric())).ok_or("Unknown disk.")?;
    if !std::fs::metadata(path).map(|m| m.file_type().is_block_device()).unwrap_or(false) { return Err("Unknown disk.".into()); }
    if std::env::var("FLASHR_TEST_DISK").is_ok_and(|d| d == path) { return Ok(()); }
    let sys = std::fs::canonicalize(format!("/sys/block/{name}")).map_err(|_| "Unknown disk.")?;
    if !sys.to_string_lossy().contains("/usb") { return Err("For safety Flashr only works on USB sticks.".into()); }
    Ok(())
}

fn tool(cmd: &str, args: &[&str]) -> Result<i32, String> {
    let mut c = Command::new(cmd).args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()
        .map_err(|_| format!("{cmd} is missing on this PC. Install {} and try again.", if cmd.contains("ntfs") { "ntfs-3g" } else { "e2fsprogs" }))?;
    if let Some(mut i) = c.stdin.take() { let _ = i.write_all(b"y\n"); }
    let o = c.wait_with_output().map_err(|e| e.to_string())?;
    Ok(o.status.code().unwrap_or(-1))
}

/// Partitie 1 32 MB kleiner maken. Kan alleen bij NTFS en ext. Geeft terug waar partitie 2 dan begint.
fn shrink(disk: &str, sectors: u64) -> Result<u64, String> {
    let p1 = part(disk, 1);
    let mb = (sectors / 2048).checked_sub(32).filter(|m| *m > 0).ok_or("The first partition is too small.")?;
    let o = Command::new("blkid").args(["-p", "-o", "value", "-s", "TYPE", &p1]).output().map_err(|e| e.to_string())?;
    let failed = || "The first partition could not be made smaller. Is there at least 64 MB free on it? If not, remove a file and try again.".to_string();
    match String::from_utf8_lossy(&o.stdout).trim() {
        "ntfs" => {
            tool("ntfsfix", &["-b", "-d", &p1])?;
            if tool("ntfsresize", &["-f", "--size", &format!("{mb}Mi"), &p1])? != 0 { return Err(failed()); }
        }
        "ext2" | "ext3" | "ext4" => {
            tool("e2fsck", &["-f", "-y", &p1])?;
            if tool("resize2fs", &[&p1, &format!("{mb}M")])? != 0 { return Err(failed()); }
        }
        _ => return Err("There is no free space behind the first partition, and this file system cannot be made smaller. Make the stick from scratch instead.".into()),
    }
    let _ = Command::new("sync").status();
    Ok(PART1_START + mb * 2048)
}

/// Het startdeel leeg en opnieuw geformatteerd, als de mappen erop kapot zijn (stick eruit getrokken tijdens het schrijven).
fn empty_start(disk: &str) -> Result<(), String> {
    let mut d = Dev::open(disk, false)?;
    let h = super::read_at(&mut d, 0, 34 * 512)?;
    if !super::has_start(&h) { return Err("no start partition".into()); }
    let dev = part(disk, 3);
    renew(&dev, super::u64_at(&h, 1024 + 2 * 128 + 32))
}

pub(crate) fn renew(dev: &str, start: u64) -> Result<(), String> {
    let _ = Command::new("umount").arg(dev).stdout(Stdio::null()).stderr(Stdio::null()).status();
    super::empty_start(Dev::open(dev, true)?, start)?;
    let _ = Command::new("udevadm").args(["settle", "-t", "10"]).status();
    Ok(())
}

pub fn run(o: &Order, on: &mut dyn FnMut(f64)) -> Result<(), String> {
    check(&o.disk)?;
    if o.op == "start" { return empty_start(&o.disk); }
    let p = Payload::open(std::path::Path::new(&o.archive), &o.sha)?;
    on(0.05);
    let d = match o.op.as_str() {
        "fresh" => {
            let mut d = Dev::open(&o.disk, true)?;
            if o.fs == "ntfs" { tool("mkntfs", &["--version"])?; }
            // Eerst de oude partities laten verdwijnen, zodat Linux er niets meer van onthoudt
            super::zero(&mut d, 0, MB)?;
            d.settle().map_err(|e| e.to_string())?;
            d.reread();
            // Linux maakt altijd exFAT, zoals Flashr dat ook met het installatieprogramma van Ventoy deed
            // (alleen met een startdeel wordt het NTFS, want Ubuntu leest bij het opstarten geen exFAT)
            let fs = if o.fs == "ntfs" { Fs::Later { fat: false } } else { Fs::ExFat };
            super::fresh(&mut d, &p, &Fresh { gpt: o.gpt, secure_boot: o.secure_boot, start: o.start, fs, reserve_mb: o.reserve_mb, label: &o.label, serial: o.serial() }, on)?;
            d
        }
        "keep" => {
            unmount(&o.disk);
            let r = room(&mut Dev::open(&o.disk, false)?)?;
            let p2 = if r.free { PART1_START + r.part1 } else { shrink(&o.disk, r.part1)? };
            let mut d = Dev::open(&o.disk, true)?;
            keep(&mut d, &p, p2, o.secure_boot, on)?;
            d
        }
        "update" => {
            let mut d = Dev::open(&o.disk, true)?;
            super::update(&mut d, None, &p, o.secure_boot, on)?;
            d
        }
        _ => return Err("Unknown task.".into()),
    };
    // De tabel staat goed op de stick; leest Linux hem nu niet opnieuw, dan pas na opnieuw insteken
    if !d.reread() { return Err("The stick is ready, but Linux does not see it yet. Unplug it, plug it back in and try again.".into()); }
    drop(d);
    let settle = || { let _ = Command::new("udevadm").args(["settle", "-t", "10"]).status(); };
    settle();
    if o.op == "fresh" && o.fs == "ntfs" {
        let p1 = part(&o.disk, 1);
        unmount(&o.disk);
        if tool("mkntfs", &["-Q", "-q", "-F", "-L", &o.label, "-p", "2048", "-H", "255", "-S", "63", &p1])? != 0 { return Err("The stick could not be formatted. Unplug it, plug it back in and try again.".into()); }
        settle();
    }
    Ok(())
}

pub fn main() -> i32 {
    let mut line = String::new();
    let say = |v: serde_json::Value| { println!("{v}"); let _ = std::io::stdout().flush(); };
    let _ = std::io::stdin().lock().read_line(&mut line);
    let res = serde_json::from_str::<Order>(&line).map_err(|e| e.to_string())
        .and_then(|o| run(&o, &mut |p| say(serde_json::json!({ "p": p }))));
    match res {
        Ok(()) => { say(serde_json::json!({ "ok": true })); 0 }
        Err(e) => { say(serde_json::json!({ "error": e })); 1 }
    }
}
