# Shared by updates.ps1 (a new Windows) and pc.ps1 ("Update this PC" in the app): drivers and BIOS from Windows Update.
function Bios($u) { $u.DriverClass -eq "Firmware" -or $u.Title -match " - Firmware - " }

# 0 = no BitLocker on this disk, 1 = on, 2 = there but paused or not protecting yet
function Protection {
  $v = Get-CimInstance -Namespace root/cimv2/Security/MicrosoftVolumeEncryption -ClassName Win32_EncryptableVolume -Filter "DriveLetter='$env:SystemDrive'"
  if (-not $v) { return 0 }
  if ((Invoke-CimMethod -InputObject $v -MethodName GetProtectionStatus).ProtectionStatus -ne 0) { return 1 }
  if ((Invoke-CimMethod -InputObject $v -MethodName GetConversionStatus).ConversionStatus) { 2 } else { 0 }
}
# A BIOS update changes what BitLocker checks at the start. Without a pause until the next restart Windows asks for the recovery key.
# True when this paused it
function Pause-BitLocker {
  if ((Protection) -ne 1) { return $false }
  $v = Get-CimInstance -Namespace root/cimv2/Security/MicrosoftVolumeEncryption -ClassName Win32_EncryptableVolume -Filter "DriveLetter='$env:SystemDrive'"
  [void](Invoke-CimMethod -InputObject $v -MethodName DisableKeyProtectors -Arguments @{ DisableCount = [uint32]1 })
  if ((Protection) -eq 1) { throw "BitLocker could not be paused" }
  $true
}
function Power {
  Add-Type -AssemblyName System.Windows.Forms
  [System.Windows.Forms.SystemInformation]::PowerStatus
}
function Plugged { $p = Power; "$($p.PowerLineStatus)" -ne "Offline" -and $p.BatteryLifePercent -ge 0.3 }

function Session { New-Object -ComObject Microsoft.Update.Session }
function Find-Updates($session) {
  $search = $session.CreateUpdateSearcher(); $search.ServerSelection = 2
  @($search.Search("IsInstalled=0 and Type='Driver' and IsHidden=0").Updates | Where-Object { $_.Title -notmatch "Preview" })
}
# True when Windows wants a restart for it
function Install($session, $u) {
  if (-not $u.EulaAccepted) { $u.AcceptEula() }
  $one = New-Object -ComObject Microsoft.Update.UpdateColl; [void]$one.Add($u)
  $d = $session.CreateUpdateDownloader(); $d.Updates = $one; [void]$d.Download()
  $i = $session.CreateUpdateInstaller(); $i.Updates = $one; $r = $i.Install()
  if ($r.ResultCode -ne 2) { throw "Windows Update gave result $($r.ResultCode)" }
  [bool]$r.RebootRequired
}
