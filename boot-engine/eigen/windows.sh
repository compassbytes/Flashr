#!/bin/bash
# Windows met Secure Boot: Microsofts eigen bootmgfw + boot.wim op FAT, de rest van de ISO uitgepakt op de datapartitie.
# Gebruik: windows.sh win.iso fat-map doelmap
set -euo pipefail
iso=$1; F=$2; D=$3; H=$(cd "$(dirname "$0")"; pwd); n=$(basename "$D"); T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
[ ! -e "$F/sources/boot.wim" ] || { echo "Secure Boot: voorlopig maar een Windows per stick, $n overgeslagen"; exit 0; }
mkdir -p "$D" "$F/EFI" "$F/boot" "$F/sources"
7z x -y -o"$D" "$iso" >/dev/null
wimextract "$D/sources/boot.wim" 1 /Windows/Boot/EFI/bootmgfw.efi --dest-dir="$T" >/dev/null
# De hele map mee: met Secure Boot weigert Windows zonder de beleidsbestanden (cipolicies, winsipolicy.p7b)
cp -r "$D/efi/microsoft" "$F/EFI/Microsoft"; rm -f "$F"/EFI/Microsoft/boot/{cdboot*,efisys*,memtest*}
cp "$T/bootmgfw.efi" "$F/EFI/Microsoft/boot/"
cp "$D/boot/boot.sdi" "$F/boot/"; cp "$D/sources/boot.wim" "$F/sources/"
printf '[LaunchApps]\r\n%%SYSTEMDRIVE%%\\Windows\\System32\\cmd.exe, /c %%SYSTEMDRIVE%%\\flashr.cmd\r\n' > "$T/winpeshl.ini"
sed "s/@MAP@/$n/; s/\$/\r/" "$H/flashr.cmd" > "$T/flashr.cmd"
i=$(wiminfo "$D/sources/boot.wim" | awk '/^Image Count/{print $3}')
printf 'add "%s" /flashr.cmd\nadd "%s" /Windows/System32/winpeshl.ini\n' "$T/flashr.cmd" "$T/winpeshl.ini" | wimupdate "$F/sources/boot.wim" "$i" >/dev/null
