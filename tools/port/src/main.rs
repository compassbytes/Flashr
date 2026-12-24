#![allow(dead_code)]
#[path = "../../../src-tauri/src/netcard.rs"]
mod netcard;
mod util { pub const CREATE_NO_WINDOW: u32 = 0x0800_0000; }
use std::{net::*, time::*};
fn say(who: &str, n: usize, b: &[u8], from: SocketAddr) { println!("{who}: {n} bytes {from} type {} mac {:02x?}", b.get(242).unwrap_or(&0), &b[28..34]); }
fn main() {
    let secs: u64 = std::env::args().nth(1).unwrap().parse().unwrap();
    let ip = Ipv4Addr::new(10, 42, 0, 1);
    for c in netcard::cards() { println!("{c:?}"); }
    let end = Instant::now() + Duration::from_secs(secs);
    let mut t = vec![];
    for (who, a, to) in [("std any timeout", [0, 0, 0, 0], true), ("std any block", [0, 0, 0, 0], false), ("std ip timeout", ip.octets(), true)] {
        t.push(std::thread::spawn(move || {
            use socket2::*;
            let k = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP)).unwrap(); k.set_reuse_address(true).unwrap(); k.set_broadcast(true).unwrap();
            if to { k.set_read_timeout(Some(Duration::from_millis(500))).unwrap(); }
            if let Err(e) = k.bind(&SocketAddr::from((a, 67)).into()) { println!("{who}: bind {e}"); return; }
            let k: UdpSocket = k.into(); let mut b = [0u8; 1500];
            while Instant::now() < end { if let Ok((n, f)) = k.recv_from(&mut b) { say(who, n, &b, f); } }
        }));
    }
    std::thread::spawn(move || match netcard::Port::open(ip, 67, None) {
        Err(e) => println!("port: open {e}"),
        Ok(p) => { let mut b = [0u8; 1500]; let mut errs = std::collections::BTreeMap::<String, u32>::new(); let s = Instant::now(); let mut told = false;
            while Instant::now() < end { match p.recv_from(&mut b) { Ok((n, f)) => say("port", n, &b, f), Err(e) => *errs.entry(e.to_string()).or_default() += 1 }
                if !told && s.elapsed() > Duration::from_secs(secs - 3) { told = true; println!("port errors {errs:?}"); } } }
    });
    std::thread::sleep(end - Instant::now());
}
