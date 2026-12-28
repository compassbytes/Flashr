//! "Drivers" uit de catalogus: netwerkdrivers van alle grote merken, rechtstreeks uit de Microsoft Update Catalog.
//! Op de stick staan ze als één tar-bestand met een vast controlegetal (Drivers/Network). Windows Setup leest zelf de map
//! `$WinPEDriver$` in de hoofdmap van een stick, dus daar worden ze uitgepakt.

use crate::catalog::Part;
use std::io::{Cursor, Read, Write};
use std::path::{Component, Path, PathBuf};

/// Map die Windows Setup zelf doorzoekt, met daarin een eigen map: de rest is van de gebruiker.
const SETUP_DIR: &str = "$WinPEDriver$";
const OURS: &str = "Flashr";
const DONE: &str = "flashr.txt";

/// Naam in het tar-bestand: "Intel Wi-Fi 6" wordt "Intel-Wi-Fi-6.cab". Zelfde als in tools/find_drivers.py.
fn file_name(part: &str) -> String {
    let s: String = part.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let words: Vec<_> = s.split('-').filter(|w| !w.is_empty()).collect();
    format!("{}.cab", words.join("-"))
}

/// Kop van 512 bytes. Zonder datum of eigenaar, zodat het bestand bij iedereen hetzelfde is.
fn header(name: &str, size: u64) -> [u8; 512] {
    let mut h = [0u8; 512];
    let mut put = |at: usize, t: &str| h[at..at + t.len()].copy_from_slice(t.as_bytes());
    put(0, name); put(100, "0000644"); put(108, "0000000"); put(116, "0000000");
    put(124, &format!("{size:011o}")); put(136, "00000000000"); put(148, "        "); put(156, "0"); put(257, "ustar"); put(263, "00");
    let sum: u32 = h.iter().map(|b| u32::from(*b)).sum();
    h[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
    h
}

/// Zet de opgehaalde bestanden achter elkaar in één tar-bestand.
pub fn pack(parts: &[(Part, PathBuf)], to: &Path) -> Result<(), String> {
    let run = || -> std::io::Result<()> {
        let mut out = std::io::BufWriter::new(std::fs::File::create(to)?);
        for (p, file) in parts {
            let size = std::fs::metadata(file)?.len();
            out.write_all(&header(&file_name(&p.name), size))?;
            std::io::copy(&mut std::fs::File::open(file)?, &mut out)?;
            out.write_all(&vec![0; (512 - size as usize % 512) % 512])?;
        }
        out.write_all(&[0; 1024])?;
        out.flush()
    };
    run().map_err(|e| format!("The drivers could not be saved: {e}"))
}

/// Houdt `$WinPEDriver$` op de stick gelijk met wat er in Drivers/Network staat: uitpakken, vernieuwen of weghalen.
pub fn sync(root: &Path) -> Result<(), String> {
    let ours = root.join(SETUP_DIR).join(OURS);
    let tar = std::fs::read_dir(root.join("Drivers/Network")).ok().into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "tar")).max();
    let Some(tar) = tar else {
        if ours.join(DONE).exists() || ours.is_dir() {
            let _ = std::fs::remove_dir_all(&ours);
            let _ = std::fs::remove_dir(root.join(SETUP_DIR)); // alleen als hij leeg is
        }
        return Ok(());
    };
    let size = std::fs::metadata(&tar).map(|m| m.len()).unwrap_or(0);
    let mark = format!("{} {size}\n", tar.file_name().unwrap_or_default().to_string_lossy());
    if std::fs::read_to_string(ours.join(DONE)).is_ok_and(|t| t == mark) { return Ok(()); }
    let _ = std::fs::remove_dir_all(&ours);
    let done = unpack(&tar, &ours).and_then(|_| std::fs::write(ours.join(DONE), &mark).map_err(|e| e.to_string()));
    if done.is_err() { let _ = std::fs::remove_dir_all(&ours); }
    done.map_err(|e| format!("The drivers could not be unpacked on the stick: {e}"))
}

fn unpack(tar: &Path, to: &Path) -> Result<(), String> {
    let text = |e: std::io::Error| e.to_string();
    let mut f = std::io::BufReader::with_capacity(1 << 20, std::fs::File::open(tar).map_err(text)?);
    loop {
        let mut h = [0u8; 512];
        f.read_exact(&mut h).map_err(text)?;
        if h[0] == 0 { return Ok(()); }
        let field = |r: std::ops::Range<usize>| h[r].iter().take_while(|b| **b != 0).map(|b| *b as char).collect::<String>();
        let size = usize::from_str_radix(&field(124..135), 8).map_err(|_| "damaged file")?;
        let name = field(0..100);
        if size > 200 << 20 || name.contains(['/', '\\', ':']) || name.starts_with('.') { return Err("damaged file".into()); }
        let mut data = vec![0u8; size.next_multiple_of(512)];
        f.read_exact(&mut data).map_err(text)?;
        data.truncate(size);
        unpack_cab(data, &to.join(name.trim_end_matches(".cab"))).map_err(|e| format!("{name}: {e}"))?;
    }
}

fn unpack_cab(data: Vec<u8>, to: &Path) -> std::io::Result<()> {
    let mut cab = cab::Cabinet::new(Cursor::new(data))?;
    let names: Vec<String> = cab.folder_entries().flat_map(|f| f.file_entries().map(|e| e.name().to_string()).collect::<Vec<_>>()).collect();
    for n in names {
        let rel = PathBuf::from(n.replace('\\', "/"));
        if !rel.components().all(|c| matches!(c, Component::Normal(_))) || n.contains(':') { return Err(std::io::Error::other("unexpected file name")); }
        let dest = to.join(rel);
        if let Some(d) = dest.parent() { std::fs::create_dir_all(d)?; }
        std::io::copy(&mut cab.read_file(&n)?, &mut std::fs::File::create(dest)?)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cab(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut b = cab::CabinetBuilder::new();
        let f = b.add_folder(cab::CompressionType::MsZip);
        for (n, _) in files { f.add_file(*n); }
        let mut w = b.build(Cursor::new(vec![])).unwrap();
        for (_, d) in files { w.next_file().unwrap().unwrap().write_all(d).unwrap(); }
        w.finish().unwrap().into_inner()
    }

    #[test]
    fn unpacks_for_windows_setup_and_cleans_up() {
        let d = std::env::temp_dir().join(format!("flashr-drivers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("Drivers/Network")).unwrap();
        let part = |name: &str| Part { name: name.into(), url: String::new(), sha256: String::new(), size: 0 };
        std::fs::write(d.join("a"), cab(&[("net.inf", b"[Version]"), ("x64\\net.sys", &[7; 90_000])])).unwrap();
        std::fs::write(d.join("b"), cab(&[("wifi.inf", b"[Version] 2")])).unwrap();
        let tar = d.join("Drivers/Network/flashr-drivers-1.tar");
        pack(&[(part("Realtek Ethernet 2.5G"), d.join("a")), (part("Intel Wi-Fi 6"), d.join("b"))], &tar).unwrap();
        assert_eq!(std::fs::metadata(&tar).unwrap().len() % 512, 0);
        // Van de gebruiker zelf: blijft altijd staan
        std::fs::create_dir_all(d.join("$WinPEDriver$/own")).unwrap();
        sync(&d).unwrap();
        let at = d.join("$WinPEDriver$/Flashr");
        assert_eq!(std::fs::read(at.join("Realtek-Ethernet-2-5G/x64/net.sys")).unwrap(), [7; 90_000]);
        assert_eq!(std::fs::read(at.join("Intel-Wi-Fi-6/wifi.inf")).unwrap(), b"[Version] 2");
        // Niets veranderd: niet opnieuw uitpakken
        std::fs::remove_file(at.join("Intel-Wi-Fi-6/wifi.inf")).unwrap();
        sync(&d).unwrap();
        assert!(!at.join("Intel-Wi-Fi-6/wifi.inf").exists());
        std::fs::remove_file(&tar).unwrap();
        sync(&d).unwrap();
        assert!(!at.exists() && d.join("$WinPEDriver$/own").exists());
        // Echte pakketten van Microsoft (LZX): DRIVERS_TAR=bestand, wordt uitgepakt in DRIVERS_OUT
        if let (Ok(t), Ok(o)) = (std::env::var("DRIVERS_TAR"), std::env::var("DRIVERS_OUT")) { unpack(Path::new(&t), Path::new(&o)).unwrap(); }
        std::fs::remove_dir_all(&d).unwrap();
    }
}
