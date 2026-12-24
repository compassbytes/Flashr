# Try-out: the disc sign-in of WinPE on a normal Windows, where the driver has all its helpers.
param($exe)
$ErrorActionPreference = "Continue"
$w = "$env:TEMP\disc"; New-Item -ItemType Directory $w -Force | Out-Null
fsutil file createnew "$w\x.iso" 20971520 | Out-Null
New-VMSwitch -Name cable -SwitchType Internal | Out-Null; Get-NetAdapter | Where-Object Name -like "*cable*" | Rename-NetAdapter -NewName "Cable"
Start-Sleep 3
$i = [Diagnostics.ProcessStartInfo]::new($exe, "--netserver"); $i.RedirectStandardInput = $i.RedirectStandardOutput = $true; $i.UseShellExecute = $false
$p = [Diagnostics.Process]::Start($i); $all = $p.StandardOutput.ReadToEndAsync()
$p.StandardInput.WriteLine((@{ ip = ""; iface = "Cable"; direct = $true; port = 8099; firewall = $true; default = 0; timeout = 2; items = @(@{ name = "X"; folder = "Own"; path = "$w\x.iso"; size = 1 }); opts = @{} } | ConvertTo-Json -Compress -Depth 5))
Start-Sleep 20; ipconfig | Select-String 10.42
$name = "iqn.2025-12.com.compassbytes.flashr:iso0"
function say($t) { "== $t bfe=$((Get-Service BFE).Status) msiscsi=$((Get-Service MSiSCSI).Status)" }
$par = Get-ChildItem "HKLM:\SYSTEM\CurrentControlSet\Control\Class\{4d36e97b-e325-11ce-bfc1-08002be10318}" -ErrorAction Ignore | Where-Object { (Get-ItemProperty $_.PSPath).DriverDesc -match "iSCSI" } | ForEach-Object { "$($_.PSPath)\Parameters" }
say "service off"; & src-tauri\netboot\flashriso.exe 10.42.0.1 8099 $name
# What does the service tell the driver when it starts? Watched from outside with the debugger of the Windows SDK.
$cdb = "C:\Program Files (x86)\Windows Kits\10\Debuggers\x64\cdb.exe"; "cdb $(Test-Path $cdb)"
Copy-Item C:\Windows\System32\svchost.exe C:\Windows\System32\svcwatch.exe
Set-Content C:\watch.txt @'
sxd av
sxn ld
bu wmiclnt!WmiOpenBlock ".echo CALL open; dt ntdll!_GUID @rcx; dq @rcx L2; r rdx; gc"
bu wmiclnt!WmiNotificationRegistrationW ".echo CALL listen; dq @rcx L2; r rdx; gc"
bu wmiclnt!WmiExecuteMethodW ".echo CALL method; r rcx,r8,r9; du @rdx; db poi(@rsp+28) L80; gc"
bu wmiclnt!WmiSetSingleInstanceW ".echo CALL set; r rcx,r8,r9; du @rdx; db poi(@rsp+28) L80; gc"
bu wmiclnt!WmiSetSingleItemW ".echo CALL setitem; r rcx,r8,r9; gc"
bu wmiclnt!WmiQueryAllDataW ".echo CALL query; r rcx; gc"
bu wmiclnt!WmiQuerySingleInstanceW ".echo CALL query1; r rcx; gc"
bu kernelbase!CreateFileW ".echo CALL file; du @rcx; gc"
bu kernelbase!GetOverlappedResult ".echo CALL result; gc"
bu kernelbase!DeviceIoControl ".if (@edx == 0x4d038) { .echo CALL port; r r8,r9; db @r8 L480; dq @rsp+28 L4 } .elsif (@edx == 0x228144) { .echo CALL event }; gc"
g
'@
reg add "HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\svcwatch.exe" /v Debugger /d "`"$cdb`" -G -logo C:\watch.log -cf C:\watch.txt" /f | Out-Null
sc.exe config MSiSCSI type= own binPath= "C:\Windows\System32\svcwatch.exe -k netsvcs" | Out-Null
reg add HKLM\SYSTEM\CurrentControlSet\Control /v ServicesPipeTimeout /t REG_DWORD /d 120000 /f | Out-Null
Start-Job { Start-Service MSiSCSI } | Out-Null; Start-Sleep 25; Get-Process cdb, svcwatch -ErrorAction Ignore | Format-Table Id, Name
say "service watched"; & src-tauri\netboot\flashriso.exe 10.42.0.1 8099 $name; Start-Sleep 3
Start-Job { Stop-Service MSiSCSI -Force } | Out-Null; Start-Sleep 12; Get-Process cdb, svcwatch -ErrorAction Ignore | Stop-Process -Force; Start-Sleep 2
Get-Content C:\watch.log -ErrorAction Ignore | Where-Object { $_ -notmatch "^ModLoad" } | Select-Object -First 700 | ForEach-Object { "W $_" }
iscsicli SessionList | Select-String "Session Id"
sc.exe config MSiSCSI type= share binPath= "%systemroot%\system32\svchost.exe -k netsvcs -p" | Out-Null
pnputil /restart-device "ROOT\ISCSIPRT\0000"; Start-Sleep 3
say "service off again"; & src-tauri\netboot\flashriso.exe 10.42.0.1 8099 $name
Start-Service MSiSCSI; Start-Sleep 3; say "service on"; & src-tauri\netboot\flashriso.exe 10.42.0.1 8099 $name
Stop-Service MSiSCSI -Force; Start-Sleep 2; say "service stopped after"; & src-tauri\netboot\flashriso.exe 10.42.0.1 8099 $name
iscsicli ReportTargetMappings; iscsicli SessionList
iscsicli LogoutTarget 0 | Out-Null
"== iscsicli"; iscsicli QAddTarget $name 10.42.0.1 8099; iscsicli LoginTarget $name T 10.42.0.1 8099 * * * * * * * * * * * * * 0
Get-ItemProperty "HKLM:\SYSTEM\CurrentControlSet\Control\Class\{4d36e97b-e325-11ce-bfc1-08002be10318}\*\Parameters" -ErrorAction Ignore | Format-List | Out-String
Get-WinEvent -LogName System -MaxEvents 400 | Where-Object ProviderName -match iscsi | Select-Object -First 60 | ForEach-Object { "EV $($_.TimeCreated.ToString("HH:mm:ss")) $($_.Id) $($_.Message -replace "\s+", " ") $(([xml]$_.ToXml()).Event.EventData.Binary)" }
$p.StandardInput.WriteLine('{"cmd":"stop"}'); $p.StandardInput.Close(); if (-not $p.WaitForExit(15000)) { $p.Kill() }
Get-ChildItem $env:TEMP, C:\Windows\Temp -Filter iscsi.txt -ErrorAction Ignore | ForEach-Object { Get-Content $_.FullName | Select-Object -First 90 | ForEach-Object { "ISCSI $_" } }
$all.Result; exit 0
