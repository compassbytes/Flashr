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
# Also on the screen, for the start from a stick
"OSDCLOUD FOUND $($f.Count) EDITION $e"
Start-Sleep 60
# Only has internet when FlashrNet passes it on over the cable
[Net.ServicePointManager]::SecurityProtocol = "Tls12"
$net = foreach ($u in "http://www.msftconnecttest.com/connecttest.txt", "https://www.powershellgallery.com/", "https://github.com/") { try { (Invoke-WebRequest $u -Method Head -UseBasicParsing -TimeoutSec 30).StatusCode } catch { "no" } }
"INTERNET $net"
try { [void](Invoke-WebRequest "http://10.42.0.1:8099/say/$([uri]::EscapeDataString("driver installed for PCI\VEN_1&DEV_2: Test"))" -UseBasicParsing -TimeoutSec 10) } catch { }
$d = Get-PSDrive -PSProvider FileSystem | Where-Object { Test-Path "$($_.Root)extra\big.bin" } | Select-Object -First 1
$h = if ($d) { (Get-FileHash "$($d.Root)extra\big.bin").Hash.Substring(0, 12) } else { "none" }
for ($i = 0; $i -lt 30; $i++) { try { (New-Object Net.WebClient).DownloadString("http://10.42.0.1:8098/found=$($f.Count),edition=$e,from=$(if ($f) { $f[0].FullName.Substring(0,1) }),big=$h,net=$($net -join "."),drivers=$(Test-Path X:\OSDCloud\Config\Scripts\Shutdown\flashr-drivers.ps1)"); break } catch { Start-Sleep 2 } }
'@ | Set-Content "$w\mount\Windows\System32\say.ps1" -Encoding ascii
# The script that looks up drivers after OSDCloud: on this image, with network chips that it does not know
$c = "$w\drv"; New-Item -ItemType Directory $c | Out-Null; Copy-Item "$pe\amd64\en-us\winpe.wim" "$w\drv.wim"; Mount-WindowsImage -ImagePath "$w\drv.wim" -Index 1 -Path $c | Out-Null
foreach ($id in 'PCI\VEN_14C3&DEV_7925', 'PCI\VEN_10EC&DEV_B852', 'PCI\VEN_17CB&DEV_1107', 'PCI\VEN_1234&DEV_FFFE') { $t = Get-Date; & powershell.exe -NoProfile -ExecutionPolicy Bypass -File src-tauri\netboot\drivers.ps1 -Server 127.0.0.1:1 -Root $c -Ids $id; "took $([int]((Get-Date) - $t).TotalSeconds) s" }
$got = @(Get-WindowsDriver -Path $c | ForEach-Object { "$($_.ProviderName) $($_.OriginalFileName | Split-Path -Leaf)" }); "drivers in the image: $($got -join ", ")"
$left = Test-Path "$c\Windows\Temp\flashr-drivers"
Dismount-WindowsImage -Path $c -Discard | Out-Null
$drv = $got.Count -ge 3 -and -not $left; if ($drv) { "ok   drivers" } else { "FAIL drivers: $($got.Count) added, downloads left: $left" }
Get-ChildItem "$w\mount\Windows\System32" -Recurse -Include *iscsi*, winpeshl.ini, net.exe, wpeutil.exe -ErrorAction Ignore | ForEach-Object { "in WinPE: $($_.FullName.Substring("$w\mount".Length))" }
Dismount-WindowsImage -Path "$w\mount" -Save | Out-Null
'{ "OSEdition": "Pro" }' | Set-Content "$m\OSDCloud\Automate\Start-OSDCloudGUI.json"
New-Item -ItemType Directory "$m\extra" | Out-Null
$r = [byte[]]::new(40MB); [Random]::new(1).NextBytes($r); [IO.File]::WriteAllBytes("$m\extra\big.bin", $r); $big = (Get-FileHash "$m\extra\big.bin").Hash.Substring(0, 12)
$os = "$adk\Deployment Tools\amd64\Oscdimg"
function iso($name) { & "$os\oscdimg.exe" -m -o -u2 -udfver102 "-bootdata:2#p0,e,b$os\etfsboot.com#pEF,e,b$os\efisys.bin" $m "$w\$name.iso" 2>&1 | Select-Object -Last 1 }
iso pe
Copy-Item "$w\pe.iso" own.iso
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
# The test PC of GitHub has a web server of its own on port 80
Stop-Service W3SVC, WAS -Force -ErrorAction SilentlyContinue; Get-NetTCPConnection -LocalPort 80, 443 -State Listen -ErrorAction SilentlyContinue | ForEach-Object { "still on port $($_.LocalPort): $((Get-Process -Id $_.OwningProcess).Name)" }
netsh advfirewall firewall add rule name=try dir=in action=allow protocol=TCP localport=8098 profile=any | Out-Null
$l = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Any, 8098); $l.Start()
$bad = if ($drv) { 0 } else { 1 }
function try_iso($vm, $file, $want, $slow) {
  $i = [Diagnostics.ProcessStartInfo]::new($exe, "--netserver"); $i.RedirectStandardInput = $i.RedirectStandardOutput = $true; $i.UseShellExecute = $false
  $p = [Diagnostics.Process]::Start($i); $all = $p.StandardOutput.ReadToEndAsync()
  $p.StandardInput.WriteLine((@{ ip = ""; iface = "Cable"; direct = $true; port = 8099; firewall = $true; default = 0; timeout = 2; items = @(@{ name = "PE"; folder = "Own"; path = "$w\$file.iso"; size = 1 }); opts = @{ internet = $true } } | ConvertTo-Json -Compress -Depth 5))
  Start-Sleep 20
  # As if the other PC could not connect the drive by itself: then it goes the other way
  if ($slow) { Invoke-WebRequest "http://10.42.0.1:8099/w/0/nodisc" -TimeoutSec 10 | Out-Null }
  Start-VM $vm; $from = Get-Date
  $t = Get-Date; while (-not $l.Pending() -and ((Get-Date) - $t).TotalSeconds -lt 270) { Start-Sleep 1 }
  $said = "nothing"
  if ($l.Pending()) { $c = $l.AcceptTcpClient(); $s = $c.GetStream(); $r = [IO.StreamReader]::new($s); $said = [Uri]::UnescapeDataString($r.ReadLine()); $b = [Text.Encoding]::ASCII.GetBytes("HTTP/1.1 200 OK`r`nContent-Length: 2`r`nConnection: close`r`n`r`nok"); $s.Write($b, 0, $b.Length); $c.Close() }
  "$vm ${file}: started after $([int]((Get-Date) - $from).TotalSeconds) s"
  Stop-VM $vm -TurnOff -Force
  $p.StandardInput.WriteLine('{"cmd":"stop"}'); $p.StandardInput.Close(); if (-not $p.WaitForExit(20000)) { $p.Kill() }
  $all.Result -split "`n" | Where-Object { $_ -notmatch "boot.wim" }
  if ($all.Result -notmatch '"ev":"hw"[^\n]*Virtual Machine') { "FAIL $vm ${file}: did not tell its model"; $script:bad = 1 }
  if ($file -eq "pe" -and $all.Result -notmatch "driver installed for PCI.{1,3}VEN_1&DEV_2: Test") { "FAIL $vm ${file}: message about drivers is not in the log"; $script:bad = 1 }
  if ($said -match $want) { "ok   $vm ${file}: $said" } else { "FAIL $vm ${file}: $said"; $script:bad = 1 }
}
try_iso osd pe "found=1,edition=Pro,from=[D-W],big=$big,net=200\.200\.200,drivers=True"
try_iso osd pe "found=1,edition=Pro,from=[D-W],big=$big,net=200\.200\.200,drivers=True" $true
try_iso osd win "setup from [D-Y] CDRom"
exit $bad
