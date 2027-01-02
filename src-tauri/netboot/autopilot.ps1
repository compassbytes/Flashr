# Flashr: runs once in the Windows that was just installed, before anyone signs in. Sends the hardware hash for Windows Autopilot
# over the cable to the PC that Flashr runs on, and nowhere else. After that, or after a day, this script and its service are gone.
# With "Flashr Client" on in FlashrNet it installs that too, from the same PC.
# It also sets the clock: a new Windows can be hours off, and Autopilot does not work then.
param($Server = "@SRV@")
$ErrorActionPreference = "Stop"; $ProgressPreference = "SilentlyContinue"
$since = (Get-Item $PSCommandPath).LastWriteTimeUtc
$clock = $false
function Say($text) { try { [void](Invoke-WebRequest "http://$Server/say/$([uri]::EscapeDataString($text))" -UseBasicParsing -TimeoutSec 5) } catch { } }
@CLIENT@
@READY@
$sent = $false; $client = $false; $ready = $false
while ([math]::Abs(((Get-Date).ToUniversalTime() - $since).TotalHours) -lt 24) {
  if (-not $clock) {
    try {
      $now = [DateTimeOffset]::FromUnixTimeSeconds([long]"$((Invoke-WebRequest "http://$Server/time" -UseBasicParsing -TimeoutSec 10).Content)")
      $off = [int64]($now - [DateTimeOffset]::UtcNow).TotalSeconds
      if ([math]::Abs($off) -gt 30) { [void](Set-Date $now.LocalDateTime); $since = $since.AddSeconds($off); Say "the clock was $([math]::Round([math]::Abs($off) / 60)) minutes $(if ($off -gt 0) { 'slow' } else { 'fast' }) and is now right" }
      else { Say "the clock is right" }
      $clock = $true
    } catch { }
  }
  if (-not $ready) { $ready = Ready }
  if (-not $client) { $client = Client }
  if (-not $sent) { try {
    $hash = (Get-CimInstance -Namespace root/cimv2/mdm/dmmap -ClassName MDM_DevDetail_Ext01 -Filter "InstanceID='Ext' AND ParentID='./DevDetail'").DeviceHardwareData
    if ($hash) {
      $pc = Get-CimInstance Win32_ComputerSystem
      $say = foreach ($v in "$($pc.Manufacturer)", "$($pc.Model)", "$((Get-CimInstance Win32_BIOS).SerialNumber)") { [uri]::EscapeDataString($v.Trim()) }
      $url = "http://$Server/ap/m=$($say[0])/p=$($say[1])/s=$($say[2])/h=$($hash.Replace('+', '-').Replace('/', '_'))"
      if ("$((Invoke-WebRequest $url -UseBasicParsing -TimeoutSec 10).Content)" -match "ok") { $sent = $true }
    }
  } catch { } }
  if ($sent -and $client -and $ready) { break }
  Start-Sleep 20
}
[void](& sc.exe delete FlashrAutopilot)
Remove-Item $PSCommandPath -Force
