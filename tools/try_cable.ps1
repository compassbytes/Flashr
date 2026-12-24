# FlashrNet with only a cable, as between two real PCs: a second network card on the same switch asks for an address
# with the DHCP client of Windows itself (broadcast, firewall on). Usage: try_cable.ps1 <program>
param($exe)
$bad = 0
function Check($ok, $what) { if ($ok) { "ok   $what" } else { "FAIL $what"; $script:bad = 1 } }
Get-NetFirewallProfile | Format-Table Name, Enabled, DefaultInboundAction, AllowLocalFirewallRules
if (-not (Get-NetAdapter -Name Cable -ErrorAction SilentlyContinue)) {
  New-VMSwitch -Name cable -SwitchType Internal | Out-Null
  Get-NetAdapter | Where-Object Name -like "*cable*" | Rename-NetAdapter -NewName "Cable"
}
Add-VMNetworkAdapter -ManagementOS -SwitchName cable -Name other
Get-NetAdapter | Where-Object Name -like "*other*" | Rename-NetAdapter -NewName "Other"
function Try-Server($what, $between, $want, $said) {
  "== $what"
  $i = [Diagnostics.ProcessStartInfo]::new($exe, "--netserver"); $i.RedirectStandardInput = $i.RedirectStandardOutput = $true; $i.UseShellExecute = $false
  $p = [Diagnostics.Process]::Start($i)
  $p.StandardInput.WriteLine('{"ip":"","iface":"Cable","direct":true,"port":8099,"items":[],"firewall":true,"opts":{}}')
  $all = $p.StandardOutput.ReadToEndAsync()
  Start-Sleep 22
  if ($between) { & $between }
  $r = Start-Process ipconfig "/renew Other" -PassThru -NoNewWindow; $r.WaitForExit(30000) | Out-Null
  $ip = (Get-NetIPAddress -InterfaceAlias Other -AddressFamily IPv4 -ErrorAction SilentlyContinue).IPAddress
  $p.StandardInput.WriteLine('{"cmd":"stop"}'); $p.StandardInput.Close()
  if (-not $p.WaitForExit(20000)) { $p.Kill() }
  $all.Result -split "`n" | ForEach-Object { "    $_" }
  if ($said) { Check ($all.Result -match $said) "says $said" }
  Check (("$ip" -like "10.42.0.*") -eq $want) "$what : $ip"
  Start-Process ipconfig "/release Other" -NoNewWindow; Start-Sleep 3
}
Try-Server "firewall as it is" $null $true
Try-Server "cable out and in" { Disable-NetAdapter Cable -Confirm:$false; Start-Sleep 4; Enable-NetAdapter Cable; Start-Sleep 18 } $true
# A real PC that starts from the network, if this machine can run one
try {
  New-VM -Name pc -Generation 2 -MemoryStartupBytes 1GB -NoVHD -SwitchName cable -ErrorAction Stop | Out-Null
  Set-VMFirmware pc -EnableSecureBoot Off -FirstBootDevice (Get-VMNetworkAdapter pc)
  Start-VM pc -ErrorAction Stop
  Try-Server "a PC starts from the network" { Restart-VM pc -Force; Start-Sleep 45 } $true 'loaded the Flashr menu'
} catch { "skip a PC starts from the network: $_" }
Remove-VM pc -Force -ErrorAction SilentlyContinue
foreach ($n in "DomainProfile", "StandardProfile", "PublicProfile") {
  $k = "HKLM:\SOFTWARE\Policies\Microsoft\WindowsFirewall\$n"; New-Item $k -Force | Out-Null
  Set-ItemProperty $k AllowLocalPolicyMerge 0 -Type DWord; Set-ItemProperty $k EnableFirewall 1 -Type DWord; Set-ItemProperty $k DefaultInboundAction 1 -Type DWord
}
Start-Sleep 6
Get-NetFirewallProfile -PolicyStore ActiveStore | Format-Table Name, Enabled, DefaultInboundAction, AllowLocalFirewallRules
Try-Server "own firewall rules not allowed by policy" $null $false '"blocked":"Public"'
Remove-Item HKLM:\SOFTWARE\Policies\Microsoft\WindowsFirewall -Recurse
exit $bad
