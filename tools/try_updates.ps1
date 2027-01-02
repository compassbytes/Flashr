# Runs src-tauri/netboot/updates.ps1 in Windows PowerShell with a made-up Windows Update, BitLocker and charger: nothing on this PC changes.
# Checks what a virtual PC cannot show: a BIOS update only with the charger connected and with BitLocker paused, and never a second try.
$ErrorActionPreference = "Stop"
$common = (Get-Content src-tauri\netboot\winupdate.ps1 -Raw) -replace '(?s)function Power \{.*?\n\}', ''
$text = (Get-Content src-tauri\netboot\updates.ps1 -Raw).Replace("@COMMON@", $common).Replace("@CLIENT@", 'function Client { $true }').Replace("@READY@", 'function Ready { $true }')
$script:bad = 0
function check($what, $ok) { if ($ok) { "ok   $what" } else { "FAIL $what"; $script:bad++ } }
function Power { $script:sleeps++; if ($script:charger -and $script:sleeps -gt 3) { $script:power = "Online" }; [pscustomobject]@{ PowerLineStatus = $script:power; BatteryLifePercent = 0.8 } }
function Start-Sleep($n) { if (++$script:naps -gt 20) { throw "END" } }
function Invoke-WebRequest($u) { if ($u -match "/say/(.*)") { [void]$script:said.Add([uri]::UnescapeDataString($Matches[1])) } else { throw "no time" } }
function sc.exe { [void]$script:did.Add("service $($args[0])") }
function Get-CimInstance { if ($script:lock -ge 0) { [pscustomobject]@{ v = 1 } } }
function Invoke-CimMethod([Parameter()]$InputObject, $MethodName, $Arguments) { if ($MethodName -eq "DisableKeyProtectors") { [void]$script:did.Add("pause"); if (-not $script:stuck) { $script:lock = 0 } } else { [pscustomobject]@{ ProtectionStatus = $script:lock; ConversionStatus = 1 } } }
function New-Object($name, $ComObject) {
  if ($ComObject -eq "Microsoft.Update.UpdateColl") { return ,[Collections.ArrayList]::new() }
  $o = [pscustomobject]@{}
  $o | Add-Member ScriptMethod CreateUpdateSearcher { $q = [pscustomobject]@{ ServerSelection = 0 }; $q | Add-Member ScriptMethod Search { param($c) [pscustomobject]@{ Updates = @($script:offer) } }; $q }
  $o | Add-Member ScriptMethod CreateUpdateDownloader { $q = [pscustomobject]@{ Updates = $null }; $q | Add-Member ScriptMethod Download { }; $q }
  $o | Add-Member ScriptMethod CreateUpdateInstaller { $q = [pscustomobject]@{ Updates = $null }; $q | Add-Member ScriptMethod Install {
    $u = $this.Updates[0]; [void]$script:did.Add("install $($u.Title)")
    if ($u.Works) { $script:offer = @($script:offer | Where-Object { $_ -ne $u }) }
    [pscustomobject]@{ ResultCode = $(if ($u.Works -or $u.Bios) { 2 } else { 4 }); RebootRequired = [bool]$u.Bios } }; $q }
  $o
}
function update($title, $class, $works) { [pscustomobject]@{ Title = $title; DriverClass = $class; Works = $works; Bios = $class -eq "Firmware"; EulaAccepted = $true; Identity = [pscustomobject]@{ UpdateID = [guid]::NewGuid().ToString() } } }
function start_pc($keep, $what = "both") {
  $script:said = [Collections.ArrayList]::new(); $script:did = [Collections.ArrayList]::new(); $script:naps = $script:sleeps = 0
  $f = "$env:TEMP\flashr-try.ps1"; if (-not $keep) { Remove-Item "$env:TEMP\flashr-try.*"; "x" | Set-Content $f }
  try { & ([scriptblock]::Create($text)) -Me $f -What $what } catch { if ("$_" -ne "END") { throw } }
  "  did: $($script:did -join ", ")"; $script:said | ForEach-Object { "  said: $_" }
  $script:order = $script:did -join ","
}
$net = update "Maker - Net - 1.0" "Net" $true; $odd = update "Maker - Display - 2.0" "Display" $false; $fw = update "Maker - Firmware - 1.5" "Firmware" $false

$script:offer = @($fw, $net, $odd); $script:lock = 1; $script:power = "Online"; start_pc
check "drivers first, then BitLocker paused, then the BIOS" ($order -eq "install $($net.Title),install $($odd.Title),install $($odd.Title),pause,install $($fw.Title)")
check "asks for a restart and stays for the next start" ($said[-1] -like "restart this PC*" -and (Test-Path "$env:TEMP\flashr-try.ps1"))
start_pc $true
check "after the restart: no second try, script and service gone" ($order -eq "service delete" -and -not (Test-Path "$env:TEMP\flashr-try.ps1"))

$script:offer = @($fw); $script:lock = 0; $script:power = "Offline"; $script:charger = $false; start_pc
check "no BIOS update on the battery" ($order -eq "" -and "$said" -match "connect the charger")
$script:charger = $true; start_pc
check "goes on once the charger is in" ($order -eq "install $($fw.Title)")

$script:offer = @($fw); $script:lock = 1; $script:stuck = $true; $script:power = "Online"; start_pc
check "no BIOS update when BitLocker does not pause" ($order -eq "pause,service delete")
$script:stuck = $false; $script:lock = 0; $script:offer = @($fw, $net); start_pc $false "drivers"
check "drivers only: the BIOS stays as it is" ($order -eq "install $($net.Title),service delete")
$script:offer = @($fw, $net); start_pc $false "bios"
check "BIOS only: no drivers" ($order -eq "install $($fw.Title)")
$script:offer = @(); $script:lock = -1; start_pc
check "nothing to do: gone at once" ($order -eq "service delete")

# The app asks this PC itself: what is it, and what does the real Windows Update have for it. Nothing is installed
Remove-Item function:New-Object, function:Get-CimInstance, function:Invoke-CimMethod, function:Power, function:Invoke-WebRequest, function:Start-Sleep
$app = (Get-Content src-tauri\netboot\pc.ps1 -Raw).Replace("@COMMON@", (Get-Content src-tauri\netboot\winupdate.ps1 -Raw))
$i = powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command "`$mode='info'; $($app.Replace('"', '\"'))"; $i
$i = $i | ConvertFrom-Json
check "the app knows this PC" ($i.model -and $i.system -match "Windows" -and $i.bios -and $i.plugged -is [bool])
$l = powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command "`$mode='find'; $($app.Replace('"', '\"'))"; "$l"
check "the app gets a list" ("$l".StartsWith("[") -and $LASTEXITCODE -eq 0)
exit $bad
