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

try {
  if (-not (Test-Path "$Root\Windows\System32\ntoskrnl.exe")) { exit 0 }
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
