# Flashr: runs in a Windows 10 or 11 that was just installed with FlashrNet. Gets the drivers and the BIOS update for this PC from
# Windows Update, once someone has answered the first questions of Windows. After that this script and its service are gone.
# It never restarts the PC by itself: a BIOS update is ready then, and the PC installs it at its next restart.
param($Me = $PSCommandPath, $Server = "@SRV@")
$ErrorActionPreference = "Stop"; $ProgressPreference = "SilentlyContinue"
$name = "FlashrUpdates"
if (-not $Me) {
  # Windows Setup runs this from the answer file ($s is this text): put it on the disk and start it with every start of Windows
  $f = "$env:SystemRoot\Temp\flashr-updates.ps1"
  Set-Content $f $s -Encoding ascii
  [void](New-Service $name -StartupType Automatic -BinaryPathName "$env:SystemRoot\System32\cmd.exe /c start `"`" /b powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File $f")
  return
}
$log = [IO.Path]::ChangeExtension($Me, "log"); $list = [IO.Path]::ChangeExtension($Me, "txt")
$since = (Get-Item $Me).LastWriteTimeUtc
function Say($text) {
  Add-Content $log "$(Get-Date -Format s) $text"
  try { [void](Invoke-WebRequest "http://$Server/say/$([uri]::EscapeDataString($text))" -UseBasicParsing -TimeoutSec 5) } catch { }
}
function Finish($text) { Say $text; [void](& sc.exe delete $name); Remove-Item $Me, $list -Force -ErrorAction SilentlyContinue }
# What was tried already, also before a restart: one line for each time
function Times($u) { @(Get-Content $list -ErrorAction SilentlyContinue | Where-Object { $_ -eq $u.Identity.UpdateID }).Count }
function Bios($u) { $u.DriverClass -eq "Firmware" -or $u.Title -match " - Firmware - " }

# A BIOS update changes what BitLocker checks at the start. Without a pause until the next restart Windows asks for the recovery key
function Pause-BitLocker {
  $v = Get-CimInstance -Namespace root/cimv2/Security/MicrosoftVolumeEncryption -ClassName Win32_EncryptableVolume -Filter "DriveLetter='$env:SystemDrive'"
  if (-not $v -or (Invoke-CimMethod $v GetProtectionStatus).ProtectionStatus -eq 0) { return }
  [void](Invoke-CimMethod $v DisableKeyProtectors -Arguments @{ DisableCount = [uint32]1 })
  if ((Invoke-CimMethod $v GetProtectionStatus).ProtectionStatus -ne 0) { throw "BitLocker could not be paused" }
  Say "BitLocker is paused until the next restart"
}
function Plugged {
  Add-Type -AssemblyName System.Windows.Forms
  $p = [System.Windows.Forms.SystemInformation]::PowerStatus
  "$($p.PowerLineStatus)" -ne "Offline" -and $p.BatteryLifePercent -ge 0.3
}

# True when Windows wants a restart for it
function Install($session, $u) {
  Add-Content $list $u.Identity.UpdateID
  if (-not $u.EulaAccepted) { $u.AcceptEula() }
  $one = New-Object -ComObject Microsoft.Update.UpdateColl; [void]$one.Add($u)
  $d = $session.CreateUpdateDownloader(); $d.Updates = $one; [void]$d.Download()
  $i = $session.CreateUpdateInstaller(); $i.Updates = $one; $r = $i.Install()
  if ($r.ResultCode -ne 2) { throw "Windows Update gave result $($r.ResultCode)" }
  $r.RebootRequired
}

# Not during the first questions: a new network driver would break the connection there
while ($true) { $x = Get-ItemProperty HKLM:\SYSTEM\Setup; if ($x.OOBEInProgress -ne 1 -and $x.SystemSetupInProgress -ne 1) { break }; Start-Sleep 15 }
if (-not (Test-Path $list)) {
  # A new Windows can be hours off, and Windows Update does not work then
  try {
    $now = [DateTimeOffset]::FromUnixTimeSeconds([long]"$((Invoke-WebRequest "http://$Server/time" -UseBasicParsing -TimeoutSec 10).Content)")
    if ([math]::Abs(($now - [DateTimeOffset]::UtcNow).TotalSeconds) -gt 30) { [void](Set-Date $now.LocalDateTime); (Get-Item $Me).LastWriteTimeUtc = $since = $now.UtcDateTime }
  } catch { }
  Set-Content $list "start"
}

$restart = $false; $staged = $false; $told = ""
while ($true) {
  if ([math]::Abs(((Get-Date).ToUniversalTime() - $since).TotalDays) -gt 14) { Finish "stopped looking for drivers and BIOS after two weeks"; return }
  try {
    $session = New-Object -ComObject Microsoft.Update.Session
    $search = $session.CreateUpdateSearcher(); $search.ServerSelection = 2
    $all = @($search.Search("IsInstalled=0 and Type='Driver' and IsHidden=0").Updates | Where-Object { $_.Title -notmatch "Preview" })
  } catch {
    # No internet yet
    if ($told -ne "net") { $told = "net"; Say "waiting for internet to look up drivers and the BIOS update" }
    Start-Sleep 60; continue
  }
  $drivers = @($all | Where-Object { -not (Bios $_) -and (Times $_) -lt 2 })
  # Once only: a BIOS that refuses an update does so the next time too
  $bios = @($all | Where-Object { (Bios $_) -and (Times $_) -lt 1 })
  if ($drivers) {
    foreach ($u in $drivers) { try { if (Install $session $u) { $restart = $true }; Say "driver installed: $($u.Title)" } catch { Say "driver $($u.Title) failed: $($_.Exception.Message)"; Start-Sleep 60 } }
    continue
  }
  if (-not $bios) { break }
  if (-not (Plugged)) {
    if ($told -ne "power") { $told = "power"; Say "a BIOS update is waiting: connect the charger of this PC (battery at least 30%)" }
    Start-Sleep 60; continue
  }
  foreach ($u in $bios) { try { Pause-BitLocker; if (Install $session $u) { $restart = $true }; $staged = $restart = $true; Say "BIOS or firmware update ready, it installs at the next restart: $($u.Title)" } catch { Say "BIOS or firmware update $($u.Title) failed: $($_.Exception.Message)"; if (-not (Times $u)) { Add-Content $list $u.Identity.UpdateID } } }
}
if (-not $restart) { Finish "drivers and BIOS are up to date, as far as Windows Update has them"; return }
Say "restart this PC to finish the drivers and BIOS. Keep the charger connected"
# Windows can turn on device encryption in the meantime, when someone signs in with a Microsoft account
while ($staged) { Start-Sleep 60; try { Pause-BitLocker } catch { } }
