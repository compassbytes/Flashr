//! Slimme opruimer: overbodige bestanden op de stick en op de pc vinden en (na bevestiging) weghalen.
//! Er wordt alleen weggehaald wat Flashr zelf heeft gemaakt.
use std::path::Path;
use serde::Serialize;
use tauri::AppHandle;
use crate::{builder, catalog};

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Junk { pub name: String, pub size: u64, pub kind: String, #[serde(skip)] pub path: std::path::PathBuf }

fn size_of(p: &Path) -> u64 {
    if p.is_file() { return p.metadata().map(|m| m.len()).unwrap_or(0) }
    std::fs::read_dir(p).map(|d| d.flatten().map(|e| size_of(&e.path())).sum()).unwrap_or(0)
}

/// Oude versies en half gedownloade bestanden op de stick.
pub async fn stick_junk(disk_id: &str) -> Result<Vec<Junk>, String> {
    let Some(root) = builder::mount_of(disk_id).await? else { return Ok(vec![]) };
    let cat = catalog::load();
    let mut out = vec![];
    for e in builder::read_manifest_files(&root) {
        if let Some(i) = cat.items.iter().find(|i| i.id == e.id) {
            let p = i.file_on(&root, &e.file);
            if i.file != e.file && p.exists() && !out.iter().any(|j: &Junk| j.name == e.file) {
                out.push(Junk { name: e.file.clone(), size: size_of(&p), kind: "old".into(), path: p });
            }
        }
    }
    for d in catalog::BOOT_DIRS.iter().chain(["eigen"].iter()) {
        if let Ok(rd) = std::fs::read_dir(root.join(d)) {
            for f in rd.flatten() {
                let name = f.file_name().to_string_lossy().to_string();
                if name.ends_with(".part") { out.push(Junk { size: size_of(&f.path()), name, kind: "partial".into(), path: f.path() }); }
            }
        }
    }
    Ok(out)
}

pub async fn stick_clean(disk_id: &str, names: Vec<String>) -> Result<u64, String> {
    let root = builder::stick_root(disk_id).await?;
    let junk = stick_junk(disk_id).await?;
    let mut freed = 0;
    for n in names {
        // Alleen wat de opruimer zelf als overbodig heeft aangewezen
        if let Some(j) = junk.iter().find(|j| j.name == n) {
            std::fs::remove_file(&j.path).map_err(|e| e.to_string())?;
            freed += j.size;
        }
    }
    builder::write_config(&root, &catalog::load())?;
    Ok(freed)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PcUsage { pub cache: u64, pub library: u64, pub partial: u64 }

/// Wat Flashr zelf in de cache zet. Op Windows bewaart het venster in dezelfde map zijn instellingen en logboek
/// (EBWebView): die horen niet bij de cache en blijven dus altijd staan.
const CACHE: [&str; 8] = ["engine", "windows", "stage", "multi", "netserver", "netboot", "updates", "view"];

fn empty(cache: &Path) -> std::io::Result<()> {
    for d in CACHE.iter().map(|d| cache.join(d)).filter(|d| d.exists()) { std::fs::remove_dir_all(d)?; }
    Ok(())
}

fn library_files(app: &AppHandle) -> Vec<(std::path::PathBuf, bool)> {
    let cat = catalog::load();
    let Ok(dir) = builder::library_dir(app) else { return vec![] };
    std::fs::read_dir(dir).map(|d| d.flatten().filter_map(|e| {
        let name = e.file_name().to_string_lossy().to_string();
        let part = name.ends_with(".part");
        let ours = part || cat.items.iter().any(|i| i.file == name);
        ours.then(|| (e.path(), part))
    }).collect()).unwrap_or_default()
}

pub fn pc_usage(app: &AppHandle) -> Result<PcUsage, String> {
    let cache = builder::cache_dir(app).map(|d| CACHE.iter().map(|c| size_of(&d.join(c))).sum()).unwrap_or(0);
    let files = library_files(app);
    Ok(PcUsage {
        cache,
        library: files.iter().filter(|(_, p)| !p).map(|(f, _)| size_of(f)).sum(),
        partial: files.iter().filter(|(_, p)| *p).map(|(f, _)| size_of(f)).sum(),
    })
}

/// what: "cache", "library" of "partial"
pub fn pc_clean(app: &AppHandle, what: &str) -> Result<(), String> {
    match what {
        "cache" => {
            let d = builder::cache_dir(app)?;
            empty(&d).map_err(|e| e.to_string())?;
            std::fs::create_dir_all(&d).map_err(|e| e.to_string())
        }
        "library" | "partial" => {
            for (f, part) in library_files(app) {
                if what == "library" || part { std::fs::remove_file(f).map_err(|e| e.to_string())?; }
            }
            Ok(())
        }
        _ => Err("Unknown choice.".into()),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn keeps_the_settings_of_the_window() {
        let d = std::env::temp_dir().join(format!("flashr-cache-{}", std::process::id()));
        for f in ["EBWebView/Default/settings", "engine/ventoy.tar.gz", "netboot/a/b"] {
            let p = d.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, "x").unwrap();
        }
        super::empty(&d).unwrap();
        let left: Vec<_> = std::fs::read_dir(&d).unwrap().flatten().map(|e| e.file_name()).collect();
        assert_eq!(left, ["EBWebView"]);
        assert!(d.join("EBWebView/Default/settings").exists());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
