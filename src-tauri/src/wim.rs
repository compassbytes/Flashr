//! Leest kleine bestanden uit een boot.wim (WinPE), om te weten wat die zelf bij het opstarten doet.
//! Alleen std: de stick-server (netboot-image/httpd.rs) gebruikt hetzelfde bestand.
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

/// Een wim die los op schijf staat of als stukken (begin, lengte) in een ISO.
pub struct Wim { f: File, parts: Vec<(u64, u64)>, pub(crate) table: Vec<u8>, pub(crate) meta: Vec<u8>, pub(crate) boot_at: u64, chunk: usize, kind: u32 }

#[derive(Clone, Copy)]
struct Res { size: u64, flags: u8, at: u64, full: u64 }

fn u16l(b: &[u8], i: usize) -> Option<usize> { Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?) as usize) }
fn u32l(b: &[u8], i: usize) -> Option<u32> { Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?)) }
fn u64l(b: &[u8], i: usize) -> Option<u64> { Some(u64::from_le_bytes(b.get(i..i + 8)?.try_into().ok()?)) }
fn res(b: &[u8], i: usize) -> Option<Res> { let x = u64l(b, i)?; Some(Res { size: x & 0xff_ffff_ffff_ffff, flags: (x >> 56) as u8, at: u64l(b, i + 8)?, full: u64l(b, i + 16)? }) }

const PACKED: u8 = 4;
const XPRESS: u32 = 0x20000;
const LZX: u32 = 0x40000;

/// De edities in een install.wim of install.esd, in volgorde (de eerste heeft nummer 1).
pub fn editions(f: File) -> Option<Vec<String>> {
    let size = f.metadata().ok()?.len();
    let mut w = Wim { f, parts: vec![(0, size)], table: vec![], meta: vec![], boot_at: 0, chunk: 0, kind: 0 };
    let h = w.read(0, 208)?;
    if !h.starts_with(b"MSWIM\0\0\0") { return None; }
    // De beschrijving is nooit ingepakt
    let r = res(&h, 72)?; if r.flags & PACKED != 0 || r.size > 8 << 20 { return None; }
    let x: Vec<u16> = w.read(r.at, r.size as usize)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    Some(names(&String::from_utf16_lossy(&x)))
}
fn names(xml: &str) -> Vec<String> {
    let mut v: Vec<(usize, String)> = xml.split("<IMAGE INDEX=\"").skip(1).filter_map(|i| Some((i.split('"').next()?.parse().ok()?, i.split("<EDITIONID>").nth(1).and_then(|e| e.split('<').next()).unwrap_or("").to_string()))).collect();
    v.sort(); v.into_iter().map(|x| x.1).collect()
}

impl Wim {
    pub fn open(f: File, parts: Vec<(u64, u64)>) -> Option<Wim> {
        let mut w = Wim { f, parts, table: vec![], meta: vec![], boot_at: 0, chunk: 0, kind: 0 };
        let h = w.read(0, 208)?;
        if !h.starts_with(b"MSWIM\0\0\0") { return None; }
        w.kind = u32l(&h, 16)?;
        w.chunk = u32l(&h, 20)? as usize;
        if w.kind & 2 != 0 && (w.chunk != 32768 || w.kind & (XPRESS | LZX) == 0) { return None; }
        w.table = w.whole(res(&h, 48)?, 64 << 20)?;
        // De image waar hij van start; staat die niet in de kop, dan de laatste
        let mut boot = res(&h, 96)?;
        if boot.full == 0 { boot = w.table.chunks_exact(50).filter_map(|e| res(e, 0)).filter(|r| r.flags & 2 != 0).last()?; }
        w.boot_at = boot.at;
        w.meta = w.whole(boot, 256 << 20)?;
        Some(w)
    }

    pub(crate) fn read(&mut self, mut at: u64, mut n: usize) -> Option<Vec<u8>> {
        let mut o = Vec::with_capacity(n);
        for (start, len) in &self.parts {
            if at >= *len { at -= len; continue; }
            let k = ((len - at) as usize).min(n);
            self.f.seek(SeekFrom::Start(start + at)).ok()?;
            if (&mut self.f).take(k as u64).read_to_end(&mut o).ok()? != k { return None; }
            n -= k; at = 0;
            if n == 0 { break; }
        }
        (n == 0).then_some(o)
    }

    fn whole(&mut self, r: Res, max: u64) -> Option<Vec<u8>> {
        if r.full > max || r.size > max || r.flags & 0x18 != 0 { return None; }
        let b = self.read(r.at, r.size as usize)?;
        if r.flags & PACKED == 0 { return Some(b); }
        let full = r.full as usize;
        let n = full.div_ceil(self.chunk);
        let head = n.checked_sub(1)? * 4;
        let mut o = Vec::with_capacity(full);
        for i in 0..n {
            let from = head + if i == 0 { 0 } else { u32l(&b, i * 4 - 4)? as usize };
            let to = if i + 1 == n { b.len() } else { head + u32l(&b, i * 4)? as usize };
            let c = b.get(from..to)?;
            let want = (full - o.len()).min(self.chunk);
            if c.len() == want { o.extend_from_slice(c); }
            else { o.extend(if self.kind & LZX != 0 { lzx(c, want)? } else { xpress(c, want)? }); }
        }
        Some(o)
    }

    /// Bestand (hooguit 1 MB) uit de image waar hij van start. Ok(None) = bestaat niet, Err = niet te lezen.
    pub fn file(&mut self, path: &str) -> Result<Option<Vec<u8>>, ()> {
        let m = &self.meta;
        let mut at = (u32l(m, 0).ok_or(())? as usize + 7) & !7;
        at = u64l(m, at + 16).ok_or(())? as usize; // hoofdmap
        let mut hash = None;
        for part in path.split(['\\', '/']) {
            let mut found = false;
            loop {
                let len = u64l(m, at).ok_or(())? as usize;
                if len <= 8 { break; }
                let n = u16l(m, at + 100).ok_or(())?;
                let name = m.get(at + 102..at + 102 + n).ok_or(())?;
                let name: Vec<u16> = name.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
                let mut next = at + ((len + 7) & !7);
                let mut h = m.get(at + 64..at + 84).ok_or(())?;
                for _ in 0..u16l(m, at + 96).ok_or(())? { // extra stromen; die zonder naam is de inhoud
                    let l = u64l(m, next).ok_or(())? as usize;
                    if l < 38 { return Err(()); }
                    if u16l(m, next + 36) == Some(0) && h.iter().all(|b| *b == 0) { h = m.get(next + 16..next + 36).ok_or(())?; }
                    next += (l + 7) & !7;
                }
                if String::from_utf16_lossy(&name).eq_ignore_ascii_case(part) {
                    hash = Some(h.to_vec());
                    at = u64l(m, at + 16).ok_or(())? as usize;
                    found = true;
                    break;
                }
                at = next;
            }
            if !found { return Ok(None); }
        }
        let hash = hash.ok_or(())?;
        if hash.iter().all(|b| *b == 0) { return Ok(Some(vec![])); }
        let r = self.table.chunks_exact(50).find(|e| e[30..50] == hash[..]).and_then(|e| res(e, 0)).ok_or(())?;
        self.whole(r, 1 << 20).map(Some).ok_or(())
    }
}

/// Is deze Windows 32-bit? Daar werkt flashriso.exe niet.
pub fn old32(w: &mut Wim) -> bool {
    let Ok(Some(b)) = w.file("Windows/System32/cmd.exe") else { return false };
    let at = b.get(60..64).map_or(0, |x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]) as usize);
    b.get(at..).is_some_and(|p| p.starts_with(b"PE\0\0\x4c\x01"))
}

/// winpeshl.ini die eerst `first` (in System32) draait en daarna start wat er al stond; zonder eigen winpeshl.ini is dat startnet.cmd.
pub fn shell_with(own: Option<&[u8]>, first: &str) -> String {
    let own = own.unwrap_or(&[]);
    let text = if own.starts_with(&[0xff, 0xfe]) { String::from_utf16_lossy(&own[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()) } else { String::from_utf8_lossy(own).trim_start_matches('\u{feff}').to_string() };
    let (mut part, mut run) = (String::new(), vec![]);
    for l in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with(';')) {
        if l.starts_with('[') { part = l.to_ascii_lowercase(); continue; }
        match part.as_str() {
            "[launchapps]" => run.push(l.to_string()),
            "[launchapp]" => if let Some((k, v)) = l.split_once('=') { if k.trim().eq_ignore_ascii_case("AppPath") { run.push(v.trim().to_string()); } },
            _ => {}
        }
    }
    let cmd = "\"%SYSTEMROOT%\\System32\\cmd.exe\"";
    if run.is_empty() { run.push(format!("{cmd}, \"/k %SYSTEMROOT%\\System32\\startnet.cmd\"")); }
    format!("[LaunchApps]\r\n{cmd}, \"/c %SYSTEMROOT%\\System32\\{first}\"\r\n{}\r\n", run.join("\r\n"))
}

// ---------- uitpakken ----------

/// Bits uit woorden van 16 bits, hoogste eerst. Voorbij het einde komen er nullen.
struct Bits<'a> { b: &'a [u8], at: usize, buf: u32, n: u32 }
impl Bits<'_> {
    fn need(&mut self, k: u32) {
        while self.n < k { let w = u16l(self.b, self.at).unwrap_or(0) as u32; self.at += 2; self.buf |= w << (16 - self.n); self.n += 16; }
    }
    fn peek(&mut self, k: u32) -> usize { if k == 0 { return 0; } self.need(k); (self.buf >> (32 - k)) as usize }
    fn skip(&mut self, k: u32) { self.need(k); self.buf = if k == 32 { 0 } else { self.buf << k }; self.n -= k; }
    fn get(&mut self, k: u32) -> usize { let v = self.peek(k); self.skip(k); v }
}

/// Huffmancode: opzoektabel van `bits` breed met (symbool, lengte).
struct Code { bits: u32, t: Vec<(u16, u8)> }
impl Code {
    fn new(lens: &[u8], bits: u32) -> Option<Code> {
        let mut t = vec![(0u16, 0u8); 1 << bits];
        let mut at = 0usize;
        for l in 1..=bits as u8 {
            for (s, _) in lens.iter().enumerate().filter(|x| *x.1 == l) {
                let k = 1usize << (bits - l as u32);
                t.get_mut(at..at + k)?.fill((s as u16, l));
                at += k;
            }
        }
        Some(Code { bits, t })
    }
    fn get(&self, b: &mut Bits) -> Option<usize> { let (s, l) = self.t[b.peek(self.bits)]; if l == 0 { return None; } b.skip(l as u32); Some(s as usize) }
}

fn copy(o: &mut Vec<u8>, off: usize, len: usize, max: usize) -> Option<()> {
    if off == 0 || off > o.len() || o.len() + len > max { return None; }
    for _ in 0..len { o.push(o[o.len() - off]); }
    Some(())
}

fn xpress(c: &[u8], want: usize) -> Option<Vec<u8>> {
    let lens: Vec<u8> = c.get(..256)?.iter().flat_map(|b| [b & 15, b >> 4]).collect();
    let code = Code::new(&lens, 15)?;
    let d = &c[256..];
    // Losse bytes staan tussen de bitwoorden in, dus precies twee woorden vooruit lezen zoals Windows
    let word = |i: usize| u16l(d, i).unwrap_or(0) as u32;
    let (mut buf, mut n, mut at) = (word(0) << 16 | word(2), 32i32, 4usize);
    let mut o = Vec::with_capacity(want);
    let eat = |buf: &mut u32, n: &mut i32, at: &mut usize, k: u32| {
        *buf = buf.checked_shl(k).unwrap_or(0); *n -= k as i32;
        if *n < 16 { *buf |= word(*at) << (16 - *n); *n += 16; *at += 2; }
    };
    while o.len() < want {
        let (s, l) = code.t[(buf >> 17) as usize];
        if l == 0 { return None; }
        eat(&mut buf, &mut n, &mut at, l as u32);
        if s < 256 { o.push(s as u8); continue; }
        let bits = (s as u32 - 256) >> 4;
        let mut len = (s as usize) & 15;
        if len == 15 {
            len += *d.get(at)? as usize; at += 1;
            if len == 15 + 255 { len = u16l(d, at)?; at += 2; }
        }
        let off = (1usize << bits) + if bits == 0 { 0 } else { (buf >> (32 - bits)) as usize };
        eat(&mut buf, &mut n, &mut at, bits);
        copy(&mut o, off, len + 3, want)?;
    }
    Some(o)
}

fn lens(b: &mut Bits, l: &mut [u8]) -> Option<()> {
    let pre: Vec<u8> = (0..20).map(|_| b.get(4) as u8).collect();
    let code = Code::new(&pre, 15)?;
    let mut i = 0;
    while i < l.len() {
        let s = code.get(b)?;
        let (v, k) = match s {
            17 => (0, 4 + b.get(4)),
            18 => (0, 20 + b.get(5)),
            19 => { let k = 4 + b.get(1); let d = code.get(b)?; if d > 16 { return None; } (((l[i] as usize + 17 - d) % 17) as u8, k) }
            _ => (((l[i] as usize + 17 - s) % 17) as u8, 1),
        };
        l.get_mut(i..i + k)?.fill(v);
        i += k;
    }
    Some(())
}

fn lzx(c: &[u8], want: usize) -> Option<Vec<u8>> {
    const SLOTS: usize = 30; // venster van 32 kB
    let mut b = Bits { b: c, at: 0, buf: 0, n: 0 };
    let mut main = [0u8; 256 + 8 * SLOTS];
    let mut long = [0u8; 249];
    let mut r = [1usize; 3];
    let mut o: Vec<u8> = Vec::with_capacity(want);
    while o.len() < want {
        let kind = b.get(3);
        let size = if b.get(1) == 1 { 32768 } else { b.get(16) };
        let end = o.len() + size;
        if size == 0 || end > want { return None; }
        if kind == 3 { // onverpakt
            // Tot het volgende woord overslaan (minstens 1 bit); vooruit gelezen woorden terugleggen
            b.at = b.at + 2 - (b.n as usize).div_ceil(16) * 2;
            b.n = 0; b.buf = 0;
            for x in &mut r { *x = u32l(c, b.at)? as usize; b.at += 4; }
            o.extend_from_slice(c.get(b.at..b.at + size)?);
            b.at += size + size % 2;
            continue;
        }
        if kind != 1 && kind != 2 { return None; }
        let aligned = if kind == 2 { let l: Vec<u8> = (0..8).map(|_| b.get(3) as u8).collect(); Some(Code::new(&l, 7)?) } else { None };
        lens(&mut b, &mut main[..256])?;
        lens(&mut b, &mut main[256..])?;
        lens(&mut b, &mut long)?;
        let (mc, lc) = (Code::new(&main, 16)?, Code::new(&long, 16)?);
        while o.len() < end {
            let s = mc.get(&mut b)?;
            if s < 256 { o.push(s as u8); continue; }
            let (slot, mut len) = ((s - 256) >> 3, (s - 256) & 7);
            if len == 7 { len += lc.get(&mut b)?; }
            let off = if slot < 3 { let x = r[slot]; r[slot] = r[0]; r[0] = x; x } else {
                let extra = (slot as u32 / 2).saturating_sub(1).min(17);
                let base = if slot < 4 { slot } else { (2 + (slot & 1)) << extra };
                let add = match &aligned { Some(a) if extra >= 3 => (b.get(extra - 3) << 3) + a.get(&mut b)?, _ => b.get(extra) };
                let x = base + add - 2;
                r = [x, r[0], r[1]];
                x
            };
            copy(&mut o, off, len + 2, end)?;
        }
    }
    // Sprongadressen in programma's terugrekenen
    if o.len() > 10 {
        let mut i = 0;
        while i < o.len() - 10 {
            if o[i] != 0xe8 { i += 1; continue; }
            let v = u32l(&o, i + 1)? as i32;
            let (at, all) = (i as i32, 12_000_000);
            if v >= -at && v < all { o[i + 1..i + 5].copy_from_slice(&(if v >= 0 { v - at } else { v + all }).to_le_bytes()); }
            i += 5;
        }
    }
    Some(o)
}

#[cfg(test)]
mod tests {
    #[test]
    fn knows_the_editions_of_an_iso() {
        assert_eq!(super::names("<WIM><IMAGE INDEX=\"2\"><WINDOWS><EDITIONID>Professional</EDITIONID></WINDOWS></IMAGE><IMAGE INDEX=\"1\"><WINDOWS><EDITIONID>Core</EDITIONID></WINDOWS></IMAGE></WIM>"), ["Core", "Professional"]);
    }
    #[test]
    fn own_start_of_winpe_is_kept() {
        let with = |x: Option<&[u8]>| super::shell_with(x, "flashr.cmd").lines().skip(2).collect::<Vec<_>>().join("|");
        assert!(with(None).ends_with("startnet.cmd\""));
        assert_eq!(with(Some(b"[LaunchApps]\r\n; x\r\nwpeinit.exe\r\na.exe, -b\r\n")), "wpeinit.exe|a.exe, -b");
        assert_eq!(with(Some(b"[LaunchApp]\nAppPath = %SYSTEMDRIVE%\\m.exe\n")), "%SYSTEMDRIVE%\\m.exe");
    }
}
