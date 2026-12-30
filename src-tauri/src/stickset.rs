//! Stickset (.flashr): een klein tekstbestand met wat er op een stick staat. De inhoud controleert src/stickset.ts.
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

const MAX: u64 = 100_000;

fn read(path: &Path) -> Result<String, String> {
    if !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("flashr")) { return Err("Not a .flashr file".into()); }
    let m = std::fs::metadata(path).map_err(|e| e.to_string())?;
    if !m.is_file() || m.len() > MAX { return Err("Not a .flashr file".into()); }
    std::fs::read_to_string(path).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn set_read(path: PathBuf) -> Result<String, String> { read(&path) }

/// Inhoud van het .flashr-bestand waarmee Flashr is gestart; maar één keer.
#[tauri::command]
pub fn set_started() -> Option<String> {
    static DONE: AtomicBool = AtomicBool::new(false);
    if DONE.swap(true, Ordering::Relaxed) { return None; }
    std::env::args_os().nth(1).and_then(|p| read(Path::new(&p)).ok())
}

/// Opslaan op de plek die de gebruiker koos. Geeft het pad terug.
#[tauri::command(async)]
pub fn set_save(path: PathBuf, ext: String, data: Vec<u8>) -> Result<String, String> {
    save(&path, &ext, &data).map(|p| p.to_string_lossy().to_string())
}
fn save(path: &Path, ext: &str, data: &[u8]) -> Result<PathBuf, String> {
    if !matches!(ext, "flashr" | "png") || data.len() > 5 << 20 { return Err("Not a stick set".into()); }
    let p = crate::util::save_paths(path, ext, 1).remove(0);
    std::fs::write(&p, data).map_err(|e| e.to_string())?;
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saves_and_reads() {
        let d = std::env::temp_dir().join(format!("flashr-set-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let a = save(&d.join("set-my-stick.flashr"), "flashr", b"{}").unwrap();
        assert_eq!(a, d.join("set-my-stick.flashr"));
        assert_eq!(save(&d.join("set-my-stick"), "flashr", b"{ }").unwrap(), d.join("set-my-stick-2.flashr"));
        assert_eq!(read(&a).unwrap(), "{}");
        assert!(save(&d.join("x"), "exe", b"").is_err());
        let t = d.join("x.txt");
        std::fs::write(&t, "{}").unwrap();
        assert!(read(&t).is_err());
        let big = d.join("big.flashr");
        std::fs::write(&big, vec![b' '; MAX as usize + 1]).unwrap();
        assert!(read(&big).is_err());
        std::fs::remove_dir_all(d).unwrap();
    }
}
