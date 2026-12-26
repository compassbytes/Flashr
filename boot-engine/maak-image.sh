#!/bin/bash
# Maakt een startbare schijfimage. Gebruik (als root op Linux): ./maak-image.sh uit.img grootteGB [iso...]
# De image mag daarna met Rufus, balenaEtcher of dd op een lege stick.
set -euo pipefail
H=$(cd "$(dirname "$0")"; pwd); IMG=$1; GB=$2; shift 2
[ -f "$H/motor/VERSIE" ] || { echo "Eerst ./overnemen.sh <versie> draaien"; exit 1; }
SBMB=${SBMB:-1024}; W=$(mktemp -d); L=
trap 'mountpoint -q "$W/m" && umount "$W/m"; [ -z "$L" ] || losetup -d "$L"; rm -rf "$W"' EXIT
mkdir "$W/m" "$W/t"; rm -f "$IMG"; truncate -s "${GB}G" "$IMG"
TOT=$((GB*2097152)); S3=$((TOT-2048-SBMB*2048)); S2=$((S3-65536))
# Deel 2 en 3 zijn gewone, verborgen delen: alleen met bit 62 en 63 samen geeft Windows ze op een USB-stick geen schijfletter
# (test/letters.py). Bij het type EFI stopt Windows Setup onder UEFI bij de schijfkeuze
sgdisk -a 2048 -n1:2048:$((S2-1)) -t1:0700 -c1:Flashr -n2:$S2:$((S3-1)) -t2:0700 -A2:set:62 -A2:set:63 -c2:VTOYEFI -n3:$S3:$((S3+SBMB*2048-1)) -t3:0700 -A3:set:62 -A3:set:63 -c3:FLASHR-SB "$IMG" >/dev/null
# Deel 2: de motor met ons menu
P=$W/p2; cp "$H/motor/vtoyefi.img" "$P"
cat "$H/motor/motor.cfg" "$H/eigen/menu.cfg" > "$W/grub.cfg"
mcopy -o -i "$P" "$W/grub.cfg" ::/grub/grub.cfg; mcopy -o -i "$P" "$H/motor/motor.cfg" ::/grub/motor.cfg
mcopy -o -i "$P" "$H/eigen/eigen.cfg" ::/grub/eigen.cfg
TH=$H/eigen/thema; [ -d "$TH" ] || TH=$H/../src-tauri/theme/flashr
cp -r "$TH" "$W/flashr"; sed -i 's/Flashr @FLASHR_VERSION@/Flashr proef/; s/@VTOY_HOTKEY_TIP@/Enter: start    Esc: back    F5: tools/' "$W/flashr/theme.txt"; mcopy -s -i "$P" "$W/flashr" ::/grub/flashr
mdel -i "$P" ::/EFI/BOOT/BOOTX64.EFI ::/EFI/BOOT/mmx64.efi ::/EFI/BOOT/fbx64.efi
mcopy -i "$P" "$H/eigen/efi/BOOTX64.EFI" "$H/eigen/efi/grubx64.efi" "$H/eigen/efi/mmx64.efi" ::/EFI/BOOT/
mmd -i "$P" ::/EFI/ubuntu; mcopy -i "$P" "$H/eigen/start.cfg" ::/EFI/ubuntu/grub.cfg
dd if="$P" of="$IMG" bs=1M seek=$((S2*512)) oflag=seek_bytes conv=notrunc status=none
# Deel 1: hier komen de ISO's
L=$(losetup -f --show -o 1048576 --sizelimit $(((S2-2048)*512)) "$IMG")
mkfs.ntfs -Q -q -L Flashr -p 2048 -H 255 -S 63 "$L" >/dev/null
ntfs-3g "$L" "$W/m"; mkdir "$W/m/iso" "$W/m/windows"; [ -n "${ZONDER_ISO:-}" ] || for i in "$@"; do cp "$i" "$W/m/iso/"; done; [ -z "${EXTRA:-}" ] || cp -r "$EXTRA"/. "$W/m/"
# Deel 3: startbestanden voor Secure Boot
truncate -s "${SBMB}M" "$W/p3"; mkfs.fat -F32 -n FLASHR-SB "$W/p3" >/dev/null; "$H/eigen/secureboot.sh" "$W/p3" "$W/m/windows" "$@"
dd if="$W/p3" of="$IMG" bs=4M seek=$((S3*512)) oflag=seek_bytes conv=notrunc,sparse status=none
# BIOS: startsector en motor in de vrije ruimte voor deel 1
python3 - "$IMG" "$H/motor" <<'P'
import os,sys
f=open(sys.argv[1],'r+b'); b=bytearray(open(sys.argv[2]+'/boot.img','rb').read()); c=bytearray(open(sys.argv[2]+'/core.img','rb').read()[:2014*512])
b[92]=0x22; c[17908-34*512]=0x23; b[384:400]=os.urandom(16)
f.write(b[:440]+os.urandom(4)); f.seek(34*512); f.write(c)
P
umount "$W/m"
echo "Klaar: $IMG (motor $(cut -d' ' -f1 "$H/motor/VERSIE"))"
