# Try-out: the disc sign-in of WinPE on a normal Windows, where the driver has all its helpers.
param($exe)
$ErrorActionPreference = "Continue"
$w = "$env:TEMP\disc"; New-Item -ItemType Directory $w -Force | Out-Null
$sys = "$env:WINDIR\System32\drivers\msiscsi.sys"
$b = [IO.File]::ReadAllBytes($sys); $u = [Text.Encoding]::Unicode.GetString($b); $a = [Text.Encoding]::ASCII.GetString($b)
[regex]::Matches($u, '[\x20-\x7e]{6,}') | ForEach-Object { "WSTR $($_.Value)" } | Select-Object -Unique
[regex]::Matches($a, '[\x20-\x7e]{8,}') | ForEach-Object { $_.Value } | Where-Object { $_ -match 'Fwp|Wsk|Tdi|IPsec|Net|Bfe|Addr|Zw|\.sys' } | Select-Object -Unique | ForEach-Object { "STR $_" }
Get-ChildItem "C:\Program Files (x86)\Windows Kits\10\Include" -Recurse -Include iscsi*.h, iscsi*.mof -ErrorAction Ignore | ForEach-Object { "HDR $($_.FullName)" }
Get-ChildItem "$env:WINDIR\System32\wbem" -Include *iscsi* -Recurse | ForEach-Object { "MOF $($_.FullName)" }
$h = Get-ChildItem "C:\Program Files (x86)\Windows Kits\10\Include" -Recurse -Include iscsiop.h -ErrorAction Ignore | Select-Object -First 1
if ($h) { Get-Content $h.FullName | Select-String -Pattern "LoginToTarget" -Context 2, 60 | Select-Object -First 3 | ForEach-Object { "H $_" } }
foreach ($f in "msiscsi.mof", "iscsihba.mof") { $m = Get-Content "$env:WINDIR\System32\wbem\$f"; for ($i = 0; $i -lt $m.Count; $i++) { if ($m[$i] -match "WmiMethodId|^class|guid\(") { "MOF $($m[$i].Trim())" } } }
reg query HKLM\SYSTEM\CurrentControlSet\Services\MSiSCSI /s | ForEach-Object { "REG $_" }; reg query "HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\iSCSI" /s | ForEach-Object { "REG $_" }
fsutil file createnew "$w\x.iso" 20971520 | Out-Null
New-VMSwitch -Name cable -SwitchType Internal | Out-Null; Get-NetAdapter | Where-Object Name -like "*cable*" | Rename-NetAdapter -NewName "Cable"
Start-Sleep 3
$i = [Diagnostics.ProcessStartInfo]::new($exe, "--netserver"); $i.RedirectStandardInput = $i.RedirectStandardOutput = $true; $i.UseShellExecute = $false
$p = [Diagnostics.Process]::Start($i); $all = $p.StandardOutput.ReadToEndAsync()
$p.StandardInput.WriteLine((@{ ip = ""; iface = "Cable"; direct = $true; port = 8099; firewall = $true; default = 0; timeout = 2; items = @(@{ name = "X"; folder = "Own"; path = "$w\x.iso"; size = 1 }); opts = @{} } | ConvertTo-Json -Compress -Depth 5))
Start-Sleep 20; ipconfig | Select-String 10.42
$name = "iqn.2025-12.com.compassbytes.flashr:iso0"
function say($t) { "== $t bfe=$((Get-Service BFE).Status) msiscsi=$((Get-Service MSiSCSI).Status)" }
say "service off"; & src-tauri\netboot\flashriso.exe 10.42.0.1 8099 $name
Start-Service MSiSCSI; Start-Sleep 2
say "service on"; & src-tauri\netboot\flashriso.exe 10.42.0.1 8099 $name
iscsicli ReportTargetMappings; iscsicli SessionList
iscsicli LogoutTarget 0 | Out-Null
"== iscsicli"; iscsicli QAddTarget $name 10.42.0.1 8099; iscsicli LoginTarget $name T 10.42.0.1 8099 * * * * * * * * * * * * * 0
Get-ItemProperty "HKLM:\SYSTEM\CurrentControlSet\Control\Class\{4d36e97b-e325-11ce-bfc1-08002be10318}\*\Parameters" -ErrorAction Ignore | Format-List | Out-String
Get-WinEvent -LogName System -MaxEvents 40 | Where-Object ProviderName -match iscsi | ForEach-Object { "EV $($_.Id) $($_.Message)" }
$p.StandardInput.WriteLine('{"cmd":"stop"}'); $p.StandardInput.Close(); if (-not $p.WaitForExit(15000)) { $p.Kill() }
Get-ChildItem $env:TEMP, C:\Windows\Temp -Filter iscsi.txt -ErrorAction Ignore | ForEach-Object { Get-Content $_.FullName | Select-Object -First 90 | ForEach-Object { "ISCSI $_" } }
$all.Result; exit 0
