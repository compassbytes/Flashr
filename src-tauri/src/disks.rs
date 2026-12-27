//! USB-sticks vinden. Per besturingssysteem een eigen implementatie,
//! zodat Linux (en later misschien macOS) erbij kan zonder de rest te wijzigen.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsbDisk {
    /// Windows: schijfnummer ("2"). Linux: apparaatpad ("/dev/sdb").
    pub id: String,
    pub name: String,
    pub size_bytes: u64,
    /// Staat er al een Flashr/Ventoy-indeling op de stick?
    pub has_engine: bool,
    /// Waar de datapartitie gekoppeld is ("E:\\" of "/media/..."), als bekend.
    pub mount: Option<String>,
    /// Merk zoals het apparaat het zelf meldt (bijv. "SanDisk"), als bekend.
    #[serde(default)]
    pub vendor: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub serial: Option<String>,
    /// Vrije ruimte op de datapartitie, als die gekoppeld is.
    #[serde(default)]
    pub free_bytes: Option<u64>,
    /// Wat Windows zelf over de schijf meldt ("Healthy", "Warning", ...).
    #[serde(default)]
    pub health: Option<String>,
    /// Bestandssysteem van de datapartitie ("exFAT", "NTFS", "FAT32"), als bekend.
    #[serde(default)]
    pub filesystem: Option<String>,
    /// Snelheid van de USB-verbinding in Mbit/s (480 = USB 2, 5000 = USB 3), als bekend.
    #[serde(default)]
    pub usb_mbps: Option<u32>,
}

#[cfg(windows)]
pub async fn list() -> Result<Vec<UsbDisk>, String> {
    // Reageert een stick niet, dan niet blijven wachten en het via PowerShell proberen
    let ask = tokio::time::timeout(std::time::Duration::from_secs(20), tokio::task::spawn_blocking(crate::stick::windows::usb_sticks)).await;
    if let Ok(Ok(Ok(l))) = ask { return Ok(l); }
    by_powershell().await
}

#[cfg(windows)]
async fn by_powershell() -> Result<Vec<UsbDisk>, String> {
    const SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
$d = @(Get-Disk | Where-Object { $_.BusType -eq 'USB' } | ForEach-Object {
  $n = $_.Number
  $vols = @(Get-Partition -DiskNumber $n -ErrorAction SilentlyContinue | Get-Volume -ErrorAction SilentlyContinue)
  # Flashr-stick: datapartitie heet "Flashr" (of "Ventoy" bij oudere sticks), of er is een VTOYEFI-partitie
  $v = $vols | Where-Object { $_.FileSystemLabel -in @('Flashr', 'Ventoy') } | Select-Object -First 1
  if (-not $v -and ($vols | Where-Object { $_.FileSystemLabel -eq 'VTOYEFI' })) {
    $v = Get-Partition -DiskNumber $n -PartitionNumber 1 -ErrorAction SilentlyContinue | Get-Volume -ErrorAction SilentlyContinue
  }
  $m = $null; $free = $null
  $fsys = $null
  if ($v) { $fsys = "$($v.FileSystem)" }
  if ($v -and $v.DriveLetter) { $m = "$($v.DriveLetter):\"; $free = [uint64]$v.SizeRemaining }
  elseif (-not $v) {
    # Gewone stick (nog geen Flashr): het eerste volume met een stationsletter
    $o = Get-Partition -DiskNumber $n -ErrorAction SilentlyContinue | Where-Object { $_.DriveLetter } | Select-Object -First 1
    if ($o) { $m = "$($o.DriveLetter):\"; $ov = $o | Get-Volume -ErrorAction SilentlyContinue; if ($ov) { $free = [uint64]$ov.SizeRemaining; $fsys = "$($ov.FileSystem)" } }
  }
  $ven = $null; $prod = $null
  $dd = Get-CimInstance Win32_DiskDrive -Filter "Index=$n" -ErrorAction SilentlyContinue
  if ($dd -and $dd.PNPDeviceID -match 'VEN_([^&]+)&PROD_([^&]+)') { $ven = $Matches[1] -replace '_',' '; $prod = $Matches[2] -replace '_',' ' }
  [pscustomobject]@{ id = "$n"; name = "$($_.FriendlyName)"; sizeBytes = [uint64]$_.Size; hasEngine = [bool]$v; mount = $m;
    vendor = $ven; model = $prod; serial = "$($_.SerialNumber)".Trim(); freeBytes = $free; health = "$($_.HealthStatus)"; filesystem = $fsys }
})
ConvertTo-Json -InputObject $d -Compress
"#;
    let out = crate::util::powershell(SCRIPT).await?;
    let out = out.trim();
    if out.is_empty() {
        return Ok(vec![]);
    }
    serde_json::from_str(out).map_err(|e| format!("Could not read the list of sticks: {e}"))
}

#[cfg(target_os = "linux")]
pub async fn list() -> Result<Vec<UsbDisk>, String> {
    // Platte lijst met PKNAME: betrouwbaarder dan geneste JSON (verschilt per lsblk-versie)
    let out = tokio::process::Command::new("lsblk")
        .args(["-J", "-l", "-b", "-o", "NAME,PATH,PKNAME,SIZE,TRAN,VENDOR,MODEL,SERIAL,TYPE,LABEL,MOUNTPOINT,FSTYPE"])
        .output()
        .await
        .map_err(|e| format!("lsblk failed: {e}"))?;
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
    let all = v["blockdevices"].as_array().cloned().unwrap_or_default();
    let num = |x: &serde_json::Value| x.as_u64().or_else(|| x.as_str().and_then(|s| s.trim().parse().ok()));
    let mut disks = vec![];
    for d in all.iter() {
        if d["type"] != "disk" || d["tran"] != "usb" {
            continue;
        }
        let name = d["name"].as_str().unwrap_or_default();
        let dev = d["path"].as_str().map(String::from).unwrap_or_else(|| format!("/dev/{name}"));
        let kids: Vec<&serde_json::Value> = all.iter().filter(|c| c["pkname"].as_str() == Some(name) && c["type"] == "part").collect();
        let lbl = |c: &serde_json::Value| c["label"].as_str().unwrap_or_default().to_string();
        let has_efi = kids.iter().any(|c| lbl(c).eq_ignore_ascii_case("VTOYEFI"));
        let data = kids.iter().find(|c| { let l = lbl(c); l == "Flashr" || l == "Ventoy" })
            .or_else(|| if has_efi { kids.first() } else { None })
            .or_else(|| kids.iter().find(|c| !lbl(c).eq_ignore_ascii_case("VTOYEFI") && !c["mountpoint"].is_null()))
            .or_else(|| kids.iter().find(|c| !lbl(c).eq_ignore_ascii_case("VTOYEFI")))
            .copied();
        let mut has_engine = has_efi || data.map(|c| { let l = lbl(c); l == "Flashr" || l == "Ventoy" }).unwrap_or(false);
        let mut mount = data.and_then(|c| c["mountpoint"].as_str().map(String::from))
            .or_else(|| d["mountpoint"].as_str().map(String::from));
        let mut filesystem = data.and_then(|c| c["fstype"].as_str().map(String::from)).or_else(|| d["fstype"].as_str().map(String::from));
        if mount.is_none() {
            // Vangnet: lees /proc/mounts direct (werkt ongeacht de lsblk-versie)
            if let Some((_, m)) = proc_mounts(&dev).into_iter().next() { mount = Some(m); }
        }
        if let Some(m) = &mount {
            // Ook herkennen aan de bestanden op de stick zelf
            let p = std::path::Path::new(m);
            if p.join("flashr.json").exists() || p.join("ventoy").join("ventoy.json").exists() { has_engine = true; }
            if filesystem.is_none() { filesystem = fs_of(m); }
        }
        // Vrije ruimte altijd via df op het koppelpunt (lsblk FSAVAIL is niet overal betrouwbaar)
        let free_bytes = match &mount { Some(m) => free_space(m).await, None => None };
        let text = |k: &str| d[k].as_str().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        let state = std::fs::read_to_string(format!("/sys/block/{name}/device/state")).unwrap_or_default();
        let health = match state.trim() { "running" | "" => Some("Healthy".to_string()), s => Some(s.to_string()) };
        disks.push(UsbDisk {
            id: dev,
            name: text("model").unwrap_or_else(|| "USB-stick".into()),
            size_bytes: num(&d["size"]).unwrap_or(0),
            has_engine,
            mount,
            vendor: text("vendor"),
            model: text("model"),
            serial: text("serial"),
            free_bytes,
            health,
            filesystem,
            usb_mbps: usb_speed(name),
        });
    }
    Ok(disks)
}

/// Snelheid van de USB-verbinding: loop in sysfs omhoog tot het USB-apparaat met een "speed"-bestand.
#[cfg(target_os = "linux")]
fn usb_speed(name: &str) -> Option<u32> {
    let mut p = std::fs::canonicalize(format!("/sys/block/{name}/device")).ok()?;
    for _ in 0..12 {
        if let Ok(v) = std::fs::read_to_string(p.join("speed")) {
            if let Ok(f) = v.trim().parse::<f64>() { return Some(f.round() as u32); }
        }
        if !p.pop() { break; }
    }
    None
}

/// Bestandssysteem van een koppelpunt volgens /proc/mounts.
#[cfg(target_os = "linux")]
fn fs_of(mount: &str) -> Option<String> {
    let txt = std::fs::read_to_string("/proc/mounts").ok()?;
    txt.lines().find_map(|l| {
        let f: Vec<&str> = l.split_whitespace().collect();
        (f.len() > 2 && f[1].replace("\\040", " ") == mount).then(|| f[2].to_string())
    })
}

/// Gekoppelde partities van een stick volgens /proc/mounts: (apparaat, koppelpunt).
#[cfg(target_os = "linux")]
pub fn proc_mounts(disk: &str) -> Vec<(String, String)> {
    let txt = std::fs::read_to_string("/proc/mounts").unwrap_or_default();
    let mut out = vec![];
    for line in txt.lines() {
        let mut it = line.split_whitespace();
        let (Some(dev), Some(mnt)) = (it.next(), it.next()) else { continue };
        if dev.starts_with(disk) && dev.len() > disk.len() {
            let rest = &dev[disk.len()..];
            if rest.trim_start_matches('p').chars().all(|c| c.is_ascii_digit()) {
                let mnt = mnt.replace("\\040", " ").replace("\\011", "\t");
                // De kleine Ventoy-EFI-partitie (VTOYEFI) overslaan: die heeft geen eigen bestanden
                if !["VTOYEFI", crate::stick::START_NAME].iter().any(|n| mnt.to_uppercase().ends_with(n)) { out.push((dev.to_string(), mnt)); }
            }
        }
    }
    out
}

#[cfg(target_os = "linux")]
async fn free_space(path: &str) -> Option<u64> {
    let o = tokio::process::Command::new("df").args(["-B1", "--output=avail", path]).output().await.ok()?;
    String::from_utf8_lossy(&o.stdout).lines().nth(1)?.trim().parse().ok()
}

/// De datapartitie van een stick (Ventoy-partitie, anders de eerste), voor udisksctl mount.
#[cfg(target_os = "linux")]
pub async fn data_partition(disk: &str) -> Option<String> {
    // 1. Platte lsblk-lijst met de ouder van elke partitie (robuuster dan geneste JSON)
    let name = disk.rsplit('/').next().unwrap_or(disk).to_string();
    if let Ok(out) = tokio::process::Command::new("lsblk").args(["-J", "-l", "-o", "NAME,PATH,PKNAME,LABEL,TYPE,FSTYPE"]).output().await {
        if let Ok(v) = serde_json::from_slice::<serde_json::Value>(&out.stdout) {
            let kids: Vec<_> = v["blockdevices"].as_array().cloned().unwrap_or_default().into_iter()
                .filter(|c| c["pkname"].as_str() == Some(name.as_str()) && c["type"] == "part").collect();
            // De startdelen zijn nooit het deel met de bestanden
            let small = |c: &serde_json::Value| c["label"] == "VTOYEFI" || c["label"] == crate::stick::START_NAME;
            let pick = kids.iter().find(|c| c["label"] == "Flashr" || c["label"] == "Ventoy")
                .or_else(|| kids.iter().find(|c| !small(c) && !c["fstype"].is_null()))
                .or_else(|| kids.iter().find(|c| !small(c)));
            if let Some(p) = pick.and_then(|c| c["path"].as_str()) { return Some(p.to_string()); }
        }
    }
    // 2. Vangnet: /sys/block/<schijf>/<schijf>1 bestaat? Dan is /dev/<schijf>1 de eerste partitie.
    let mut parts: Vec<String> = std::fs::read_dir(format!("/sys/block/{name}")).ok()?
        .flatten().map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| n.starts_with(&name) && n.len() > name.len()).collect();
    parts.sort();
    parts.first().map(|p| format!("/dev/{p}"))
}

#[cfg(not(any(windows, target_os = "linux")))]
pub async fn list() -> Result<Vec<UsbDisk>, String> {
    Err("This operating system is not supported yet.".into())
}

/// Wacht tot de datapartitie van de stick een koppelpunt (stationsletter) heeft.
pub async fn wait_for_mount(id: &str) -> Result<String, String> {
    ensure_mounted(id, 90).await
}

/// Eén plek voor "geef het pad van de stick", voor Windows en Linux.
/// Windows: de stationsletter (Windows koppelt zelf, we wachten alleen).
/// Linux: het koppelpunt (/run/media/...). Is de stick niet gekoppeld, dan koppelt Flashr hem
/// via udisks; eerst zonder vragen, en als Linux om toestemming vraagt (bij sommige sticks),
/// één keer met de gewone wachtwoordvraag van het systeem.
pub async fn ensure_mounted(id: &str, wait_secs: u32) -> Result<String, String> {
    #[cfg(target_os = "linux")]
    let mut last_err = String::new();
    #[cfg(target_os = "linux")]
    let mut asked = false;
    for attempt in 0..wait_secs.max(1) {
        if let Ok(list) = list().await {
            if let Some(d) = list.iter().find(|d| d.id == id) {
                if let Some(m) = &d.mount {
                    return Ok(m.clone());
                }
                #[cfg(target_os = "linux")]
                if attempt % 3 == 0 {
                    let _ = tokio::process::Command::new("udevadm").args(["settle", "-t", "3"]).output().await;
                    match data_partition(id).await {
                        Some(part) => match udisks_mount(&part, asked).await {
                            Ok(()) => continue,
                            Err(e) => {
                                if !asked && (e.contains("NotAuthorized") || e.contains("not authorized")) { asked = true; if udisks_mount(&part, true).await.is_ok() { continue; } }
                                last_err = format!("{part}: {e}");
                            }
                        },
                        None => last_err = "no partition found yet".into(),
                    }
                }
            } else if attempt > 10 {
                return Err("Stick not found. Is it still plugged in?".into());
            }
        }
        let _ = attempt;
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    }
    #[cfg(windows)]
    return Err("The stick did not get a drive letter. Unplug it, plug it back in and try again.".into());
    #[cfg(not(windows))]
    {
        #[cfg(target_os = "linux")]
        let info = {
            let o = tokio::process::Command::new("lsblk").args(["-o", "PATH,SIZE,FSTYPE,LABEL,MOUNTPOINT", id]).output().await;
            format!("{last_err}\n{}", o.map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default())
        };
        #[cfg(not(target_os = "linux"))]
        let info = String::new();
        Err(format!("The stick was not mounted by the system. Unplug it, plug it back in, open it once in your file manager and try again.\n{}", info.trim()))
    }
}

/// Geeft de datapartitie de naam "Flashr" (Windows; op Linux gebeurt dat al bij het installeren).
pub async fn name_flashr(mount: &str) {
    #[cfg(windows)]
    {
        let letter: String = mount.chars().take(1).filter(|c| c.is_ascii_alphabetic()).collect();
        if letter.is_empty() { return; }
        let _ = crate::util::powershell_for(&format!("$v = Get-Volume -DriveLetter {letter} -ErrorAction SilentlyContinue; if ($v -and $v.FileSystemLabel -ne 'Flashr') {{ Set-Volume -DriveLetter {letter} -NewFileSystemLabel 'Flashr' }}"), 20).await;
    }
    #[cfg(not(windows))]
    let _ = mount;
}

/// Ontkoppelt alle partities van een stick (nodig voor wissen, motor installeren, uitwerpen).
#[cfg(target_os = "linux")]
pub async fn unmount_all(disk: &str) -> Result<(), String> {
    let o = tokio::process::Command::new("lsblk").args(["-lnpo", "PATH,MOUNTPOINT", disk]).output().await.map_err(|e| e.to_string())?;
    for line in String::from_utf8_lossy(&o.stdout).lines() {
        let mut it = line.split_whitespace();
        if let (Some(part), Some(_)) = (it.next(), it.next()) {
            let r = tokio::process::Command::new("udisksctl").args(["unmount", "-b", part]).output().await.map_err(|e| e.to_string())?;
            if !r.status.success() {
                return Err(format!("The stick is still in use. Close open files and windows on it and try again.\n{}", String::from_utf8_lossy(&r.stderr).trim()));
            }
        }
    }
    Ok(())
}

/// Koppelt een partitie via udisks (geen root). interactive = mag om het wachtwoord vragen.
#[cfg(target_os = "linux")]
pub async fn udisks_mount(part: &str, interactive: bool) -> Result<(), String> {
    let mut c = tokio::process::Command::new("udisksctl");
    c.arg("mount");
    if !interactive { c.arg("--no-user-interaction"); }
    let o = c.args(["-b", part]).output().await.map_err(|e| format!("udisksctl: {e}"))?;
    let err = String::from_utf8_lossy(&o.stderr).to_string();
    if o.status.success() || err.contains("AlreadyMounted") { Ok(()) } else { Err(err.trim().to_string()) }
}
