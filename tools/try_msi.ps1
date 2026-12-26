# Installs the MSI silently, starts Flashr, removes it, and lets the .exe installer update it, as Flashr does itself.
# Usage: try_msi.ps1 <folder with the msi and the setup>
param($dir)
$bad = 0; $dir = (Resolve-Path $dir).Path
$msi = (Get-ChildItem "$dir\*.msi").FullName; $setup = (Get-ChildItem "$dir\*setup.exe").FullName
$home2 = "C:\Program Files\Flashr"; $exe = "$home2\flashr-app.exe"
function ok($yes, $what) { if ($yes) { "ok   $what" } else { "FAIL $what"; $script:bad = 1 } }
function msi($a) { (Start-Process msiexec -ArgumentList "$a /qn /norestart /l*v C:\msi.log" -PassThru -Wait).ExitCode }
function entries { @(Get-ItemProperty HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*, HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\* -ErrorAction SilentlyContinue | Where-Object DisplayName -eq Flashr) }
function look($what) {
  Start-Process $exe; Start-Sleep 20
  $a = @(Get-Process flashr-app -ErrorAction SilentlyContinue)
  ok ($a.Count -eq 1 -and $a[0].MainWindowTitle) "$what ($($a.Count) running)"
  Get-Process flashr-app, msedgewebview2 -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep 3
}
$c = msi "/i `"$msi`""; ok ($c -eq 0) "install ($c)"
if ($c) { Get-Content C:\msi.log | Select-Object -Last 60 }
Get-ChildItem $home2 | Format-Table Name, Length
$e = entries; $e | Format-List DisplayName, DisplayVersion, Publisher, UninstallString
ok ($e.Count -eq 1) "one entry in Installed apps"
ok ($e[0].UninstallString -match "/passive") "an update does not ask to remove it"
ok ((Get-ChildItem "$env:ProgramData\Microsoft\Windows\Start Menu\Programs" -Recurse -Filter Flashr*.lnk).Count -ge 1) "in the Start menu"
ok ((cmd /c "assoc .flashr") -match "Flashr") ".flashr files open with Flashr"
look "start"
ok (-not (Test-Path "$home2\flashr-data")) "not seen as the portable version"
Start-Process "$home2\uninstall.exe" -ArgumentList "/S" -Wait
foreach ($i in 1..30) { if (-not (Test-Path $exe)) { break }; Start-Sleep 2 }; Start-Sleep 5
ok (-not (Test-Path $exe) -and -not (entries).Count) "uninstall.exe /S removes everything"
$c = msi "/i `"$msi`""; ok ($c -eq 0) "install again ($c)"
$p = Start-Process $setup -ArgumentList "/P", "/UPDATE" -PassThru; if (-not $p.WaitForExit(60000)) { ok $false "update stays open"; Get-Process msiexec, *setup* -ErrorAction SilentlyContinue | Format-Table Id, Name, MainWindowTitle; $p.Kill() } else { ok ($p.ExitCode -eq 0) "update with the installer ($($p.ExitCode))" }
Start-Sleep 5; $e = entries; $e | Format-List DisplayName, UninstallString
ok ($e.Count -eq 1 -and (Test-Path $exe)) "after an update still one Flashr"
look "start after the update"
$c = msi "/i `"$msi`""; ok ($c -eq 1603) "stops when the .exe installer is there ($c)"
exit $bad
