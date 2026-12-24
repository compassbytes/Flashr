//! Geeft een ISO aan een andere pc als dvd-station over het netwerk (iSCSI, alleen lezen), tot die pc herstart.
//! Zo vindt WinPE alles op de ISO, net als bij een USB-stick. Loopt over dezelfde poort als HTTP, dus geen extra firewallregel,
//! gedeelde map of gebruiker nodig. Alleen std: de stick-server (netboot-image/httpd.rs) gebruikt hetzelfde bestand.
use std::io::{ErrorKind, Read, Result, Seek, SeekFrom, Write};
use std::net::TcpStream;
use std::time::Duration;

const BASE: &str = "iqn.2025-12.com.compassbytes.flashr:iso";
const BLOCK: u64 = 2048;
/// Meer hoeft een pc ons nooit te sturen: er wordt alleen gelezen.
const MAX_IN: usize = 65536;

/// Eerste byte van een iSCSI-verbinding (Login); HTTP begint altijd met een andere letter.
pub fn is_login(first: u8) -> bool { first == 0x43 || first == 0x03 }

pub struct Disc { pub path: String, pub size: u64 }

fn be32(b: &[u8]) -> u32 { u32::from_be_bytes([b[0], b[1], b[2], b[3]]) }
fn put32(b: &mut [u8], v: u32) { b[..4].copy_from_slice(&v.to_be_bytes()); }

struct Pdu { h: [u8; 48], data: Vec<u8> }

/// Lezen tot de buffer vol is. None = een halve minuut stil, voordat er iets kwam.
fn fill(c: &mut TcpStream, b: &mut [u8]) -> Result<Option<()>> {
    let mut n = 0;
    while n < b.len() {
        match c.read(&mut b[n..]) {
            Ok(0) => return Err(ErrorKind::UnexpectedEof.into()),
            Ok(k) => n += k,
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(e) if n == 0 && matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => return Ok(None),
            Err(e) => return Err(e),
        }
    }
    Ok(Some(()))
}

fn recv(c: &mut TcpStream) -> Result<Option<Pdu>> {
    let mut h = [0u8; 48];
    if fill(c, &mut h)?.is_none() { return Ok(None); }
    let ahs = h[4] as usize * 4;
    let len = (h[5] as usize) << 16 | (h[6] as usize) << 8 | h[7] as usize;
    if len > MAX_IN { return Err(ErrorKind::InvalidData.into()); }
    let mut data = vec![0; ahs + (len + 3) / 4 * 4];
    if !data.is_empty() { fill(c, &mut data)?.ok_or(ErrorKind::TimedOut)?; }
    data.drain(..ahs);
    data.truncate(len);
    Ok(Some(Pdu { h, data }))
}

fn send(c: &mut TcpStream, h: &mut [u8; 48], data: &[u8]) -> Result<()> {
    h[5..8].copy_from_slice(&(data.len() as u32).to_be_bytes()[1..]);
    let mut o = Vec::with_capacity(48 + data.len() + 3);
    o.extend_from_slice(h);
    o.extend_from_slice(data);
    o.resize(48 + (data.len() + 3) / 4 * 4, 0);
    c.write_all(&o)
}

fn note(t: String) { // FLASHR_TRY
    if std::env::var("FLASHR_TRY").is_err() { return; }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(std::env::temp_dir().join("iscsi.txt")) {
        let _ = writeln!(f, "{} {t}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() % 1000000).unwrap_or(0));
    }
}

struct Session { stat: u32, exp: u32, seg: usize, burst: usize }
impl Session {
    /// Volgnummers in een antwoord zetten; `count` = dit antwoord telt als status.
    fn numbers(&mut self, h: &mut [u8; 48], count: bool) {
        put32(&mut h[24..], self.stat);
        put32(&mut h[28..], self.exp);
        put32(&mut h[32..], self.exp.wrapping_add(31));
        if count { self.stat = self.stat.wrapping_add(1); }
    }
}

fn keys(data: &[u8]) -> Vec<(String, String)> {
    data.split(|b| *b == 0).filter_map(|x| String::from_utf8_lossy(x).split_once('=').map(|(k, v)| (k.to_string(), v.to_string()))).collect()
}

/// Eén verbinding afhandelen. `disc(n)` geeft ISO n als die klaarstaat, `list` alle nummers, `used(n, bytes)` telt mee wat er gelezen is.
/// Geeft het nummer van de ISO die in gebruik was door aan `open` (true = aangekoppeld, false = klaar).
pub fn serve(c: &mut TcpStream, disc: &dyn Fn(usize) -> Option<Disc>, list: &dyn Fn() -> Vec<usize>, used: &mut dyn FnMut(usize, u64), open: &dyn Fn(usize, bool)) -> Result<()> {
    c.set_read_timeout(Some(Duration::from_secs(30)))?;
    c.set_write_timeout(Some(Duration::from_secs(90)))?;
    let _ = c.set_nodelay(true);
    let mut s = Session { stat: 1, exp: 1, seg: 8192, burst: 262144 };
    note(format!("connect {:?}", c.peer_addr())); // FLASHR_TRY
    let r = login(c, &mut s, disc); // FLASHR_TRY
    note(format!("login {r:?}")); // FLASHR_TRY
    let Some(n) = r? else { return Ok(()) };
    let Some(n) = n else { return discovery(c, &mut s, &list()) };
    let d = disc(n).ok_or(ErrorKind::NotFound)?;
    let mut f = std::fs::File::open(&d.path)?;
    open(n, true);
    let r = session(c, &mut s, &d, &mut f, &mut |b| used(n, b));
    open(n, false);
    note(format!("end {r:?}")); // FLASHR_TRY
    r
}

/// None = geweigerd, Some(None) = alleen opvragen welke ISO's er zijn, Some(Some(n)) = ISO n.
fn login(c: &mut TcpStream, s: &mut Session, disc: &dyn Fn(usize) -> Option<Disc>) -> Result<Option<Option<usize>>> {
    let (mut target, mut find, mut told) = (None, false, false);
    let mut text = vec![];
    for _ in 0..16 {
        let Some(p) = recv(c)? else { return Ok(None) };
        note(format!("in {:02x?} {:?}", p.h, String::from_utf8_lossy(&p.data))); // FLASHR_TRY
        if p.h[0] & 0x3f != 0x03 { return Err(ErrorKind::InvalidData.into()); }
        let mut h = [0u8; 48];
        h[0] = 0x23;
        h[8..14].copy_from_slice(&p.h[8..14]);
        h[14..16].copy_from_slice(&1u16.to_be_bytes());
        h[16..20].copy_from_slice(&p.h[16..20]);
        s.exp = be32(&p.h[24..]);
        text.extend_from_slice(&p.data);
        if text.len() > MAX_IN { return Err(ErrorKind::InvalidData.into()); }
        if p.h[1] & 0x40 != 0 { h[1] = p.h[1] & 0x0c; s.numbers(&mut h, true); send(c, &mut h, &[])?; continue; }
        let mut o = String::new();
        for (k, v) in keys(&std::mem::take(&mut text)) {
            let num = v.parse::<usize>().unwrap_or(0);
            match k.as_str() {
                "InitiatorName" | "InitiatorAlias" => {}
                "SessionType" => find = v == "Discovery",
                "TargetName" => target = Some(v),
                "AuthMethod" | "HeaderDigest" | "DataDigest" => o += &format!("{k}=None\0"),
                "MaxRecvDataSegmentLength" => { s.seg = num.clamp(512, 262144); o += &format!("{k}={MAX_IN}\0"); }
                "MaxBurstLength" => { s.burst = num.clamp(512, 1 << 20); o += &format!("{k}={}\0", s.burst); }
                "FirstBurstLength" => o += &format!("{k}={}\0", num.clamp(512, MAX_IN)),
                "MaxConnections" | "MaxOutstandingR2T" => o += &format!("{k}=1\0"),
                "InitialR2T" | "DataPDUInOrder" | "DataSequenceInOrder" => o += &format!("{k}=Yes\0"),
                "ImmediateData" | "IFMarker" | "OFMarker" => o += &format!("{k}=No\0"),
                "DefaultTime2Wait" => o += &format!("{k}={num}\0"),
                "DefaultTime2Retain" | "ErrorRecoveryLevel" => o += &format!("{k}=0\0"),
                _ => o += &format!("{k}=NotUnderstood\0"),
            }
        }
        let n = target.as_deref().and_then(|t| t.strip_prefix(BASE)).and_then(|t| t.parse::<usize>().ok()).filter(|n| disc(*n).is_some());
        if !find && n.is_none() { // deze ISO is er niet (meer)
            h[36] = 2; h[37] = 3;
            s.numbers(&mut h, true);
            send(c, &mut h, &[])?;
            return Ok(None);
        }
        if !find && !told { o += "TargetPortalGroupTag=1\0"; told = true; }
        h[1] = p.h[1] & 0x8f;
        s.numbers(&mut h, true);
        note(format!("out {:02x?} {o:?}", h)); // FLASHR_TRY
        send(c, &mut h, o.as_bytes())?;
        if p.h[1] & 0x83 == 0x83 { s.seg = s.seg.min(s.burst); return Ok(Some(n.filter(|_| !find))); }
    }
    Ok(None)
}

fn answer(p: &Pdu, op: u8) -> [u8; 48] {
    let mut h = [0u8; 48];
    h[0] = op; h[1] = 0x80;
    h[16..20].copy_from_slice(&p.h[16..20]);
    h
}

fn count(s: &mut Session, p: &Pdu) { if p.h[0] & 0x40 == 0 { s.exp = be32(&p.h[24..]).wrapping_add(1); } }

fn logout(c: &mut TcpStream, s: &mut Session, p: &Pdu) -> Result<()> {
    let mut h = answer(p, 0x26);
    s.numbers(&mut h, true);
    send(c, &mut h, &[])
}

fn discovery(c: &mut TcpStream, s: &mut Session, list: &[usize]) -> Result<()> {
    let me = c.local_addr()?;
    loop {
        let Some(p) = recv(c)? else { return Ok(()) };
        count(s, &p);
        match p.h[0] & 0x3f {
            0x04 => {
                let text: String = list.iter().map(|n| format!("TargetName={BASE}{n}\0TargetAddress={me},1\0")).collect();
                let mut h = answer(&p, 0x24);
                put32(&mut h[20..], u32::MAX);
                s.numbers(&mut h, true);
                // Heel lange lijsten passen niet in één antwoord; aankoppelen op naam werkt dan nog steeds
                let max = text.len().min(s.seg);
                let cut = if max == text.len() { max } else { text[..max].rfind("TargetName=").unwrap_or(0) };
                send(c, &mut h, text[..cut].as_bytes())?;
            }
            0x06 => return logout(c, s, &p),
            _ => return Err(ErrorKind::InvalidData.into()),
        }
    }
}

fn session(c: &mut TcpStream, s: &mut Session, d: &Disc, f: &mut std::fs::File, used: &mut dyn FnMut(u64)) -> Result<()> {
    let mut quiet = 0;
    loop {
        let Some(p) = recv(c)? else {
            // Stil: vragen of de pc er nog is. Uitgezet of herstart zonder afmelden = klaar.
            quiet += 1;
            if quiet > 3 { return Err(ErrorKind::TimedOut.into()); }
            let mut h = [0u8; 48];
            h[0] = 0x20; h[1] = 0x80;
            put32(&mut h[16..], u32::MAX);
            put32(&mut h[20..], 1);
            s.numbers(&mut h, false);
            send(c, &mut h, &[])?;
            continue;
        };
        quiet = 0;
        if p.h[0] & 0x3f != 0x01 { note(format!("op {:02x?}", p.h)); } // FLASHR_TRY
        count(s, &p);
        match p.h[0] & 0x3f {
            0x00 if be32(&p.h[16..]) != u32::MAX => {
                let mut h = answer(&p, 0x20);
                put32(&mut h[20..], u32::MAX);
                s.numbers(&mut h, true);
                send(c, &mut h, &p.data[..p.data.len().min(s.seg)])?;
            }
            0x00 | 0x05 => {}
            0x01 => command(c, s, d, f, &p, used)?,
            0x02 => { let mut h = answer(&p, 0x22); s.numbers(&mut h, true); send(c, &mut h, &[])?; }
            0x06 => return logout(c, s, &p),
            _ => return Err(ErrorKind::InvalidData.into()),
        }
    }
}

enum Reply { Data(Vec<u8>), Read(u64, u64), Error(u8, u8) }

fn command(c: &mut TcpStream, s: &mut Session, d: &Disc, f: &mut std::fs::File, p: &Pdu, used: &mut dyn FnMut(u64)) -> Result<()> {
    let want = be32(&p.h[20..]) as u64;
    let lun = u16::from_be_bytes([p.h[8], p.h[9]]) & 0x3fff;
    let writes = p.h[1] & 0x20 != 0;
    let (mut sent, mut sn, mut sense) = (0u64, 0u32, None);
    let mut full = 0;
    match if writes { Reply::Error(7, 0x27) } else { scsi(&p.h[32..48], lun, d.size) } {
        Reply::Error(key, code) => sense = Some((key, code)),
        Reply::Data(b) => {
            full = b.len() as u64;
            sent = full.min(want);
            for (i, x) in b[..sent as usize].chunks(s.seg).enumerate() { data_in(c, s, p, &mut sn, (i * s.seg) as u64, x, sent)?; }
        }
        Reply::Read(at, len) => {
            full = len;
            let todo = len.min(want);
            let mut buf = vec![0; s.seg.min(todo as usize)];
            while sent < todo {
                let k = (todo - sent).min(s.seg as u64) as usize;
                if read_at(f, d.size, at + sent, &mut buf[..k]).is_err() { sense = Some((3, 0x11)); break; } // stick eruit
                data_in(c, s, p, &mut sn, sent, &buf[..k], todo)?;
                sent += k as u64;
            }
            used(sent);
        }
    }
    let mut h = answer(p, 0x21);
    let mut data = vec![];
    if let Some((key, code)) = sense {
        h[3] = 2;
        data = vec![0, 18, 0x70, 0, key, 0, 0, 0, 0, 10, 0, 0, 0, 0, code, 0, 0, 0, 0, 0];
        full = sent;
    }
    if full > want { h[1] |= 4; put32(&mut h[44..], (full - want) as u32); }
    else if sent < want { h[1] |= 2; put32(&mut h[44..], (want - sent) as u32); }
    s.numbers(&mut h, true);
    put32(&mut h[36..], sn);
    send(c, &mut h, &data)
}

fn data_in(c: &mut TcpStream, s: &mut Session, p: &Pdu, sn: &mut u32, at: u64, data: &[u8], total: u64) -> Result<()> {
    let end = at + data.len() as u64;
    let mut h = [0u8; 48];
    h[0] = 0x25;
    // Een reeks mag niet langer zijn dan MaxBurstLength; per stuk afsluiten mag altijd
    h[1] = if end == total || s.seg * 2 > s.burst || (end / s.seg as u64) % (s.burst / s.seg) as u64 == 0 { 0x80 } else { 0 };
    h[16..20].copy_from_slice(&p.h[16..20]);
    put32(&mut h[20..], u32::MAX);
    s.numbers(&mut h, false);
    put32(&mut h[24..], 0);
    put32(&mut h[36..], *sn);
    put32(&mut h[40..], at as u32);
    *sn += 1;
    send(c, &mut h, data)
}

/// Voorbij het einde van de ISO (laatste halve blok): nullen.
fn read_at(f: &mut std::fs::File, size: u64, at: u64, b: &mut [u8]) -> Result<()> {
    let n = size.saturating_sub(at).min(b.len() as u64) as usize;
    f.seek(SeekFrom::Start(at))?;
    f.read_exact(&mut b[..n])?;
    b[n..].fill(0);
    Ok(())
}

/// Wat een dvd-station antwoordt.
fn scsi(cdb: &[u8], lun: u16, size: u64) -> Reply {
    let blocks = size.div_ceil(BLOCK).max(1);
    let last = blocks - 1;
    let cut = |mut b: Vec<u8>, n: usize| { b.truncate(n); Reply::Data(b) };
    let len16 = |i: usize| u16::from_be_bytes([cdb[i], cdb[i + 1]]) as usize;
    let bad = Reply::Error(5, 0x24);
    if lun != 0 && !matches!(cdb[0], 0x12 | 0xa0 | 0x03) { return Reply::Error(5, 0x25); }
    let read = |at: u64, n: u64| if at + n > blocks { Reply::Error(5, 0x21) } else { Reply::Read(at * BLOCK, n * BLOCK) };
    match cdb[0] {
        0x00 | 0x1b | 0x1e | 0x2f | 0x35 => Reply::Data(vec![]),
        0x03 => cut(vec![0x70, 0, 0, 0, 0, 0, 0, 10, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], cdb[4] as usize),
        0x12 => {
            let kind = if lun == 0 { 5 } else { 0x7f };
            let b = match (cdb[1] & 1, cdb[2]) {
                (0, 0) => { let mut b = vec![kind, 0x80, 5, 2, 31, 0, 0, 0]; b.extend_from_slice(b"Flashr  FlashrNet ISO   1.0 "); b }
                (1, 0) => vec![kind, 0, 0, 3, 0, 0x80, 0x83],
                (1, 0x80) => { let mut b = vec![kind, 0x80, 0, 8]; b.extend_from_slice(b"FLASHR01"); b }
                (1, 0x83) => { let mut b = vec![kind, 0x83, 0, 20, 2, 1, 0, 16]; b.extend_from_slice(b"Flashr  FLASHR01"); b }
                _ => return bad,
            };
            cut(b, len16(3))
        }
        0x08 => read((cdb[1] as u64 & 31) << 16 | len16(2) as u64, if cdb[4] == 0 { 256 } else { cdb[4] as u64 }),
        0x28 => read(be32(&cdb[2..]) as u64, len16(7) as u64),
        0xa8 => read(be32(&cdb[2..]) as u64, be32(&cdb[6..]) as u64),
        0x88 => { if be32(&cdb[2..]) != 0 { return Reply::Error(5, 0x21); } read(be32(&cdb[6..]) as u64, be32(&cdb[10..]) as u64) }
        0x25 => { let mut b = vec![0; 8]; put32(&mut b, last as u32); put32(&mut b[4..], BLOCK as u32); Reply::Data(b) }
        0x9e if cdb[1] & 31 == 0x10 => { let mut b = vec![0; 32]; b[..8].copy_from_slice(&last.to_be_bytes()); put32(&mut b[8..], BLOCK as u32); cut(b, be32(&cdb[10..]) as usize) }
        0x43 => { // inhoudsopgave: één dataspoor
            let at = |lba: u64| if cdb[1] & 2 != 0 { let x = lba + 150; [0, (x / 4500).min(255) as u8, (x / 75 % 60) as u8, (x % 75) as u8] } else { (lba as u32).to_be_bytes() };
            let form = if cdb[2] & 15 != 0 { cdb[2] & 15 } else { cdb[9] >> 6 };
            let mut b = vec![0, 0, 1, 1];
            match form {
                0 => {
                    if cdb[6] > 1 && cdb[6] != 0xaa { return bad; }
                    if cdb[6] != 0xaa { b.extend([0, 0x14, 1, 0]); b.extend(at(0)); }
                    b.extend([0, 0x14, 0xaa, 0]); b.extend(at(blocks));
                }
                1 => { b.extend([0, 0x14, 1, 0]); b.extend(at(0)); }
                _ => return bad,
            }
            b[1] = b.len() as u8 - 2;
            cut(b, len16(7))
        }
        0x46 => { // eigenschappen: dvd-rom met schijf erin
            let mut b = vec![0, 0, 0, 0, 0, 0, 0, 0x10];
            b.extend([0, 0, 3, 4, 0, 0x10, 1, 0]);
            b.extend([0, 1, 7, 4, 0, 0, 0, 1]);
            b.extend([0, 3, 3, 4, 0x29, 0, 0, 0]);
            b.extend([0, 0x10, 1, 8, 0, 0, 8, 0, 0, 1, 0, 0]);
            b.extend([0, 0x1f, 1, 0]);
            let n = b.len() as u32 - 4;
            put32(&mut b, n);
            cut(b, len16(7))
        }
        0x4a => if cdb[1] & 1 == 0 { bad } else if cdb[4] & 0x10 != 0 { cut(vec![0, 6, 4, 0x10, 0, 2, 0, 0], len16(7)) } else { cut(vec![0, 2, 0x80, 0x10], len16(7)) },
        0x51 => { let mut b = vec![0; 34]; b[1] = 32; b[2] = 0x0e; b[3] = 1; b[4] = 1; b[5] = 1; b[6] = 1; cut(b, len16(7)) }
        0x1a | 0x5a => {
            let page = match cdb[2] & 0x3f {
                0x2a | 0x3f => { let mut p = vec![0x2a, 0x14, 0x3b, 0, 0x71, 0x60, 0x29, 0]; p.resize(22, 0); p }
                0x01 => vec![1, 6, 0, 0, 0, 0, 0, 0],
                _ => return bad,
            };
            let (mut b, n) = if cdb[0] == 0x1a { (vec![3 + page.len() as u8, 0, 0x80, 0], cdb[4] as usize) } else { (vec![0, 6 + page.len() as u8, 0, 0x80, 0, 0, 0, 0], len16(7)) };
            b.extend(page);
            cut(b, n)
        }
        0xa0 => cut(vec![0, 0, 0, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], be32(&cdb[6..]) as usize),
        _ => Reply::Error(5, 0x20),
    }
}

/// iPXE-regel: ISO n aankoppelen. iPXE geeft dat door aan het systeem dat daarna start (iBFT) en WinPE neemt het over.
pub fn hook(srv: &str, port: u16, n: usize) -> String { format!("sanhook --drive 0xe0 iscsi:{srv}::{port}::{BASE}{n} ||\n") }

/// Opdrachten voor WinPE: wachten tot de ISO er is en zijn schijfletter in %ISO% zetten. Alleen een schijf waar niet op te schrijven is
/// telt mee: in de pc kan ook een stick met dezelfde bestanden zitten.
pub fn find_cmd() -> &'static str {
    // Pas met het netwerk aan verschijnt de schijf
    "wpeutil InitializeNetwork >nul 2>&1\nset ISO=\nset n=0\n:look\n\
for %%d in (C D E F G H I J K L M N O P Q R S T U V W Y Z) do if not defined ISO if exist %%d:\\sources\\boot.wim (md %%d:\\flashr.tmp >nul 2>&1 && rd %%d:\\flashr.tmp || set ISO=%%d:)\n\
if defined ISO goto found\nset /a n+=1\nif %n% GEQ 20 goto found\nping -n 2 127.0.0.1 >nul\ngoto look\n:found\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(c: &mut TcpStream, op: u8, flags: u8, sn: u32, cdb: &[u8], want: u32, data: &[u8]) {
        let mut h = [0u8; 48];
        h[0] = op; h[1] = flags;
        put32(&mut h[16..], sn);
        put32(&mut h[20..], want);
        put32(&mut h[24..], sn);
        h[32..32 + cdb.len()].copy_from_slice(cdb);
        send(c, &mut h, data).unwrap();
    }

    #[test]
    fn reads_an_iso_as_a_disc() {
        let p = std::env::temp_dir().join(format!("flashr-iscsi-{}", std::process::id()));
        let body: Vec<u8> = (0..300_100u32).map(|i| (i % 251) as u8).collect();
        std::fs::write(&p, &body).unwrap();
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = l.local_addr().unwrap();
        let path = p.to_string_lossy().to_string();
        let t = std::thread::spawn(move || {
            let mut total = 0;
            let mut c = l.accept().unwrap().0;
            serve(&mut c, &|n| (n == 3).then(|| Disc { path: path.clone(), size: 300_100 }), &|| vec![3], &mut |_, b| total += b, &|_, _| {}).unwrap();
            total
        });
        let mut c = TcpStream::connect(at).unwrap();
        ask(&mut c, 0x43, 0x87, 1, &[], 0, format!("InitiatorName=iqn.a\0TargetName={BASE}3\0SessionType=Normal\0MaxRecvDataSegmentLength=65536\0MaxBurstLength=131072\0HeaderDigest=None\0").as_bytes());
        let r = recv(&mut c).unwrap().unwrap();
        assert_eq!((r.h[0], r.h[1], r.h[36]), (0x23, 0x87, 0));
        assert!(keys(&r.data).contains(&("TargetPortalGroupTag".into(), "1".into())));
        ask(&mut c, 1, 0xc0, 1, &[0x25], 8, &[]);
        let r = recv(&mut c).unwrap().unwrap();
        assert_eq!(be32(&r.data), 146); // 300100 / 2048, naar boven afgerond, min 1
        recv(&mut c).unwrap();
        ask(&mut c, 1, 0xc0, 2, &[0x28, 0, 0, 0, 0, 1, 0, 0, 146], 146 * 2048, &[]);
        let (mut got, mut ends) = (vec![], 0);
        loop {
            let r = recv(&mut c).unwrap().unwrap();
            if r.h[0] == 0x21 { assert_eq!(r.h[3], 0); break; }
            assert_eq!(be32(&r.h[40..]) as usize, got.len());
            got.extend(r.data);
            if r.h[1] & 0x80 != 0 { ends += 1; }
        }
        let mut full = body[2048..].to_vec();
        full.resize(146 * 2048, 0);
        assert!(got == full && ends == 3);
        ask(&mut c, 1, 0xc0, 3, &[0x28, 0, 0, 0, 0, 147, 0, 0, 1], 2048, &[]);
        assert_eq!(recv(&mut c).unwrap().unwrap().h[3], 2); // voorbij het einde
        ask(&mut c, 0x46, 0x80, 4, &[], 0, &[]);
        assert_eq!(recv(&mut c).unwrap().unwrap().h[0], 0x26);
        assert_eq!(t.join().unwrap(), 146 * 2048);
        std::fs::remove_file(&p).unwrap();
    }
}
