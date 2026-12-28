# The first start of a new Windows 11 (the questions before anyone signs in) on a virtual PC, with the internet that FlashrNet passes on
# or, to compare, with normal internet (NAT). Keeps pictures of the screen and the logs of Windows Update.
# With "updates" Windows first installs all updates and restarts, before the questions: the way OSDCloud does it in SetupComplete.cmd.
# Usage: try_oobe.ps1 <program> flashr|nat [updates]
param($exe, $net, $first)
$ErrorActionPreference = "Stop"
$w = "$env:TEMP\oobe"; $out = "$PWD\out"; New-Item -ItemType Directory $w, $out -Force | Out-Null
$url = (Select-String -Path tools\app_stick.py -Pattern "^WIN11 = '(.+)'").Matches[0].Groups[1].Value
& curl.exe -fsSL --retry 4 --retry-all-errors -A curl -o "$w\win.iso" $url; if ($LASTEXITCODE) { "Microsoft did not give the ISO"; exit 1 }
$iso = (Mount-DiskImage "$w\win.iso" -PassThru | Get-Volume).DriveLetter
$disk = New-VHD "$w\pc.vhdx" -SizeBytes 64GB -Dynamic | Mount-VHD -Passthru | Initialize-Disk -PartitionStyle GPT -PassThru
$boot = $disk | New-Partition -Size 300MB -AssignDriveLetter; $boot | Format-Volume -FileSystem FAT32 | Out-Null
$c = $disk | New-Partition -UseMaximumSize -AssignDriveLetter; $c | Format-Volume -FileSystem NTFS | Out-Null
$c = "$(($c | Get-Partition).DriveLetter):"; $efi = "$(($boot | Get-Partition).DriveLetter):"
Get-WindowsImage -ImagePath "${iso}:\sources\install.wim" | ForEach-Object { "$($_.ImageIndex) $($_.ImageName)" }
$n = (Get-WindowsImage -ImagePath "${iso}:\sources\install.wim" | Where-Object ImageName -match "Pro|Enterprise" | Select-Object -First 1).ImageIndex; if (-not $n) { $n = 1 }
Expand-WindowsImage -ImagePath "${iso}:\sources\install.wim" -Index $n -ApplyPath "$c\" | Out-Null
& "$env:WINDIR\System32\bcdboot.exe" "$c\Windows" /s $efi /f UEFI
New-Item -ItemType Directory "$efi\EFI\Boot" -Force | Out-Null; Copy-Item "$c\Windows\Boot\EFI\bootmgfw.efi" "$efi\EFI\Boot\bootx64.efi" -Force
$boot | Set-Partition -GptType "{c12a7328-f81f-11d2-ba4b-00a0c93ec93b}"
if ($first) {
  New-Item -ItemType Directory "$c\Windows\Setup\Scripts" -Force | Out-Null
  "powershell.exe -NoProfile -ExecutionPolicy Bypass -File C:\Windows\Setup\Scripts\up.ps1 > C:\up.log 2>&1" | Set-Content "$c\Windows\Setup\Scripts\SetupComplete.cmd" -Encoding ascii
@'
for ($i = 0; $i -lt 30 -and "$((Get-NetConnectionProfile).IPv4Connectivity)" -ne "Internet"; $i++) { Start-Sleep 4 }
$s = New-Object -ComObject Microsoft.Update.Session
$l = New-Object -ComObject Microsoft.Update.UpdateColl
foreach ($u in $s.CreateUpdateSearcher().Search("IsInstalled=0").Updates) { "$(Get-Date) $($u.Title)"; if (-not $u.InstallationBehavior.CanRequestUserInput) { if (-not $u.EulaAccepted) { $u.AcceptEula() }; [void]$l.Add($u) } }
$d = $s.CreateUpdateDownloader(); $d.Updates = $l; "$(Get-Date) download: $($d.Download().ResultCode)"
$n = $s.CreateUpdateInstaller(); $n.Updates = $l; $r = $n.Install(); "$(Get-Date) install: $($r.ResultCode), restart: $($r.RebootRequired)"
shutdown.exe /r /t 5
'@ | Set-Content "$c\Windows\Setup\Scripts\up.ps1" -Encoding ascii
}
Dismount-VHD "$w\pc.vhdx"; Dismount-DiskImage "$w\win.iso" | Out-Null; Remove-Item "$w\win.iso"
New-VMSwitch -Name cable -SwitchType Internal | Out-Null
Get-NetAdapter | Where-Object Name -like "*cable*" | Rename-NetAdapter -NewName "Cable"
New-VM -Name pc -Generation 2 -MemoryStartupBytes 6GB -VHDPath "$w\pc.vhdx" -SwitchName cable | Out-Null
Set-VMMemory pc -DynamicMemoryEnabled $false; Set-VMProcessor pc -Count 4
if ($net -eq "flashr") {
  Stop-Service W3SVC, WAS -Force -ErrorAction SilentlyContinue
  $i = [Diagnostics.ProcessStartInfo]::new($exe, "--netserver"); $i.RedirectStandardInput = $i.RedirectStandardOutput = $true; $i.UseShellExecute = $false
  $p = [Diagnostics.Process]::Start($i); $all = $p.StandardOutput.ReadToEndAsync()
  $p.StandardInput.WriteLine((@{ ip = ""; iface = "Cable"; direct = $true; port = 8099; firewall = $true; default = 0; timeout = 2; items = @(); opts = @{ internet = $true } } | ConvertTo-Json -Compress -Depth 5))
} else {
  New-NetIPAddress -InterfaceAlias Cable -IPAddress 10.43.0.1 -PrefixLength 24 | Out-Null
  New-NetNat -Name cable -InternalIPInterfaceAddressPrefix 10.43.0.0/24 | Out-Null
  Install-WindowsFeature DHCP -IncludeManagementTools | Out-Null
  Add-DhcpServerv4Scope -Name cable -StartRange 10.43.0.50 -EndRange 10.43.0.99 -SubnetMask 255.255.255.0
  Set-DhcpServerv4OptionValue -Router 10.43.0.1; Set-DhcpServerv4OptionValue -DnsServer 1.1.1.1 -Force
  Set-DhcpServerv4Binding -BindingState $true -InterfaceAlias Cable
}
Start-Sleep 20; Start-VM pc; $from = Get-Date
$ns = "root\virtualization\v2"
$vm = Get-CimInstance -Namespace $ns Msvm_ComputerSystem -Filter "ElementName='pc'"
$sv = Get-CimInstance -Namespace $ns Msvm_VirtualSystemManagementService
$vs = Get-CimInstance -Namespace $ns Msvm_VirtualSystemSettingData -Filter "VirtualSystemIdentifier='$($vm.Name)' AND VirtualSystemType='Microsoft:Hyper-V:System:Realized'"
Add-Type -AssemblyName System.Drawing
function shot {
  $b = (Invoke-CimMethod $sv GetVirtualSystemThumbnailImage -Arguments @{ TargetSystem = $vs; WidthPixels = [uint16]1024; HeightPixels = [uint16]768 }).ImageData
  $n = 1024 * 768 * 2; if (-not $b -or $b.Count -lt $n) { "picture of $($b.Count) bytes" | Out-Host; return }
  # The bytes are a picture of 16 bits per point: with a BMP header in front it can be read
  $s = [IO.MemoryStream]::new(); $o = [IO.BinaryWriter]::new($s)
  $o.Write([byte[]](0x42, 0x4D)); foreach ($v in ($n + 66), 0, 66, 40, 1024, -768) { $o.Write([int]$v) }
  $o.Write([int16]1); $o.Write([int16]16); foreach ($v in 3, $n, 0, 0, 0, 0, 0xF800, 0x07E0, 0x001F) { $o.Write([int]$v) }
  $o.Write([byte[]]$b, $b.Count - $n, $n); $s.Position = 0
  [Drawing.Bitmap]::new($s)
}
function key($k) { $kb = Get-CimAssociatedInstance -InputObject (Get-CimInstance -Namespace $ns Msvm_ComputerSystem -Filter "ElementName='pc'") -ResultClassName Msvm_Keyboard; Invoke-CimMethod $kb TypeKey -Arguments @{ keyCode = [uint32]$k } | Out-Null }
function sum($m) { $s = [IO.MemoryStream]::new(); $m.Save($s, [Drawing.Imaging.ImageFormat]::Bmp); [BitConverter]::ToString([Security.Cryptography.MD5]::HashData($s.ToArray())) }
# A screen that stands still asks something: the first three questions (country, keyboard, second keyboard) get the answer that is already chosen
$last = ""; $still = 0; $asked = 0; $kept = ""
while (((Get-Date) - $from).TotalMinutes -lt $(if ($first) { 100 } else { 45 })) {
  Start-Sleep 8
  $t = [int]((Get-Date) - $from).TotalSeconds; $m = try { shot } catch { $null }; if (-not $m) { continue }
  $s = sum $m; if ($s -eq $last) { $still++ } else { $still = 0; $last = $s }
  if ($still -eq 2 -and $s -ne $kept) { $kept = $s; $m.Save("$out\$("{0:d4}" -f $t)-still.png") } elseif ($t % 60 -lt 9) { $m.Save("$out\$("{0:d4}" -f $t).png") }
  # Behind the questions the screen is light; "Just a moment" is black and can stand still for a long time
  $light = $m.GetPixel(300, 60).GetBrightness() -gt 0.5; $m.Dispose()
  if ($still -ge 3 -and $light -and $asked -lt 3) { "$t s: answer $($asked + 1)"; key 13; $asked++; $still = 0 }
  elseif ($still -gt 40 -and $light) { "$t s: nothing changes any more"; break }
}
Stop-VM pc -TurnOff -Force
if ($p) { $p.StandardInput.WriteLine('{"cmd":"stop"}'); $p.StandardInput.Close(); if (-not $p.WaitForExit(20000)) { $p.Kill() }; $all.Result | Set-Content "$out\flashrnet.log" }
$c = "$((Mount-VHD "$w\pc.vhdx" -Passthru | Get-Disk | Get-Partition | Get-Volume | Where-Object FileSystemType -eq NTFS | Select-Object -First 1).DriveLetter):"
foreach ($l in "WindowsUpdateClient%4Operational", "Shell-Core%4Operational", "NCSI%4Operational", "DNS-Client%4Operational", "NetworkProfile%4Operational") {
  Get-WinEvent -Path "$c\Windows\System32\winevt\Logs\Microsoft-Windows-$l.evtx" -ErrorAction SilentlyContinue | Sort-Object TimeCreated | ForEach-Object { "$($_.TimeCreated.ToString("HH:mm:ss")) $($_.Id) $($_.LevelDisplayName) $($_.Message -replace '\s+', ' ')" } | Set-Content "$out\$($l -replace '%4', '-').txt"
}
Get-WinEvent -Path "$c\Windows\System32\winevt\Logs\System.evtx" | Where-Object Level -in 1, 2, 3 | Sort-Object TimeCreated | ForEach-Object { "$($_.TimeCreated.ToString("HH:mm:ss")) $($_.ProviderName) $($_.Id) $($_.Message -replace '\s+', ' ')" } | Set-Content "$out\System.txt"
Get-WindowsUpdateLog -ETLPath "$c\Windows\Logs\WindowsUpdate" -LogPath "$out\WindowsUpdate.log" -ErrorAction Continue 2>&1 | Out-Null
Copy-Item "$c\up.log" $out -ErrorAction SilentlyContinue
New-Item -ItemType Directory "$out\Panther" -Force | Out-Null; Copy-Item "$c\Windows\Panther\*.log", "$c\Windows\Panther\UnattendGC\*.log" "$out\Panther" -ErrorAction SilentlyContinue
Dismount-VHD "$w\pc.vhdx"; exit 0
