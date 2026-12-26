//! Zet een paar bestanden in de start-image van een boot.wim, zonder iets opnieuw in te pakken: de nieuwe inhoud, de
//! aangepaste mappenlijst en de tabel komen achteraan, en daarna wijst de kop daarheen.
use crate::wim::Wim;
use std::io::{Seek, SeekFrom, Write};

fn u16l(b: &[u8], i: usize) -> Option<u16> { Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?)) }
fn u64l(b: &[u8], i: usize) -> Option<u64> { Some(u64::from_le_bytes(b.get(i..i + 8)?.try_into().ok()?)) }
fn sha1(b: &[u8]) -> [u8; 20] { ring::digest::digest(&ring::digest::SHA1_FOR_LEGACY_USE_ONLY, b).as_ref().try_into().unwrap() }

/// Regel voor in de tabel of de kop: lengte + soort, plek, volle lengte.
fn res(len: u64, flags: u8, at: u64) -> [u8; 24] {
    let mut o = [0u8; 24];
    o[..8].copy_from_slice(&(len | (flags as u64) << 56).to_le_bytes());
    o[8..16].copy_from_slice(&at.to_le_bytes());
    o[16..].copy_from_slice(&len.to_le_bytes());
    o
}

/// Een regel in een map, met de extra stromen die erbij horen.
struct Item { name: String, raw: Vec<u8> }

fn children(m: &[u8], mut at: usize) -> Option<Vec<Item>> {
    let mut v = vec![];
    loop {
        let len = u64l(m, at)? as usize;
        if len <= 8 { return Some(v); }
        let n = u16l(m, at + 100)? as usize;
        let name: Vec<u16> = m.get(at + 102..at + 102 + n)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        let mut end = at + len.next_multiple_of(8);
        for _ in 0..u16l(m, at + 96)? { let l = u64l(m, end)? as usize; if l < 38 { return None; } end += l.next_multiple_of(8); }
        v.push(Item { name: String::from_utf16_lossy(&name), raw: m.get(at..end)?.to_vec() });
        at = end;
    }
}

fn entry(name: &str, hash: &[u8; 20], like: Option<&Item>) -> Item {
    let n: Vec<u8> = name.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let len = (102 + n.len() + 2).next_multiple_of(8);
    let mut e = vec![0u8; len];
    e[..8].copy_from_slice(&(len as u64).to_le_bytes());
    e[8..12].copy_from_slice(&0x20u32.to_le_bytes());
    // Rechten en tijden van een bestand dat er al staat
    match like { Some(l) => { e[12..16].copy_from_slice(&l.raw[12..16]); e[40..64].copy_from_slice(&l.raw[40..64]); } None => e[12..16].fill(0xFF) }
    e[64..84].copy_from_slice(hash);
    e[100..102].copy_from_slice(&(n.len() as u16).to_le_bytes());
    e[102..102 + n.len()].copy_from_slice(&n);
    Item { name: name.into(), raw: e }
}

/// Een bestand in een map zetten. De map krijgt een nieuwe lijst achteraan.
fn put(m: &mut Vec<u8>, path: &str, hash: &[u8; 20]) -> Option<()> {
    let root = (u32::from_le_bytes(m.get(..4)?.try_into().ok()?) as usize).next_multiple_of(8);
    let mut dir = root;
    let mut parts: Vec<&str> = path.split('/').collect();
    let file = parts.pop()?;
    for p in parts {
        let at = u64l(m, dir + 16)? as usize;
        let c = children(m, at)?;
        let i = c.iter().position(|x| x.name.eq_ignore_ascii_case(p))?;
        dir = at + c[..i].iter().map(|x| x.raw.len()).sum::<usize>();
    }
    let list = u64l(m, dir + 16)? as usize;
    let mut c = if list == 0 { vec![] } else { children(m, list)? };
    c.retain(|x| !x.name.eq_ignore_ascii_case(file));
    let like = c.iter().find(|x| u32::from_le_bytes(x.raw[8..12].try_into().unwrap()) & 0x410 == 0);
    let new = entry(file, hash, like);
    // Op alfabet, zoals de rest
    let at = c.iter().position(|x| x.name.to_uppercase() > file.to_uppercase()).unwrap_or(c.len());
    c.insert(at, new);
    m.resize(m.len().next_multiple_of(8), 0);
    let to = m.len() as u64;
    for x in c { m.extend(x.raw); }
    m.extend([0u8; 8]);
    m[dir + 16..dir + 24].copy_from_slice(&to.to_le_bytes());
    Some(())
}

/// `w` is de bron; `out` is een kopie daarvan (even lang), die hier verder wordt aangevuld.
pub fn add(w: &mut Wim, out: &mut std::fs::File, files: &[(&str, &[u8])]) -> Result<(), String> {
    let bad = || "The Windows start file has an unexpected form.".to_string();
    let io = |e: std::io::Error| e.to_string();
    let mut head = w.read(0, 208).ok_or_else(bad)?;
    let mut at = out.seek(SeekFrom::End(0)).map_err(io)?;
    let mut table = w.table.clone();
    let mut meta = w.meta.clone();
    for (path, data) in files {
        let h = sha1(data);
        put(&mut meta, path, &h).ok_or_else(bad)?;
        if table.chunks_exact(50).any(|e| e[30..50] == h) { continue; }
        out.write_all(data).map_err(io)?;
        table.extend(res(data.len() as u64, 0, at));
        table.extend([1, 0, 1, 0, 0, 0]);
        table.extend(h);
        at += data.len() as u64;
    }
    let old = table.chunks_exact(50).position(|e| e[7] & 2 != 0 && e[8..16] == w.boot_at.to_le_bytes()).ok_or_else(bad)?;
    let place = res(meta.len() as u64, 2, at);
    table[old * 50..old * 50 + 24].copy_from_slice(&place);
    table[old * 50 + 30..old * 50 + 50].copy_from_slice(&sha1(&meta));
    out.write_all(&meta).map_err(io)?;
    at += meta.len() as u64;
    out.write_all(&table).map_err(io)?;
    let flags = head[55];
    head[48..72].copy_from_slice(&res(table.len() as u64, flags & !4, at));
    head[96..120].copy_from_slice(&place);
    head[124..148].fill(0); // controletabel over het oude bestand
    out.seek(SeekFrom::Start(0)).map_err(io)?;
    out.write_all(&head).map_err(io)
}

/// Nummer van de Windows-versie (bijvoorbeeld 26100) uit de beschrijving in de wim.
pub fn build(w: &mut Wim) -> Option<u32> {
    let h = w.read(0, 208)?;
    let (len, at) = (u64l(&h, 72)? & 0xff_ffff_ffff_ffff, u64l(&h, 80)?);
    if h[79] & 4 != 0 || len > 4 << 20 { return None; }
    let x = w.read(at, len as usize)?;
    let t = String::from_utf16_lossy(&x.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>());
    t.rsplit("<BUILD>").next()?.split('<').next()?.trim().parse().ok()
}
