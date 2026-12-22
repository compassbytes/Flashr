//! Linux-persistentie: een leeg ext4-bestand op de stick waarin een live-systeem wijzigingen bewaart
//! (Ventoy-plugin "persistence"). De lege ext4-bestanden zijn vooraf gemaakt met mkfs.ext4
//! (tools: /persist/*.bin, alleen de niet-lege blokken), zodat het op Windows en Linux hetzelfde werkt.
use crate::catalog::{self, Item};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

pub const DIR: &str = "persistence";
pub const SIZES: [u32; 3] = [1, 4, 8];

/// Ventoy-label per distro (zie ventoy.net/en/plugin_persistence.html). None = niet ondersteund.
pub fn label_for(item: &Item) -> Option<&'static str> {
    let id = item.id.as_str();
    if id == "ubuntu-server" { return None; }
    if id.starts_with("ubuntu") || ["kubuntu", "xubuntu", "lubuntu", "edubuntu", "ubuntustudio", "linuxlite"].contains(&id)
        || id.starts_with("mint-") || id.starts_with("zorin") { return Some("casper-rw"); }
    if id == "kali-live" { return Some("persistence"); }
    if id == "arch" { return Some("vtoycow"); }
    None
}

fn template(label: &str, gb: u32) -> Option<&'static [u8]> {
    Some(match (label, gb) {
        ("casper-rw", 1) => include_bytes!("../persist/casper-rw-1.bin"),
        ("casper-rw", 4) => include_bytes!("../persist/casper-rw-4.bin"),
        ("casper-rw", 8) => include_bytes!("../persist/casper-rw-8.bin"),
        ("vtoycow", 1) => include_bytes!("../persist/vtoycow-1.bin"),
        ("vtoycow", 4) => include_bytes!("../persist/vtoycow-4.bin"),
        ("vtoycow", 8) => include_bytes!("../persist/vtoycow-8.bin"),
        ("persistence", 1) => include_bytes!("../persist/persistence-1.bin"),
        ("persistence", 4) => include_bytes!("../persist/persistence-4.bin"),
        ("persistence", 8) => include_bytes!("../persist/persistence-8.bin"),
        _ => return None,
    })
}

pub fn file_of(root: &Path, item: &Item) -> std::path::PathBuf {
    root.join(DIR).join(format!("{}.dat", item.id))
}

/// Ventoy-regels voor ventoy.json: elk systeem op de stick met een bewaarbestand.
pub fn config_entries(root: &Path, cat: &catalog::Catalog) -> Vec<serde_json::Value> {
    cat.items.iter().filter_map(|i| {
        let p = i.path_on(root);
        if !p.exists() || label_for(i).is_none() || !file_of(root, i).exists() { return None; }
        let rel = p.strip_prefix(root).unwrap_or(&p).to_string_lossy().replace('\\', "/");
        Some(serde_json::json!({ "image": format!("/{rel}"), "backend": format!("/{DIR}/{}.dat", i.id), "autosel": 1, "timeout": 5 }))
    }).collect()
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PersistInfo { pub id: String, pub name: String, pub gb: u32 }

pub fn list(root: &Path, cat: &catalog::Catalog) -> Vec<PersistInfo> {
    cat.items.iter().filter(|i| label_for(i).is_some() && i.path_on(root).exists()).map(|i| {
        let gb = std::fs::metadata(file_of(root, i)).map(|m| ((m.len() + (1 << 29)) >> 30) as u32).unwrap_or(0);
        PersistInfo { id: i.id.clone(), name: format!("{} {}", i.name, i.version), gb }
    }).collect()
}

/// Maak (of verwijder bij gb = 0) het bewaarbestand. Schrijft de ext4-blokken en leest ze terug.
pub fn set(root: &Path, item: &Item, gb: u32) -> Result<(), String> {
    let path = file_of(root, item);
    if path.exists() { std::fs::remove_file(&path).map_err(|e| format!("Could not delete the old save file: {e}"))?; }
    if gb == 0 { return Ok(()); }
    let label = label_for(item).ok_or("This system can't save changes.")?;
    let tpl = template(label, gb).ok_or("Unknown size.")?;
    let mut data = vec![];
    flate2::read::ZlibDecoder::new(tpl).read_to_end(&mut data).map_err(|e| e.to_string())?;
    let size = u64::from_le_bytes(data[0..8].try_into().unwrap());
    let n = u32::from_le_bytes(data[8..12].try_into().unwrap()) as usize;
    let res = (|| -> Result<(), String> {
        std::fs::create_dir_all(root.join(DIR)).map_err(|e| e.to_string())?;
        let mut f = std::fs::OpenOptions::new().create(true).write(true).read(true).open(&path).map_err(|e| e.to_string())?;
        f.set_len(size).map_err(|e| if size >= 4 << 30 { "This stick uses FAT32, which can't hold files of 4 GB or more. Pick 1 GB.".to_string() } else { format!("Not enough space on the stick? {e}") })?;
        for k in 0..n {
            let o = 12 + k * (8 + 4096);
            let off = u64::from_le_bytes(data[o..o + 8].try_into().unwrap());
            f.seek(SeekFrom::Start(off)).map_err(|e| e.to_string())?;
            f.write_all(&data[o + 8..o + 8 + 4096]).map_err(|e| format!("Writing failed: {e}"))?;
        }
        f.sync_all().map_err(|e| e.to_string())?;
        drop(f);
        // Teruglezen: elk geschreven blok moet kloppen.
        let mut f = std::fs::File::open(&path).map_err(|e| e.to_string())?;
        let mut buf = vec![0u8; 4096];
        for k in 0..n {
            let o = 12 + k * (8 + 4096);
            let off = u64::from_le_bytes(data[o..o + 8].try_into().unwrap());
            f.seek(SeekFrom::Start(off)).map_err(|e| e.to_string())?;
            f.read_exact(&mut buf).map_err(|e| e.to_string())?;
            if buf[..] != data[o + 8..o + 8 + 4096] { return Err("The save file did not read back correctly.".into()); }
        }
        Ok(())
    })();
    if res.is_err() { let _ = std::fs::remove_file(&path); }
    res
}
