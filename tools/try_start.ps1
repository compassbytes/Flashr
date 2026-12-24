# Installs the finished setup silently and starts it, and the portable version: normally and with a separate administrator account.
# Usage: try_start.ps1 <folder with the setup and the portable>
param($dir)
$bad = 0
$s = (Get-ChildItem "$dir\*setup.exe").FullName; $s
$p = Start-Process $s -ArgumentList "/S" -PassThru -Wait; "setup: $($p.ExitCode)"
$exe = "C:\Program Files\Flashr\flashr-app.exe"; (Get-Item $exe).VersionInfo.FileVersion
function look($what) {
  Start-Sleep 20
  $a = @(Get-Process flashr-app -ErrorAction SilentlyContinue); $w = @(Get-CimInstance Win32_Process -Filter "Name = 'msedgewebview2.exe'" | Where-Object CommandLine -match "com.compassbytes.flashr|flashr-data")
  $a | Format-Table Id, MainWindowTitle, Responding
  if ($a.Count -eq 1 -and $a[0].MainWindowTitle -and $w.Count) { "ok   $what" } else { "FAIL $what ($($a.Count) running, $($w.Count) screens)"; $script:bad = 1 }
  Get-Process flashr-app, msedgewebview2 -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 3
}
Start-Process $exe; look "normal start"
New-Item -ItemType Directory C:\loose | Out-Null; Copy-Item (Get-ChildItem "$dir\*portable.exe").FullName C:\loose\flashr-app.exe
Start-Process C:\loose\flashr-app.exe; look "portable"
$pw = "Aa1!" + [guid]::NewGuid(); net user otheradmin $pw /add /y | Out-Null; net localgroup Administrators otheradmin /add | Out-Null
$cred = [pscredential]::new("$env:COMPUTERNAME\otheradmin", (ConvertTo-SecureString $pw -AsPlainText -Force))
foreach ($i in 1, 2) {
  Start-Process powershell -Credential $cred -WorkingDirectory C:\loose -ArgumentList "-NoProfile -Command Start-Process '$exe' -Verb RunAs"
  look "other administrator, start $i"
}
Get-WinEvent -FilterHashtable @{ LogName = "Application"; Level = 2 } -MaxEvents 5 -ErrorAction SilentlyContinue | Where-Object Message -match flashr | Format-List TimeCreated, Message
exit $bad
