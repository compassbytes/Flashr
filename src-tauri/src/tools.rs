//! Schijftools voor het stickprofiel: SMART uitlezen en een stick wissen/formatteren.
//! Werkt alleen op USB-schijven; de systeemschijf wordt altijd geweigerd.

use serde::Serialize;

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Smart {
    /// Geeft de stick zelf SMART-gegevens door? Veel USB-sticks doen dat niet.
    pub supported: bool,
    pub temperature: Option<f64>,
    pub wear: Option<f64>,
    pub read_errors: Option<u64>,
    pub write_errors: Option<u64>,
    pub power_on_hours: Option<u64>,
}

pub(crate) async fn ensure_usb(disk_id: &str) -> Result<(), String> {
    let list = crate::disks::list().await?;
    if !list.iter().any(|d| d.id == disk_id) {
        return Err("This disk is not a USB stick, so Flashr will not touch it.".into());
    }
    Ok(())
}

#[cfg(windows)]
pub async fn smart(disk_id: &str) -> Result<Smart, String> {
    ensure_usb(disk_id).await?;
    let n: u32 = disk_id.parse().map_err(|_| "Unknown disk.")?;
    let script = format!(r#"
$ErrorActionPreference = 'SilentlyContinue'
$p = Get-PhysicalDisk | Where-Object {{ $_.DeviceId -eq '{n}' }}
$c = $null; if ($p) {{ $c = $p | Get-StorageReliabilityCounter }}
[pscustomobject]@{{ t = $c.Temperature; w = $c.Wear; r = $c.ReadErrorsTotal; e = $c.WriteErrorsTotal; h = $c.PowerOnHours }} | ConvertTo-Json -Compress
"#);
    // Veel USB-sticks geven geen SMART; na 20 seconden stoppen we en gaan verder.
    let Ok(out) = crate::util::powershell_for(&script, 20).await else { return Ok(Smart::default()) };
    let v: serde_json::Value = serde_json::from_str(out.trim()).unwrap_or_default();
    let num = |k: &str| v[k].as_f64().filter(|x| *x > 0.0 || k != "t");
    let s = Smart {
        temperature: v["t"].as_f64().filter(|x| *x > 0.0),
        wear: num("w"),
        read_errors: v["r"].as_u64(),
        write_errors: v["e"].as_u64(),
        power_on_hours: v["h"].as_u64(),
        supported: false,
    };
    let supported = s.temperature.is_some() || s.wear.is_some() || s.read_errors.is_some() || s.power_on_hours.is_some();
    Ok(Smart { supported, ..s })
}

#[cfg(target_os = "linux")]
pub async fn smart(disk_id: &str) -> Result<Smart, String> {
    ensure_usb(disk_id).await?;
    let Ok(out) = tokio::process::Command::new("smartctl").args(["-j", "-a", disk_id]).output().await else {
        return Ok(Smart::default());
    };
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap_or_default();
    let temperature = v["temperature"]["current"].as_f64();
    let power_on_hours = v["power_on_time"]["hours"].as_u64();
    Ok(Smart { supported: temperature.is_some() || power_on_hours.is_some(), temperature, power_on_hours, ..Default::default() })
}

#[cfg(not(any(windows, target_os = "linux")))]
pub async fn smart(_: &str) -> Result<Smart, String> {
    Ok(Smart::default())
}

/// Maakt een veilige volumenaam: alleen letters, cijfers, spatie, - en _, max. 11 tekens.
fn clean_label(label: &str) -> String {
    let s: String = label.chars().filter(|c| c.is_ascii_alphanumeric() || " -_".contains(*c)).take(11).collect();
    if s.trim().is_empty() { "USB".into() } else { s }
}

/// Wist de hele stick en maakt er één gewone partitie op, voor gebruik in een pc.
#[cfg(windows)]
pub async fn wipe_format(disk_id: &str, filesystem: &str, label: &str, gpt: bool) -> Result<(), String> {
    ensure_usb(disk_id).await?;
    let n: u32 = disk_id.parse().map_err(|_| "Unknown disk.")?;
    let fs = match filesystem { "ntfs" => "NTFS", "fat32" => "FAT32", _ => "exFAT" };
    let style_l = if gpt { "gpt" } else { "mbr" };
    let fs_l = fs.to_lowercase();
    let label = clean_label(label);
    let script = format!(r#"
$ErrorActionPreference = 'Stop'
$d = Get-Disk -Number {n}
if ($d.IsBoot -or $d.IsSystem -or $d.BusType -ne 'USB') {{ throw 'Refused: this is not a removable USB stick.' }}
if ($d.IsOffline) {{ Set-Disk -Number {n} -IsOffline $false }}
if ($d.IsReadOnly) {{ Set-Disk -Number {n} -IsReadOnly $false }}
# diskpart werkt betrouwbaarder op USB-sticks dan Clear-Disk/Initialize-Disk
$size = if ('{fs}' -eq 'FAT32' -and $d.Size -gt 32GB) {{ ' size=32000' }} else {{ '' }}
$cmds = @(
  'select disk {n}', 'clean', 'rescan', 'select disk {n}',
  'convert {style_l} noerr',
  "create partition primary$size",
  'format fs={fs_l} quick label="{label}"',
  'assign', 'exit'
)
$f = Join-Path $env:TEMP 'flashr-wipe.txt'
$cmds | Set-Content -Path $f -Encoding ASCII
$out = diskpart /s $f 2>&1 | Out-String
$code = $LASTEXITCODE
Remove-Item $f -ErrorAction SilentlyContinue
if ($code -ne 0) {{ throw "diskpart failed ($code): $out" }}
Start-Sleep -Seconds 2
Update-HostStorageCache
$v = Get-Partition -DiskNumber {n} | Get-Volume | Where-Object {{ $_.FileSystem }}
if (-not $v) {{ throw "No volume after formatting. $out" }}
'ok'
"#);
    let out = crate::util::powershell(&script).await?;
    if out.trim().ends_with("ok") { Ok(()) } else { Err(format!("Wiping failed.\n{}", out.trim())) }
}

#[cfg(target_os = "linux")]
pub async fn wipe_format(disk_id: &str, filesystem: &str, label: &str, gpt: bool) -> Result<(), String> {
    ensure_usb(disk_id).await?;
    if !disk_id.starts_with("/dev/") || disk_id.contains(|c: char| c.is_whitespace() || c == '\'') {
        return Err("Unknown disk.".into());
    }
    let label = clean_label(label);
    let (mkfs, lab) = match filesystem { "ntfs" => ("mkfs.ntfs -f -L", label.clone()), "fat32" => ("mkfs.vfat -F 32 -n", label.to_uppercase()), _ => ("mkfs.exfat -L", label.clone()) };
    let tool = mkfs.split_whitespace().next().unwrap_or_default();
    let found = ["/usr/sbin/", "/sbin/", "/usr/bin/"].iter().any(|d| std::path::Path::new(&format!("{d}{tool}")).exists());
    if !found {
        let pkg = match tool { "mkfs.ntfs" => "ntfsprogs", "mkfs.vfat" => "dosfstools", _ => "exfatprogs" };
        return Err(format!("{tool} is missing on this PC. Install it with: sudo dnf install {pkg}"));
    }
    crate::disks::unmount_all(disk_id).await?;
    let table = if gpt { "gpt" } else { "msdos" };
    // Partitienaam: /dev/sdb -> /dev/sdb1, /dev/nvme0n1 of /dev/mmcblk0 -> ...p1
    let part = if disk_id.chars().last().map(|c| c.is_ascii_digit()).unwrap_or(false) { format!("{disk_id}p1") } else { format!("{disk_id}1") };
    let script = format!(
        "set -e; wipefs -a '{disk_id}'; parted -s '{disk_id}' mklabel {table} mkpart primary 1MiB 100%; udevadm settle -t 10; \
         for i in 1 2 3 4 5 6 7 8 9 10; do [ -b '{part}' ] && break; sleep 1; done; wipefs -a '{part}' || true; {mkfs} '{lab}' '{part}'"
    );
    let out = tokio::process::Command::new("pkexec").args(["bash", "-c", &script]).output().await
        .map_err(|e| format!("Could not ask for administrator rights (pkexec): {e}"))?;
    match out.status.code() {
        Some(0) => {}
        Some(126) | Some(127) => return Err("Administrator rights were not given, so the stick was not changed.".into()),
        _ => return Err(format!("Wiping failed.\n{}", String::from_utf8_lossy(&out.stderr).trim())),
    }
    let _ = crate::disks::ensure_mounted(disk_id, 15).await;
    Ok(())
}

#[cfg(not(any(windows, target_os = "linux")))]
pub async fn wipe_format(disk_id: &str, _: &str, label: &str, _: bool) -> Result<(), String> {
    ensure_usb(disk_id).await?;
    let _ = clean_label(label);
    Err("Wiping is not available on this system yet.".into())
}

/// Start de stick in een virtuele pc (QEMU) om het bootmenu te testen.
/// Schrijven gaat naar een tijdelijke laag (snapshot=on), de stick zelf verandert niet.
/// QEMU wordt (nog) niet meegeleverd: Flashr zoekt een bestaande installatie.
pub async fn test_boot(disk_id: &str) -> Result<(), String> {
    ensure_usb(disk_id).await?;
    let qemu = find_qemu().ok_or("QEMU_MISSING")?;
    #[cfg(windows)]
    let drive = {
        let n: u32 = disk_id.parse().map_err(|_| "Unknown disk.")?;
        format!(r"\\.\PhysicalDrive{n}")
    };
    #[cfg(not(windows))]
    let drive = disk_id.to_string();
    // cache=none: QEMU leest direct van de stick en niet uit een oude cache, zodat nieuwe ISO's zichtbaar zijn
    let args = [
        "-name".to_string(), "Flashr test".into(),
        "-m".into(), "2048".into(),
        "-drive".into(), format!("file={drive},format=raw,snapshot=on,media=disk,cache=none"),
        "-boot".into(), "c".into(),
        // Snelste versneller die werkt, anders gewone emulatie (QEMU probeert ze op volgorde)
        "-accel".into(), (if cfg!(windows) { "whpx" } else { "kvm" }).into(),
        "-accel".into(), "tcg".into(),
    ];
    #[cfg(windows)]
    let mut cmd = {
        // Eerst alles wat Windows nog vasthoudt naar de stick schrijven
        if let Some(l) = crate::disks::list().await?.into_iter().find(|d| d.id == disk_id).and_then(|d| d.mount) {
            let letter: String = l.chars().take(1).collect();
            let _ = crate::util::powershell_for(&format!("Write-VolumeCache -DriveLetter {letter}"), 20).await;
        }
        let mut c = tokio::process::Command::new(&qemu);
        c.args(&args);
        c
    };
    #[cfg(not(windows))]
    let mut cmd = {
        // pkexec wist de omgeving: geef het scherm mee, anders kan QEMU geen venster openen.
        // Vooraf sync + buffers legen, zodat QEMU dezelfde bestanden ziet als de pc.
        let mut c = tokio::process::Command::new("pkexec");
        c.args(["sh", "-c", "sync; blockdev --flushbufs \"$1\" 2>/dev/null; shift; exec \"$@\"", "sh", &drive, "env"]);
        for k in ["DISPLAY", "XAUTHORITY", "WAYLAND_DISPLAY", "XDG_RUNTIME_DIR"] {
            if let Ok(v) = std::env::var(k) { c.arg(format!("{k}={v}")); }
        }
        c.arg(&qemu).args(&args);
        c
    };
    let mut child = cmd.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::piped())
        .spawn().map_err(|e| format!("Could not start the virtual PC: {e}"))?;
    // Stopt QEMU binnen een paar seconden met een fout? Dan tonen we wat QEMU zegt.
    if let Ok(Ok(st)) = tokio::time::timeout(std::time::Duration::from_secs(4), child.wait()).await {
        if !st.success() {
            use tokio::io::AsyncReadExt;
            let mut err = String::new();
            if let Some(mut e) = child.stderr.take() { let _ = e.read_to_string(&mut err).await; }
            if st.code() == Some(126) || st.code() == Some(127) { return Err("Administrator rights were not given.".into()); }
            let last: Vec<&str> = err.lines().filter(|l| !l.trim().is_empty()).collect();
            return Err(format!("The virtual PC stopped: {}", last.iter().rev().take(3).rev().cloned().collect::<Vec<_>>().join(" ")));
        }
    }
    // Blijft QEMU draaien: uitvoer blijven lezen tot het venster dicht is (anders loopt de pijp vol)
    tokio::spawn(async move {
        use tokio::io::AsyncReadExt;
        if let Some(mut e) = child.stderr.take() { let mut sink = Vec::new(); let _ = e.read_to_end(&mut sink).await; }
        let _ = child.wait().await;
    });
    Ok(())
}

/// Installeert QEMU via de officiële route van het systeem: winget op Windows, dnf/apt op Linux.
pub async fn install_qemu() -> Result<(), String> {
    if find_qemu().is_some() { return Ok(()); }
    #[cfg(windows)]
    {
        let out = tokio::process::Command::new("winget")
            .args(["install", "--id", "SoftwareFreedomConservancy.QEMU", "-e", "--silent", "--scope", "machine",
                   "--accept-package-agreements", "--accept-source-agreements", "--disable-interactivity"])
            .creation_flags(0x0800_0000)
            .output().await
            .map_err(|_| "Windows has no winget (App Installer). Install QEMU from qemu.weilnetz.de and try again.".to_string())?;
        if find_qemu().is_none() {
            let txt = String::from_utf8_lossy(&out.stdout);
            let last: Vec<&str> = txt.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
            return Err(format!("QEMU could not be installed. {}", last.iter().rev().take(2).rev().cloned().collect::<Vec<_>>().join(" ")));
        }
        Ok(())
    }
    #[cfg(target_os = "linux")]
    {
        let cmd = "if command -v dnf >/dev/null; then dnf install -y qemu-system-x86; \
                   elif command -v apt-get >/dev/null; then apt-get install -y qemu-system-x86; \
                   elif command -v zypper >/dev/null; then zypper -n install qemu-x86; \
                   elif command -v pacman >/dev/null; then pacman -S --noconfirm qemu-system-x86; else exit 3; fi";
        let st = tokio::process::Command::new("pkexec").args(["sh", "-c", cmd]).status().await.map_err(|e| e.to_string())?;
        match st.code() {
            Some(126) | Some(127) => Err("Administrator rights were not given.".into()),
            Some(3) => Err("No known package manager found. Install QEMU yourself and try again.".into()),
            _ if find_qemu().is_some() => Ok(()),
            _ => Err("QEMU could not be installed. Check your internet connection and try again.".into()),
        }
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    { Err("Not available on this system yet.".into()) }
}

fn find_qemu() -> Option<std::path::PathBuf> {
    let exe = if cfg!(windows) { "qemu-system-x86_64.exe" } else { "qemu-system-x86_64" };
    let mut dirs: Vec<std::path::PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    if cfg!(windows) {
        dirs.push(r"C:\Program Files\qemu".into());
        if let Some(pf) = std::env::var_os("ProgramFiles") { dirs.push(std::path::PathBuf::from(pf).join("qemu")); }
    }
    dirs.into_iter().map(|d| d.join(exe)).find(|p| p.exists())
}

/// Stick veilig verwijderen: alles wegschrijven en ontkoppelen, zodat hij eruit kan.
pub async fn eject(disk_id: &str) -> Result<(), String> {
    ensure_usb(disk_id).await?;
    let disk = crate::disks::list().await?.into_iter().find(|d| d.id == disk_id).ok_or("Stick not found.")?;
    #[cfg(windows)]
    {
        let letter: String = disk.mount.unwrap_or_default().chars().take(1).collect();
        if letter.is_empty() { return Err("The stick has no drive letter.".into()); }
        let script = format!(r#"
$ErrorActionPreference = 'Stop'
$v = (New-Object -ComObject Shell.Application).Namespace(17).ParseName('{letter}:')
if (-not $v) {{ throw 'Drive not found' }}
$v.InvokeVerb('Eject')
Start-Sleep -Milliseconds 1500
if (Test-Path '{letter}:\') {{ throw 'The stick is still in use. Close open files and try again.' }}
"#);
        crate::util::powershell(&script).await.map(|_| ())
    }
    #[cfg(not(windows))]
    {
        let _ = disk;
        #[cfg(target_os = "linux")]
        crate::disks::unmount_all(disk_id).await?;
        let out = tokio::process::Command::new("udisksctl").args(["power-off", "-b", disk_id]).output().await.map_err(|e| e.to_string())?;
        if out.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&out.stderr).trim().to_string()) }
    }
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry { pub name: String, pub is_dir: bool, pub size: u64 }

/// Wat er nu op de stick staat (bovenste map), om te laten zien voordat er gewist wordt.
pub async fn contents(disk_id: &str) -> Result<Vec<Entry>, String> {
    ensure_usb(disk_id).await?;
    let Some(root) = crate::builder::mount_of(disk_id).await? else { return Ok(vec![]) };
    let mut out = vec![];
    for e in std::fs::read_dir(&root).map_err(|e| e.to_string())?.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        if name == "System Volume Information" || name.starts_with('$') || name == "lost+found" { continue; }
        let md = match e.metadata() { Ok(m) => m, Err(_) => continue };
        out.push(Entry { name, is_dir: md.is_dir(), size: if md.is_dir() { 0 } else { md.len() } });
    }
    out.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    Ok(out)
}

/// Veilig wissen: de hele stick 1x (nullen) of 3x (willekeurig, willekeurig, nullen) overschrijven,
/// daarna gewoon formatteren met wipe_format. Alleen USB-sticks (ensure_usb + IsBoot/IsSystem-check).
/// Let op: door wear-leveling in flashgeheugen is 100% wissen van verborgen reservecellen niet te garanderen.
pub async fn overwrite(app: tauri::AppHandle, disk_id: &str, passes: u8) -> Result<(), String> {
    use tauri::Emitter;
    ensure_usb(disk_id).await?;
    let size = crate::disks::list().await?.into_iter().find(|d| d.id == disk_id).map(|d| d.size_bytes).ok_or("Unknown disk.")?;
    let emit = move |pass: u8, p: f64| { let _ = app.emit("wipe-progress", serde_json::json!({ "pass": pass, "passes": passes, "progress": p })); };
    #[cfg(windows)]
    {
        let n: u32 = disk_id.parse().map_err(|_| "Unknown disk.")?;
        // Eerst alle partities weg (zelfde veiligheidscheck als bij formatteren), dan mag er rauw geschreven worden
        let script = format!(r#"
$ErrorActionPreference = 'Stop'
$d = Get-Disk -Number {n}
if ($d.IsBoot -or $d.IsSystem -or $d.BusType -ne 'USB') {{ throw 'Refused: this is not a removable USB stick.' }}
$f = Join-Path $env:TEMP 'flashr-clean.txt'
@('select disk {n}', 'clean', 'exit') | Set-Content -Path $f -Encoding ASCII
diskpart /s $f | Out-Null
Remove-Item $f -ErrorAction SilentlyContinue
'ok'
"#);
        let out = crate::util::powershell(&script).await?;
        if !out.trim().ends_with("ok") { return Err(format!("Wiping failed.\n{}", out.trim())); }
        let dev = format!(r"\\.\PhysicalDrive{n}");
        tauri::async_runtime::spawn_blocking(move || raw_passes(&dev, size, passes, &emit)).await.map_err(|e| e.to_string())??;
        Ok(())
    }
    #[cfg(target_os = "linux")]
    {
        use tokio::io::AsyncReadExt;
        if !disk_id.starts_with("/dev/") || disk_id.contains(|c: char| c.is_whitespace() || c == '\'') { return Err("Unknown disk.".into()); }
        crate::disks::unmount_all(disk_id).await?;
        let mut script = String::from("set -e; ");
        for p in 1..=passes {
            let src = if p == passes { "/dev/zero" } else { "/dev/urandom" };
            script += &format!("echo PASS {p} >&2; head -c {size} {src} | dd of='{disk_id}' bs=4M iflag=fullblock oflag=direct status=progress; ");
        }
        script += "sync";
        let mut child = tokio::process::Command::new("pkexec").args(["bash", "-c", &script])
            .stderr(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).spawn()
            .map_err(|e| format!("Could not ask for administrator rights (pkexec): {e}"))?;
        let mut err = child.stderr.take().unwrap();
        let mut buf = [0u8; 4096];
        let mut line = String::new();
        let mut all = String::new();
        let mut pass = 1u8;
        loop {
            let n = err.read(&mut buf).await.unwrap_or(0);
            if n == 0 { break; }
            for ch in String::from_utf8_lossy(&buf[..n]).chars() {
                if ch == '\r' || ch == '\n' {
                    if let Some(p) = line.strip_prefix("PASS ") { pass = p.trim().parse().unwrap_or(pass); }
                    else if let Some(b) = line.split_whitespace().next().and_then(|x| x.parse::<u64>().ok()) { emit(pass, b as f64 / size.max(1) as f64); }
                    if all.len() < 4000 { all += &line; all.push('\n'); }
                    line.clear();
                } else { line.push(ch); }
            }
        }
        let st = child.wait().await.map_err(|e| e.to_string())?;
        match st.code() {
            Some(0) => Ok(()),
            Some(126) | Some(127) => Err("Administrator rights were not given, so the stick was not changed.".into()),
            _ => Err(format!("Overwriting failed.\n{}", all.trim())),
        }
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    { let _ = (size, emit); Err("Not available on this system yet.".into()) }
}

#[cfg(windows)]
fn raw_passes(dev: &str, size: u64, passes: u8, emit: &dyn Fn(u8, f64)) -> Result<(), String> {
    use std::io::{Seek, SeekFrom, Write};
    const B: usize = 4 << 20;
    let mut buf = crate::health::Aligned::new(B);
    for pass in 1..=passes {
        let mut f = std::fs::OpenOptions::new().write(true).open(dev).map_err(|e| format!("Could not open the stick for writing: {e}"))?;
        f.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
        let mut x: u64 = 0x9E37_79B9_7F4A_7C15 ^ (pass as u64) ^ std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(1);
        let mut done = 0u64;
        while done < size {
            let n = ((size - done) as usize).min(B) / 512 * 512;
            if n == 0 { break; }
            let b = &mut buf.buf()[..n];
            if pass == passes { b.fill(0); } else {
                for c in b.chunks_exact_mut(8) { x ^= x << 13; x ^= x >> 7; x ^= x << 17; c.copy_from_slice(&x.to_le_bytes()); }
            }
            f.write_all(b).map_err(|e| format!("Write failed at {} MB: {e}", done >> 20))?;
            done += n as u64;
            if (done >> 20) % 64 == 0 { emit(pass, done as f64 / size as f64); }
        }
        f.flush().ok();
        f.sync_all().ok();
        emit(pass, 1.0);
    }
    Ok(())
}
