//! exFAT en FAT32 voor partitie 1. Zelfde indeling als het installatieprogramma van Ventoy op Windows,
//! dat FatFs R0.14 (ChaN, zie THIRD_PARTY.md) gebruikt.

use super::{write_at, zero, Disk, PART1_START, SECTOR};

/// Blokken van 32 KB, op grotere sticks (vanaf 33 GB) van 128 KB. In sectoren.
fn cluster(disk: u64) -> u64 { if disk >> 30 <= 32 { 64 } else { 256 } }

fn put(b: &mut [u8], o: usize, v: &[u8]) { b[o..o + v.len()].copy_from_slice(v); }

fn sum32(data: &[u8], mut s: u32) -> u32 {
    for b in data { s = s.rotate_right(1).wrapping_add(*b as u32); }
    s
}

/// Zelfde hoofdletters als FatFs: (eerste teken, aantal, regel) en losse tekens.
enum Up { Pairs, Add(i32), To(&'static [u16]) }
static UPPER: &[(u16, u16, Up)] = &[
    (0x0061, 26, Up::Add(-32)), (0x00E0, 23, Up::Add(-32)), (0x00F8, 7, Up::Add(-32)), (0x00FF, 1, Up::To(&[0x0178])),
    (0x0100, 0x30, Up::Pairs), (0x0132, 6, Up::Pairs), (0x0139, 0x10, Up::Pairs), (0x014A, 0x2E, Up::Pairs), (0x0179, 6, Up::Pairs),
    (0x0180, 0x4D, Up::To(&[0x0243, 0x0181, 0x0182, 0x0182, 0x0184, 0x0184, 0x0186, 0x0187, 0x0187, 0x0189, 0x018A, 0x018B, 0x018B, 0x018D, 0x018E, 0x018F, 0x0190, 0x0191, 0x0191, 0x0193, 0x0194, 0x01F6, 0x0196, 0x0197, 0x0198, 0x0198, 0x023D, 0x019B, 0x019C, 0x019D, 0x0220, 0x019F, 0x01A0, 0x01A0, 0x01A2, 0x01A2, 0x01A4, 0x01A4, 0x01A6, 0x01A7, 0x01A7, 0x01A9, 0x01AA, 0x01AB, 0x01AC, 0x01AC, 0x01AE, 0x01AF, 0x01AF, 0x01B1, 0x01B2, 0x01B3, 0x01B3, 0x01B5, 0x01B5, 0x01B7, 0x01B8, 0x01B8, 0x01BA, 0x01BB, 0x01BC, 0x01BC, 0x01BE, 0x01F7, 0x01C0, 0x01C1, 0x01C2, 0x01C3, 0x01C4, 0x01C5, 0x01C4, 0x01C7, 0x01C8, 0x01C7, 0x01CA, 0x01CB, 0x01CA])),
    (0x01CD, 0x10, Up::Pairs), (0x01DD, 1, Up::To(&[0x018E])), (0x01DE, 0x12, Up::Pairs), (0x01F3, 3, Up::To(&[0x01F1, 0x01F4, 0x01F4])),
    (0x01F8, 0x28, Up::Pairs), (0x0222, 0x12, Up::Pairs),
    (0x023A, 9, Up::To(&[0x2C65, 0x023B, 0x023B, 0x023D, 0x2C66, 0x023F, 0x0240, 0x0241, 0x0241])), (0x0246, 0x0A, Up::Pairs),
    (0x0253, 0x40, Up::To(&[0x0181, 0x0186, 0x0255, 0x0189, 0x018A, 0x0258, 0x018F, 0x025A, 0x0190, 0x025C, 0x025D, 0x025E, 0x025F, 0x0193, 0x0261, 0x0262, 0x0194, 0x0264, 0x0265, 0x0266, 0x0267, 0x0197, 0x0196, 0x026A, 0x2C62, 0x026C, 0x026D, 0x026E, 0x019C, 0x0270, 0x0271, 0x019D, 0x0273, 0x0274, 0x019F, 0x0276, 0x0277, 0x0278, 0x0279, 0x027A, 0x027B, 0x027C, 0x2C64, 0x027E, 0x027F, 0x01A6, 0x0281, 0x0282, 0x01A9, 0x0284, 0x0285, 0x0286, 0x0287, 0x01AE, 0x0244, 0x01B1, 0x01B2, 0x0245, 0x028D, 0x028E, 0x028F, 0x0290, 0x0291, 0x01B7])),
    (0x037B, 3, Up::To(&[0x03FD, 0x03FE, 0x03FF])), (0x03AC, 4, Up::To(&[0x0386, 0x0388, 0x0389, 0x038A])), (0x03B1, 0x11, Up::Add(-32)),
    (0x03C2, 2, Up::To(&[0x03A3, 0x03A3])), (0x03C4, 8, Up::Add(-32)), (0x03CC, 3, Up::To(&[0x038C, 0x038E, 0x038F])), (0x03D8, 0x18, Up::Pairs),
    (0x03F2, 10, Up::To(&[0x03F9, 0x03F3, 0x03F4, 0x03F5, 0x03F6, 0x03F7, 0x03F7, 0x03F9, 0x03FA, 0x03FA])),
    (0x0430, 0x20, Up::Add(-32)), (0x0450, 0x10, Up::Add(-80)), (0x0460, 0x22, Up::Pairs), (0x048A, 0x36, Up::Pairs), (0x04C1, 0x0E, Up::Pairs),
    (0x04CF, 1, Up::To(&[0x04C0])), (0x04D0, 0x44, Up::Pairs), (0x0561, 0x26, Up::Add(-48)),
    (0x1D7D, 1, Up::To(&[0x2C63])), (0x1E00, 0x96, Up::Pairs), (0x1EA0, 0x5A, Up::Pairs),
    (0x1F00, 8, Up::Add(8)), (0x1F10, 6, Up::Add(8)), (0x1F20, 8, Up::Add(8)), (0x1F30, 8, Up::Add(8)), (0x1F40, 6, Up::Add(8)),
    (0x1F51, 7, Up::To(&[0x1F59, 0x1F52, 0x1F5B, 0x1F54, 0x1F5D, 0x1F56, 0x1F5F])), (0x1F60, 8, Up::Add(8)),
    (0x1F70, 14, Up::To(&[0x1FBA, 0x1FBB, 0x1FC8, 0x1FC9, 0x1FCA, 0x1FCB, 0x1FDA, 0x1FDB, 0x1FF8, 0x1FF9, 0x1FEA, 0x1FEB, 0x1FFA, 0x1FFB])),
    (0x1F80, 8, Up::Add(8)), (0x1F90, 8, Up::Add(8)), (0x1FA0, 8, Up::Add(8)), (0x1FB0, 4, Up::To(&[0x1FB8, 0x1FB9, 0x1FB2, 0x1FBC])),
    (0x1FCC, 1, Up::To(&[0x1FC3])), (0x1FD0, 2, Up::Add(8)), (0x1FE0, 2, Up::Add(8)), (0x1FE5, 1, Up::To(&[0x1FEC])), (0x1FF3, 1, Up::To(&[0x1FFC])),
    (0x214E, 1, Up::To(&[0x2132])), (0x2170, 0x10, Up::Add(-16)), (0x2184, 1, Up::To(&[0x2183])), (0x24D0, 26, Up::Add(-26)),
    (0x2C30, 0x2F, Up::Add(-48)), (0x2C60, 2, Up::Pairs), (0x2C67, 6, Up::Pairs), (0x2C75, 2, Up::Pairs), (0x2C80, 0x64, Up::Pairs),
    (0x2D00, 0x26, Up::Add(-0x1C60)), (0xFF41, 26, Up::Add(-32)),
];

fn upper(c: u16) -> u16 {
    let i = UPPER.partition_point(|u| u.0 <= c);
    let Some((first, n, how)) = i.checked_sub(1).map(|i| &UPPER[i]) else { return c };
    let k = c - first;
    if k >= *n { return c; }
    match how { Up::Pairs => c - (k & 1), Up::Add(a) => (c as i32 + a) as u16, Up::To(t) => t[k as usize] }
}

/// De hoofdlettertabel die op elke exFAT-schijf staat, ingekort: lange stukken zonder hoofdletters worden "FFFF, aantal".
fn upcase_table() -> Vec<u8> {
    let up: Vec<u16> = (0..=0xFFFF).map(upper).collect();
    let mut out = vec![];
    let mut c = 0usize;
    while c < 0x10000 {
        if up[c] != c as u16 { out.push(up[c]); c += 1; continue; }
        let run = up[c..].iter().enumerate().take_while(|(i, u)| **u as usize == c + i).count();
        if run >= 128 { out.extend([0xFFFF, run as u16]); } else { out.extend(&up[c..c + run]); }
        c += run;
    }
    out.iter().flat_map(|w| w.to_le_bytes()).collect()
}

/// `sectors` = grootte van partitie 1.
pub fn exfat(d: &mut impl Disk, disk: u64, sectors: u64, label: &str, serial: u32) -> Result<(), String> {
    let au = cluster(disk);
    let fat_size = ((sectors / au + 2) * 4).div_ceil(SECTOR);
    let data = (PART1_START + 32 + fat_size).next_multiple_of(8) - PART1_START;
    let clusters = (sectors - data) / au;
    let at = |s: u64| (PART1_START + s) * SECTOR;
    let au_bytes = au * SECTOR;

    let upcase = upcase_table();
    let bitmap_len = clusters.div_ceil(8);
    let chain = [bitmap_len.div_ceil(au_bytes), (upcase.len() as u64).div_ceil(au_bytes), 1];
    let used: u64 = chain.iter().sum();

    // Hoofdlettertabel, in hele sectoren
    let mut t = upcase.clone();
    t.resize(upcase.len().next_multiple_of(512), 0);
    write_at(d, at(data + au * chain[0]), &t)?;

    // Bezet: alleen de clusters van het bestandssysteem zelf
    zero(d, at(data), bitmap_len.next_multiple_of(SECTOR))?;
    let mut b = vec![0u8; 512];
    for i in 0..used as usize { b[i / 8] |= 1 << (i % 8); }
    write_at(d, at(data), &b)?;

    // FAT: de ketens van bitmap, hoofdlettertabel en hoofdmap
    zero(d, at(32), fat_size * SECTOR)?;
    let mut f = vec![0xFFFF_FFF8u32, 0xFFFF_FFFF];
    for n in chain { for k in 1..=n { f.push(if k == n { 0xFFFF_FFFF } else { f.len() as u32 + 1 }); } }
    let mut f: Vec<u8> = f.iter().flat_map(|v| v.to_le_bytes()).collect();
    f.resize(f.len().next_multiple_of(512), 0);
    write_at(d, at(32), &f)?;

    // Hoofdmap: naam, bitmap, hoofdlettertabel
    let mut r = vec![0u8; au_bytes as usize];
    r[0] = 0x83;
    let name: Vec<u16> = label.encode_utf16().take(11).collect();
    r[1] = name.len() as u8;
    for (i, c) in name.iter().enumerate() { put(&mut r, 2 + i * 2, &c.to_le_bytes()); }
    r[32] = 0x81;
    put(&mut r, 32 + 20, &2u32.to_le_bytes());
    put(&mut r, 32 + 24, &bitmap_len.to_le_bytes());
    r[64] = 0x82;
    put(&mut r, 64 + 4, &sum32(&upcase, 0).to_le_bytes());
    put(&mut r, 64 + 20, &(2 + chain[0] as u32).to_le_bytes());
    put(&mut r, 64 + 24, &(upcase.len() as u64).to_le_bytes());
    write_at(d, at(data + au * (chain[0] + chain[1])), &r)?;

    // Opstartblok (12 sectoren), twee keer
    let mut v = vec![0u8; 12 * 512];
    put(&mut v, 0, b"\xEB\x76\x90EXFAT   ");
    put(&mut v, 64, &PART1_START.to_le_bytes());
    put(&mut v, 72, &sectors.to_le_bytes());
    put(&mut v, 80, &32u32.to_le_bytes());
    put(&mut v, 84, &(fat_size as u32).to_le_bytes());
    put(&mut v, 88, &(data as u32).to_le_bytes());
    put(&mut v, 92, &(clusters as u32).to_le_bytes());
    put(&mut v, 96, &(2 + (chain[0] + chain[1]) as u32).to_le_bytes());
    put(&mut v, 100, &serial.to_le_bytes());
    put(&mut v, 104, &[0, 1]);
    v[108] = 9;
    v[109] = au.trailing_zeros() as u8;
    v[110] = 1;
    v[111] = 0x80;
    put(&mut v, 120, &[0xEB, 0xFE]);
    for s in 0..9 { put(&mut v, s * 512 + 510, &[0x55, 0xAA]); }
    // Vlaggen en vulgraad (106, 107, 112) tellen niet mee in het controlegetal; die zijn hier 0
    let s = sum32(&v[113..11 * 512], sum32(&v[108..112], sum32(&v[..106], 0)));
    for i in 0..128 { put(&mut v, 11 * 512 + i * 4, &s.to_le_bytes()); }
    write_at(d, at(0), &[&v[..], &v[..]].concat())
}

/// Grote FAT32 (meer dan 32 GB): Windows formatteert die niet zelf.
pub fn fat32(d: &mut impl Disk, disk: u64, start: u64, sectors: u64, label: &str, serial: u32) -> Result<(), String> {
    if sectors > u32::MAX as u64 { return Err("This stick is too large for FAT32. Choose exFAT (the default).".into()); }
    // Een klein deel krijgt kleine clusters: onder 65525 stuks is het geen geldige FAT32
    let au = if start == PART1_START { cluster(disk).min(128) } else { 8 };
    let fat_size = (sectors / au * 4 + 8).div_ceil(SECTOR);
    let reserved = (start + 32 + fat_size).next_multiple_of(8) - start - fat_size;
    let clusters = (sectors - reserved - fat_size) / au;
    if clusters <= 0xFFF5 { return Err("This stick is too small for FAT32. Choose exFAT (the default).".into()); }
    let at = |s: u64| (start + s) * SECTOR;

    let mut v = vec![0u8; 512];
    put(&mut v, 0, b"\xEB\xFE\x90MSDOS5.0");
    put(&mut v, 11, &512u16.to_le_bytes());
    v[13] = au as u8;
    put(&mut v, 14, &(reserved as u16).to_le_bytes());
    v[16] = 1;
    v[21] = 0xF8;
    put(&mut v, 24, &63u16.to_le_bytes());
    put(&mut v, 26, &255u16.to_le_bytes());
    put(&mut v, 28, &(start as u32).to_le_bytes());
    put(&mut v, 32, &(sectors as u32).to_le_bytes());
    put(&mut v, 36, &(fat_size as u32).to_le_bytes());
    put(&mut v, 44, &2u32.to_le_bytes());
    put(&mut v, 48, &1u16.to_le_bytes());
    put(&mut v, 50, &6u16.to_le_bytes());
    v[64] = 0x80;
    v[66] = 0x29;
    put(&mut v, 67, &serial.to_le_bytes());
    put(&mut v, 71, b"NO NAME    FAT32   ");
    put(&mut v, 510, &[0x55, 0xAA]);
    let mut info = vec![0u8; 512];
    put(&mut info, 0, b"RRaA");
    put(&mut info, 484, b"rrAa");
    put(&mut info, 488, &(clusters as u32 - 1).to_le_bytes());
    put(&mut info, 492, &2u32.to_le_bytes());
    put(&mut info, 510, &[0x55, 0xAA]);

    zero(d, at(0), reserved * SECTOR)?;
    write_at(d, at(0), &[&v[..], &info[..]].concat())?;
    write_at(d, at(6), &[&v[..], &info[..]].concat())?;
    zero(d, at(reserved), (fat_size + au) * SECTOR)?;
    let mut f = vec![0u8; 512];
    put(&mut f, 0, &0xFFFF_FFF8u32.to_le_bytes());
    put(&mut f, 4, &0xFFFF_FFFFu32.to_le_bytes());
    put(&mut f, 8, &0x0FFF_FFFFu32.to_le_bytes());
    write_at(d, at(reserved), &f)?;
    let mut r = vec![0u8; 512];
    put(&mut r, 0, b"           ");
    let name = label.to_uppercase();
    put(&mut r, 0, &name.as_bytes()[..name.len().min(11)]);
    r[11] = 0x08;
    write_at(d, at(reserved + fat_size), &r)
}

#[cfg(test)]
mod tests {
    #[test]
    fn upcase_is_the_one_from_fatfs() {
        assert_eq!(super::upper('a' as u16), 'A' as u16);
        assert_eq!(super::upper(0x00FF), 0x0178);
        assert_eq!(super::upper(0x2D25), 0x10C5);
        assert_eq!(super::upper(0x4E00), 0x4E00);
        let t = super::upcase_table();
        assert_eq!(t[..4], [0x00, 0x00, 0x01, 0x00]);
    }
}
