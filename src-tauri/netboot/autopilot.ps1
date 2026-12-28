# Flashr: runs once in the Windows that was just installed, before anyone signs in. Sends the hardware hash for Windows Autopilot
# over the cable to the PC that Flashr runs on, and nowhere else. After that, or after a day, this script and its service are gone.
param($Server = "@SRV@")
$ErrorActionPreference = "Stop"; $ProgressPreference = "SilentlyContinue"
$since = (Get-Item $PSCommandPath).LastWriteTimeUtc
while ([math]::Abs(((Get-Date).ToUniversalTime() - $since).TotalHours) -lt 24) {
  try {
    $hash = (Get-CimInstance -Namespace root/cimv2/mdm/dmmap -ClassName MDM_DevDetail_Ext01 -Filter "InstanceID='Ext' AND ParentID='./DevDetail'").DeviceHardwareData
    if ($hash) {
      $pc = Get-CimInstance Win32_ComputerSystem
      $say = foreach ($v in "$($pc.Manufacturer)", "$($pc.Model)", "$((Get-CimInstance Win32_BIOS).SerialNumber)") { [uri]::EscapeDataString($v.Trim()) }
      $url = "http://$Server/ap/m=$($say[0])/p=$($say[1])/s=$($say[2])/h=$($hash.Replace('+', '-').Replace('/', '_'))"
      if ("$((Invoke-WebRequest $url -UseBasicParsing -TimeoutSec 10).Content)" -match "ok") { break }
    }
  } catch { }
  Start-Sleep 20
}
[void](& sc.exe delete FlashrAutopilot)
Remove-Item $PSCommandPath -Force
