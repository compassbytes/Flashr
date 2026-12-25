# A real WinPE with PowerShell and an OSDCloud folder on the ISO: a virtual PC starts it over the cable and says what it sees of that ISO.
# Needs the Windows ADK with the WinPE add-on. Usage: try_osdcloud.ps1 <program>
param($exe)
$ErrorActionPreference = "Stop"
$adk = "${env:ProgramFiles(x86)}\Windows Kits\10\Assessment and Deployment Kit"; $pe = "$adk\Windows Preinstallation Environment"
$w = "$env:TEMP\osd"; $m = "$w\media"; New-Item -ItemType Directory "$w\mount", "$m\sources", "$m\OSDCloud\Automate" -Force | Out-Null
Copy-Item "$pe\amd64\Media\*" $m -Recurse -Force
Copy-Item "$pe\amd64\en-us\winpe.wim" "$m\sources\boot.wim"
Mount-WindowsImage -ImagePath "$m\sources\boot.wim" -Index 1 -Path "$w\mount" | Out-Null
foreach ($c in "WMI", "NetFx", "Scripting", "PowerShell") { "adding $c"; Add-WindowsPackage -Path "$w\mount" -PackagePath "$pe\amd64\WinPE_OCs\WinPE-$c.cab" | Out-Null }
# This WinPE starts its own program instead of startnet.cmd: that must still run
"[LaunchApps]`r`nwpeinit.exe`r`npowershell.exe, -NoProfile -ExecutionPolicy Bypass -File %SYSTEMROOT%\System32\say.ps1`r`n" | Set-Content "$w\mount\Windows\System32\winpeshl.ini" -Encoding ascii
# Looks for its settings the way OSDCloud does, reads a file from the ISO a while later, and says what it found
@'
$f = @(Get-PSDrive -PSProvider FileSystem | Where-Object { $_.Name -ne 'C' } | ForEach-Object { Get-ChildItem "$($_.Root)OSDCloud\Automate" -Include "Start-OSDCloudGUI.json" -File -Force -Recurse -ErrorAction Ignore })
$e = if ($f) { (Get-Content $f[0].FullName -Raw | ConvertFrom-Json).OSEdition } else { "none" }
Start-Sleep 60
$d = Get-PSDrive -PSProvider FileSystem | Where-Object { Test-Path "$($_.Root)extra\big.bin" } | Select-Object -First 1
$h = if ($d) { (Get-FileHash "$($d.Root)extra\big.bin").Hash.Substring(0, 12) } else { "none" }
for ($i = 0; $i -lt 30; $i++) { try { (New-Object Net.WebClient).DownloadString("http://10.42.0.1:8098/found=$($f.Count),edition=$e,from=$(if ($f) { $f[0].FullName.Substring(0,1) }),big=$h"); break } catch { Start-Sleep 2 } }
'@ | Set-Content "$w\mount\Windows\System32\say.ps1" -Encoding ascii
Get-ChildItem "$w\mount\Windows\System32" -Recurse -Include *iscsi*, winpeshl.ini, net.exe, wpeutil.exe -ErrorAction Ignore | ForEach-Object { "in WinPE: $($_.FullName.Substring("$w\mount".Length))" }
Dismount-WindowsImage -Path "$w\mount" -Save | Out-Null
'{ "OSEdition": "Pro" }' | Set-Content "$m\OSDCloud\Automate\Start-OSDCloudGUI.json"
New-Item -ItemType Directory "$m\extra" | Out-Null
$r = [byte[]]::new(40MB); [Random]::new(1).NextBytes($r); [IO.File]::WriteAllBytes("$m\extra\big.bin", $r); $big = (Get-FileHash "$m\extra\big.bin").Hash.Substring(0, 12)
$os = "$adk\Deployment Tools\amd64\Oscdimg"
function iso($name) { & "$os\oscdimg.exe" -m -o -u2 -udfver102 "-bootdata:2#p0,e,b$os\etfsboot.com#pEF,e,b$os\efisys.bin" $m "$w\$name.iso" 2>&1 | Select-Object -Last 1 }
iso pe
# The same with a setup.exe, like a Windows ISO
'class P { static void Main() { for (int i = 0; i < 30; i++) try { new System.Net.WebClient().DownloadString("http://10.42.0.1:8098/setup from " + System.Reflection.Assembly.GetEntryAssembly().Location.Substring(0, 1) + " " + new System.IO.DriveInfo(System.Reflection.Assembly.GetEntryAssembly().Location.Substring(0, 1)).DriveType); return; } catch { System.Threading.Thread.Sleep(2000); } } }' | Set-Content "$w\s.cs"
& "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo "/out:$m\setup.exe" "$w\s.cs"
iso win
if (-not (Get-NetAdapter -Name Cable -ErrorAction SilentlyContinue)) {
  New-VMSwitch -Name cable -SwitchType Internal | Out-Null
  Get-NetAdapter | Where-Object Name -like "*cable*" | Rename-NetAdapter -NewName "Cable"
}
New-VM -Name osd -Generation 2 -MemoryStartupBytes 3GB -NoVHD -SwitchName cable | Out-Null
Set-VMMemory osd -DynamicMemoryEnabled $false; Set-VMFirmware osd -EnableSecureBoot Off -FirstBootDevice (Get-VMNetworkAdapter osd)
# An older PC, without UEFI. Windows has no driver for the card such a virtual PC starts from, so a second card does the work in WinPE:
# the ISO drive hangs on the first card and can't come back here, the OSDCloud folder must still arrive.
New-VM -Name old -Generation 1 -MemoryStartupBytes 3GB -NoVHD | Out-Null; Set-VMMemory old -DynamicMemoryEnabled $false
Get-VMNetworkAdapter old | Remove-VMNetworkAdapter; Add-VMNetworkAdapter old -IsLegacy $true -SwitchName cable; Add-VMNetworkAdapter old -SwitchName cable; Set-VMBios old -StartupOrder @("LegacyNetworkAdapter", "CD", "IDE", "Floppy")
netsh advfirewall firewall add rule name=try dir=in action=allow protocol=TCP localport=8098 profile=any | Out-Null
$l = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Any, 8098); $l.Start()
$bad = 0
# The screen of a virtual PC as a small picture in the log (base64), only when it changed
Add-Type -AssemblyName System.Drawing
$script:last = ""
function shot($vm) {
  try {
    $ns = "root\virtualization\v2"; $c = Get-CimInstance -Namespace $ns Msvm_ComputerSystem -Filter "ElementName='$vm'"
    $v = $c | Get-CimAssociatedInstance -ResultClassName Msvm_VirtualSystemSettingData | Where-Object VirtualSystemType -eq "Microsoft:Hyper-V:System:Realized"
    $x, $y = 720, 400
    $r = Get-CimInstance -Namespace $ns Msvm_VirtualSystemManagementService | Invoke-CimMethod -MethodName GetVirtualSystemThumbnailImage -Arguments @{ TargetSystem = [CimInstance]$v; WidthPixels = [uint16]$x; HeightPixels = [uint16]$y }
    if (-not $r.ImageData) { return }
    $h = [Convert]::ToHexString([Security.Cryptography.SHA1]::HashData([byte[]]$r.ImageData)); if ($h -eq $script:last) { return }; $script:last = $h
    $b = [Drawing.Bitmap]::new($x, $y, [Drawing.Imaging.PixelFormat]::Format16bppRgb565)
    $d = $b.LockBits([Drawing.Rectangle]::new(0, 0, $x, $y), "WriteOnly", $b.PixelFormat); [Runtime.InteropServices.Marshal]::Copy([byte[]]$r.ImageData, 0, $d.Scan0, $r.ImageData.Length); $b.UnlockBits($d)
    $m = [IO.MemoryStream]::new(); $b.Save($m, [Drawing.Imaging.ImageFormat]::Png)
    if ($m.Length -lt 60KB) { Write-Host "SHOT $vm $(Get-Date -Format HH:mm:ss) $([Convert]::ToBase64String($m.ToArray()))" }
  } catch { Write-Host "no shot: $_" }
}
function try_iso($vm, $file, $want) {
  $i = [Diagnostics.ProcessStartInfo]::new($exe, "--netserver"); $i.RedirectStandardInput = $i.RedirectStandardOutput = $true; $i.UseShellExecute = $false
  $p = [Diagnostics.Process]::Start($i); $all = $p.StandardOutput.ReadToEndAsync()
  $p.StandardInput.WriteLine((@{ ip = ""; iface = "Cable"; direct = $true; port = 8099; firewall = $true; default = 0; timeout = 2; items = @(@{ name = "PE"; folder = "Own"; path = "$w\$file.iso"; size = 1 }); opts = @{} } | ConvertTo-Json -Compress -Depth 5))
  Start-Sleep 20; Start-VM $vm; $from = Get-Date
  $t = Get-Date; while (-not $l.Pending() -and ((Get-Date) - $t).TotalSeconds -lt 270) { Start-Sleep 3; if ($vm -eq "old") { shot $vm } }
  $said = "nothing"
  if ($l.Pending()) { $c = $l.AcceptTcpClient(); $s = $c.GetStream(); $r = [IO.StreamReader]::new($s); $said = [Uri]::UnescapeDataString($r.ReadLine()); $b = [Text.Encoding]::ASCII.GetBytes("HTTP/1.1 200 OK`r`nContent-Length: 2`r`nConnection: close`r`n`r`nok"); $s.Write($b, 0, $b.Length); $c.Close() }
  "$vm ${file}: started after $([int]((Get-Date) - $from).TotalSeconds) s"
  Stop-VM $vm -TurnOff -Force
  $p.StandardInput.WriteLine('{"cmd":"stop"}'); $p.StandardInput.Close(); if (-not $p.WaitForExit(20000)) { $p.Kill() }
  $all.Result -split "`n" | Where-Object { $_ -notmatch "boot.wim" }
  if ($said -match $want) { "ok   $vm ${file}: $said" } else { "FAIL $vm ${file}: $said"; $script:bad = 1 }
}
try_iso old pe "found=1,edition=Pro"
try_iso osd pe "found=1,edition=Pro,from=[D-W],big=$big"
try_iso osd win "setup from [D-Y] CDRom"
exit $bad
