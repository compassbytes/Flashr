# Packs the finished Flashr program as an MSI. Usage: build.ps1 <flashr-app.exe> <output folder>
param($exe, $out)
$ErrorActionPreference = "Stop"
$root = (Resolve-Path "$PSScriptRoot\..\..").Path; $v = (Get-Content "$root\package.json" -Raw | ConvertFrom-Json).version
$tmp = "$root\src-tauri\target\msi"; New-Item -ItemType Directory -Force $tmp, "$root\src-tauri\target\release", $out | Out-Null
gcc -municode -mwindows -Os -s -static "$PSScriptRoot\uninstall.c" -o "$tmp\uninstall.exe" -lmsi
if ($LASTEXITCODE) { exit 1 }
(Get-Content "$PSScriptRoot\flashr.wxs" -Raw).Replace("UNINSTALL_EXE", "$tmp\uninstall.exe") | Set-Content "$tmp\flashr.wxs" -Encoding utf8
Copy-Item $exe "$root\src-tauri\target\release\flashr-app.exe" -Force
Push-Location $root
# --no-binary-patching: the program stays the same, or its signature breaks
npx tauri bundle --ci --verbose --bundles msi --no-binary-patching --config src-tauri/tauri.msi.conf.json
$bad = $LASTEXITCODE; Pop-Location
if ($bad) { exit $bad }
Copy-Item (Get-ChildItem "$root\src-tauri\target\release\bundle\msi\*.msi").FullName "$out\Flashr_${v}_x64.msi"
Get-FileHash "$out\Flashr_${v}_x64.msi", $exe, "$root\src-tauri\target\release\flashr-app.exe" | Format-List
