//! Map Updates in het bootmenu van de stick, voor een pc waar al Windows op staat: drivers, BIOS of beide.
//! Ventoy kent per bestand maar één antwoordbestand. Daarom staat de Windows-ISO hier nog drie keer onder een andere naam, als
//! harde koppeling: dat kost geen ruimte. De Windows PE van die ISO voert updates.cmd uit en start de pc daarna opnieuw, dus
//! Setup zelf komt nooit aan bod. Kan alleen op NTFS, en dat is een stick die ook met Secure Boot start.
use std::path::Path;

pub const DIR: &str = "Updates";
/// Bestanden die de Windows PE nodig heeft.
const FILES: &str = "ventoy/updates";
pub struct Kind { pub file: &'static str, pub name: &'static str, pub long: &'static str, what: &'static str, pub class: &'static str, pub tip: &'static str }
pub const KINDS: [Kind; 3] = [
    Kind { file: "1-drivers-and-bios.iso", name: "Drivers and BIOS", long: "Updates: drivers and BIOS", what: "both", class: "upd-both", tip: "Newest drivers first, the BIOS and firmware last" },
    Kind { file: "2-drivers-only.iso", name: "Drivers only", long: "Updates: drivers only", what: "drivers", class: "upd-drivers", tip: "The BIOS stays as it is" },
    Kind { file: "3-bios-only.iso", name: "BIOS and firmware only", long: "Updates: BIOS and firmware only", what: "bios", class: "upd-bios", tip: "Keep the charger connected" },
];
const SCRIPT: &str = include_str!("../netboot/updates.cmd");

/// Haalt de map weg. Ook nodig voordat een ISO weg moet: de ruimte komt pas vrij als hij nergens meer staat.
pub fn clear(root: &Path) {
    for k in &KINDS { let _ = std::fs::remove_file(root.join(DIR).join(k.file)); }
    // Alleen als er niets van de gebruiker in staat
    let _ = std::fs::remove_dir(root.join(DIR));
}

/// Zet de map klaar. Geeft de ISO die eronder zit, of niets als het op deze stick niet kan.
pub fn sync(root: &Path) -> Option<String> {
    clear(root);
    let isos = crate::unattend::isos(root);
    let iso = isos.iter().find(|n| n.contains("11")).or(isos.first());
    let done = iso.and_then(|i| fill(root, i).ok());
    if done.is_none() { clear(root); let _ = std::fs::remove_dir_all(root.join(FILES)); }
    done
}

fn fill(root: &Path, iso: &str) -> std::io::Result<String> {
    let real = root.join("Windows").join(iso);
    std::fs::create_dir_all(root.join(DIR))?;
    for k in &KINDS { std::fs::hard_link(&real, root.join(DIR).join(k.file))?; }
    let to = root.join(FILES); std::fs::create_dir_all(&to)?;
    // Zonder adres van een FlashrNet: er is niemand om iets aan te melden
    std::fs::write(to.join("flashr-updates.ps1"), script())?;
    for k in &KINDS {
        std::fs::write(to.join(format!("{}.cmd", k.what)), command(k))?;
        std::fs::write(to.join(format!("{}.xml", k.what)), crate::unattend::only_run(crate::unattend::language(iso), &format!("{}\\{}.cmd", FILES.replace('/', "\\"), k.what)))?;
    }
    Ok(format!("/Windows/{iso}"))
}
pub fn answer(k: &Kind) -> String { format!("/{FILES}/{}.xml", k.what) }
fn command(k: &Kind) -> String { SCRIPT.replace("@NAME@", k.name).replace("@WHAT@", k.what).replace("\r\n", "\n").replace('\n', "\r\n") }
fn script() -> String { crate::netd::updates_script("both", "function Client { $true }", "") }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn folder_follows_the_windows_iso() {
        let root = std::env::temp_dir().join(format!("flashr-stickupd-{}", std::process::id())); let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("Windows")).unwrap();
        assert!(sync(&root).is_none() && !root.join(DIR).exists());
        std::fs::write(root.join("Windows/Win10_22H2_Dutch_x64.iso"), b"ten").unwrap(); std::fs::write(root.join("Windows/Win11_25H2_Dutch_x64.iso"), b"eleven").unwrap();
        assert_eq!(sync(&root).as_deref(), Some("/Windows/Win11_25H2_Dutch_x64.iso"));
        for k in &KINDS {
            assert_eq!(std::fs::read(root.join(DIR).join(k.file)).unwrap(), b"eleven");
            let (c, x) = (std::fs::read_to_string(root.join(FILES).join(format!("{}.cmd", k.what))).unwrap(), std::fs::read_to_string(root.join(answer(k).trim_start_matches('/'))).unwrap());
            assert!(!c.contains('@') || !c.contains("@WHAT@") && !c.contains("@NAME@")); assert!(x.contains(&format!("updates\\{}.cmd", k.what)) && x.contains("nl-NL") && !x.contains("DiskConfiguration"));
            assert!(crate::builder::THEME.get_file(format!("icons/{}.png", k.class)).is_some());
        }
        // Alleen de oude is er nog, en een eigen bestand in de map blijft staan
        std::fs::remove_file(root.join("Windows/Win11_25H2_Dutch_x64.iso")).unwrap(); std::fs::write(root.join(DIR).join("mine.txt"), b"x").unwrap();
        sync(&root); assert_eq!(std::fs::read(root.join(DIR).join(KINDS[0].file)).unwrap(), b"ten");
        std::fs::remove_file(root.join("Windows/Win10_22H2_Dutch_x64.iso")).unwrap();
        assert!(sync(&root).is_none() && root.join(DIR).join("mine.txt").exists() && !root.join(DIR).join(KINDS[0].file).exists() && !root.join(FILES).exists());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
