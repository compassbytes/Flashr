# The Flashr Client on a laptop. $mode: stop, install (with $exe and $version), start or remove. Runs as administrator.
$ErrorActionPreference = "Stop"; $ProgressPreference = "SilentlyContinue"
$dir = "$env:ProgramFiles\Flashr Client"; $app = "$dir\Flashr-Client.exe"; $data = "$env:ProgramData\Flashr Client"; $task = "Flashr Client"
$run = "HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Run"; $gone = "HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Flashr Client"
$layers = "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers"; $link = "$env:ProgramData\Microsoft\Windows\Start Menu\Programs\Flashr Client.lnk"
function Stop-Client {
  if (Get-ScheduledTask $task -ErrorAction SilentlyContinue) { Stop-ScheduledTask $task }
  Get-Process Flashr-Client -ErrorAction SilentlyContinue | Where-Object Path -eq $app | Stop-Process -Force
  Start-Sleep -Milliseconds 500
}
if ($mode -eq "stop") { Stop-Client }
elseif ($mode -eq "install") {
  [void](New-Item -ItemType Directory -Force $dir, $data)
  # The key for the server is in here: only for administrators and the system
  # Someone without rights could have made the folder before, so nothing of that stays
  icacls $data /setowner "*S-1-5-32-544" /T /C /Q | Out-Null; icacls $data /reset /T /C /Q | Out-Null
  icacls $data /inheritance:r /grant:r "*S-1-5-18:(OI)(CI)F" "*S-1-5-32-544:(OI)(CI)F" | Out-Null
  if ($LASTEXITCODE) { throw "The folder for the key could not be protected" }
  Copy-Item -LiteralPath $exe $app -Force; Unblock-File -LiteralPath $app
  # Flashr itself asks for administrator rights at every start; the window of the Client does not need them
  if (-not (Test-Path $layers)) { [void](New-Item -Force $layers) }
  Set-ItemProperty $layers $app "~ RUNASINVOKER"
  $what = New-ScheduledTaskAction -Execute $app -Argument "--client-agent"
  $how = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit 0 -RestartCount 99 -RestartInterval (New-TimeSpan -Minutes 1) -StartWhenAvailable
  [void](Register-ScheduledTask $task -Action $what -Trigger (New-ScheduledTaskTrigger -AtStartup) -Settings $how -Principal (New-ScheduledTaskPrincipal -UserId "S-1-5-18" -LogonType ServiceAccount -RunLevel Highest) -Force)
  Set-ItemProperty $run $task "`"$app`" --client-watch"
  $s = (New-Object -ComObject WScript.Shell).CreateShortcut($link); $s.TargetPath = $app; $s.Arguments = "--client"; $s.Save()
  [void](New-Item -Force $gone)
  @{ DisplayName = "Flashr Client"; DisplayVersion = $version; Publisher = "Compassbytes"; DisplayIcon = $app; InstallLocation = $dir; UninstallString = "`"$app`" --client-remove" }.GetEnumerator() | ForEach-Object { Set-ItemProperty $gone $_.Key $_.Value }
  "NoModify", "NoRepair" | ForEach-Object { Set-ItemProperty $gone $_ 1 -Type DWord }
}
elseif ($mode -eq "start") { Start-ScheduledTask $task }
elseif ($mode -eq "remove") {
  Unregister-ScheduledTask $task -Confirm:$false -ErrorAction SilentlyContinue
  Remove-ItemProperty $run $task -ErrorAction SilentlyContinue; Remove-ItemProperty $layers $app -ErrorAction SilentlyContinue
  Remove-Item $gone, $link, $data -Recurse -Force -ErrorAction SilentlyContinue
  # This program itself is still running from that folder: a moment later it is gone
  Start-Process cmd.exe -WindowStyle Hidden -ArgumentList "/c ping -n 4 127.0.0.1 >nul & taskkill /im Flashr-Client.exe /f & ping -n 2 127.0.0.1 >nul & rd /s /q `"$dir`""
}
