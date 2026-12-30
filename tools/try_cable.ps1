# FlashrNet with only a cable, as between two real PCs: the other one
# is a virtual PC that starts from the network, with the firewall on. Usage: try_cable.ps1 <program>
param($exe)
$bad = 0
function Check($ok, $what) { if ($ok) { "ok   $what" } else { "FAIL $what"; $script:bad = 1 } }
Get-NetFirewallProfile | Format-Table Name, Enabled, DefaultInboundAction, AllowLocalFirewallRules
if (-not (Get-NetAdapter -Name Cable -ErrorAction SilentlyContinue)) {
  New-VMSwitch -Name cable -SwitchType Internal | Out-Null
  Get-NetAdapter | Where-Object Name -like "*cable*" | Rename-NetAdapter -NewName "Cable"
}
function Try-Server($what, $between, $said, $opts = "{}") {
  "== $what"
  $i = [Diagnostics.ProcessStartInfo]::new($exe, "--netserver"); $i.RedirectStandardInput = $i.RedirectStandardOutput = $true; $i.UseShellExecute = $false
  $p = [Diagnostics.Process]::Start($i)
  $p.StandardInput.WriteLine('{"ip":"","iface":"Cable","direct":true,"port":8099,"items":[],"firewall":true,"opts":' + $opts + '}')
  $all = $p.StandardOutput.ReadToEndAsync()
  Start-Sleep 20
  if ($between) { & $between }
  $p.StandardInput.WriteLine('{"cmd":"stop"}'); $p.StandardInput.Close()
  if (-not $p.WaitForExit(20000)) { $p.Kill() }
  $all.Result -split "`n" | ForEach-Object { "    $_" }
  Check ($all.Result -match $said) "$what, says: $said"
}
# A real PC that starts from the network
New-VM -Name pc -Generation 2 -MemoryStartupBytes 1GB -NoVHD -SwitchName cable | Out-Null
Set-VMFirmware pc -EnableSecureBoot Off -FirstBootDevice (Get-VMNetworkAdapter pc)
$pc = { Start-VM pc; Start-Sleep 50; Stop-VM pc -TurnOff -Force }
Try-Server "a PC starts from the network" $pc 'loaded the Flashr menu'
Try-Server "cable out and in" { Disable-NetAdapter Cable -Confirm:$false; Start-Sleep 4; Enable-NetAdapter Cable; Start-Sleep 12; & $pc } 'loaded the Flashr menu'
# Internet passed on: every site has its own address, the time comes along, and nothing stays behind on the network card
function Extra { @(Get-NetIPAddress -InterfaceAlias Cable -AddressFamily IPv4 -ErrorAction SilentlyContinue | Where-Object { $_.IPAddress -match '^10\.42\.0\.\d{1,2}$' -and $_.IPAddress -ne '10.42.0.1' }) }
$net = {
  $x = Extra; Check ($x.Count -eq 98 -and -not ($x | Where-Object { -not $_.SkipAsSource })) "98 addresses for sites, never used as sender ($($x.Count))"
  $at = foreach ($n in "www.microsoft.com", "github.com", "www.microsoft.com") { (Resolve-DnsName $n -Type A -Server 10.42.0.1 -DnsOnly | Where-Object IPAddress | Select-Object -First 1).IPAddress }
  Check ($at[0] -and $at[0] -eq $at[2] -and $at[0] -ne $at[1] -and "10.42.0.1" -notin $at) "every site its own address: $at"
  foreach ($k in @("github.com", $at[1]), @("www.microsoft.com", $at[0])) { $code = & curl.exe -s -o NUL -m 30 -w "%{http_code}" --resolve "$($k[0]):443:$($k[1])" "https://$($k[0])/"; Check ($code -match "^[23]") "$($k[0]) through $($k[1]): $code" }
  $t = [int64]"$(& curl.exe -s -m 10 http://10.42.0.1:8099/time)" - [DateTimeOffset]::UtcNow.ToUnixTimeSeconds(); Check ([math]::Abs($t) -lt 5) "the time, $t s off"
}
Try-Server "internet passed on" $net 'uses the internet of this PC: github.com' '{"internet":true}'
Try-Server "internet passed on, cable out and in" { Disable-NetAdapter Cable -Confirm:$false; Start-Sleep 4; Enable-NetAdapter Cable; Start-Sleep 12; & $net } 'uses the internet of this PC: github.com' '{"internet":true}'
Check ((Extra).Count -eq 0) "no addresses left after stopping"
Set-NetFirewallProfile -PolicyStore localhost -All -Enabled True -DefaultInboundAction Block -AllowLocalFirewallRules False
gpupdate /target:computer /force | Out-Null; Start-Sleep 5
Get-NetFirewallProfile -PolicyStore ActiveStore | Format-Table Name, Enabled, DefaultInboundAction, AllowLocalFirewallRules
Try-Server "own firewall rules not allowed by policy" $null '"blocked":"Public"'
exit $bad
