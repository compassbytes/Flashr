#!/bin/sh
# Draait in de initrd van Debian Live-systemen (GParted, Clonezilla), voor het systeem zelf naar de ISO zoekt.
# Staat de ISO ergens anders op de stick, dan gaat de juiste plek mee. Staat hij er niet, dan komt er een duidelijke melding.
for w in $(cat /proc/cmdline); do case $w in findiso=*) want=${w#findiso=};; esac; done
[ -n "$want" ] || exit 0
name=${want##*/}; m=/flashr-stick; mkdir -p $m; n=0; dev=
while [ $n -lt 30 ]; do dev=$(blkid -L Flashr) && [ -b "$dev" ] && break; dev=; sleep 1; n=$((n+1)); done
[ -n "$dev" ] || exit 0
mount -t "$(blkid -o value -s TYPE "$dev")" -o ro "$dev" $m || exit 0
pad=
for f in "$m$want" $m/*.[iI][sS][oO] $m/*/*.[iI][sS][oO]; do
  [ -f "$f" ] || continue
  [ "$(echo "${f##*/}" | tr A-Z a-z)" = "$(echo "$name" | tr A-Z a-z)" ] && pad=${f#$m} && break
done
if [ -n "$pad" ]; then
  umount $m
  [ "$pad" = "$want" ] || echo "FINDISO='$pad'" >> /conf/param.conf
  exit 0
fi
printf '\033[2J\033[H\n\n  FLASHR\n\n  This file is not on the stick:  %s\n  Copy it to the folder "iso" on the stick, with exactly this name, and start again.\n\n  ISO files on the stick now:\n' "$name"
found=
for f in $m/*.[iI][sS][oO] $m/*/*.[iI][sS][oO]; do [ -f "$f" ] && found=1 && echo "    ${f#$m}"; done
[ -n "$found" ] || echo "    none"
umount $m
printf '\n  Press Enter to restart the PC.\n'
read x; reboot -f
