# Installs a set of real programs with Flashr-Deployer on this Windows, the way a new PC does it.
# Usage: try_deployer.ps1 <folder of the filled stick>
param($stick)
$ErrorActionPreference = "Continue"; $bad = 0
function check($what, $ok) { if ($ok) { "ok   $what" } else { "FAIL $what"; $script:bad = 1 } }
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
function shot($name) {
  $a = [Windows.Forms.Screen]::PrimaryScreen.WorkingArea; $w = [Math]::Min(470, $a.Width); $h = [Math]::Min(620, $a.Height)
  $b = New-Object Drawing.Bitmap $w, $h; $g = [Drawing.Graphics]::FromImage($b)
  try { $g.CopyFromScreen($a.Right - $w, $a.Bottom - $h, 0, 0, $b.Size) } catch { "no picture: $_"; return }
  $m = New-Object IO.MemoryStream; $b.Save($m, [Drawing.Imaging.ImageFormat]::Jpeg); "SHOT $name $([Convert]::ToBase64String($m.ToArray()))"
}
$dir = "$stick\ventoy\windows\deploy"; $home2 = "$env:ProgramData\Flashr Deployer"
Get-ChildItem $dir -Recurse -File | Select-Object -First 60 | ForEach-Object { "$($_.Length) $($_.FullName.Substring($dir.Length))" }
if (-not (Get-Process explorer -ErrorAction Ignore)) { "starting the desktop"; Start-Process explorer; Start-Sleep 8 }
Start-Process "$dir\flashr-deployer.exe" -ArgumentList prepare -Wait
check "copied to the PC" (Test-Path "$home2\flashr-deployer.exe")
$task = Get-ScheduledTask | Where-Object TaskName -match "Flashr"; check "starts with the first sign-in" ($task -and $task.Triggers[0].CimClass.CimClassName -match "Logon")
(icacls $home2) -join "`n"
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep 1
# Windows Server has animations off: Flashy only throws with them on
Add-Type -Namespace Win -Name Look -MemberDefinition '[DllImport("user32.dll")] public static extern bool SystemParametersInfo(uint a, uint b, IntPtr c, uint d);'
"animations on: $([Win.Look]::SystemParametersInfo(0x1043, 0, [IntPtr]1, 3))"
$task | Start-ScheduledTask
$end = (Get-Date).AddMinutes(16); $n = 0
while (-not (Test-Path "$home2\finished") -and (Get-Date) -lt $end) { Start-Sleep 5; if ($n++ -in 0, 2, 6, 14, 30) { shot "run$n" }; if ($n -eq 7) { 1..6 | ForEach-Object { Start-Sleep -Milliseconds 150; shot "throw$_" } } }
Start-Sleep 4; shot "end"
Get-Content "$home2\log.txt" | ForEach-Object { "LOG $_" }; Get-Content "$home2\state.ini"
check "finished" (Test-Path "$home2\finished")
$log = Get-Content "$home2\log.txt" -Raw
check "a broken program gets 4 tries and the rest goes on" (([regex]::Matches($log, "Broken: try \d, result")).Count -eq 4)
$failed = @(Get-Content "$home2\state.ini" | Where-Object { $_ -match "=3$" }); check "nothing else failed ($($failed -join ' '))" ($failed.Count -eq 1)
check "no longer starts by itself" (-not (Get-ScheduledTask | Where-Object TaskName -match "Flashr"))
$app = Get-Process flashr-deployer -ErrorAction Ignore; check "window is still open" ($app -and $app.MainWindowTitle -eq "Flashr-Deployer")
if ($app) { $app.CloseMainWindow() | Out-Null; $app.WaitForExit(10000) | Out-Null }
Start-Sleep 7; if (Test-Path "$home2\packages") { Get-ChildItem "$home2\packages" -Recurse -File | ForEach-Object { "LEFT $($_.FullName)" } }
$wait = (Get-ItemProperty "HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager").PendingFileRenameOperations -match "Flashr Deployer"
check "packages removed, or at the next restart" (-not (Test-Path "$home2\packages") -or $wait)
check "program cleaned up, log kept" (-not (Test-Path "$home2\flashr-deployer.exe") -and (Test-Path "$home2\log.txt"))
exit $bad
