//! Tekent het scherm van de FlashrNet-server: een plaatje uit het thema met tekst eroverheen, op /dev/fb0.
//! Alles is getekend voor 1920x1080 en wordt passend gemaakt voor het echte scherm.
//! Gebruik: flashr-screen on | off      console stil zetten of teruggeven
//!          flashr-screen <plaatje.png|-> <font.bin> < opdrachten
//!          flashr-screen <tekstscherm.png> <font.bin> <uit.png> < opdrachten    schrijft op het tekstscherm van iPXE (1024x768)
//! Opdrachten, één per regel (kleur = RRGGBB, x = links, r = rechts uitgelijnd, c = midden):
//!          T <x> <y> <x|r|c> <font 0-5> <kleur> <maximale breedte> <tekst>
//!          R <x> <y> <breedte> <hoogte> <straal> <kleur>
//!          P <x> <y> <plaatje.png>
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::fd::AsRawFd;

const W: usize = 1920;
const H: usize = 1080;

extern "C" { fn ioctl(fd: i32, req: i32, ...) -> i32; }

/// Uitpakken van deflate (RFC 1951); de controlesom slaan we over.
fn inflate(d: &[u8]) -> Option<Vec<u8>> {
    struct Bits<'a> { d: &'a [u8], at: usize, buf: u32, n: u32 }
    impl Bits<'_> {
        fn get(&mut self, n: u32) -> Option<u32> {
            while self.n < n { self.buf |= (*self.d.get(self.at)? as u32) << self.n; self.at += 1; self.n += 8; }
            let v = self.buf & ((1 << n) - 1);
            self.buf >>= n; self.n -= n;
            Some(v)
        }
    }
    struct Tree { count: [u16; 16], sym: Vec<u16> }
    fn tree(len: &[u8]) -> Tree {
        let mut count = [0u16; 16];
        for &l in len { count[l as usize] += 1; }
        count[0] = 0;
        let mut at = [0usize; 16];
        for i in 1..16 { at[i] = at[i - 1] + count[i - 1] as usize; }
        let mut sym = vec![0u16; len.len()];
        for (i, &l) in len.iter().enumerate() { if l > 0 { sym[at[l as usize]] = i as u16; at[l as usize] += 1; } }
        Tree { count, sym }
    }
    fn next(b: &mut Bits, t: &Tree) -> Option<usize> {
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for l in 1..16 {
            code |= b.get(1)? as i32;
            let c = t.count[l] as i32;
            if code - c < first { return t.sym.get((index + code - first) as usize).map(|s| *s as usize); }
            index += c; first = (first + c) << 1; code <<= 1;
        }
        None
    }
    const LB: [u16; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
    const LE: [u8; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
    const DB: [u16; 30] = [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];
    let mut b = Bits { d, at: 0, buf: 0, n: 0 };
    let mut out = Vec::new();
    loop {
        let last = b.get(1)?;
        let (lit, dist) = match b.get(2)? {
            0 => {
                b.buf = 0; b.n = 0;
                let n = u16::from_le_bytes([*d.get(b.at)?, *d.get(b.at + 1)?]) as usize;
                out.extend_from_slice(d.get(b.at + 4..b.at + 4 + n)?);
                b.at += 4 + n;
                if last == 1 { return Some(out); }
                continue;
            }
            1 => {
                let mut l = [8u8; 288];
                l[144..256].fill(9); l[256..280].fill(7);
                (tree(&l), tree(&[5; 30]))
            }
            2 => {
                let (nl, nd, nc) = (b.get(5)? as usize + 257, b.get(5)? as usize + 1, b.get(4)? as usize + 4);
                let mut l = [0u8; 19];
                for &i in [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15].iter().take(nc) { l[i] = b.get(3)? as u8; }
                let t = tree(&l);
                let mut l = Vec::new();
                while l.len() < nl + nd {
                    let (v, n) = match next(&mut b, &t)? {
                        16 => (*l.last()?, 3 + b.get(2)?),
                        17 => (0, 3 + b.get(3)?),
                        18 => (0, 11 + b.get(7)?),
                        s => (s as u8, 1),
                    };
                    for _ in 0..n { l.push(v); }
                }
                (tree(&l[..nl]), tree(&l[nl..nl + nd]))
            }
            _ => return None,
        };
        loop {
            let s = next(&mut b, &lit)?;
            if s < 256 { out.push(s as u8); continue; }
            if s == 256 { break; }
            let n = *LB.get(s - 257)? as usize + b.get(LE[s - 257] as u32)? as usize;
            let s = next(&mut b, &dist)?;
            let back = *DB.get(s)? as usize + b.get(if s < 2 { 0 } else { s as u32 / 2 - 1 })? as usize;
            let from = out.len().checked_sub(back)?;
            for i in from..from + n { out.push(out[i]); }
        }
        if last == 1 { return Some(out); }
    }
}

/// PNG met 8 bits per kleur (RGB of RGBA, niet geïnterlinieerd): breedte, hoogte en RGBA.
fn png(path: &str) -> Option<(usize, usize, Vec<u8>)> {
    let f = std::fs::read(path).ok()?;
    let num = |i: usize| Some(u32::from_be_bytes(f.get(i..i + 4)?.try_into().ok()?) as usize);
    let (w, h) = (num(16)?, num(20)?);
    let n = match f.get(24..29)? { [8, 2, 0, 0, 0] => 3, [8, 6, 0, 0, 0] => 4, _ => return None };
    if !f.starts_with(b"\x89PNG") || w == 0 || h == 0 || w > 4096 || h > 4096 { return None; }
    let (mut at, mut z) = (8, Vec::new());
    while let Some(len) = num(at) {
        match f.get(at + 4..at + 8)? { b"IDAT" => z.extend_from_slice(f.get(at + 8..at + 8 + len)?), b"IEND" => break, _ => {} }
        at += 12 + len;
    }
    let mut raw = inflate(z.get(2..)?)?;
    let line = w * n + 1;
    if raw.len() < line * h { return None; }
    let mut out = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        let (done, rest) = raw.split_at_mut(y * line);
        let (up, row) = (if y > 0 { &done[(y - 1) * line + 1..] } else { &[][..] }, &mut rest[..line]);
        let kind = row[0];
        let row = &mut row[1..];
        for i in 0..row.len() {
            let a = if i >= n { row[i - n] as i32 } else { 0 };
            let b = up.get(i).map_or(0, |v| *v as i32);
            let c = if i >= n { up.get(i - n).map_or(0, |v| *v as i32) } else { 0 };
            let add = match kind {
                1 => a,
                2 => b,
                3 => (a + b) / 2,
                4 => {
                    let (pa, pb, pc) = ((b - c).abs(), (a - c).abs(), (a + b - 2 * c).abs());
                    if pa <= pb && pa <= pc { a } else if pb <= pc { b } else { c }
                }
                _ => 0,
            };
            row[i] = row[i].wrapping_add(add as u8);
        }
        for p in row.chunks_exact(n) { out.extend_from_slice(&[p[0], p[1], p[2], if n == 4 { p[3] } else { 255 }]); }
    }
    Some((w, h, out))
}

struct Glyph { step: i32, w: usize, h: usize, at: usize }

struct Canvas { px: Vec<[u8; 3]>, font: Vec<u8>, glyphs: Vec<Option<Glyph>> }

impl Canvas {
    fn new(font: Vec<u8>) -> Self {
        let mut glyphs: Vec<Option<Glyph>> = (0..6 * 128).map(|_| None).collect();
        let mut i = 0;
        while i + 6 <= font.len() {
            let (w, h) = (font[i + 4] as usize, font[i + 5] as usize);
            if let Some(g) = glyphs.get_mut(font[i] as usize * 128 + font[i + 1] as usize) {
                *g = Some(Glyph { step: u16::from_le_bytes([font[i + 2], font[i + 3]]) as i32, w, h, at: i + 6 });
            }
            i += 6 + w * h;
        }
        Canvas { px: vec![[0; 3]; W * H], font, glyphs }
    }
    fn dot(&mut self, x: i32, y: i32, c: [u8; 3], a: u8) {
        if a == 0 || x < 0 || y < 0 || x >= W as i32 || y >= H as i32 { return; }
        let p = &mut self.px[y as usize * W + x as usize];
        for i in 0..3 { p[i] = ((p[i] as u32 * (255 - a as u32) + c[i] as u32 * a as u32 + 127) / 255) as u8; }
    }
    fn glyph(&self, font: usize, c: char) -> Option<&Glyph> {
        let c = if (' '..='~').contains(&c) { c as usize } else { '?' as usize };
        self.glyphs.get(font * 128 + c)?.as_ref()
    }
    fn width(&self, font: usize, s: &str) -> i32 { s.chars().filter_map(|c| self.glyph(font, c)).map(|g| g.step).sum::<i32>() / 64 }
    fn text(&mut self, x: i32, y: i32, side: &str, font: usize, c: [u8; 3], max: i32, s: &str) {
        let mut s = s.to_string();
        if self.width(font, &s) > max {
            while !s.is_empty() && self.width(font, &s) + self.width(font, "...") > max { s.pop(); }
            s = s.trim_end().to_string() + "...";
        }
        let w = self.width(font, &s);
        let mut at = (match side { "r" => x - w, "c" => x - w / 2, _ => x }) * 64;
        for ch in s.chars() {
            let Some(g) = self.glyph(font, ch) else { continue };
            let (step, w, h, from) = (g.step, g.w, g.h, g.at);
            for i in 0..w * h {
                let a = self.font.get(from + i).copied().unwrap_or(0);
                self.dot((at + 32) / 64 - 2 + (i % w) as i32, y + (i / w) as i32, c, a);
            }
            at += step;
        }
    }
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, c: [u8; 3]) {
        let r = r.min(w / 2).min(h / 2) as f32;
        for j in 0..h { for i in 0..w {
            let (px, py) = (i as f32 + 0.5, j as f32 + 0.5);
            let (dx, dy) = ((r - px).max(px - (w as f32 - r)).max(0.0), (r - py).max(py - (h as f32 - r)).max(0.0));
            let a = (r - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0);
            self.dot(x + i, y + j, c, if r < 1.0 { 255 } else { (a * 255.0) as u8 });
        } }
    }
    fn picture(&mut self, x: i32, y: i32, path: &str) -> bool {
        let Some((w, _, d)) = png(path) else { return false };
        for (i, p) in d.chunks_exact(4).enumerate() { self.dot(x + (i % w) as i32, y + (i / w) as i32, [p[0], p[1], p[2]], p[3]); }
        true
    }
    /// Gemiddelde kleur per punt van een kleiner plaatje, in beide richtingen passend gemaakt.
    fn squeeze(&self, w: usize, h: usize) -> Vec<[u8; 3]> {
        let axis = |i: usize, n: usize, max: usize| (i * max / n, ((i + 1) * max).div_ceil(n));
        let mut out = Vec::with_capacity(w * h);
        for y in 0..h { for x in 0..w {
            let ((y0, y1), (x0, x1)) = (axis(y, h, H), axis(x, w, W));
            let (mut s, mut all) = ([0usize; 3], 0);
            // Gewicht: hoeveel van dit punt binnen het kleine punt valt
            for py in y0..y1 { let wy = ((py + 1) * h).min((y + 1) * H) - (py * h).max(y * H); for px in x0..x1 {
                let k = wy * (((px + 1) * w).min((x + 1) * W) - (px * w).max(x * W));
                for i in 0..3 { s[i] += self.px[py * W + px][i] as usize * k; } all += k;
            } }
            out.push(s.map(|v| ((v + all / 2) / all) as u8));
        } }
        out
    }
    /// Passend maken: hele beeld zichtbaar; op een smaller of breder scherm loopt de rand door.
    fn fit(&self, sw: usize, sh: usize) -> Vec<[u8; 3]> {
        if (sw, sh) == (W, H) { return self.px.clone(); }
        let k = (W as f32 / sw as f32).max(H as f32 / sh as f32);
        let (ox, oy) = ((sw as f32 * k - W as f32) / 2.0, (sh as f32 * k - H as f32) / 2.0);
        // Per as: welke punten samen één schermpunt vormen (gemiddelde, of tussen twee punten in bij vergroten)
        let axis = |n: usize, off: f32, max: usize| -> Vec<Vec<(usize, f32)>> {
            (0..n).map(|i| {
                let lim = |v: i32| v.clamp(0, max as i32 - 1) as usize;
                let from = i as f32 * k - off;
                if k <= 1.0 {
                    let c = from + k / 2.0 - 0.5;
                    let f = c - c.floor();
                    return vec![(lim(c.floor() as i32), 1.0 - f), (lim(c.floor() as i32 + 1), f)];
                }
                let to = from + k;
                (from.floor() as i32..to.ceil() as i32).map(|p| (lim(p), ((p as f32 + 1.0).min(to) - (p as f32).max(from)) / k)).collect()
            }).collect()
        };
        let (xs, ys) = (axis(sw, ox, W), axis(sh, oy, H));
        let mut out = Vec::with_capacity(sw * sh);
        for y in &ys { for x in &xs {
            let mut s = [0.5f32; 3];
            for &(py, wy) in y { for &(px, wx) in x { let p = self.px[py * W + px]; for i in 0..3 { s[i] += p[i] as f32 * wx * wy; } } }
            out.push([s[0] as u8, s[1] as u8, s[2] as u8]);
        } }
        out
    }
}

fn sys(name: &str) -> Option<String> { Some(std::fs::read_to_string(format!("/sys/class/graphics/fb0/{name}")).ok()?.trim().to_string()) }

fn show(c: &Canvas) -> Option<()> {
    let size = sys("virtual_size")?;
    let (w, h) = size.split_once(',')?;
    let (w, mut h): (usize, usize) = (w.parse().ok()?, h.parse().ok()?);
    let (bits, stride): (usize, usize) = (sys("bits_per_pixel")?.parse().ok()?, sys("stride")?.parse().ok()?);
    let mut fb = OpenOptions::new().read(true).write(true).open("/dev/fb0").ok()?;
    let (mut red, mut blue) = (16u32, 0u32);
    let mut v = [0u32; 40];
    // FBIOGET_VSCREENINFO: echte hoogte en de volgorde van de kleuren
    if unsafe { ioctl(fb.as_raw_fd(), 0x4600, v.as_mut_ptr()) } == 0 {
        if v[1] > 0 && (v[1] as usize) < h { h = v[1] as usize; }
        if bits >= 24 { red = v[8]; blue = v[14]; }
    }
    if w < 640 || h < 480 || !matches!(bits, 16 | 24 | 32) || red > 24 || blue > 24 { return None; }
    let px = c.fit(w, h);
    let mut line = vec![0u8; stride];
    fb.seek(SeekFrom::Start(0)).ok()?;
    let mut all = Vec::with_capacity(stride * h);
    for row in px.chunks_exact(w) {
        for (x, p) in row.iter().enumerate() {
            let n = bits / 8;
            let v = if n == 2 { (p[0] as u32 >> 3) << 11 | (p[1] as u32 >> 2) << 5 | p[2] as u32 >> 3 }
                else { (p[0] as u32) << red | (p[1] as u32) << 8 | (p[2] as u32) << blue };
            if let Some(o) = line.get_mut(x * n..x * n + n) { o.copy_from_slice(&v.to_le_bytes()[..n]); }
        }
        all.extend_from_slice(&line);
    }
    fb.write_all(&all).ok()
}

/// Schrijft op een ingedrukt plaatje (1024x768, getekend voor 1920x1080) en bewaart dat als PNG zonder inpakken.
fn save(before: &Canvas, after: &Canvas, w: usize, h: usize, from: &[u8], to: &str) -> Option<()> {
    let (a, b) = (before.squeeze(w, h), after.squeeze(w, h));
    let mut raw = Vec::with_capacity((w * 3 + 1) * h);
    for y in 0..h {
        raw.push(0);
        // Waar niets getekend is, blijft het plaatje precies zoals het was
        for i in y * w..(y + 1) * w { if a[i] == b[i] { raw.extend_from_slice(&from[i * 4..i * 4 + 3]) } else { raw.extend_from_slice(&b[i]) } }
    }
    let mut z = vec![0x78, 1];
    let blocks = raw.chunks(65535).count();
    for (i, c) in raw.chunks(65535).enumerate() {
        z.push((i + 1 == blocks) as u8);
        z.extend_from_slice(&(c.len() as u16).to_le_bytes()); z.extend_from_slice(&(!(c.len() as u16)).to_le_bytes()); z.extend_from_slice(c);
    }
    let (mut s1, mut s2) = (1u32, 0u32);
    for v in &raw { s1 = (s1 + *v as u32) % 65521; s2 = (s2 + s1) % 65521; }
    z.extend_from_slice(&(s2 << 16 | s1).to_be_bytes());
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut head = [w as u32, h as u32].iter().flat_map(|v| v.to_be_bytes()).collect::<Vec<u8>>();
    head.extend_from_slice(&[8, 2, 0, 0, 0]);
    for (kind, d) in [(b"IHDR", &head), (b"IDAT", &z), (b"IEND", &vec![])] {
        out.extend_from_slice(&(d.len() as u32).to_be_bytes());
        let at = out.len();
        out.extend_from_slice(kind); out.extend_from_slice(d);
        let mut crc = !0u32;
        for v in &out[at..] { crc ^= *v as u32; for _ in 0..8 { crc = if crc & 1 == 1 { crc >> 1 ^ 0xEDB88320 } else { crc >> 1 }; } }
        out.extend_from_slice(&(!crc).to_be_bytes());
    }
    std::fs::write(to, out).ok()
}

fn colour(s: &str) -> [u8; 3] {
    let n = u32::from_str_radix(s, 16).unwrap_or(0x808080);
    [(n >> 16) as u8, (n >> 8) as u8, n as u8]
}

fn run() -> Option<()> {
    let a: Vec<String> = std::env::args().collect();
    if let [_, m] = &a[..] {
        // KDSETMODE: grafisch = de console tekent niet meer door ons beeld heen
        let tty = File::open("/dev/tty1").ok()?;
        return (unsafe { ioctl(tty.as_raw_fd(), 0x4B3A, (m == "on") as std::ffi::c_long) } == 0).then_some(());
    }
    let mut c = Canvas::new(std::fs::read(a.get(2)?).ok()?);
    let small = if let Some(to) = a.get(3) {
        let (w, h, d) = png(&a[1])?;
        for y in 0..H { for x in 0..W { let i = (y * h / H * w + x * w / W) * 4; c.px[y * W + x] = [d[i], d[i + 1], d[i + 2]]; } }
        Some((w, h, d, to, Canvas { px: c.px.clone(), font: vec![], glyphs: vec![] }))
    } else {
        if a[1] != "-" && !c.picture(0, 0, &a[1]) { return None; }
        None
    };
    let mut todo = String::new();
    std::io::stdin().read_to_string(&mut todo).ok()?;
    for l in todo.lines() {
        let Some((what, rest)) = l.split_once(' ') else { continue };
        let int = |s: Option<&str>| s.and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
        match what {
            "T" => {
                let mut p = rest.splitn(7, ' ');
                let (x, y, side) = (int(p.next()), int(p.next()), p.next()?);
                let (font, col, max) = (int(p.next()), colour(p.next()?), int(p.next()));
                c.text(x, y, side, font.clamp(0, 5) as usize, col, max, p.next().unwrap_or(""));
            }
            "R" => {
                let p: Vec<&str> = rest.split(' ').collect();
                let n = |i: usize| int(p.get(i).copied());
                c.rect(n(0), n(1), n(2), n(3), n(4), colour(p.get(5).copied().unwrap_or("")));
            }
            "P" => {
                let mut p = rest.splitn(3, ' ');
                let (x, y) = (int(p.next()), int(p.next()));
                c.picture(x, y, p.next()?);
            }
            _ => {}
        }
    }
    match small { Some((w, h, d, to, before)) => save(&before, &c, w, h, &d, to), None => show(&c) }
}

fn main() { std::process::exit(if run().is_some() { 0 } else { 1 }) }
