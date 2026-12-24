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
function Try-Server($what, $between, $said) {
  "== $what"
  $i = [Diagnostics.ProcessStartInfo]::new($exe, "--netserver"); $i.RedirectStandardInput = $i.RedirectStandardOutput = $true; $i.UseShellExecute = $false
  $p = [Diagnostics.Process]::Start($i)
  $p.StandardInput.WriteLine('{"ip":"","iface":"Cable","direct":true,"port":8099,"items":[],"firewall":true,"opts":{}}')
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
foreach ($n in "DomainProfile", "StandardProfile", "PublicProfile") {
  $k = "HKLM:\SOFTWARE\Policies\Microsoft\WindowsFirewall\$n"; New-Item $k -Force | Out-Null
  Set-ItemProperty $k AllowLocalPolicyMerge 0 -Type DWord; Set-ItemProperty $k EnableFirewall 1 -Type DWord; Set-ItemProperty $k DefaultInboundAction 1 -Type DWord
}
Start-Sleep 6
Get-NetFirewallProfile -PolicyStore ActiveStore | Format-Table Name, Enabled, DefaultInboundAction, AllowLocalFirewallRules
Try-Server "own firewall rules not allowed by policy" $null '"blocked":"Public"'
Remove-Item HKLM:\SOFTWARE\Policies\Microsoft\WindowsFirewall -Recurse
exit $bad
