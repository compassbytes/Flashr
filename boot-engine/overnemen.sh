#!/bin/bash
# Haalt de losse startonderdelen uit een officiele Ventoy-uitgave en controleert of ons menu er nog op past.
# Gebruik: ./overnemen.sh 1.1.19 [sha256]
set -euo pipefail
cd "$(dirname "$0")"; V=$1; WANT=${2:-}; T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
F=ventoy-$V-linux.tar.gz; U=https://github.com/ventoy/Ventoy/releases/download/v$V
curl -fsSL -o "$T/$F" "$U/$F"
[ -n "$WANT" ] || WANT=$(curl -fsSL "$U/sha256.txt" | awk -v f="$F" '$2 ~ f"$" {print $1}')
echo "$WANT  $T/$F" | sha256sum -c --quiet || { echo "Controlegetal klopt niet"; exit 1; }
tar -xzf "$T/$F" -C "$T"; D=$T/ventoy-$V; O=$T/uit; mkdir "$O"
cp "$D/boot/boot.img" "$O/"; xz -dkc "$D/boot/core.img.xz" > "$O/core.img"
xz -dkc "$D/ventoy/ventoy.disk.img.xz" > "$O/vtoyefi.img"
I=$O/vtoyefi.img
mtype -i "$I" ::/grub/grub.cfg | tr -d '\r' > "$T/grub.cfg"
# Alles tot aan Ventoy's eigen menulijst is de motor; daarna komt ons menu.
M='#colect all image files (iso files)'
[ "$(grep -cF "$M" "$T/grub.cfg")" = 1 ] || { echo "AFGEKEURD: herkenningspunt in grub.cfg is weg"; exit 1; }
awk -v m="$M" 'index($0,m){exit} {print}' "$T/grub.cfg" > "$O/motor.cfg"
for f in iso_common_menuentry wim_common_menuentry img_common_menuentry get_os_type legacy_linux_menu_func uefi_linux_menu_func; do
  grep -q "^function $f " "$O/motor.cfg" || { echo "AFGEKEURD: functie $f ontbreekt"; exit 1; }
done
for c in vt_list_img vt_ext_select_img_path; do
  mcopy -n -i "$I" ::/EFI/BOOT/grubx64_real.efi "$T/g.efi" 2>/dev/null || :
  grep -qa "$c" "$T/g.efi" || { echo "AFGEKEURD: opdracht $c ontbreekt"; exit 1; }
done
# Niet nodig op een gewone pc: ruimte vrijmaken voor ons thema.
for x in BOOTAA64.EFI BOOTMIPS.EFI; do mdel -i "$I" ::/EFI/BOOT/$x; done
for x in arm64-efi mips64el-efi; do mdeltree -i "$I" ::/grub/$x 2>/dev/null || :; done
echo "$V $WANT" > "$O/VERSIE"
rm -rf motor; mv "$O" motor; echo "Overgenomen: Ventoy $V"
