//! Internet doorgeven aan een pc die met een losse kabel aan deze pc zit. Zonder NAT en zonder iets aan Windows of Linux te
//! veranderen: op elke vraag naar een naam (DNS) antwoordt deze pc met zijn eigen adres. De verbinding komt dan hier binnen, en
//! het begin ervan noemt de echte site (HTTP: Host, HTTPS: de naam uit de TLS-begroeting). Daarna gaan de bytes ongelezen door.
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, Shutdown, SocketAddr, TcpStream, ToSocketAddrs};
use std::time::Duration;

/// Hiermee kijkt Windows of er internet is; dat wil het echte adres zien.
const REAL: [&str; 1] = ["dns.msftncsi.com"];

/// Naam en soort uit een DNS-vraag, en waar de vraag ophoudt.
fn question(q: &[u8]) -> Option<(String, u16, usize)> {
    if q.len() < 17 || q[2] & 0x80 != 0 || q[4..6] != [0, 1] { return None; }
    let (mut i, mut name) = (12, String::new());
    loop {
        let n = *q.get(i)? as usize; i += 1;
        if n == 0 { break; }
        if n > 63 { return None; }
        let part = q.get(i..i + n)?;
        if !part.iter().all(|c| c.is_ascii_alphanumeric() || b"-_".contains(c)) { return None; }
        if !name.is_empty() { name.push('.'); }
        name.push_str(std::str::from_utf8(part).ok()?);
        i += n;
    }
    let t = q.get(i..i + 4)?;
    Some((name.to_ascii_lowercase(), u16::from_be_bytes([t[0], t[1]]), i + 4))
}

/// Antwoord op een DNS-vraag. `find`: de adressen die deze pc zelf voor een naam vindt.
pub fn dns(q: &[u8], me: Ipv4Addr, find: impl Fn(&str) -> Vec<IpAddr>) -> Option<Vec<u8>> {
    let (name, kind, end) = question(q)?;
    let found = if kind == 1 || kind == 28 { find(&name) } else { vec![] };
    let known = !(kind == 1 || kind == 28) || !found.is_empty();
    let mut r = q[..end].to_vec();
    r[2] = 0x84 | (q[2] & 1); r[3] = if known { 0x80 } else { 0x83 };
    r[6..12].fill(0);
    if kind == 1 && known {
        let real = found.iter().find_map(|a| if let IpAddr::V4(a) = a { Some(*a) } else { None });
        let a = if REAL.contains(&name.as_str()) { real? } else { me };
        r[7] = 1;
        r.extend_from_slice(&[0xc0, 12, 0, 1, 0, 1, 0, 0, 0, 60, 0, 4]); r.extend_from_slice(&a.octets());
    }
    Some(r)
}

/// Wat een pc met deze naam bedoelt, of niets als de naam niet bestaat.
pub fn lookup(name: &str) -> Vec<IpAddr> {
    // Namen zonder punt horen bij het eigen netwerk; "wpad" zou elke pc een proxy laten zoeken
    if !name.contains('.') || name.starts_with("wpad.") { return vec![]; }
    (name, 0).to_socket_addrs().map(|l| l.map(|a| a.ip()).collect()).unwrap_or_default()
}

enum Said { More, No, Host(String) }

/// Naam van de site uit de TLS-begroeting (SNI).
fn tls_name(b: &[u8]) -> Said {
    // De begroeting kan over meerdere stukken (records) verdeeld zijn
    let mut h = vec![]; let mut i = 0;
    loop {
        if b.len() < i + 5 { return if b.first().is_some_and(|c| *c != 22) { Said::No } else { Said::More }; }
        if b[i] != 22 { return Said::No; }
        let n = u16::from_be_bytes([b[i + 3], b[i + 4]]) as usize;
        h.extend_from_slice(&b[i + 5..(i + 5 + n).min(b.len())]);
        if h.len() >= 4 {
            if h[0] != 1 { return Said::No; }
            let all = 4 + u32::from_be_bytes([0, h[1], h[2], h[3]]) as usize;
            if h.len() >= all { h.truncate(all); break; }
        }
        if b.len() < i + 5 + n { return Said::More; }
        i += 5 + n;
    }
    let get = || -> Option<String> {
        let two = |i: usize| h.get(i..i + 2).map(|x| u16::from_be_bytes([x[0], x[1]]) as usize);
        let mut i = 4 + 2 + 32;
        i += 1 + *h.get(i)? as usize; i += 2 + two(i)?; i += 1 + *h.get(i)? as usize; i += 2;
        while let (Some(kind), Some(n)) = (two(i), two(i + 2)) {
            if kind == 0 { let l = two(i + 7)?; return String::from_utf8(h.get(i + 9..i + 9 + l)?.to_vec()).ok(); }
            i += 4 + n;
        }
        None
    };
    get().map_or(Said::No, Said::Host)
}

/// Naam van de site uit de kop van een gewoon webverzoek.
fn http_name(b: &[u8]) -> Said {
    let end = b.windows(4).position(|w| w == b"\r\n\r\n");
    let t = String::from_utf8_lossy(&b[..end.unwrap_or(b.len())]);
    for l in t.split("\r\n").skip(1) {
        if let Some((k, v)) = l.split_once(':') { if k.eq_ignore_ascii_case("host") && (end.is_some() || t.contains(&format!("{l}\r\n"))) { return Said::Host(v.trim().to_string()); } }
    }
    if end.is_some() { Said::No } else { Said::More }
}

/// Mag een pc aan de kabel hierheen? Niet naar deze pc zelf.
fn outside(a: IpAddr, me: Ipv4Addr) -> bool {
    match a {
        IpAddr::V4(a) => !(a == me || a.is_loopback() || a.is_unspecified() || a.is_link_local() || a.is_broadcast() || a.is_multicast()),
        IpAddr::V6(a) => !(a.is_loopback() || a.is_unspecified() || a.is_multicast() || a.to_ipv4_mapped().is_some()),
    }
}

/// Eén verbinding van een pc doorgeven. Geeft de naam van de site terug, of niets als het niet kon. `on`: elke hoeveelheid bytes
/// die naar de pc gaat; geeft die false, dan stopt de verbinding.
pub fn pass(mut c: TcpStream, port: u16, me: Ipv4Addr, start: impl Fn(&str), on: impl Fn(u64) -> bool) -> Option<String> {
    c.set_read_timeout(Some(Duration::from_secs(15))).ok()?;
    let (mut first, mut b) = (vec![], [0u8; 16384]);
    let host = loop {
        let n = c.read(&mut b).ok()?;
        if n == 0 || first.len() > 65536 { return None; }
        first.extend_from_slice(&b[..n]);
        match if port == 443 { tls_name(&first) } else { http_name(&first) } { Said::More => {}, Said::No => return None, Said::Host(h) => break h }
    };
    let host = host.split(':').next().unwrap_or_default().trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() || !host.bytes().all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c)) { return None; }
    let to: Vec<SocketAddr> = (host.as_str(), port).to_socket_addrs().ok()?.filter(|a| outside(a.ip(), me)).collect();
    let mut up = to.iter().take(4).find_map(|a| TcpStream::connect_timeout(a, Duration::from_secs(8)).ok())?;
    start(&host);
    up.write_all(&first).ok()?;
    let _ = (c.set_nodelay(true), up.set_nodelay(true));
    // Een download kan lang stil zijn, maar een verbinding zonder iemand eraan moet wel een keer weg
    let quiet = Some(Duration::from_secs(600));
    let _ = (c.set_read_timeout(quiet), up.set_read_timeout(quiet), c.set_write_timeout(quiet), up.set_write_timeout(quiet));
    let (mut c2, mut up2) = (c.try_clone().ok()?, up.try_clone().ok()?);
    std::thread::scope(|s| {
        s.spawn(move || { let mut b = [0u8; 16384]; while let Ok(n) = c2.read(&mut b) { if n == 0 || up2.write_all(&b[..n]).is_err() { break; } } let _ = up2.shutdown(Shutdown::Write); });
        let mut b = vec![0u8; 65536];
        while let Ok(n) = up.read(&mut b) { if n == 0 || c.write_all(&b[..n]).is_err() || !on(n as u64) { break; } }
        let _ = (c.shutdown(Shutdown::Both), up.shutdown(Shutdown::Both));
    });
    Some(host)
}

#[cfg(test)]
mod tests {
    use super::*;
    const ME: Ipv4Addr = Ipv4Addr::new(10, 42, 0, 1);
    fn ask(name: &str, kind: u8) -> Vec<u8> {
        let mut q = vec![7, 7, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0];
        for p in name.split('.') { q.push(p.len() as u8); q.extend_from_slice(p.as_bytes()); }
        q.extend_from_slice(&[0, 0, kind, 0, 1]); q
    }

    #[test]
    fn answers_names_with_its_own_address() {
        let some = |_: &str| vec![IpAddr::from([1, 2, 3, 4])];
        let r = dns(&ask("dl.delivery.mp.microsoft.com", 1), ME, some).unwrap();
        assert_eq!((&r[..2], r[3], r[7], &r[r.len() - 4..]), (&[7u8, 7][..], 0x80, 1, &[10u8, 42, 0, 1][..]));
        assert_eq!(dns(&ask("dns.msftncsi.com", 1), ME, some).unwrap().last(), Some(&4));
        // Geen IPv6-adres, wel een geldig antwoord; en een naam die niet bestaat, bestaat hier ook niet
        let r = dns(&ask("a.nl", 28), ME, some).unwrap(); assert_eq!((r[3], r[7]), (0x80, 0));
        let r = dns(&ask("a.nl", 1), ME, |_| vec![]).unwrap(); assert_eq!((r[3], r[7]), (0x83, 0));
        for bad in [&b""[..], &[0; 12], &[0, 0, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 60, 1, 2, 3, 4, 5, 6]] { assert!(dns(bad, ME, some).is_none()); }
    }

    #[test]
    fn reads_the_name_of_the_site() {
        let is = |s: Said, n: &str| matches!(s, Said::Host(h) if h == n);
        assert!(is(http_name(b"HEAD /x HTTP/1.1\r\nUser-Agent: a\r\nhost: dl.x.com:80\r\n\r\n"), "dl.x.com:80"));
        assert!(matches!(http_name(b"GET / HTTP/1.1\r\nHost: dl.x"), Said::More) && matches!(http_name(b"GET / HTTP/1.0\r\n\r\n"), Said::No));
        let name = b"www.powershellgallery.com";
        let mut sni = vec![0, 0]; for n in [name.len() + 5, name.len() + 3] { sni.extend_from_slice(&(n as u16).to_be_bytes()); }
        sni.push(0); sni.extend_from_slice(&(name.len() as u16).to_be_bytes()); sni.extend_from_slice(name);
        let mut ext = vec![0, 10, 0, 2, 0, 0]; ext.extend_from_slice(&sni);
        let mut h = vec![3, 3]; h.extend_from_slice(&[9; 32]); h.extend_from_slice(&[2, 1, 1, 0, 2, 19, 1, 1, 0]); h.extend_from_slice(&(ext.len() as u16).to_be_bytes()); h.extend_from_slice(&ext);
        let mut hs = vec![1, 0, 0, h.len() as u8]; hs.extend_from_slice(&h);
        let rec = |b: &[u8]| { let mut r = vec![22, 3, 1, 0, b.len() as u8]; r.extend_from_slice(b); r };
        let whole = rec(&hs); assert!(is(tls_name(&whole), "www.powershellgallery.com"));
        let two = [rec(&hs[..50]), rec(&hs[50..])].concat(); assert!(is(tls_name(&two), "www.powershellgallery.com"));
        for n in 0..two.len() { assert!(matches!(tls_name(&two[..n]), Said::More), "{n}"); }
        assert!(matches!(tls_name(b"SSH-2.0"), Said::No));
    }

    #[test]
    fn never_reaches_this_pc() {
        for a in ["127.0.0.1", "10.42.0.1", "0.0.0.0", "169.254.169.254", "::1", "::ffff:127.0.0.1"] { assert!(!outside(a.parse().unwrap(), ME), "{a}"); }
        assert!(outside("192.168.1.10".parse().unwrap(), ME));
    }
}
