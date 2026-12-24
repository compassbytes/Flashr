# An own WinPE ISO, as oscdimg makes them: files only readable as UDF, no setup.exe. Usage: try_winpe.ps1 <program>
param($exe)
$d = "$env:TEMP\pe"; Remove-Item $d -Recurse -ErrorAction SilentlyContinue
New-Item -ItemType Directory "$d\sources", "$d\boot" | Out-Null
foreach ($f in "sources\boot.wim", "boot\bcd", "boot\boot.sdi") { [IO.File]::WriteAllBytes("$d\$f", [byte[]]::new(3000)) }
$iso = "$env:TEMP\pe.iso"; Remove-Item $iso -ErrorAction SilentlyContinue
$fs = New-Object -ComObject IMAPI2FS.MsftFileSystemImage; $fs.FileSystemsToCreate = 4; $fs.Root.AddTree($d, $false)
Add-Type -TypeDefinition @"
using System; using System.IO; using System.Runtime.InteropServices.ComTypes;
public static class Iso { public static void Save(object s, string p, int size, int n) { var i = (IStream)s; var b = new byte[size]; using (var o = File.Create(p)) { while (n-- > 0) { i.Read(b, size, IntPtr.Zero); o.Write(b, 0, size); } } } }
"@
$r = $fs.CreateResultImage(); [Iso]::Save($r.ImageStream, $iso, $r.BlockSize, $r.TotalBlocks)
$i = [Diagnostics.ProcessStartInfo]::new($exe, "--netserver"); $i.RedirectStandardInput = $i.RedirectStandardOutput = $true; $i.UseShellExecute = $false
$ip = (Get-NetIPAddress -AddressFamily IPv4 -PrefixOrigin Dhcp | Select-Object -First 1).IPAddress
$p = [Diagnostics.Process]::Start($i); $all = $p.StandardOutput.ReadToEndAsync()
$p.StandardInput.WriteLine((@{ ip = $ip; port = 8099; items = @(@{ name = "PE"; folder = "Own"; path = $iso; size = 1 }); opts = @{} } | ConvertTo-Json -Compress -Depth 5))
Start-Sleep 15
$boot = curl.exe -s "http://${ip}:8099/boot/0"; $wim = curl.exe -s -o NUL -w "%{http_code} %{size_download}" "http://${ip}:8099/m/0/sources/boot.wim"
$p.StandardInput.WriteLine('{"cmd":"stop"}'); $p.StandardInput.Close(); if (-not $p.WaitForExit(20000)) { $p.Kill() }
$all.Result
if ("$boot" -match "wimboot" -and $wim -eq "200 3000") { "ok   WinPE starts with wimboot" } else { "FAIL $wim"; $boot; exit 1 }
