# A real WinPE with PowerShell and an OSDCloud folder on the ISO: a virtual PC starts it over the cable and says which edition it read.
# Needs the Windows ADK with the WinPE add-on. Usage: try_osdcloud.ps1 <program>
param($exe)
$ErrorActionPreference = "Stop"
$adk = "${env:ProgramFiles(x86)}\Windows Kits\10\Assessment and Deployment Kit"; $pe = "$adk\Windows Preinstallation Environment"
$w = "$env:TEMP\osd"; $m = "$w\media"; New-Item -ItemType Directory "$w\mount", "$m\sources", "$m\OSDCloud\Automate", "$m\OSDCloud\Config\Scripts" -Force | Out-Null
Copy-Item "$pe\amd64\Media\*" $m -Recurse -Force
Copy-Item "$pe\amd64\en-us\winpe.wim" "$m\sources\boot.wim"
Mount-WindowsImage -ImagePath "$m\sources\boot.wim" -Index 1 -Path "$w\mount" | Out-Null
foreach ($c in "WMI", "NetFx", "Scripting", "PowerShell") { "adding $c"; Add-WindowsPackage -Path "$w\mount" -PackagePath "$pe\amd64\WinPE_OCs\WinPE-$c.cab" | Out-Null }
@'
wpeinit
powershell -NoProfile -ExecutionPolicy Bypass -File %SYSTEMROOT%\System32\say.ps1
'@ | Set-Content "$w\mount\Windows\System32\startnet.cmd" -Encoding ascii
# Looks for its settings the way OSDCloud does
@'
$f = Get-PSDrive -PSProvider FileSystem | Where-Object { $_.Name -ne 'C' } | ForEach-Object { Get-ChildItem "$($_.Root)OSDCloud\Automate" -Include "Start-OSDCloudGUI.json" -File -Force -Recurse -ErrorAction Ignore }
$e = if ($f) { (Get-Content $f[0].FullName -Raw | ConvertFrom-Json).OSEdition } else { "none" }
$s = Test-Path X:\OSDCloud\Config\Scripts\a.ps1
for ($i = 0; $i -lt 30; $i++) { try { (New-Object Net.WebClient).DownloadString("http://10.42.0.1:8098/edition=$e,script=$s"); break } catch { Start-Sleep 2 } }
'@ | Set-Content "$w\mount\Windows\System32\say.ps1" -Encoding ascii
Get-ChildItem "$w\mount\Windows\System32" -Recurse -Include *iscsi*, winpeshl.ini, net.exe, wpeutil.exe -ErrorAction Ignore | ForEach-Object { "in WinPE: $($_.FullName.Substring("$w\mount".Length))" }
Dismount-WindowsImage -Path "$w\mount" -Save | Out-Null
'{ "OSEdition": "Pro" }' | Set-Content "$m\OSDCloud\Automate\Start-OSDCloudGUI.json"
'1' | Set-Content "$m\OSDCloud\Config\Scripts\a.ps1"
$os = "$adk\Deployment Tools\amd64\Oscdimg"
& "$os\oscdimg.exe" -m -o -u2 -udfver102 "-bootdata:2#p0,e,b$os\etfsboot.com#pEF,e,b$os\efisys.bin" $m "$w\pe.iso" 2>&1 | Select-Object -Last 2
if (-not (Get-NetAdapter -Name Cable -ErrorAction SilentlyContinue)) {
  New-VMSwitch -Name cable -SwitchType Internal | Out-Null
  Get-NetAdapter | Where-Object Name -like "*cable*" | Rename-NetAdapter -NewName "Cable"
}
New-VM -Name osd -Generation 2 -MemoryStartupBytes 3GB -NoVHD -SwitchName cable | Out-Null
Set-VMMemory osd -DynamicMemoryEnabled $false; Set-VMFirmware osd -EnableSecureBoot Off -FirstBootDevice (Get-VMNetworkAdapter osd)
netsh advfirewall firewall add rule name=try dir=in action=allow protocol=TCP localport=8098 profile=any | Out-Null
$l = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Any, 8098); $l.Start()
$i = [Diagnostics.ProcessStartInfo]::new($exe, "--netserver"); $i.RedirectStandardInput = $i.RedirectStandardOutput = $true; $i.UseShellExecute = $false
$p = [Diagnostics.Process]::Start($i); $all = $p.StandardOutput.ReadToEndAsync()
$p.StandardInput.WriteLine((@{ ip = ""; iface = "Cable"; direct = $true; port = 8099; firewall = $true; default = 0; timeout = 2; items = @(@{ name = "PE"; folder = "Own"; path = "$w\pe.iso"; size = 1 }); opts = @{} } | ConvertTo-Json -Compress -Depth 5))
Start-Sleep 25; Start-VM osd
$t = Get-Date; while (-not $l.Pending() -and ((Get-Date) - $t).TotalSeconds -lt 300) { Start-Sleep 1 }
$said = "nothing"
if ($l.Pending()) { $c = $l.AcceptTcpClient(); $s = $c.GetStream(); $r = [IO.StreamReader]::new($s); $said = $r.ReadLine(); $b = [Text.Encoding]::ASCII.GetBytes("HTTP/1.1 200 OK`r`nContent-Length: 2`r`nConnection: close`r`n`r`nok"); $s.Write($b, 0, $b.Length); $c.Close() }
Stop-VM osd -TurnOff -Force
$p.StandardInput.WriteLine('{"cmd":"stop"}'); $p.StandardInput.Close(); if (-not $p.WaitForExit(20000)) { $p.Kill() }
$all.Result
if ($said -match "edition=Pro,script=True") { "ok   WinPE read its OSDCloud folder: $said" } else { "FAIL WinPE said: $said"; exit 1 }
