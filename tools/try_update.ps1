# An installed Windows 11 on a virtual PC with only the cable to FlashrNet: does it see the internet that Flashr passes on,
# and can Windows Update find, download and install something? The clock must be right and the hash for Autopilot must arrive by themselves. Usage: try_update.ps1 <program>
param($exe)
$ErrorActionPreference = "Stop"
$w = "$env:TEMP\wu"; New-Item -ItemType Directory $w -Force | Out-Null
$url = (Select-String -Path tools\app_stick.py -Pattern "^WIN11 = '(.+)'").Matches[0].Groups[1].Value
& curl.exe -fsSL --retry 4 --retry-all-errors -A curl -o "$w\win.iso" $url; if ($LASTEXITCODE) { "Microsoft did not give the ISO"; exit 1 }
$iso = (Mount-DiskImage "$w\win.iso" -PassThru | Get-Volume).DriveLetter
$disk = New-VHD "$w\pc.vhdx" -SizeBytes 64GB -Dynamic | Mount-VHD -Passthru | Initialize-Disk -PartitionStyle GPT -PassThru
# Windows gives no letter to an EFI partition: it becomes one after its files are on it
$boot = $disk | New-Partition -Size 300MB -AssignDriveLetter; $boot | Format-Volume -FileSystem FAT32 | Out-Null
$c = $disk | New-Partition -UseMaximumSize -AssignDriveLetter; $c | Format-Volume -FileSystem NTFS | Out-Null
$c = "$(($c | Get-Partition).DriveLetter):"; $efi = "$(($boot | Get-Partition).DriveLetter):"
Expand-WindowsImage -ImagePath "${iso}:\sources\install.wim" -Index 1 -ApplyPath "$c\" | Out-Null
& "$env:WINDIR\System32\bcdboot.exe" "$c\Windows" /s $efi /f UEFI; "bcdboot: $LASTEXITCODE, Windows on ${c}, start files on ${efi}"
if (-not [IO.File]::Exists("$efi\EFI\Microsoft\Boot\BCD")) { Get-Volume; "FAIL no start files on $efi"; exit 1 }
New-Item -ItemType Directory "$efi\EFI\Boot" -Force | Out-Null; Copy-Item "$c\Windows\Boot\EFI\bootmgfw.efi" "$efi\EFI\Boot\bootx64.efi" -Force
$boot | Set-Partition -GptType "{c12a7328-f81f-11d2-ba4b-00a0c93ec93b}"
# What OSDCloud runs at its end, with the script for the first start in it
$n = "$w\drivers.ps1"; (Get-Content src-tauri\netboot\drivers.ps1 -Raw).Replace("@AUTOPILOT@", (Get-Content src-tauri\netboot\autopilot.ps1 -Raw)).Replace("@CLIENT@", 'function Client { $true }').Replace("@READY@", 'function Ready { $true }').Replace("@SRV@", "10.42.0.1:8099") | Set-Content $n -Encoding ascii
& powershell.exe -NoProfile -ExecutionPolicy Bypass -File $n -Root $c -Ids "PCI\VEN_1234&DEV_FFFE"
"Windows is on the disk after $([int]((Get-Date) - (Get-Process -Id $PID).StartTime).TotalMinutes) minutes"
New-Item -ItemType Directory "$c\Windows\Panther" -Force | Out-Null
$part = 'processorArchitecture="amd64" publicKeyToken="31bf3856ad364e35" language="neutral" versionScope="nonSxS"'
@"
<?xml version="1.0" encoding="utf-8"?>
<unattend xmlns="urn:schemas-microsoft-com:unattend" xmlns:wcm="http://schemas.microsoft.com/WMIConfig/2002/State"><settings pass="oobeSystem">
<component name="Microsoft-Windows-International-Core" $part><InputLocale>en-US</InputLocale><SystemLocale>en-US</SystemLocale><UILanguage>en-US</UILanguage><UserLocale>en-US</UserLocale></component>
<component name="Microsoft-Windows-Shell-Setup" $part><OOBE><HideEULAPage>true</HideEULAPage><HideOnlineAccountScreens>true</HideOnlineAccountScreens><HideWirelessSetupInOOBE>true</HideWirelessSetupInOOBE><ProtectYourPC>3</ProtectYourPC></OOBE>
<UserAccounts><LocalAccounts><LocalAccount wcm:action="add"><Name>test</Name><Group>Administrators</Group><Password><Value>Test-1234</Value><PlainText>true</PlainText></Password></LocalAccount></LocalAccounts></UserAccounts>
<AutoLogon><Enabled>true</Enabled><LogonCount>5</LogonCount><Username>test</Username><Password><Value>Test-1234</Value><PlainText>true</PlainText></Password></AutoLogon>
<FirstLogonCommands><SynchronousCommand wcm:action="add"><Order>1</Order><CommandLine>powershell.exe -NoProfile -ExecutionPolicy Bypass -File C:\say.ps1</CommandLine></SynchronousCommand></FirstLogonCommands></component></settings></unattend>
"@ | Set-Content "$c\Windows\Panther\unattend.xml" -Encoding utf8
@'
function say($t) { for ($i = 0; $i -lt 30; $i++) { try { [void](New-Object Net.WebClient).DownloadString("http://10.42.0.1:8098/$([uri]::EscapeDataString($t))"); return } catch { Start-Sleep 2 } } }
say "logged on"
for ($i = 0; $i -lt 60 -and ((Get-Service FlashrAutopilot -ErrorAction SilentlyContinue) -or (Test-Path C:\Windows\Temp\flashr-autopilot.ps1)); $i++) { Start-Sleep 5 }
say "autopilot: service $([bool](Get-Service FlashrAutopilot -ErrorAction SilentlyContinue)), script $(Test-Path C:\Windows\Temp\flashr-autopilot.ps1)"
for ($i = 0; $i -lt 30 -and "$((Get-NetConnectionProfile).IPv4Connectivity)" -ne "Internet"; $i++) { Start-Sleep 4 }
say "network: $((Get-NetConnectionProfile).IPv4Connectivity)"
say "time: $([int64](New-Object Net.WebClient).DownloadString("http://10.42.0.1:8099/time") - [DateTimeOffset]::UtcNow.ToUnixTimeSeconds()) s off"
$s = New-Object -ComObject Microsoft.Update.Session
for ($i = 1; $i -le 4; $i++) {
  try { $r = $s.CreateUpdateSearcher().Search("IsInstalled=0"); break } catch { say "search $i failed: $($_.Exception.Message)"; Start-Sleep 30 }
}
if (-not $r) { say "end search"; exit }
foreach ($u in $r.Updates) { say "found: $($u.Title) ($([int]($u.MaxDownloadSize / 1MB)) MB)" }
# The smallest one that needs no questions
$u = @($r.Updates | Where-Object { -not $_.InstallationBehavior.CanRequestUserInput -and $_.MaxDownloadSize -gt 0 } | Sort-Object MaxDownloadSize)[0]
if (-not $u) { say "end nothing to download"; exit }
if (-not $u.EulaAccepted) { $u.AcceptEula() }
$l = New-Object -ComObject Microsoft.Update.UpdateColl; [void]$l.Add($u)
$d = $s.CreateUpdateDownloader(); $d.Updates = $l; $t = Get-Date
try { $got = $d.Download().ResultCode } catch { $got = $_.Exception.Message }
say "download: $got in $([int]((Get-Date) - $t).TotalSeconds) s, $($u.Title)"
$n = $s.CreateUpdateInstaller(); $n.Updates = $l
try { $in = $n.Install().ResultCode } catch { $in = $_.Exception.Message }
say "end download=$got install=$in"
'@ | Set-Content "$c\say.ps1" -Encoding utf8
Dismount-VHD "$w\pc.vhdx"; Dismount-DiskImage "$w\win.iso" | Out-Null; Remove-Item "$w\win.iso"
New-VMSwitch -Name cable -SwitchType Internal | Out-Null
Get-NetAdapter | Where-Object Name -like "*cable*" | Rename-NetAdapter -NewName "Cable"
New-VM -Name wu -Generation 2 -MemoryStartupBytes 6GB -VHDPath "$w\pc.vhdx" -SwitchName cable | Out-Null
# The clock may only come from Flashr, not from this PC through Hyper-V
Disable-VMIntegrationService wu -Name "Time Synchronization"
Set-VMMemory wu -DynamicMemoryEnabled $false; Set-VMProcessor wu -Count 4
Stop-Service W3SVC, WAS -Force -ErrorAction SilentlyContinue
netsh advfirewall firewall add rule name=try dir=in action=allow protocol=TCP localport=8098 profile=any | Out-Null
$l = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Any, 8098); $l.Start()
$i = [Diagnostics.ProcessStartInfo]::new($exe, "--netserver"); $i.RedirectStandardInput = $i.RedirectStandardOutput = $true; $i.UseShellExecute = $false
$p = [Diagnostics.Process]::Start($i); $all = $p.StandardOutput.ReadToEndAsync()
$p.StandardInput.WriteLine((@{ ip = ""; iface = "Cable"; direct = $true; port = 8099; firewall = $true; default = 0; timeout = 2; items = @(); opts = @{ internet = $true } } | ConvertTo-Json -Compress -Depth 5))
Start-Sleep 20; Start-VM wu; $from = Get-Date; $said = ""; $net = $gone = $time = $false
while ($said -notlike "end *" -and ((Get-Date) - $from).TotalMinutes -lt 40) {
  if (-not $l.Pending()) { Start-Sleep 1; continue }
  $c = $l.AcceptTcpClient(); $s = $c.GetStream(); $s.ReadTimeout = 5000
  try { $said = ([Uri]::UnescapeDataString([IO.StreamReader]::new($s).ReadLine()) -replace "^GET /| HTTP/1.*$"); $b = [Text.Encoding]::ASCII.GetBytes("HTTP/1.1 200 OK`r`nContent-Length: 2`r`nConnection: close`r`n`r`nok"); $s.Write($b, 0, $b.Length) } catch { }
  $c.Close(); if ($said -eq "network: Internet") { $net = $true }; if ($said -match "^time: -?\d s off") { $time = $true }; if ($said -eq "autopilot: service False, script False") { $gone = $true }
  "$([int]((Get-Date) - $from).TotalSeconds) s: $said"
}
Stop-VM wu -TurnOff -Force
$p.StandardInput.WriteLine('{"cmd":"stop"}'); $p.StandardInput.Close(); if (-not $p.WaitForExit(20000)) { $p.Kill() }
$all.Result -replace '"hash":"[^"]+', '"hash":"...'
$ap = [regex]::Match($all.Result, '"hash":"([^"]+)').Groups[1].Value; $ok = $true
if ($gone -and $ap.Length -gt 1000 -and $all.Result -match "sent its hash") { "ok   Autopilot hash, $($ap.Length) characters" } else { "FAIL Autopilot: $($ap.Length) characters, gone after that: $gone"; $ok = $false }
if ($net -and $said -eq "end download=2 install=2") { "ok   Windows Update" } else { "FAIL internet seen: $net, last: $said"; $ok = $false }
if ($time -and $all.Result -match "the clock (is right|was \d+ minutes)") { "ok   $($Matches[0])" } else { "FAIL clock: right after the first start $time"; $ok = $false }
if (-not $ok) { exit 1 }
exit 0
