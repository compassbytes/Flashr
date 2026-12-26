#!/bin/bash
# Zet per ISO de ondertekende startbestanden klaar op een FAT-deel. De ondertekende GRUB leest namelijk geen NTFS
# of exFAT. Elke distributie start via haar eigen ondertekende shim en GRUB, dus er hoeft geen sleutel ingesteld.
# Gebruik: secureboot.sh fat.img map-voor-windows iso...
set -euo pipefail
P=$1; WIN=$2; shift 2; H=$(cd "$(dirname "$0")"; pwd)
T=$(mktemp -d); trap 'chmod -R u+w "$T"; rm -rf "$T"' EXIT
mkdir -p "$T/fs/v" "$T/x"; F=$T/fs
HOOFD=$F/sb.cfg; ALLES=$F/v/alles.cfg
printf 'search --no-floppy --set=root --file /sb.cfg\nset timeout=-1\n' | tee "$HOOFD" > "$ALLES"
cat >> "$HOOFD" <<'G'
loadfont unicode
set gfxmode=1920x1080,1280x800,1024x768,auto
terminal_output gfxterm
set theme=/flashr/theme.txt
G
mkdir -p "$T/c/scripts/live-premount"; cp "$H/zoekiso.sh" "$T/c/scripts/live-premount/flashr"; chmod 755 "$T/c/scripts/live-premount/flashr"
echo '/scripts/live-premount/flashr' > "$T/c/scripts/live-premount/ORDER"
(cd "$T/c"; find . | cpio -o -H newc --quiet) > "$F/v/zoekiso.cpio"
RIJEN=()
rij(){ # onthoudt naam en icoon voor het thema en geeft de klasse terug in $k
  local i=flashr-own l=${1,,}
  case $l in *ubuntu*server*) i=ubuntu-server;; *ubuntu*) i=ubuntu-desktop;; *gparted*) i=gparted;; *clonezilla*) i=clonezilla;;
    *debian*) i=debian;; *fedora*) i=fedora-workstation;; *win*) i=win11;; "uefi settings") i=folder-tools;; restart) i=vtoyret;; esac
  k=r${#RIJEN[@]}; RIJEN+=("$i=$1")
}
pak(){ xorriso -osirrox on -indev "$iso" -extract "$1" "$2" >/dev/null 2>&1; }
regel(){ printf 'menuentry "%s" --class='"${k:-x}"' {\n linux "/v/%s/vmlinuz" %s\n initrd "/v/%s/initrd"%s\n}\n' "$n" "$n" "$1" "$n" "${2:-}"; }
via(){ # start via de shim en GRUB van de distributie zelf; de keuze gaat mee in grubenv
  local s=$1 o=$2 x=${3:-} b
  if [ ! -d "$F/$s" ]; then
    for b in EFI/boot EFI/BOOT; do pak "/$b" "$T/x/$s" && break; done; chmod -R u+w "$T/x/$s"; mkdir "$F/$s"
    for b in "$T/x/$s"/*; do case $(basename "${b,,}") in bootx64.efi) cp "$b" "$F/$s/shimx64.efi";; grubx64.efi|mmx64.efi) cp "$b" "$F/$s/$(basename "${b,,}")";; esac; done
  fi
  { echo 'set timeout=0'; regel "$o" "$x"; } > "$F/v/$n.cfg"; regel "$o" "$x" >> "$ALLES"
  rij "$n"; printf 'menuentry "%s" --class='$k' {\n set pick="%s"\n save_env -f /v/grubenv pick\n chainloader /%s/shimx64.efi\n}\n' "$n" "$n" "$s" >> "$HOOFD"
}
for iso in "$@"; do
  n=$(basename "$iso" .iso); d=$F/v/$n; mkdir "$d"
  if pak /casper/vmlinuz "$d/vmlinuz"; then
    pak /casper/initrd "$d/initrd" || { rm -rf "$d"; continue; }
    rij "$n"; regel "boot=casper iso-scan/filename=/iso/$n.iso noprompt ---" >> "$HOOFD"
  elif pak /live/vmlinuz "$d/vmlinuz"; then
    pak /live/initrd.img "$d/initrd" || pak /live/initrd "$d/initrd"
    via debian "boot=live components union=overlay username=user findiso=/iso/$n.iso" ' "/v/zoekiso.cpio"'
  elif pak /images/pxeboot/vmlinuz "$d/vmlinuz" || pak /boot/x86_64/loader/linux "$d/vmlinuz"; then
    pak /images/pxeboot/initrd.img "$d/initrd" || pak /boot/x86_64/loader/initrd "$d/initrd"
    l=$(blkid -o value -s LABEL "$iso"); s=$(tr -dc a-z <<<"${l,,}" | cut -c1-8)
    via "$s" "quiet rhgb root=live:CDLABEL=$l rd.live.image iso-scan/filename=/iso/$n.iso"
  elif 7z l "$iso" sources/boot.wim 2>/dev/null | grep -qi 'boot\.wim'; then
    rm -rf "$d"; "$H/windows.sh" "$iso" "$F" "$WIN/$n"
    rij "$n"; printf 'menuentry "%s" --class='$k' { chainloader /EFI/Microsoft/boot/bootmgfw.efi }\n' "$n" >> "$HOOFD"; continue
  else echo "Secure Boot: geen ondertekende start voor $n"; rm -rf "$d"; continue; fi
  chmod -R u+w "$d"
done
printf 'load_env -f /v/grubenv pick\nif [ -n "$pick" -a -f "/v/$pick.cfg" ]; then configfile "/v/$pick.cfg"; else configfile /v/alles.cfg; fi\n' > "$T/stub"
sed -i '1i search --no-floppy --set=root --file /sb.cfg' "$T/stub"
for p in boot/grub EFI/debian EFI/fedora EFI/BOOT; do mkdir -p "$F/$p"; cp "$T/stub" "$F/$p/grub.cfg"; done
grub-editenv "$F/v/grubenv" create
rij "UEFI settings"; printf 'menuentry "UEFI settings" --class=%s { fwsetup }\n' $k >> "$HOOFD"
rij Restart; printf 'menuentry "Restart" --class=%s { reboot }\n' $k >> "$HOOFD"
TH=$H/thema; [ -d "$TH" ] || TH=$H/../../src-tauri/theme/flashr
python3 "$H/sbthema.py" "$TH" "$F/flashr" "${RIJEN[@]}"
du -sh "$F" | cut -f1; mcopy -s -i "$P" "$F"/* ::/
