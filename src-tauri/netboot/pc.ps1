# "Update this PC" in the app. $mode: info, find or install (with $id, the update to install). Answers in JSON.
$ErrorActionPreference = "Stop"; $ProgressPreference = "SilentlyContinue"
[Console]::OutputEncoding = [Text.Encoding]::UTF8
@COMMON@
function Version($title) { [regex]::Match($title, "(\d+(\.\d+){1,3})\s*$").Groups[1].Value }
if ($mode -eq "info") {
  $pc = Get-CimInstance Win32_ComputerSystem; $b = Get-CimInstance Win32_BIOS; $os = Get-CimInstance Win32_OperatingSystem
  # Lenovo puts the normal name somewhere else
  $model = if ("$($pc.Manufacturer)" -match "lenovo") { (Get-CimInstance Win32_ComputerSystemProduct).Version } else { $pc.Model }
  $board = Get-CimInstance Win32_BaseBoard
  # A PC someone built has no name of its own, only that of the board
  if ("$model" -notmatch "\w" -or "$model" -match "System Product Name|To be filled|Default string") { $maker = $board.Manufacturer; $model = $board.Product } else { $maker = $pc.Manufacturer }
  $p = Power; $has = [bool](Get-CimInstance Win32_Battery)
  $lock = try { Protection } catch { 0 }
  @{ maker = "$maker".Trim(); model = "$model".Trim(); system = "$($os.Caption)".Replace("Microsoft ", "").Trim(); bios = "$($b.SMBIOSBIOSVersion)".Trim()
    biosDate = $(if ($b.ReleaseDate) { $b.ReleaseDate.ToString("yyyy-MM-dd") } else { "" }); battery = $(if ($has) { [int]($p.BatteryLifePercent * 100) } else { $null })
    plugged = "$($p.PowerLineStatus)" -ne "Offline"; locked = $lock -eq 1 } | ConvertTo-Json -Compress
}
elseif ($mode -eq "find") {
  $all = Find-Updates (Session)
  $have = if ($all) { @(Get-CimInstance Win32_PnPSignedDriver | Where-Object DriverVersion) } else { @() }
  $list = foreach ($u in $all) {
    $old = $have | Where-Object { $_.HardWareID -eq $u.DriverHardwareID } | Select-Object -First 1
    @{ id = $u.Identity.UpdateID; name = $(if ($u.DriverModel) { "$($u.DriverModel)" } else { "$($u.Title)" }); title = "$($u.Title)"; version = Version $u.Title; now = "$($old.DriverVersion)"; bios = [bool](Bios $u) }
  }
  ConvertTo-Json -Compress -InputObject @($list)
}
else {
  $session = Session
  $u = Find-Updates $session | Where-Object { $_.Identity.UpdateID -eq $id } | Select-Object -First 1
  if (-not $u) { throw "GONE" }
  if (Bios $u) {
    if (-not (Plugged)) { throw "POWER" }
    [void](Pause-BitLocker); [void](Install $session $u)
    @{ restart = $true } | ConvertTo-Json -Compress
  } else { @{ restart = Install $session $u } | ConvertTo-Json -Compress }
}
