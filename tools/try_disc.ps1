# Try-out: the disc sign-in of WinPE on a normal Windows, where the driver has all its helpers.
param($exe)
$ErrorActionPreference = "Continue"
$w = "$env:TEMP\disc"; New-Item -ItemType Directory $w -Force | Out-Null
Get-ChildItem "C:\Program Files (x86)\Windows Kits\10\Include" -Recurse -Include iscsierr.h | Select-Object -First 1 | ForEach-Object { Select-String -Path $_ -Pattern "define ISDSC_\w+\s+\(" } | Select-Object -First 80 | ForEach-Object { "ERR $($_.Line)" }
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
foreach ($x in @{ IPSecConfigTimeout = 0 }, @{ IPSecConfigTimeout = 10 }, @{ IPSecConfigTimeout = 1; NetworkReadyRetryCount = 10 }) {
  foreach ($k in $x.Keys) { Set-ItemProperty $par $k $x[$k] }; pnputil /restart-device "ROOT\ISCSIPRT\0000" | Out-Null; Start-Sleep 2
  say "service off, $($x | ConvertTo-Json -Compress)"; & src-tauri\netboot\flashriso.exe 10.42.0.1 8099 $name
}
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
