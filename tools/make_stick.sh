#!/bin/bash
# Makes a stick image with the code of the app itself, for tests in a virtual PC. Linux, as root, after `cargo test --no-run`.
# usage: make_stick.sh out.img size-in-GB ventoy-x-linux.tar.gz test-program folder-with-files start|sb|nosb
# The folder looks like the stick: Windows/x.iso, Linux/y.iso, ...
set -euo pipefail
IMG=$(realpath -m "$1") GB=$2 ENGINE=$(realpath "$3") APP=$(realpath "$4") FROM=$(realpath "$5") SB=${6:-start}
cd "$(dirname "$0")/../src-tauri"
W=$(mktemp -d); mkdir "$W/p1" "$W/p3"; L1= L3= COPY=
trap 'for m in p1 p3; do mountpoint -q "$W/$m" && umount "$W/$m"; done; for l in $L1 $L3; do losetup -d "$l"; done; rm -rf "${W:?}/p3"; rmdir "$W/p1" "$W"' EXIT
FLASHR_IMG="$IMG,$GB,$([ "$SB" = start ] && echo gpt || echo mbr),$SB,$([ "$SB" = start ] && echo later || echo exfat),0" FLASHR_ENGINE=$ENGINE "$APP" make_image --include-ignored | grep 'test result'
part(){ python3 - "$IMG" "$1" <<'P'
import struct,sys
b=open(sys.argv[1],'rb').read(34*512); n=int(sys.argv[2])-1
if b[450]==0xEE: s,e=struct.unpack_from('<QQ',b,1024+128*n+32); print(s*512,(e-s+1)*512)
else: s,c=struct.unpack_from('<II',b,446+16*n+8); print(s*512,c*512)
P
}
read -r at len <<<"$(part 1)"; L1=$(losetup -f --show -o "$at" --sizelimit "$len" "$IMG")
if [ "$SB" = start ]; then
  mkntfs -Q -q -F -L Flashr -p 2048 -H 255 -S 63 "$L1" >/dev/null; ntfs-3g "$L1" "$W/p1"
  read -r at len <<<"$(part 3)"; L3=$(losetup -f --show -o "$at" --sizelimit "$len" "$IMG")
  mount -t vfat "$L3" "$W/p3" 2>/dev/null || COPY=1; export FLASHR_TEST_START=$W/p3
else mount "$L1" "$W/p1" 2>/dev/null || mount.exfat-fuse "$L1" "$W/p1"; fi
cp -r "$FROM"/. "$W/p1/"
FLASHR_ROOT=$W/p1 "$APP" fill_stick --include-ignored --nocapture | grep -v '^$'
# A kernel without FAT: copy the folder with mtools
[ -z "$COPY" ] || mcopy -s -i "$IMG@@$at" "$W/p3"/* ::/
[ -z "$L3" ] || df -h "$W/p3" | tail -1
