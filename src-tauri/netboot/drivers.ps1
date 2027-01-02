# Flashr: after OSDCloud has put Windows on the disk, look up drivers for the network and storage chips it does not know yet.
# They come from the Microsoft Update Catalog, so the brand of the PC does not matter. Nothing here may ever stop the installation.
param($Server = "@SRV@", $Root = "C:", $Ids)
$ErrorActionPreference = "Stop"; $ProgressPreference = "SilentlyContinue"
$site = "https://www.catalog.update.microsoft.com"
$tmp = "$Root\Windows\Temp\flashr-drivers"
function Say($text) { Write-Host "Flashr: $text"; try { [void](Invoke-WebRequest "http://$Server/say/$([uri]::EscapeDataString($text))" -UseBasicParsing -TimeoutSec 5) } catch { } }
function Known($id) { [bool](Get-ChildItem "$Root\Windows\INF\*.inf" | Select-String -SimpleMatch $id -List | Select-Object -First 1) }

# Newest drivers first that fit this Windows
function Find($id, $build) {
  $html = (Invoke-WebRequest "$site/Search.aspx?q=$([uri]::EscapeDataString($id))" -UseBasicParsing -TimeoutSec 60).Content
  $from = @{ "21H2" = 22000; "22H2" = 22621; "23H2" = 22631; "24H2" = 26100; "25H2" = 26200 }
  $rows = foreach ($m in [regex]::Matches($html, '(?s)<tr id="([0-9a-f-]{36})_R\d+".*?</tr>')) {
    $text = ($m.Value -replace '<[^>]+>', ' ' -replace '\s+', ' ').Trim()
    if ($build -ge 22000) {
      if ($text -notmatch "Windows 11") { continue }
      $v = [regex]::Match($text, "Windows 11[^,]*, version (\d\dH\d)").Groups[1].Value
      if ($v -and (-not $from[$v] -or $from[$v] -gt $build)) { continue }
    } elseif ($text -notmatch "Windows 10") { continue }
    $d = [regex]::Match($text, "\b(\d{1,2})/(\d{1,2})/(\d{4})\b")
    [pscustomobject]@{ Id = $m.Groups[1].Value; Text = ($text -split " Windows 1[01]")[0]; Date = if ($d.Success) { "{0:d4}{1:d2}{2:d2}" -f [int]$d.Groups[3].Value, [int]$d.Groups[1].Value, [int]$d.Groups[2].Value } else { "0" } }
  }
  @($rows | Sort-Object Date -Descending | Select-Object -First 4)
}

function Add($id, $row) {
  $body = @{ updateIDs = '[{"size":0,"languages":"","uidInfo":"' + $row.Id + '","updateID":"' + $row.Id + '"}]' }
  $page = (Invoke-WebRequest "$site/DownloadDialog.aspx" -Method Post -Body $body -UseBasicParsing -TimeoutSec 60).Content
  $link = [regex]::Match($page, "https?://[a-z0-9.]+\.(?:windowsupdate|microsoft)\.com/[^'""]+\.cab").Value
  if (-not $link) { return $false }
  Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
  [void](New-Item -ItemType Directory "$tmp\x" -Force)
  Invoke-WebRequest $link -OutFile "$tmp\d.cab" -UseBasicParsing -TimeoutSec 300
  [void](& expand.exe "$tmp\d.cab" "-F:*" "$tmp\x")
  $inf = @(Get-ChildItem "$tmp\x" -Recurse -Filter *.inf | Where-Object { Select-String -Path $_.FullName -SimpleMatch $id -Quiet })
  # DISM refuses a driver that is not signed or not made for this kind of PC
  foreach ($i in $inf) { [void](& dism.exe "/Image:$Root\" /Add-Driver "/Driver:$($i.FullName)"); if ($LASTEXITCODE -eq 0) { return $true } }
  $false
}

# The hash for Windows Autopilot only exists in a running Windows: a service sends it at the first start and then removes itself.
# Not in SetupComplete.cmd: OSDCloud writes that file itself, and Windows skips it with a license from the BIOS
function Autopilot {
  $script = @'
@AUTOPILOT@
'@
  $script | Set-Content "$Root\Windows\Temp\flashr-autopilot.ps1" -Encoding ascii
  [void](& reg.exe load HKLM\FlashrSys "$Root\Windows\System32\config\SYSTEM"); if ($LASTEXITCODE) { throw "the registry does not open" }
  try {
    $n = (Get-ItemProperty HKLM:\FlashrSys\Select).Default
    $k = "HKLM\FlashrSys\ControlSet{0:d3}\Services\FlashrAutopilot" -f $n
    $run = '%SystemRoot%\System32\cmd.exe /c start "" /b powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File %SystemRoot%\Temp\flashr-autopilot.ps1'
    foreach ($v in @("Type", "REG_DWORD", 16), @("Start", "REG_DWORD", 2), @("ErrorControl", "REG_DWORD", 0), @("ObjectName", "REG_SZ", "LocalSystem"), @("ImagePath", "REG_EXPAND_SZ", $run.Replace('"', '\"'))) {
      [void](& reg.exe add $k /v $v[0] /t $v[1] /d $v[2] /f); if ($LASTEXITCODE) { throw "the service was not added" }
    }
  } finally { [gc]::Collect(); [gc]::WaitForPendingFinalizers(); [void](& reg.exe unload HKLM\FlashrSys) }
}

# After "Reinstall" without Autopilot: the file that gives this PC to an organization does not stay in the new Windows
function Clear-Json {
  if ("@FREE@" -ne "yes") { return }
  $f = "$Root\Windows\Provisioning\Autopilot\AutopilotConfigurationFile.json"
  Get-Item $f, "$Root\OSDCloud\Autopilot\Profiles\*.json", "$Root\OSDCloud\Config\AutopilotJSON\*.json" -Force -ErrorAction SilentlyContinue | Remove-Item -Force
  if (Test-Path $f) { Say "the Autopilot file could not be removed" } else { Say "there is no Autopilot file in the new Windows" }
}

try {
  if (-not (Test-Path "$Root\Windows\System32\ntoskrnl.exe")) { exit 0 }
  try { Clear-Json } catch { Say "the Autopilot file could not be removed: $($_.Exception.Message)" }
  try { Autopilot } catch { Say "no Autopilot hash from this PC: $($_.Exception.Message)" }
  [Net.ServicePointManager]::SecurityProtocol = "Tls12"
  $build = (Get-Item "$Root\Windows\System32\ntoskrnl.exe").VersionInfo.FileBuildPart
  if (-not $Ids) {
    # Network (class 02) and storage behind Intel RST or RAID (class 0104). Without a driver Windows knows no class, but the chip still tells it
    $Ids = @(Get-CimInstance Win32_PnPEntity | Where-Object { $_.PNPClass -eq "Net" -or "$($_.CompatibleID)" -match "CC_(02|0104)" } |
      ForEach-Object { [regex]::Match("$($_.HardwareID)", "(PCI\\VEN_[0-9A-F]{4}&DEV_[0-9A-F]{4}|USB\\VID_[0-9A-F]{4}&PID_[0-9A-F]{4})").Value } | Where-Object { $_ } | Select-Object -Unique)
  }
  $todo = @($Ids | Where-Object { -not (Known $_) })
  if (-not $todo) { Say "Windows already has the network drivers for this PC"; exit 0 }
  foreach ($id in $todo) {
    try {
      $done = $null
      foreach ($row in Find $id $build) { if (Add $id $row) { $done = $row; break } }
      if ($done) { Say "driver installed for ${id}: $($done.Text)" } else { Say "no driver found at Microsoft for $id" }
    } catch { Say "driver for $id failed: $($_.Exception.Message)" }
  }
} catch { Say "looking for drivers failed: $($_.Exception.Message)" }
Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
exit 0
