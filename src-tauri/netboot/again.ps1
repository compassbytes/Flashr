# "Reinstall" from FlashrNet, on the laptop itself. Runs as the system. $mode: look, check-net, check-reset, clean, pause or reset.
$ErrorActionPreference = "Stop"; $ProgressPreference = "SilentlyContinue"
[Console]::OutputEncoding = [Text.Encoding]::UTF8
@COMMON@
# The file with which a tool like OSDCloud gives a laptop to an organization. It stays behind when the laptop is removed from Intune.
# This does not change whose laptop it is: Microsoft keeps that, and only an administrator can change it there.
function Left {
  @("$env:SystemRoot\Provisioning\Autopilot\AutopilotConfigurationFile.json", "$env:SystemDrive\OSDCloud\Autopilot\Profiles\*.json", "$env:SystemDrive\OSDCloud\Config\AutopilotJSON\*.json") |
    ForEach-Object { Get-ChildItem $_ -Force -File -ErrorAction SilentlyContinue }
}
function Read-Key($path, $name) { "$((Get-ItemProperty $path -ErrorAction SilentlyContinue).$name)".Trim() }
# Whose laptop is it, as far as this Windows knows
function Org {
  $cloud = "HKLM:\SYSTEM\CurrentControlSet\Control\CloudDomainJoin"
  $join = Get-ChildItem "$cloud\JoinInfo" -ErrorAction SilentlyContinue | Select-Object -First 1
  if ($join) {
    $name = Read-Key "$cloud\TenantInfo\$(Read-Key $join.PSPath TenantId)" DisplayName
    if (-not $name) { $name = "$(Read-Key $join.PSPath UserEmail)".Split("@")[-1] }
    if ($name) { return $name } else { return "Microsoft Entra ID" }
  }
  foreach ($k in Get-ChildItem HKLM:\SOFTWARE\Microsoft\Enrollments -ErrorAction SilentlyContinue) {
    if ((Read-Key $k.PSPath ProviderID) -eq "MS DM Server" -and (Read-Key $k.PSPath EnrollmentState) -eq "1") {
      $name = "$(Read-Key $k.PSPath UPN)".Split("@")[-1]
      if ($name) { return $name } else { return "Microsoft Intune" }
    }
  }
  # Known at Microsoft, but nobody signed in yet
  if (-not (Left)) { return Read-Key HKLM:\SOFTWARE\Microsoft\Provisioning\Diagnostics\Autopilot CloudAssignedTenantDomain }
  ""
}
function Cards { @(Get-NetAdapter -Physical -ErrorAction SilentlyContinue | Where-Object { "$($_.MediaType)" -eq "802.3" }) }

if ($mode -eq "look") {
  $disk = Get-Disk -Number (Get-Partition -DriveLetter $env:SystemDrive[0]).DiskNumber
  $keys = [regex]::Match("$(& dism.exe /online /get-intl)", "\b[0-9a-fA-F]{4}:[0-9a-fA-F]{8}\b").Value
  @{ serial = "$((Get-CimInstance Win32_BIOS).SerialNumber)".Trim(); org = "$(Org)"; left = [bool](Left); macs = @(Cards | ForEach-Object { $_.MacAddress.Replace("-", ":").ToLower() } | Select-Object -Unique)
    disk = $(if ("$($disk.PartitionStyle)" -eq "GPT") { "$($disk.Guid)".Trim("{}").ToLower() } else { "" }); edition = Read-Key "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion" EditionID
    locale = (Get-WinSystemLocale).Name; keys = $keys } | ConvertTo-Json -Compress
}
elseif ($mode -eq "check-net") {
  $up = @(Cards | Where-Object { "$($_.Status)" -eq "Up" }); if (-not $up) { throw "NO_CABLE" }
  ConvertTo-Json -Compress -InputObject @($up | ForEach-Object { $_.MacAddress.Replace("-", ":").ToLower() })
}
elseif ($mode -eq "check-reset") {
  # Only when it is on, the location of the recovery tools is in the answer
  if ("$(& reagentc.exe /info)" -notmatch "harddisk\d") { [void](& reagentc.exe /enable); if ("$(& reagentc.exe /info)" -notmatch "harddisk\d") { throw "NO_RECOVERY" } }
  try { $w = Get-CimInstance -Namespace root\cimv2\mdm\dmmap -ClassName MDM_RemoteWipe -Filter "ParentID='./Vendor/MSFT' and InstanceID='RemoteWipe'" } catch { $w = $null }
  if (-not $w) { throw "NO_RESET" }
  "[]"
}
elseif ($mode -eq "clean") {
  $f = @(Left) + @(Get-Item "$env:SystemRoot\ServiceState\wmansvc\AutopilotDDSZTDFile.json" -Force -ErrorAction SilentlyContinue)
  $f | Where-Object { $_ } | Remove-Item -Force
  if (Left) { throw "JSON_STAYS" }
  "[]"
}
elseif ($mode -eq "pause") { [void](Pause-BitLocker); "[]" }
elseif ($mode -eq "reset") {
  # The same as "Reset this PC" with everything removed. Windows restarts by itself
  $s = New-CimSession
  $w = Get-CimInstance -CimSession $s -Namespace root\cimv2\mdm\dmmap -ClassName MDM_RemoteWipe -Filter "ParentID='./Vendor/MSFT' and InstanceID='RemoteWipe'"
  $p = New-Object Microsoft.Management.Infrastructure.CimMethodParametersCollection
  $p.Add([Microsoft.Management.Infrastructure.CimMethodParameter]::Create("param", "", "String", "In"))
  [void]$s.InvokeMethod("root\cimv2\mdm\dmmap", $w, "doWipeMethod", $p)
  "[]"
}
