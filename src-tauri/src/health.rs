//! Echte-capaciteitstest (zoals H2testw/F3): vult de vrije ruimte met testdata, leest alles
//! terug buiten de cache om en vergelijkt. Vangt nepsticks (minder echte ruimte dan beloofd)
//! en defecte geheugencellen. Alles staat in één map op de stick en wordt daarna weer gewist.

use serde::Serialize;
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter};

use crate::builder::CHECK_CANCEL;

const MB: usize = 1 << 20;
const BLOCK: usize = 4 * MB;
const ALIGN: usize = 4096;
const FILE_BLOCKS: u64 = 256; // 1 GB per testbestand

/// Buffer op 4096 bytes uitgelijnd: nodig om buiten de cache om te lezen (O_DIRECT / NO_BUFFERING).
pub struct Aligned { ptr: *mut u8, len: usize }
unsafe impl Send for Aligned {}
impl Aligned {
    pub fn new(len: usize) -> Self {
        let l = std::alloc::Layout::from_size_align(len, ALIGN).unwrap();
        let ptr = unsafe { std::alloc::alloc_zeroed(l) };
        assert!(!ptr.is_null());
        Aligned { ptr, len }
    }
    pub fn buf(&mut self) -> &mut [u8] { unsafe { std::slice::from_raw_parts_mut(self.ptr, self.len) } }
}
impl Drop for Aligned {
    fn drop(&mut self) { unsafe { std::alloc::dealloc(self.ptr, std::alloc::Layout::from_size_align(self.len, ALIGN).unwrap()) } }
}

/// Bestand openen om te lezen zonder de cache van het besturingssysteem (val terug op gewoon lezen).
pub fn open_direct(p: &Path) -> std::io::Result<std::fs::File> {
    let mut o = std::fs::OpenOptions::new();
    o.read(true);
    #[cfg(target_os = "linux")]
    { use std::os::unix::fs::OpenOptionsExt; o.custom_flags(0o40000); } // O_DIRECT
    #[cfg(windows)]
    { use std::os::windows::fs::OpenOptionsExt; o.custom_flags(0x2000_0000); } // FILE_FLAG_NO_BUFFERING
    o.open(p).or_else(|_| std::fs::File::open(p))
}

/// Uitgelijnd lezen tot de buffer vol is of het bestand op.
/// Windows weigert buiten de cache om verder te lezen vanaf een scheve plek. Zo'n plek is altijd het einde
/// van een bestand dat geen heel aantal blokken groot is, dus dan stoppen in plaats van nog eens vragen.
pub fn read_full(f: &mut std::fs::File, b: &mut [u8]) -> std::io::Result<usize> {
    if f.stream_position()? % ALIGN as u64 != 0 { return Ok(0); }
    let mut n = 0;
    while n < b.len() && n % ALIGN == 0 {
        let r = f.read(&mut b[n..])?;
        if r == 0 { break; }
        n += r;
    }
    Ok(n)
}

/// Uniek patroon per blok: elk blok is anders, dus een stick die adressen "terugvouwt" valt door de mand.
fn fill(b: &mut [u8], block: u64, seed: u64) {
    let mut x = seed ^ block.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    for c in b.chunks_exact_mut(8) {
        x ^= x << 13; x ^= x >> 7; x ^= x << 17;
        c.copy_from_slice(&x.to_le_bytes());
    }
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct CapResult {
    pub tested_bytes: u64,
    pub ok_bytes: u64,
    pub bad_bytes: u64,
    pub write_error: Option<String>,
    pub first_bad_gb: Option<f64>,
    pub cancelled: bool,
}

pub async fn capacity_test(app: AppHandle, disk_id: &str) -> Result<CapResult, String> {
    let root = crate::builder::stick_root(disk_id).await?;
    let free = crate::disks::list().await.ok()
        .and_then(|l| l.into_iter().find(|d| d.id == disk_id)).and_then(|d| d.free_bytes)
        .ok_or("Could not read the free space on this stick.")?;
    let blocks = free.saturating_sub(64 * MB as u64) / BLOCK as u64;
    if blocks < 4 { return Err("Not enough free space on the stick for this test.".into()); }
    let dir = root.join("flashr-captest");
    CHECK_CANCEL.store(false, Ordering::Relaxed);
    let res = tauri::async_runtime::spawn_blocking(move || run(app, dir, blocks)).await.map_err(|e| e.to_string())?;
    res
}

fn run(app: AppHandle, dir: PathBuf, blocks: u64) -> Result<CapResult, String> {
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(7) | 1;
    let emit = |phase: &str, p: f64| { let _ = app.emit("check-progress", serde_json::json!({ "step": "cap", "phase": phase, "progress": p })); };
    let mut buf = Aligned::new(BLOCK);
    let mut cmp = Aligned::new(BLOCK);
    let total = blocks;
    let mut written = 0u64;
    let mut write_error = None;
    let mut cancelled = false;
    // 1. Schrijven: bestanden van 1 GB tot de vrije ruimte vol is
    'w: for fi in 0.. {
        let first = fi * FILE_BLOCKS;
        if first >= total { break; }
        let n = FILE_BLOCKS.min(total - first);
        let path = dir.join(format!("{fi:04}.flashr"));
        let mut f = match std::fs::File::create(&path) { Ok(f) => f, Err(e) => { write_error = Some(e.to_string()); break; } };
        for b in first..first + n {
            if CHECK_CANCEL.load(Ordering::Relaxed) { cancelled = true; break 'w; }
            fill(buf.buf(), b, seed);
            if let Err(e) = f.write_all(buf.buf()) { write_error = Some(e.to_string()); break 'w; }
            written = b + 1;
            if b % 8 == 0 { emit("write", written as f64 / total as f64); }
        }
        if let Err(e) = f.sync_all() { write_error = Some(e.to_string()); break; }
    }
    // 2. Teruglezen buiten de cache om en elk blok vergelijken
    let mut ok = 0u64; let mut bad = 0u64; let mut first_bad = None;
    if !cancelled {
        let files = written.div_ceil(FILE_BLOCKS);
        'r: for fi in 0..files {
            let path = dir.join(format!("{fi:04}.flashr"));
            let mut f = match open_direct(&path) { Ok(f) => f, Err(_) => { bad += FILE_BLOCKS.min(written - fi * FILE_BLOCKS); continue; } };
            for b in fi * FILE_BLOCKS..(fi * FILE_BLOCKS + FILE_BLOCKS).min(written) {
                if CHECK_CANCEL.load(Ordering::Relaxed) { cancelled = true; break 'r; }
                fill(cmp.buf(), b, seed);
                let good = matches!(read_full(&mut f, buf.buf()), Ok(n) if n == BLOCK) && buf.buf() == cmp.buf();
                if good { ok += 1 } else { bad += 1; if first_bad.is_none() { first_bad = Some(b as f64 * BLOCK as f64 / 1e9); } }
                if b % 8 == 0 { emit("read", (ok + bad) as f64 / written.max(1) as f64); }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    Ok(CapResult {
        tested_bytes: written * BLOCK as u64, ok_bytes: ok * BLOCK as u64, bad_bytes: bad * BLOCK as u64,
        write_error, first_bad_gb: first_bad, cancelled,
    })
}

/// SHA-256 van een bestand, gelezen buiten de cache om: zo controleer je wat er echt op de stick staat.
pub async fn sha256_direct(path: &Path, mut on_p: impl FnMut(f64) + Send + 'static) -> Result<String, String> {
    let p = path.to_path_buf();
    let job = crate::job::current();
    tauri::async_runtime::spawn_blocking(move || sha256_direct_now(&p, &job, &mut on_p)).await.map_err(|e| e.to_string())?
}
/// Hetzelfde, voor werk dat al op een eigen draad loopt.
pub fn sha256_direct_now(p: &Path, job: &crate::job::Job, on_p: &mut impl FnMut(f64)) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    // Eerst alles wat nog in de schrijfcache staat echt naar de stick sturen
    if let Ok(w) = std::fs::OpenOptions::new().write(true).open(p) { let _ = w.sync_all(); }
    let mut f = open_direct(p).map_err(|e| e.to_string())?;
    let total = f.metadata().map(|m| m.len()).unwrap_or(0).max(1);
    let mut buf = Aligned::new(BLOCK);
    let mut h = Sha256::new();
    let mut done = 0u64;
    loop {
        job.check()?;
        let n = read_full(&mut f, buf.buf()).map_err(|e| format!("Read failed: {e}"))?;
        if n == 0 { break; }
        h.update(&buf.buf()[..n]);
        done += n as u64;
        if (done >> 20) % 16 == 0 { on_p(done as f64 / total as f64); }
    }
    Ok(hex::encode(h.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_back_files_of_any_size() {
        use sha2::{Digest, Sha256};
        let p = std::env::temp_dir().join(format!("flashr-size-{}.bin", std::process::id()));
        for len in [0, 1, 511, 512, 513, 4096, 4097, 2 * 4096 + 512, BLOCK - 1, BLOCK, BLOCK + 3] {
            let data: Vec<u8> = (0..len).map(|i| (i % 251) as u8).collect();
            std::fs::write(&p, &data).unwrap();
            let got = sha256_direct_now(&p, &crate::job::Job::default(), &mut |_| {}).unwrap();
            assert_eq!(got, hex::encode(Sha256::digest(&data)), "{len} bytes");
        }
        std::fs::remove_file(&p).unwrap();
    }
}
