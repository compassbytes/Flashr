//! Leest de inhoudsopgave van een UDF-image (Windows-ISO's): waar staat welk bestand.
//! Alleen de gewone vorm die Microsoft gebruikt: één partitie, één volume.
use crate::netd::IsoIdx;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

const S: u64 = 2048;

struct Udf { f: File, start: u64 }

fn u16l(b: &[u8], i: usize) -> Option<u16> { Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?)) }
fn u32l(b: &[u8], i: usize) -> Option<u32> { Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?)) }
fn u64l(b: &[u8], i: usize) -> Option<u64> { Some(u64::from_le_bytes(b.get(i..i + 8)?.try_into().ok()?)) }

/// Plek van de inhoud: stukken op de schijf, of (bij kleine bestanden) in de beschrijving zelf.
struct Node { dir: bool, parts: Vec<(u64, u64)> }

impl Udf {
    fn read(&mut self, at: u64, len: usize) -> Option<Vec<u8>> {
        let mut b = vec![0; len];
        self.f.seek(SeekFrom::Start(at)).ok()?;
        self.f.read_exact(&mut b).ok()?;
        Some(b)
    }

    fn node(&mut self, block: u32) -> Option<Node> {
        let at = (self.start + block as u64) * S;
        let b = self.read(at, S as usize)?;
        let (size, ea, ads, data) = match u16l(&b, 0)? { 261 => (56, 168, 172, 176), 266 => (56, 208, 212, 216), _ => return None };
        let mut left = u64l(&b, size)?;
        let dir = *b.get(16 + 11)? == 4;
        let from = data + u32l(&b, ea)? as usize;
        let mut desc = b.get(from..from + u32l(&b, ads)? as usize)?.to_vec();
        let kind = u16l(&b, 16 + 18)? & 7;
        if kind == 3 { return Some(Node { dir, parts: vec![(at + from as u64, left)] }); }
        let step = match kind { 0 => 8, 1 => 16, _ => return None };
        let mut parts: Vec<(u64, u64)> = vec![];
        let (mut i, mut hops) = (0, 0);
        while left > 0 {
            let len = u32l(&desc, i)?;
            let (n, place) = ((len & 0x3FFF_FFFF) as u64, (self.start + u32l(&desc, i + 4)? as u64) * S);
            if len >> 30 == 3 {
                // De lijst gaat verder in een ander blok
                hops += 1;
                if hops > 100 { return None; }
                let next = self.read(place, (n as usize).clamp(24, 1 << 20))?;
                let k = u32l(&next, 20)? as usize;
                desc = next.get(24..24 + k)?.to_vec();
                i = 0;
                continue;
            }
            if n == 0 || len >> 30 != 0 { return None; }
            let n = n.min(left);
            match parts.last_mut() { Some(p) if p.0 + p.1 == place => p.1 += n, _ => parts.push((place, n)) }
            left -= n;
            i += step;
        }
        Some(Node { dir, parts })
    }

    fn body(&mut self, n: &Node, max: u64) -> Option<Vec<u8>> {
        if n.parts.iter().map(|p| p.1).sum::<u64>() > max { return None; }
        let mut o = vec![];
        for (at, len) in &n.parts { o.extend(self.read(*at, *len as usize)?); }
        Some(o)
    }
}

pub fn index(path: &str) -> Option<IsoIdx> {
    let mut u = Udf { f: File::open(path).ok()?, start: 0 };
    let anchor = u.read(256 * S, 512)?;
    if u16l(&anchor, 0)? != 2 { return None; }
    let (len, at) = (u32l(&anchor, 16)? as u64, u32l(&anchor, 20)? as u64);
    let mut set = None;
    for i in 0..(len / S).min(64) {
        let b = u.read((at + i) * S, 512)?;
        match u16l(&b, 0)? {
            5 => u.start = u32l(&b, 188)? as u64,
            6 => { if u32l(&b, 212)? as u64 != S { return None; } set = Some(u32l(&b, 252)?); }
            8 => break,
            _ => {}
        }
    }
    let fsd = u.read((u.start + set? as u64) * S, 512)?;
    if u16l(&fsd, 0)? != 256 { return None; }
    let mut idx = IsoIdx::default();
    let mut todo = vec![(String::new(), u32l(&fsd, 404)?, 0)];
    let mut count = 0;
    while let Some((dir, block, depth)) = todo.pop() {
        let n = u.node(block)?;
        let d = u.body(&n, 64 << 20)?;
        let mut i = 0;
        while u16l(&d, i) == Some(257) {
            let (flags, nl, extra) = (*d.get(i + 18)?, *d.get(i + 19)? as usize, u16l(&d, i + 36)? as usize);
            let block = u32l(&d, i + 24)?;
            let raw = d.get(i + 38 + extra..i + 38 + extra + nl)?;
            i += (38 + extra + nl).next_multiple_of(4);
            if flags & 0x0C != 0 || raw.is_empty() { continue; } // bovenliggende map of gewist
            let name = if raw[0] == 16 { String::from_utf16_lossy(&raw[1..].chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect::<Vec<_>>()) }
                else { raw[1..].iter().map(|c| *c as char).collect() };
            let full = if dir.is_empty() { name } else { format!("{dir}/{name}") }.to_lowercase();
            count += 1;
            if count > 100_000 { return None; }
            if flags & 2 != 0 {
                if depth < 10 { todo.push((full.clone(), block, depth + 1)); }
                idx.dirs.insert(full);
            } else {
                let f = u.node(block)?;
                if !f.dir { idx.files.insert(full, f.parts); }
            }
        }
    }
    Some(idx)
}
