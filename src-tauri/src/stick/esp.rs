//! Aanpassingen in partitie 2 (FAT16) vóór het schrijven.
//! Met startdeel (`signed`): de door Microsoft en Canonical ondertekende shim en GRUB van Ubuntu komen vooraan. Staat Secure
//! Boot in de pc uit, dan gaan die door naar de GRUB van Ventoy.
//! Secure Boot uit: in partitie 2 (FAT16) start de pc dan direct GRUB in plaats van de ondertekende shim.
//! Dat zijn dezelfde stappen, met dezelfde uitkomst, als het installatieprogramma van Ventoy:
//! grubx64_real.efi wordt BOOTX64.EFI, grubia32_real.efi wordt BOOTIA32.EFI, en de shim-bestanden gaan weg.

use super::u32_at;

/// (echte GRUB, wat weg gaat, nieuwe naam, korte naam)
type Swap = (&'static str, &'static [&'static str], &'static str, &'static [u8; 11]);
const SWAPS: [Swap; 2] = [
    ("grubx64_real.efi", &["BOOTX64.EFI", "grubx64.efi", "grubx64_real.efi", "MokManager.efi", "mmx64.efi"], "BOOTX64.EFI", b"BOOTX64 EFI"),
    ("grubia32_real.efi", &["BOOTIA32.EFI", "grubia32.efi", "grubia32_real.efi", "mmia32.efi"], "BOOTIA32.EFI", b"BOOTIA32EFI"),
];
/// De GRUB van Ventoy zelf
const REAL: &str = "grubx64_real.efi";
const ENROLL: &str = "ENROLL_THIS_KEY_IN_MOKMANAGER.cer";

struct Fat<'a> { b: &'a mut [u8], fat: usize, root: usize, root_len: usize, data: usize, au: usize }
#[derive(Clone, Copy)]
struct Entry { at: usize, first: u16, size: usize, dir: bool }

fn word(b: &[u8], o: usize) -> u16 { u16::from_le_bytes([b[o], b[o + 1]]) }

impl Fat<'_> {
    fn open(b: &mut [u8]) -> Option<Fat<'_>> {
        let fat = word(b, 14) as usize * 512;
        let root = fat + b[16] as usize * word(b, 22) as usize * 512;
        let root_len = word(b, 17) as usize * 32;
        let au = b[13] as usize * 512;
        let ok = word(b, 11) == 512 && au > 0 && b[16] > 0 && root_len > 0 && root + root_len < b.len();
        ok.then(|| Fat { fat, root, root_len, data: root + root_len, au, b })
    }
    fn next(&self, c: u16) -> u16 { word(self.b, self.fat + c as usize * 2) }
    fn link(&mut self, c: u16, to: u16) { let o = self.fat + c as usize * 2; self.b[o..o + 2].copy_from_slice(&to.to_le_bytes()); }
    fn place(&self, c: u16) -> usize { self.data + (c as usize - 2) * self.au }
    fn chain(&self, mut c: u16) -> Vec<u16> {
        let mut v = vec![];
        while (2..0xFFF8).contains(&c) && v.len() < 0x10000 { v.push(c); c = self.next(c); }
        v
    }
    /// Plaatsen van alle regels van een map; `None` = de hoofdmap.
    fn slots(&self, dir: Option<u16>) -> Vec<usize> {
        match dir {
            None => (0..self.root_len / 32).map(|i| self.root + i * 32).collect(),
            Some(c) => self.chain(c).iter().flat_map(|c| { let p = self.place(*c); (0..self.au / 32).map(move |i| p + i * 32) }).collect(),
        }
    }
    fn find(&self, dir: Option<u16>, name: &str) -> Option<Entry> {
        let mut long: Vec<u16> = vec![];
        for at in self.slots(dir) {
            let e = &self.b[at..at + 32];
            if e[0] == 0 { return None; }
            if e[11] == 0x0F {
                if e[0] == 0xE5 { long.clear(); continue; }
                let part: Vec<u16> = [1, 3, 5, 7, 9, 14, 16, 18, 20, 22, 24, 28, 30].iter().map(|o| word(e, *o)).collect();
                if e[0] & 0x40 != 0 { long.clear(); }
                long.splice(0..0, part);
                continue;
            }
            let full = String::from_utf16_lossy(&std::mem::take(&mut long).into_iter().take_while(|c| *c != 0).collect::<Vec<_>>());
            if e[0] == 0xE5 || e[11] & 0x08 != 0 { continue; }
            let short = |r: std::ops::Range<usize>| String::from_utf8_lossy(&e[r]).trim_end().to_string();
            let short = if e[8] == b' ' { short(0..8) } else { format!("{}.{}", short(0..8), short(8..11)) };
            if full.eq_ignore_ascii_case(name) || short.eq_ignore_ascii_case(name) {
                return Some(Entry { at, first: word(e, 26), size: u32_at(e, 28) as usize, dir: e[11] & 0x10 != 0 });
            }
        }
        None
    }
    fn read(&self, e: Entry) -> Option<Vec<u8>> {
        let mut out = vec![];
        for c in self.chain(e.first) { let p = self.place(c); out.extend_from_slice(self.b.get(p..p + self.au)?); }
        (out.len() >= e.size).then(|| { out.truncate(e.size); out })
    }
    fn remove(&mut self, dir: Option<u16>, name: &str) {
        let Some(e) = self.find(dir, name) else { return };
        for c in self.chain(e.first) { self.link(c, 0); }
        // Alleen de korte regel, net als Ventoy; losse lange regels ervoor worden overal genegeerd
        self.b[e.at] = 0xE5;
    }
    fn free(&self, n: usize) -> Option<Vec<u16>> {
        let total = ((self.b.len() - self.data) / self.au).min(0xFFF0);
        let v: Vec<u16> = (2..total as u16 + 2).filter(|c| self.next(*c) == 0).take(n).collect();
        (v.len() == n).then_some(v)
    }
    /// Map een leeg cluster groter maken.
    fn grow(&mut self, dir: u16) -> Option<()> {
        let c = self.free(1)?[0];
        let last = *self.chain(dir).last()?;
        self.link(last, c);
        self.link(c, 0xFFFF);
        let p = self.place(c);
        self.b[p..p + self.au].fill(0);
        Some(())
    }
    fn mkdir(&mut self, dir: u16, name: &str, short: &[u8; 11]) -> Option<u16> {
        let mut body = vec![0u8; self.au];
        body[..11].copy_from_slice(b".          ");
        body[32..43].copy_from_slice(b"..         ");
        for o in [0, 32] { body[o + 11] = 0x10; body[o + 24] = 0x20; }
        body[58..60].copy_from_slice(&dir.to_le_bytes());
        self.create(dir, name, short, &body)?;
        let e = self.find(Some(dir), name)?;
        self.b[e.at + 11] = 0x10;
        self.b[e.at + 28..e.at + 32].fill(0);
        let p = self.place(e.first);
        self.b[p + 26..p + 28].copy_from_slice(&e.first.to_le_bytes());
        Some(e.first)
    }
    /// Nieuw bestand, op de eerste vrije plekken.
    fn create(&mut self, dir: u16, name: &str, short: &[u8; 11], data: &[u8]) -> Option<()> {
        let need = data.len().div_ceil(self.au);
        if need == 0 { return None; }
        let free = self.free(need)?;

        // Lange naam (13 tekens per regel) en korte regel achter elkaar. Lange regels van een gewist bestand
        // tellen als vrij; die van een bestaand bestand worden door de korte regel erachter weer afgekeurd.
        let longs = name.len().div_ceil(13);
        let slots = self.slots(Some(dir));
        let (mut run, mut from) = (0, None);
        for (i, at) in slots.iter().enumerate() {
            let e = &self.b[*at..*at + 32];
            let text = e[11] & 0x0F == 0x0F;
            if text || e[0] == 0xE5 || e[0] == 0 { run += 1; if !text && run > longs { from = Some(i + 1 - run); break; } } else { run = 0; }
        }
        let from = from?;

        for (i, c) in free.iter().enumerate() {
            self.link(*c, free.get(i + 1).copied().unwrap_or(0xFFFF));
            let part = &data[i * self.au..data.len().min((i + 1) * self.au)];
            let p = self.place(*c);
            self.b[p..p + part.len()].copy_from_slice(part);
            let end = part.len().next_multiple_of(512);
            self.b[p + part.len()..p + end].fill(0);
        }
        let sum = short.iter().fold(0u8, |s, c| s.rotate_right(1).wrapping_add(*c));
        let chars: Vec<u16> = name.encode_utf16().collect();
        for k in 0..longs {
            let n = longs - 1 - k;
            let mut e = [0u8; 32];
            e[0] = (n + 1) as u8 | if k == 0 { 0x40 } else { 0 };
            e[11] = 0x0F;
            e[13] = sum;
            for (j, o) in [1, 3, 5, 7, 9, 14, 16, 18, 20, 22, 24, 28, 30].into_iter().enumerate() {
                let i = n * 13 + j;
                let c = if i < chars.len() { chars[i] } else if i == chars.len() { 0 } else { 0xFFFF };
                e[o..o + 2].copy_from_slice(&c.to_le_bytes());
            }
            let at = slots[from + k];
            self.b[at..at + 32].copy_from_slice(&e);
        }
        let mut e = [0u8; 32];
        e[..11].copy_from_slice(short);
        e[11] = 0x20;
        for o in [16, 18, 24] { e[o] = 0x20; }
        e[26..28].copy_from_slice(&free[0].to_le_bytes());
        e[28..32].copy_from_slice(&(data.len() as u32).to_le_bytes());
        let at = slots[from + longs];
        self.b[at..at + 32].copy_from_slice(&e);
        Some(())
    }
}

/// Bestanden van Debian, ongewijzigd: shim-signed, grub-efi-amd64-signed en shim-helpers-amd64-signed. Zie THIRD_PARTY.md.
/// Deze shim is door Microsoft ondertekend met de sleutel van 2011 én die van 2023; nieuwe pc's kennen soms alleen de laatste.
/// Bovendien kan hij een oudere shim van een ander systeem starten. Met een shim 15.8 vooraan zet die de pc uit.
pub static SHIM: &[u8] = include_bytes!("../../secureboot/debian/shimx64.efi");
pub static GRUB: &[u8] = include_bytes!("../../secureboot/debian/grubx64.efi");
static MOK: &[u8] = include_bytes!("../../secureboot/debian/mmx64.efi");
static FIRST: &[u8] = include_bytes!("../../secureboot/first.cfg");

pub fn signed(img: &mut [u8]) -> Result<(), String> { sign(img).ok_or_else(|| "The Flashr engine has an unexpected layout, so the start files for Secure Boot could not be added. Turn Secure Boot support off and try again.".into()) }

fn sign(img: &mut [u8]) -> Option<()> {
    let mut f = Fat::open(img)?;
    let efi = f.find(None, "EFI").filter(|e| e.dir)?.first;
    let boot = f.find(Some(efi), "BOOT").filter(|e| e.dir)?.first;
    f.find(Some(boot), REAL)?;
    for n in ["BOOTX64.EFI", "grubx64.efi", "mmx64.efi", "MokManager.efi", "fbx64.efi"] { f.remove(Some(boot), n); }
    f.remove(None, ENROLL);
    let dir = match f.find(Some(efi), "debian") { Some(e) => e.first, None => f.mkdir(efi, "debian", b"DEBIAN     ")? };
    for (to, name, short, data) in [(boot, "BOOTX64.EFI", b"BOOTX64 EFI", SHIM), (boot, "grubx64.efi", b"GRUBX64 EFI", GRUB), (boot, "mmx64.efi", b"MMX64   EFI", MOK), (dir, "grub.cfg", b"GRUB    CFG", FIRST)] {
        while f.create(to, name, short, data).is_none() { f.grow(to).filter(|_| f.slots(Some(to)).len() < 512)?; }
    }
    // De tweede FAT gelijk aan de eerste, voor computers die daarnaar kijken
    let len = (f.root - f.fat) / 2;
    f.b.copy_within(f.fat..f.fat + len, f.fat + len);
    Some(())
}

pub fn without_secure_boot(img: &mut [u8]) -> Result<(), String> { swap(img).ok_or_else(|| "The Flashr engine has an unexpected layout, so Secure Boot support could not be turned off. Turn it on and try again.".into()) }

fn swap(img: &mut [u8]) -> Option<()> {
    let mut f = Fat::open(img)?;
    let efi = f.find(None, "EFI").filter(|e| e.dir)?.first;
    let boot = f.find(Some(efi), "BOOT").filter(|e| e.dir)?.first;
    for (real, gone, name, short) in SWAPS {
        let data = f.read(f.find(Some(boot), real)?)?;
        for g in gone { f.remove(Some(boot), g); }
        if name == "BOOTX64.EFI" { f.remove(None, ENROLL); }
        f.create(boot, name, short, &data)?;
    }
    Some(())
}

/// Voor de tests: een lege FAT16 vullen met EFI/BOOT en een nagemaakte GRUB.
#[cfg(test)]
pub fn empty(img: &mut [u8]) {
    let mut f = Fat::open(img).unwrap();
    // De hoofdmap heeft geen cluster; EFI en BOOT komen daarom met de hand op cluster 2 en 3
    let (root, a, b) = (f.root, f.place(2), f.place(3));
    f.link(2, 0xFFFF);
    f.link(3, 0xFFFF);
    for (at, name, c) in [(root, b"EFI        ", 2u16), (a, b"BOOT       ", 3)] {
        f.b[at..at + 11].copy_from_slice(name);
        f.b[at + 11] = 0x10;
        f.b[at + 26..at + 28].copy_from_slice(&c.to_le_bytes());
    }
    f.b[b] = 0;
    f.create(3, REAL, b"GRUBX6~1EFI", b"grub").unwrap();
}
