//! Stickset (.flashr): een klein tekstbestand met wat er op een stick staat. De inhoud controleert src/stickset.ts.
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::Manager;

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

/// Opslaan in Documenten/Flashr, nooit over een bestaand bestand heen. Geeft het pad terug.
#[tauri::command(async)]
pub fn set_save(app: tauri::AppHandle, name: String, ext: String, data: Vec<u8>) -> Result<String, String> {
    let dir = app.path().document_dir().map_err(|e| e.to_string())?.join("Flashr");
    save(&dir, &name, &ext, &data).map(|p| p.to_string_lossy().to_string())
}
fn save(dir: &Path, name: &str, ext: &str, data: &[u8]) -> Result<PathBuf, String> {
    use std::io::Write;
    if !matches!(ext, "flashr" | "png") || data.len() > 5 << 20 { return Err("Not a stick set".into()); }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let safe: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(60).collect();
    // "set-" ervoor: een naam als con of nul mag niet op Windows
    let safe = format!("set-{}", if safe.is_empty() { "stick" } else { &safe });
    for i in 1..1000 {
        let p = dir.join(if i == 1 { format!("{safe}.{ext}") } else { format!("{safe}-{i}.{ext}") });
        match std::fs::File::create_new(&p) {
            Ok(mut f) => return f.write_all(data).map(|_| p).map_err(|e| e.to_string()),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.to_string()),
        }
    }
    Err("Too many files".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saves_and_reads() {
        let d = std::env::temp_dir().join(format!("flashr-set-{}", std::process::id()));
        let a = save(&d, "../my-stick", "flashr", b"{}").unwrap();
        let b = save(&d, "my-stick", "flashr", b"{ }").unwrap();
        assert_eq!((a.parent(), a.file_name().unwrap()), (Some(d.as_path()), "set-my-stick.flashr".as_ref()));
        assert_eq!(b.file_name().unwrap(), "set-my-stick-2.flashr");
        assert_eq!(read(&a).unwrap(), "{}");
        assert!(save(&d, "x", "exe", b"").is_err());
        let t = d.join("x.txt");
        std::fs::write(&t, "{}").unwrap();
        assert!(read(&t).is_err());
        let big = d.join("big.flashr");
        std::fs::write(&big, vec![b' '; MAX as usize + 1]).unwrap();
        assert!(read(&big).is_err());
        std::fs::remove_dir_all(d).unwrap();
    }
}
