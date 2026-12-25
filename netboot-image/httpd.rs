//! Kleine webserver voor de stick-server. Anders dan BusyBox httpd houdt hij verbindingen open (keep-alive):
//! de HTTP-driver van UEFI hergebruikt altijd dezelfde verbinding en GRUB liep daar op vast.
//! Gebruik: flashr-httpd <poort> <map>. Bestanden met HEAD en Range, plus scripts in /cgi-bin/.
//! Op dezelfde poort zijn de ISO's in <map>/f ook een dvd-station (iSCSI) voor WinPE en Windows Setup, tot die pc herstart.
//! flashr-httpd winpe <boot.wim> geeft de winpeshl.ini voor een eigen WinPE, flashr-httpd find <nummer> de opdrachten om de schijf aan te koppelen en te zoeken.
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Command, Stdio};
use std::time::Duration;

#[path = "../src-tauri/src/iscsi.rs"]
#[allow(dead_code)]
mod iscsi;
#[path = "../src-tauri/src/wim.rs"]
mod wim;

fn decode(p: &str) -> Option<String> {
    let (b, mut o, mut i) = (p.as_bytes(), Vec::new(), 0);
    let hex = |c: u8| (c as char).to_digit(16).map(|d| d as u8);
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2])) { o.push(h * 16 + l); i += 3; continue; }
        }
        o.push(b[i]); i += 1;
    }
    String::from_utf8(o).ok().filter(|s| !s.contains('\0') && !s.split('/').any(|x| x == ".."))
}

fn empty(c: &mut TcpStream, status: &str) -> std::io::Result<()> { write!(c, "HTTP/1.1 {status}\r\nContent-Length: 0\r\n\r\n") }

/// Script uitvoeren; de uitvoer (zonder eigen kopregels) wordt met de juiste lengte verstuurd.
fn script(c: &mut TcpStream, root: &str, path: &str, ip: &str, head: bool) -> std::io::Result<()> {
    let (name, info) = match path.split_once('/') { Some((n, r)) => (n, format!("/{r}")), None => (path, String::new()) };
    let out = Command::new(format!("{root}/cgi-bin/{name}")).env("REMOTE_ADDR", ip).env("PATH_INFO", info)
        .env("REQUEST_METHOD", if head { "HEAD" } else { "GET" }).stdin(Stdio::null()).stderr(Stdio::null()).output();
    let Ok(out) = out else { return empty(c, "404 Not Found") };
    write!(c, "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nCache-Control: no-store\r\n\r\n", out.stdout.len())?;
    if head { Ok(()) } else { c.write_all(&out.stdout) }
}

fn range(h: &str, size: u64) -> Option<(u64, u64)> {
    let (a, b) = h.trim().strip_prefix("bytes=")?.split(',').next()?.split_once('-')?;
    let last = size.checked_sub(1)?;
    let (a, b) = if a.is_empty() { (size.saturating_sub(b.parse().ok()?), last) } else { (a.parse().ok()?, b.parse().unwrap_or(last).min(last)) };
    (a <= b).then_some((a, b))
}

fn file(c: &mut TcpStream, full: &str, rng: Option<&str>, head: bool) -> std::io::Result<()> {
    let f = File::open(full).and_then(|f| f.metadata().map(|m| (f, m)));
    let Ok((mut f, m)) = f else { return empty(c, "404 Not Found") };
    if !m.is_file() { return empty(c, "404 Not Found"); }
    let size = m.len();
    let (from, len) = match rng {
        None => { write!(c, "HTTP/1.1 200 OK\r\nContent-Length: {size}\r\n")?; (0, size) }
        Some(h) => match range(h, size) {
            Some((a, b)) => { write!(c, "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {a}-{b}/{size}\r\nContent-Length: {}\r\n", b - a + 1)?; (a, b - a + 1) }
            None => return write!(c, "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{size}\r\nContent-Length: 0\r\n\r\n"),
        },
    };
    write!(c, "Content-Type: application/octet-stream\r\nAccept-Ranges: bytes\r\n\r\n")?;
    if head { return Ok(()); }
    f.seek(SeekFrom::Start(from))?;
    // Minder gelezen dan beloofd (stick eruit): verbinding verbreken, anders wacht de pc eindeloos.
    let n = std::io::copy(&mut f.take(len), c)?;
    if n == len { Ok(()) } else { Err(std::io::ErrorKind::UnexpectedEof.into()) }
}

fn client(mut c: TcpStream, root: &str) -> std::io::Result<()> {
    c.set_nodelay(true)?;
    c.set_read_timeout(Some(Duration::from_secs(300)))?;
    c.set_write_timeout(Some(Duration::from_secs(300)))?;
    let peer = c.peer_addr()?;
    let mut one = [0u8];
    if c.peek(&mut one)? == 1 && iscsi::is_login(one[0]) {
        let at = |n: usize| format!("{root}/f/{n}.iso");
        return iscsi::serve(&mut c, &|n| std::fs::metadata(at(n)).ok().map(|m| iscsi::Disc { path: at(n), size: m.len() }),
            &|| (1..).take_while(|n| std::fs::metadata(at(*n)).is_ok()).collect(), &mut |_, _| {},
            &|n, on| if on { let _ = writeln!(std::io::stderr(), "[{}]:{}: url:/f/{n}.iso", peer.ip(), peer.port()); });
    }
    let mut r = BufReader::new(c.try_clone()?);
    loop {
        let (mut first, mut rng, mut close) = (String::new(), None, false);
        for i in 0.. {
            let mut l = String::new();
            if (&mut r).take(8192).read_line(&mut l)? == 0 || !l.ends_with('\n') || i > 100 { return Ok(()); }
            let l = l.trim_end();
            if i == 0 { first = l.to_string(); close = l.ends_with("HTTP/1.0"); continue; }
            if l.is_empty() { break; }
            let Some((k, v)) = l.split_once(':') else { continue };
            if k.eq_ignore_ascii_case("range") { rng = Some(v.trim().to_string()); }
            if k.eq_ignore_ascii_case("connection") { close = v.trim().eq_ignore_ascii_case("close"); }
        }
        let mut w = first.split(' ');
        let (method, url) = (w.next().unwrap_or(""), w.next().unwrap_or(""));
        let head = method == "HEAD";
        if !head && method != "GET" { return empty(&mut c, "405 Method Not Allowed"); }
        let Some(path) = decode(url.split('?').next().unwrap_or("")) else { return empty(&mut c, "404 Not Found") };
        let path = path.trim_start_matches('/');
        let _ = writeln!(std::io::stderr(), "[{}]:{}: url:/{path}", peer.ip(), peer.port());
        if let Some(n) = path.strip_prefix("w/").and_then(|p| p.strip_suffix("/nodisc")).and_then(|n| n.parse::<usize>().ok()) {
            // Zelf aankoppelen lukte daar niet: de volgende start van deze ISO doet het via iPXE
            let f = format!("{root}/boot/{n}.ipxe");
            if let Ok(t) = std::fs::read_to_string(&f) { let _ = std::fs::write(&f, t.replace("#slow ", "")); }
            empty(&mut c, "200 OK")?; if close { return Ok(()); } continue;
        }
        match path.strip_prefix("cgi-bin/") {
            Some(s) => script(&mut c, root, s, &peer.ip().to_string(), head)?,
            None => file(&mut c, &format!("{root}/{path}"), rng.as_deref(), head)?,
        }
        if close { return Ok(()); }
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a[1].as_str() {
        "find" => return print!("{}", iscsi::find_cmd("@SRV@", 80, &a[2])),
        "winpe" => {
            let own = File::open(&a[2]).ok().and_then(|f| { let n = f.metadata().ok()?.len(); wim::Wim::open(f, vec![(0, n)]) }).and_then(|mut w| Some((w.file("Windows/System32/winpeshl.ini").ok()?, wim::old32(&mut w))));
            let Some((own, old)) = own else { std::process::exit(1) };
            print!("{}", wim::shell_with(own.as_deref(), "flashr.cmd"));
            if old { let _ = std::io::stdout().flush(); std::process::exit(32) }
            return;
        }
        _ => {}
    }
    let l = TcpListener::bind(format!("0.0.0.0:{}", a[1])).expect("port in use");
    for c in l.incoming().flatten() {
        let root = a[2].clone();
        let _ = std::thread::Builder::new().spawn(move || { let _ = client(c, &root); });
    }
}
