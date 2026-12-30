//! Netwerkkaarten: welke er zijn, en een kaart tijdelijk een eigen adres geven als er geen router is.

use std::net::{Ipv4Addr, UdpSocket};
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, Default)]
pub struct Card {
    pub name: String, pub mac: [u8; 6], pub up: bool,
    /// Echte bekabelde kaart (geen wifi, bluetooth of virtuele kaart).
    pub wired: bool,
    #[cfg_attr(not(windows), allow(dead_code))]
    pub index: u32,
    /// Adressen, met erbij of ze van een DHCP-server komen (alleen op Windows bekend).
    pub ips: Vec<(Ipv4Addr, bool)>,
}

/// Laatste getallen van de adressen die er voor de sites bij komen als deze pc zijn internet doorgeeft. Andere pc's krijgen 100 tot 200.
pub const EXTRA: std::ops::RangeInclusive<u8> = 2..=99;
fn in_extra(a: Ipv4Addr, own: Ipv4Addr) -> bool { a.octets()[..3] == own.octets()[..3] && EXTRA.contains(&a.octets()[3]) }

pub fn is_virtual(name: &str) -> bool {
    let n = name.to_lowercase();
    ["vethernet", "docker", "virbr", "virtualbox", "vmware", "br-", "veth", "tailscale", "zt", "wg", "tun", "tap", "bluetooth"].iter().any(|p| n.contains(p))
}

/// Het adres dat Flashr zelf op een kaart zette. Blijft bewaard als de server hard is afgesloten.
fn marker() -> PathBuf { if cfg!(target_os = "linux") { "/run/flashrnet-direct".into() } else { std::env::temp_dir().join("flashrnet-direct") } }
fn marked() -> Option<(String, Ipv4Addr)> {
    let t = std::fs::read_to_string(marker()).ok()?;
    let (n, ip) = t.trim().rsplit_once('|')?;
    Some((n.to_string(), ip.parse().ok()?))
}

impl Card {
    /// Gewoon adres van de router (of vast ingesteld). Geen 169.254.x.x en niet het adres dat Flashr er zelf op zette.
    pub fn ip(&self) -> Option<Ipv4Addr> {
        let own = marked().filter(|m| m.0 == self.name).map(|m| m.1);
        self.ips.iter().filter(|x| !own.is_some_and(|o| x.0 == o || !x.1 && in_extra(x.0, o))).map(|x| x.0).find(|i| !i.is_link_local() && !i.is_loopback() && !i.is_unspecified())
    }
    /// Zonder router te gebruiken: bekabeld en zonder gewoon adres.
    pub fn direct(&self) -> bool { self.wired && self.ip().is_none() }
}

#[cfg(target_os = "linux")]
pub fn cards() -> Vec<Card> {
    let read = |p: String| std::fs::read_to_string(p).unwrap_or_default().trim().to_string();
    let addrs = std::process::Command::new("ip").args(["-4", "-o", "addr", "show"]).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
    let mut v = vec![];
    for e in std::fs::read_dir("/sys/class/net").into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if name == "lo" { continue; }
        let dir = format!("/sys/class/net/{name}");
        let mut mac = [0u8; 6];
        for (i, x) in read(format!("{dir}/address")).split(':').take(6).enumerate() { mac[i] = u8::from_str_radix(x, 16).unwrap_or(0); }
        let there = |f: &str| std::path::Path::new(&format!("{dir}/{f}")).exists();
        let ips = addrs.lines().filter_map(|l| {
            let w: Vec<&str> = l.split_whitespace().collect();
            if w.len() > 3 && w[1] == name && w[2] == "inet" { Some((w[3].split('/').next()?.parse().ok()?, false)) } else { None }
        }).collect();
        v.push(Card { up: read(format!("{dir}/carrier")) == "1", wired: read(format!("{dir}/type")) == "1" && there("device") && !there("wireless") && !there("phy80211") && !is_virtual(&name), name, mac, index: 0, ips });
    }
    v.sort_by(|a, b| a.name.cmp(&b.name));
    v
}

#[cfg(windows)]
pub fn cards() -> Vec<Card> {
    use windows_sys::Win32::NetworkManagement::IpHelper::*;
    use windows_sys::Win32::Networking::WinSock::{AF_INET, SOCKADDR_IN};
    let mut size = 32 * 1024u32;
    for _ in 0..4 {
        let mut buf = vec![0u64; size as usize / 8 + 1];
        let first = buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH;
        // SAFETY: buf is groot genoeg (size) en leeft zolang we de lijst lezen
        let r = unsafe { GetAdaptersAddresses(AF_INET as u32, GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER, std::ptr::null(), first, &mut size) };
        if r == 111 { continue; } // te klein: size is nu de juiste maat
        if r != 0 { return vec![]; }
        let mut v = vec![];
        let mut p = first as *const IP_ADAPTER_ADDRESSES_LH;
        while !p.is_null() {
            let a = unsafe { &*p };
            p = a.Next;
            if a.IfType == 24 { continue; }
            let name = unsafe { let mut n = 0; while *a.FriendlyName.add(n) != 0 { n += 1; } String::from_utf16_lossy(std::slice::from_raw_parts(a.FriendlyName, n)) };
            let mut mac = [0u8; 6];
            mac.copy_from_slice(&a.PhysicalAddress[..6]);
            let mut ips = vec![];
            let mut u = a.FirstUnicastAddress as *const IP_ADAPTER_UNICAST_ADDRESS_LH;
            while !u.is_null() {
                let x = unsafe { &*u };
                u = x.Next;
                if x.Address.lpSockaddr.is_null() || unsafe { (*x.Address.lpSockaddr).sa_family } != AF_INET { continue; }
                let raw = unsafe { (*(x.Address.lpSockaddr as *const SOCKADDR_IN)).sin_addr.S_un.S_addr };
                ips.push((Ipv4Addr::from(raw.to_ne_bytes()), x.PrefixOrigin == 3));
            }
            v.push(Card { up: a.OperStatus == 1, wired: a.IfType == 6 && !is_virtual(&name), index: unsafe { a.Anonymous1.Anonymous.IfIndex }, name, mac, ips });
        }
        return v;
    }
    vec![]
}
#[cfg(not(any(windows, target_os = "linux")))]
pub fn cards() -> Vec<Card> { vec![] }

/// MAC-adres bij een IP-adres in hetzelfde netwerk, uit de adrestabel van het systeem.
#[cfg(target_os = "linux")]
pub fn neighbour(ip: Ipv4Addr) -> Option<[u8; 6]> { neighbour_in(&std::fs::read_to_string("/proc/net/arp").ok()?, ip) }
#[cfg(any(target_os = "linux", test))]
fn neighbour_in(table: &str, ip: Ipv4Addr) -> Option<[u8; 6]> {
    let ip = ip.to_string();
    let l = table.lines().map(|l| l.split_whitespace().collect::<Vec<_>>()).find(|c| c.len() >= 4 && c[0] == ip && c[2] != "0x0")?;
    let v: Vec<u8> = l[3].split(':').filter_map(|x| u8::from_str_radix(x, 16).ok()).collect();
    <[u8; 6]>::try_from(v).ok().filter(|m| m != &[0; 6])
}
#[cfg(windows)]
pub fn neighbour(ip: Ipv4Addr) -> Option<[u8; 6]> {
    use windows_sys::Win32::NetworkManagement::IpHelper::*;
    let mut size = 0u32;
    unsafe { GetIpNetTable(std::ptr::null_mut(), &mut size, 0); }
    // u32's: de tabel moet op 4 bytes uitgelijnd zijn. Wat ruimte erbij, want de tabel kan intussen groeien.
    size += 4096;
    let mut buf = vec![0u32; size as usize / 4 + 1];
    if unsafe { GetIpNetTable(buf.as_mut_ptr().cast(), &mut size, 0) } != 0 { return None; }
    let want = u32::from_ne_bytes(ip.octets());
    // Per regel 24 bytes: kaart, lengte van het MAC-adres, MAC-adres (8), IP-adres, soort (2 = verlopen)
    buf[1..].chunks_exact(6).take(buf[0] as usize).find(|r| r[4] == want && r[1] == 6 && r[5] != 2).map(|r| { let (a, b) = (r[2].to_ne_bytes(), r[3].to_ne_bytes()); [a[0], a[1], a[2], a[3], b[0], b[1]] }).filter(|m| m != &[0; 6])
}
#[cfg(not(any(windows, target_os = "linux")))]
pub fn neighbour(_: Ipv4Addr) -> Option<[u8; 6]> { None }

pub fn card(name: &str) -> Option<Card> { cards().into_iter().find(|c| c.name == name) }

/// Eigen adres voor deze pc, in een reeks die nog op geen enkele kaart voorkomt.
pub fn free_net(all: &[Card]) -> Ipv4Addr {
    for n in [[10, 42, 0], [10, 43, 7], [172, 29, 42], [192, 168, 242]] {
        if !all.iter().flat_map(|c| &c.ips).any(|(i, _)| i.octets()[..3] == n) { return Ipv4Addr::new(n[0], n[1], n[2], 1); }
    }
    Ipv4Addr::new(10, 44, 9, 1)
}

fn run(c: &str, a: &[&str]) -> bool { output(c, a).is_some() }
fn output(c: &str, a: &[&str]) -> Option<String> {
    let mut p = std::process::Command::new(c);
    p.args(a).env("LC_ALL", "C");
    #[cfg(windows)]
    { use std::os::windows::process::CommandExt; p.creation_flags(crate::util::CREATE_NO_WINDOW); }
    let o = p.output().ok()?;
    if o.status.success() { Some(String::from_utf8_lossy(&o.stdout).trim().to_string()) } else { None }
}

/// Een kaart zolang de server draait een eigen adres geven. Weg bij drop, en in elk geval na opnieuw opstarten van de pc.
pub struct OwnAddress { name: String, ip: Ipv4Addr, #[cfg(target_os = "linux")] extra: std::cell::Cell<bool> }
impl OwnAddress {
    pub fn set(c: &Card, ip: Ipv4Addr) -> Result<OwnAddress, String> {
        clean_up();
        let _ = std::fs::write(marker(), format!("{}|{ip}", c.name));
        // NetworkManager blijft anders om een router vragen en haalt ons adres steeds weg
        let nm = cfg!(target_os = "linux") && output("nmcli", &["-g", "GENERAL.STATE", "device", "show", &c.name]).is_some_and(|s| !s.starts_with("10")) && run("nmcli", &["device", "set", &c.name, "managed", "no"]);
        if nm { let _ = std::fs::write(marker().with_extension("nm"), &c.name); std::thread::sleep(Duration::from_millis(400)); }
        let o = OwnAddress { name: c.name.clone(), ip, #[cfg(target_os = "linux")] extra: false.into() };
        o.keep(false);
        if cfg!(windows) && !card(&c.name).is_some_and(|c| c.ips.iter().any(|x| x.0 == ip)) && c.up {
            return Err(format!("Could not give network card {} an address.", c.name));
        }
        Ok(o)
    }
    /// Adres (weer) zetten als het er niet is. `extra`: ook de adressen voor de sites (zie `EXTRA`).
    pub fn keep(&self, extra: bool) {
        let Some(c) = card(&self.name) else { return };
        if c.ips.iter().any(|x| x.0 == self.ip) { if extra { self.add_extra(&c); } return; }
        #[cfg(target_os = "linux")]
        self.extra.set(false);
        #[cfg(target_os = "linux")]
        {
            run("ip", &["link", "set", &self.name, "up"]);
            run("ip", &["addr", "add", &format!("{}/24", self.ip), "broadcast", "+", "dev", &self.name]);
        }
        #[cfg(windows)]
        {
            // store=active: niets blijvends, en DHCP blijft aan zodat een echte router meteen opvalt
            let i = c.index.to_string();
            run("netsh", &["interface", "ipv4", "set", "interface", &i, "dhcpstaticipcoexistence=enabled", "dadtransmits=0", "store=active"]);
            run("netsh", &["interface", "ipv4", "add", "address", &i, &self.ip.to_string(), "255.255.255.0", "store=active"]);
        }
    }
    #[cfg(target_os = "linux")]
    fn add_extra(&self, _: &Card) {
        if self.extra.replace(true) { return; }
        for r in extra_ranges(self.ip) { run("ip", &["route", "replace", "local", &r, "dev", &self.name]); }
    }
    #[cfg(windows)]
    fn add_extra(&self, c: &Card) {
        use windows_sys::Win32::NetworkManagement::IpHelper::*;
        for n in EXTRA {
            let a = extra_address(self.ip, n);
            if c.ips.iter().any(|x| x.0 == a) { continue; }
            let mut r = extra_row(c.index, a);
            // Nooit het afzenderadres van deze pc, en niet wachten of een ander het al heeft
            r.SkipAsSource = true; r.OnLinkPrefixLength = 24; r.DadState = 4;
            // SAFETY: r is helemaal ingevuld en leeft tijdens de aanroep. Zo'n adres is weg na opnieuw opstarten.
            unsafe { CreateUnicastIpAddressEntry(&r); }
        }
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    fn add_extra(&self, _: &Card) {}
}

pub fn extra_address(ip: Ipv4Addr, n: u8) -> Ipv4Addr { let mut o = ip.octets(); o[3] = n; o.into() }

/// `EXTRA` in zo weinig mogelijk reeksen. Linux neemt een hele reeks in één keer aan, zonder losse adressen op de kaart.
#[cfg(any(target_os = "linux", test))]
fn extra_ranges(ip: Ipv4Addr) -> Vec<String> {
    let (mut n, end, mut v) = (*EXTRA.start() as u32, *EXTRA.end() as u32 + 1, vec![]);
    while n < end {
        let mut size = 1 << n.trailing_zeros();
        while n + size > end { size /= 2; }
        v.push(format!("{}/{}", extra_address(ip, n as u8), 32 - size.trailing_zeros()));
        n += size;
    }
    v
}

#[cfg(windows)]
fn extra_row(index: u32, a: Ipv4Addr) -> windows_sys::Win32::NetworkManagement::IpHelper::MIB_UNICASTIPADDRESS_ROW {
    use windows_sys::Win32::{NetworkManagement::IpHelper::InitializeUnicastIpAddressEntry, Networking::WinSock::AF_INET};
    // SAFETY: een rij van alleen getallen, die Windows zelf eerst met de standaardwaarden vult
    unsafe {
        let mut r = std::mem::zeroed();
        InitializeUnicastIpAddressEntry(&mut r);
        r.InterfaceIndex = index;
        r.Address.Ipv4.sin_family = AF_INET;
        r.Address.Ipv4.sin_addr.S_un.S_addr = u32::from_ne_bytes(a.octets());
        r
    }
}
impl Drop for OwnAddress { fn drop(&mut self) { clean_up(); } }

/// Ons adres weghalen, ook als de vorige keer hard is afgesloten.
pub fn clean_up() {
    let Some((name, ip)) = marked() else { return };
    #[cfg(target_os = "linux")]
    {
        for r in extra_ranges(ip) { run("ip", &["route", "del", "local", &r, "dev", &name]); }
        run("ip", &["addr", "del", &format!("{ip}/24"), "dev", &name]);
        let nm = marker().with_extension("nm");
        if nm.exists() { run("nmcli", &["device", "set", &name, "managed", "yes"]); let _ = std::fs::remove_file(nm); }
    }
    #[cfg(windows)]
    if let Some(c) = card(&name) {
        for (a, _) in c.ips.iter().filter(|x| !x.1 && in_extra(x.0, ip)) { unsafe { windows_sys::Win32::NetworkManagement::IpHelper::DeleteUnicastIpAddressEntry(&extra_row(c.index, *a)); } }
        let i = c.index.to_string();
        run("netsh", &["interface", "ipv4", "delete", "address", &i, &ip.to_string(), "store=active"]);
        run("netsh", &["interface", "ipv4", "set", "interface", &i, "dhcpstaticipcoexistence=disabled", "dadtransmits=3", "store=active"]);
    }
    let _ = (ip, std::fs::remove_file(marker()));
}

/// Luistert op één poort van één netwerkkaart.
/// Windows: met de firewall aan komen broadcasts niet binnen op een socket die aan het adres van de kaart vastzit. Daarom luistert
/// die op alle adressen en gooit alles weg wat niet via deze kaart kwam; antwoorden gaan ook altijd via deze kaart.
pub struct Port {
    sk: UdpSocket,
    #[cfg(windows)] ip: Ipv4Addr,
    #[cfg(windows)] index: u32,
    #[cfg(windows)] recv: windows_sys::Win32::Networking::WinSock::LPFN_WSARECVMSG,
}

#[cfg(not(windows))]
impl Port {
    pub fn open(ip: Ipv4Addr, port: u16, card: Option<&str>) -> std::io::Result<Port> {
        let sk = plain(port)?;
        // Linux: op 0.0.0.0 luisteren (anders geen broadcasts), vastgezet op de gekozen netwerkkaart.
        #[cfg(target_os = "linux")]
        if let Some(i) = card { let _ = sk.bind_device(Some(i.as_bytes())); }
        let _ = (ip, card);
        sk.bind(&std::net::SocketAddr::from(([0, 0, 0, 0], port)).into())?;
        Ok(Port { sk: sk.into() })
    }
    pub fn recv_from(&self, b: &mut [u8]) -> std::io::Result<(usize, std::net::SocketAddr)> { self.sk.recv_from(b) }
    pub fn send_to(&self, b: &[u8], to: std::net::SocketAddr) -> std::io::Result<usize> { self.sk.send_to(b, to) }
}

fn plain(_port: u16) -> std::io::Result<socket2::Socket> {
    use socket2::{Domain, Protocol, Socket, Type};
    let sk = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    sk.set_reuse_address(true)?;
    sk.set_broadcast(true)?;
    sk.set_read_timeout(Some(Duration::from_millis(500)))?;
    Ok(sk)
}

#[cfg(windows)]
impl Port {
    pub fn open(ip: Ipv4Addr, port: u16, _card: Option<&str>) -> std::io::Result<Port> {
        use std::os::windows::io::AsRawSocket;
        use windows_sys::Win32::Networking::WinSock::*;
        // Het adres moet er al zijn, anders kunnen antwoorden niet weg
        let index = cards().iter().find(|c| c.ips.iter().any(|x| x.0 == ip)).map(|c| c.index).ok_or(std::io::ErrorKind::AddrNotAvailable)?;
        let sk = plain(port)?;
        let raw = sk.as_raw_socket() as SOCKET;
        let on = 1u32;
        let mut recv: LPFN_WSARECVMSG = None;
        let mut n = 0u32;
        // SAFETY: gewone Winsock-aanroepen; alle verwijzingen blijven geldig tijdens de aanroep
        unsafe {
            if setsockopt(raw, IPPROTO_IP, IP_PKTINFO, &on as *const u32 as *const u8, 4) != 0 { return Err(std::io::Error::last_os_error()); }
            if WSAIoctl(raw, SIO_GET_EXTENSION_FUNCTION_POINTER, &WSAID_WSARECVMSG as *const _ as *const _, 16,
                &mut recv as *mut _ as *mut _, std::mem::size_of::<LPFN_WSARECVMSG>() as u32, &mut n, std::ptr::null_mut(), None) != 0 { return Err(std::io::Error::last_os_error()); }
        }
        sk.bind(&std::net::SocketAddr::from(([0, 0, 0, 0], port)).into())?;
        Ok(Port { sk: sk.into(), ip, index, recv })
    }
    pub fn recv_from(&self, b: &mut [u8]) -> std::io::Result<(usize, std::net::SocketAddr)> {
        use std::os::windows::io::AsRawSocket;
        use windows_sys::Win32::Networking::WinSock::*;
        let Some(recv) = self.recv else { return Err(std::io::ErrorKind::Unsupported.into()) };
        let until = Instant::now() + Duration::from_millis(500);
        loop {
            let mut from: SOCKADDR_IN = unsafe { std::mem::zeroed() };
            let mut ctl = [0u64; 16];
            let mut buf = WSABUF { len: b.len() as u32, buf: b.as_mut_ptr() };
            let mut m = WSAMSG { name: &mut from as *mut _ as *mut SOCKADDR, namelen: std::mem::size_of::<SOCKADDR_IN>() as i32, lpBuffers: &mut buf, dwBufferCount: 1,
                Control: WSABUF { len: 128, buf: ctl.as_mut_ptr() as *mut u8 }, dwFlags: 0 };
            let mut n = 0u32;
            // SAFETY: m wijst naar buffers die hierboven staan en tot na de aanroep blijven bestaan
            if unsafe { recv(self.sk.as_raw_socket() as SOCKET, &mut m, &mut n, std::ptr::null_mut(), None) } != 0 { return Err(std::io::Error::last_os_error()); }
            // Eén bericht erbij: CMSGHDR (16 bytes op 64-bits) met daarna IN_PKTINFO (adres, kaart)
            let hdr = unsafe { std::ptr::read(ctl.as_ptr() as *const CMSGHDR) };
            let at = std::mem::size_of::<CMSGHDR>();
            let index = if m.Control.len as usize >= at + 8 && hdr.cmsg_level == IPPROTO_IP && hdr.cmsg_type == IP_PKTINFO {
                unsafe { std::ptr::read_unaligned((ctl.as_ptr() as *const u8).add(at) as *const IN_PKTINFO) }.ipi_ifindex } else { 0 };
            if index == self.index {
                let a = Ipv4Addr::from(unsafe { from.sin_addr.S_un.S_addr }.to_ne_bytes());
                return Ok((n as usize, (a, u16::from_be(from.sin_port)).into()));
            }
            if Instant::now() > until { return Err(std::io::ErrorKind::TimedOut.into()); }
        }
    }
    pub fn send_to(&self, b: &[u8], to: std::net::SocketAddr) -> std::io::Result<usize> {
        use std::os::windows::io::AsRawSocket;
        use windows_sys::Win32::Networking::WinSock::*;
        let std::net::SocketAddr::V4(t) = to else { return Err(std::io::ErrorKind::Unsupported.into()) };
        let addr = |i: &Ipv4Addr| IN_ADDR { S_un: IN_ADDR_0 { S_addr: u32::from_ne_bytes(i.octets()) } };
        let mut name = SOCKADDR_IN { sin_family: AF_INET, sin_port: t.port().to_be(), sin_addr: addr(t.ip()), sin_zero: [0; 8] };
        let at = std::mem::size_of::<CMSGHDR>();
        let mut ctl = [0u64; 4];
        // SAFETY: ctl is 32 bytes: ruimte voor CMSGHDR (16) en IN_PKTINFO (8)
        unsafe {
            std::ptr::write(ctl.as_mut_ptr() as *mut CMSGHDR, CMSGHDR { cmsg_len: at + 8, cmsg_level: IPPROTO_IP, cmsg_type: IP_PKTINFO });
            std::ptr::write_unaligned((ctl.as_mut_ptr() as *mut u8).add(at) as *mut IN_PKTINFO, IN_PKTINFO { ipi_addr: addr(&self.ip), ipi_ifindex: self.index });
        }
        let mut buf = WSABUF { len: b.len() as u32, buf: b.as_ptr() as *mut u8 };
        let m = WSAMSG { name: &mut name as *mut _ as *mut SOCKADDR, namelen: std::mem::size_of::<SOCKADDR_IN>() as i32, lpBuffers: &mut buf, dwBufferCount: 1,
            Control: WSABUF { len: (at + 8) as u32, buf: ctl.as_mut_ptr() as *mut u8 }, dwFlags: 0 };
        let mut n = 0u32;
        // SAFETY: alles waar m naar wijst bestaat tot na de aanroep
        if unsafe { WSASendMsg(self.sk.as_raw_socket() as SOCKET, &m, 0, &mut n, std::ptr::null_mut(), None) } != 0 { return Err(std::io::Error::last_os_error()); }
        Ok(n as usize)
    }
}

/// Vraagt op deze kaart om een adres. Some(server) = er is al een router; None = niemand antwoordde.
pub fn find_dhcp(c: &Card, ip: Ipv4Addr) -> std::io::Result<Option<Ipv4Addr>> {
    use socket2::{Domain, Protocol, Socket, Type};
    let sk = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    sk.set_reuse_address(true)?;
    sk.set_broadcast(true)?;
    #[cfg(target_os = "linux")]
    { sk.bind_device(Some(c.name.as_bytes()))?; sk.bind(&std::net::SocketAddr::from(([0, 0, 0, 0], 68)).into())?; }
    #[cfg(not(target_os = "linux"))]
    sk.bind(&std::net::SocketAddr::from((ip, 68)).into())?;
    let sk: UdpSocket = sk.into();
    sk.set_read_timeout(Some(Duration::from_millis(250)))?;
    let id = [0x46, 0x4c, c.mac[4], c.mac[5]];
    let mut q = vec![0u8; 240];
    q[..3].copy_from_slice(&[1, 1, 6]); q[4..8].copy_from_slice(&id); q[10] = 0x80; q[28..34].copy_from_slice(&c.mac);
    q[236..].copy_from_slice(&[99, 130, 83, 99]);
    q.extend_from_slice(&[53, 1, 1, 55, 2, 1, 3, 255]);
    q.resize(300, 0);
    let mut b = [0u8; 1500];
    for _ in 0..2 {
        sk.send_to(&q, (Ipv4Addr::BROADCAST, 67))?;
        let t = Instant::now();
        while t.elapsed() < Duration::from_millis(1300) {
            let Ok((n, from)) = sk.recv_from(&mut b) else { continue };
            // Een echt aanbod heeft een adres; een PXE-server naast de router niet
            if n >= 240 && b[0] == 2 && b[4..8] == id && b[16..20] != [0; 4] {
                if let std::net::IpAddr::V4(f) = from.ip() { if f != ip { return Ok(Some(f)); } }
            }
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_the_mac_address() {
        let t = "IP address       HW type     Flags       HW address            Mask     Device\n192.168.1.5      0x1         0x2         a4:bb:6d:11:c0:3f     *        eth0\n192.168.1.6      0x1         0x0         00:00:00:00:00:00     *        eth0\n";
        assert_eq!(neighbour_in(t, Ipv4Addr::new(192, 168, 1, 5)), Some([0xa4, 0xbb, 0x6d, 0x11, 0xc0, 0x3f]));
        assert_eq!(neighbour_in(t, Ipv4Addr::new(192, 168, 1, 6)), None);
        assert_eq!(neighbour_in(t, Ipv4Addr::new(192, 168, 1, 7)), None);
    }
    #[test]
    fn own_range_is_not_in_use() {
        let c = |a: [u8; 4]| Card { ips: vec![(a.into(), false)], ..Default::default() };
        assert_eq!(free_net(&[c([192, 168, 1, 5])]), Ipv4Addr::new(10, 42, 0, 1));
        assert_eq!(free_net(&[c([10, 42, 0, 1])]), Ipv4Addr::new(10, 43, 7, 1));
    }
    #[test]
    fn extra_addresses_in_ranges() {
        assert_eq!(extra_ranges(Ipv4Addr::new(10, 42, 0, 1)), ["10.42.0.2/31", "10.42.0.4/30", "10.42.0.8/29", "10.42.0.16/28", "10.42.0.32/27", "10.42.0.64/27", "10.42.0.96/30"]);
    }
    #[test]
    fn only_a_cable_without_router_is_direct() {
        let c = |wired, a: [u8; 4]| Card { name: "test".into(), wired, ips: vec![(a.into(), false)], ..Default::default() };
        assert!(c(true, [169, 254, 3, 4]).direct());
        assert!(!c(true, [192, 168, 1, 5]).direct());
        assert!(!c(false, [169, 254, 3, 4]).direct());
    }
}
