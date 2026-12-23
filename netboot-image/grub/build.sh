#!/bin/sh
# Builds src-tauri/netboot/grubmenu.efi: GRUB without any network or disk driver.
# The whole menu sits in its memdisk, which the Flashr server fills in per PC.
# Usage: sh build.sh <grub2 source folder>   (Ubuntu 24.04: apt-get source grub2)
set -e
H=$(cd "$(dirname "$0")" && pwd); S=$1; OUT=$H/../../src-tauri/netboot/grubmenu.efi
# Room for the menu, fonts, icons and background (a tar archive), marked so the server can find it.
ROOM=4194304
cd "$S"
cp "$H/flashrpick.c" grub-core/commands/efi/flashrpick.c
grep -q 'name = flashrpick;' grub-core/Makefile.core.def || printf '\nmodule = {\n  name = flashrpick;\n  efi = commands/efi/flashrpick.c;\n  enable = efi;\n};\n' >> grub-core/Makefile.core.def
[ -f Makefile ] || { ./autogen.sh; ./configure --with-platform=efi --target=x86_64 --disable-werror --disable-nls --disable-grub-mkfont --disable-grub-mount; }
make -j"$(nproc)"
{ printf 'FLASHRMENUDISK__'; head -c $((ROOM - 16)) /dev/zero; } > /tmp/flashr-room
printf 'normal (memdisk)/menu.cfg\n' > /tmp/flashr-early.cfg
./grub-mkimage -d grub-core -O x86_64-efi -o /tmp/flashr-grubmenu.efi -p '(memdisk)' -m /tmp/flashr-room -c /tmp/flashr-early.cfg \
  memdisk tar normal minicmd test echo cat sleep all_video efi_gop efi_uga gfxterm gfxterm_background gfxmenu png font password reboot halt flashrpick
gzip -9nc /tmp/flashr-grubmenu.efi > "$OUT.gz"
rm -f /tmp/flashr-room /tmp/flashr-early.cfg /tmp/flashr-grubmenu.efi
ls -l "$OUT.gz"
