//! Waar een bestand op zijn partitie staat. Daarmee kan GRUB onder Secure Boot een ISO openen op NTFS, dat hij zelf niet
//! mag lezen: hij krijgt de lijst met sectoren. De kernel in de ISO moet nog steeds ondertekend zijn.

use std::path::Path;

/// (eerste sector in de partitie, aantal sectoren) van 512 tekens, op volgorde. None = niet zeker, dan niet gebruiken.
pub type Parts = Vec<(u64, u64)>;

/// Meer stukken dan dit past niet goed op één regel in het menu.
const MOST: usize = 400;

pub fn of(file: &Path) -> Option<Parts> {
    let size = std::fs::metadata(file).ok()?.len();
    if size == 0 { return None; }
    // Wat nog in het geheugen zit, heeft soms nog geen vaste plek
    std::fs::File::options().read(true).write(true).open(file).ok()?.sync_all().ok()?;
    let parts = tidy(read(file, size)?, size)?;
    check(file, size, &parts).then_some(parts)
}

/// Van stukken in bytes (plek in het bestand, plek op de partitie, lengte) naar aaneengesloten sectoren zonder gaten.
fn tidy(raw: Vec<(u64, u64, u64)>, size: u64) -> Option<Parts> {
    let (mut v, mut at): (Parts, u64) = (vec![], 0);
    for (from, disk, len) in raw {
        if at >= size { break; }
        if from != at || disk % 512 != 0 || len == 0 || len % 512 != 0 { return None; }
        let n = len.min((size - at).next_multiple_of(512));
        match v.last_mut() {
            Some(l) if l.0 + l.1 == disk / 512 => l.1 += n / 512,
            _ => v.push((disk / 512, n / 512)),
        }
        at += len;
    }
    (at >= size && v.len() <= MOST).then_some(v)
}

#[cfg(target_os = "linux")]
fn read(file: &Path, size: u64) -> Option<Vec<(u64, u64, u64)>> {
    use std::os::fd::AsRawFd;
    const FIEMAP: u64 = 0xC020_660B;
    const N: usize = 512;
    let f = std::fs::File::open(file).ok()?;
    let mut out = vec![];
    let mut at = 0u64;
    while at < size {
        // struct fiemap (32 tekens) met daarachter N keer struct fiemap_extent (56 tekens)
        let mut b = vec![0u64; 4 + 7 * N];
        b[0] = at;
        b[1] = size - at;
        b[2] = 1; // FIEMAP_FLAG_SYNC
        b[3] = N as u64;
        if unsafe { libc::ioctl(f.as_raw_fd(), FIEMAP as _, b.as_mut_ptr()) } != 0 {
            #[cfg(test)]
            return by_block(&f, size);
            #[cfg(not(test))]
            return None;
        }
        let n = (b[2] >> 32) as usize;
        if n == 0 { return None; }
        for e in b[4..4 + 7 * n].chunks(7) {
            // Alleen een gewoon stuk: niet onbekend, uitgesteld, versleuteld, ingepakt of nog leeg
            let flags = e[5] as u32;
            if flags & !(1 | 0x1000 | 0x2000) != 0 { return None; }
            out.push((e[0], e[1], e[2]));
            at = e[0] + e[2];
            if flags & 1 != 0 { return Some(out); }
        }
    }
    Some(out)
}

/// Alleen voor de proefstick: ntfs-3g kent de gewone vraag niet, wel blok voor blok (en alleen als root).
#[cfg(all(test, target_os = "linux"))]
fn by_block(f: &std::fs::File, size: u64) -> Option<Vec<(u64, u64, u64)>> {
    use std::os::fd::AsRawFd;
    let mut bs = 0i32;
    if unsafe { libc::ioctl(f.as_raw_fd(), 2, &mut bs) } != 0 || bs <= 0 { return None; }
    let bs = bs as u64;
    let mut out: Vec<(u64, u64, u64)> = vec![];
    for i in 0..size.div_ceil(bs) {
        let mut b = i32::try_from(i).ok()?;
        if unsafe { libc::ioctl(f.as_raw_fd(), 1, &mut b) } != 0 || b == 0 { return None; }
        let b = b as u32 as u64 * bs;
        match out.last_mut() { Some(l) if l.1 + l.2 == b => l.2 += bs, _ => out.push((i * bs, b, bs)) }
    }
    Some(out)
}

#[cfg(windows)]
fn read(file: &Path, _size: u64) -> Option<Vec<(u64, u64, u64)>> {
    crate::stick::windows::clusters(file)
}

#[cfg(not(any(windows, target_os = "linux")))]
fn read(_: &Path, _: u64) -> Option<Vec<(u64, u64, u64)>> { None }

/// Op Windows rechtstreeks nakijken: staat op die plek echt het begin en het eind van dit bestand?
#[cfg(windows)]
fn check(file: &Path, size: u64, parts: &Parts) -> bool {
    use std::io::{Read, Seek, SeekFrom};
    let go = || -> std::io::Result<bool> {
        let mut f = std::fs::File::open(file)?;
        let mut v = crate::stick::windows::volume(file)?;
        let mut at = 0u64;
        for (n, (s, l)) in parts.iter().enumerate() {
            // Van elk stuk het begin, en van het eerste ook de kop van de ISO
            for o in [0, 32768] {
                if (o > 0 && n > 0) || o + 4096 > l * 512 || at + o + 4096 > size { continue; }
                let (mut a, mut b) = ([0u8; 4096], [0u8; 4096]);
                f.seek(SeekFrom::Start(at + o))?;
                f.read_exact(&mut a)?;
                v.seek(SeekFrom::Start(s * 512 + o))?;
                v.read_exact(&mut b)?;
                if a != b { return Ok(false); }
            }
            at += l * 512;
        }
        Ok(true)
    };
    go().unwrap_or(false)
}
#[cfg(not(windows))]
fn check(_: &Path, _: u64, _: &Parts) -> bool { true }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pieces_become_sectors() {
        // Twee stukken die op elkaar aansluiten worden er één; het eind stopt bij de laatste sector van het bestand
        assert_eq!(tidy(vec![(0, 4096, 4096), (4096, 8192, 4096), (8192, 40960, 4096)], 8192 + 600), Some(vec![(8, 16), (80, 2)]));
        assert_eq!(tidy(vec![(0, 4096, 4096), (8192, 40960, 4096)], 9000), None, "gat");
        assert_eq!(tidy(vec![(0, 4096, 4096)], 9000), None, "te kort");
        assert_eq!(tidy(vec![(0, 100, 4096)], 4096), None, "niet op een sector");
    }
}
