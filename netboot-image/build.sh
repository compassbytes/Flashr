#!/bin/sh
# Bouwt flashr-netserver.iso (BIOS + UEFI). Gebruik: build.sh <werkmap> <uitvoer.iso>
# Verwacht in <werkmap>: kroot/ (uitgepakte Ubuntu-kernel + modules, depmod gedaan), fw/, ipxe-src/ (gebouwd)
set -e
W=$1; OUT=$2; S=$(cd $(dirname $0) && pwd)
V=$(ls $W/kroot/lib/modules)
R=$W/rootfs; rm -rf $R; mkdir -p $R/bin $R/sbin $R/lib/flashr/ipxe $R/lib/firmware $R/lib64 $R/etc
cp -a $S/rootfs/. $R/
cp /usr/bin/busybox $R/bin/busybox; ln -s ../bin/busybox $R/sbin/modprobe
for a in $(/usr/bin/busybox --list); do [ -e $R/bin/$a ] || ln -s busybox $R/bin/$a; done
# dnsmasq + bibliotheken
cp /usr/sbin/dnsmasq $R/bin/
for l in $(ldd /usr/sbin/dnsmasq | grep -o '/[^ ]*'); do mkdir -p $R$(dirname $l); cp -L $l $R$l; done
# ksmbd-tools (SMB-server voor Windows-installaties)
cp $W/ksmbd/usr/libexec/ksmbd.tools $R/bin/
for t in ksmbd.mountd ksmbd.adduser ksmbd.addshare ksmbd.control; do ln -sf ksmbd.tools $R/bin/$t; done
for l in $(ldd $W/ksmbd/usr/libexec/ksmbd.tools | grep -o '/[^ ]*'); do mkdir -p $R$(dirname $l); cp -L $l $R$l; done
G=/usr/lib/x86_64-linux-gnu/gconv; mkdir -p $R$G; cp $G/UNICODE.so $G/UTF-16.so $G/UTF-32.so $G/gconv-modules $R$G/; cp -r $G/gconv-modules.d $R$G/ 2>/dev/null || true
echo 'root:x:0:0:root:/:/bin/sh' > $R/etc/passwd; echo 'root:x:0:' > $R/etc/group
echo 'nobody:x:65534:65534::/:/bin/false' >> $R/etc/passwd; echo 'nogroup:x:65534:' >> $R/etc/group
# modules en firmware (netwerkkaarten)
$S/pick-modules.sh $W/kroot $R >/dev/null
for d in rtl_nic tigon bnx2 bnx2x; do [ -d $W/fw/lib/firmware/$d ] && cp -r $W/fw/lib/firmware/$d $R/lib/firmware/; done
# lettertypes (groot voor hoge resolutie)
zcat /usr/share/consolefonts/Uni2-TerminusBold32x16.psf.gz > $R/lib/flashr/font32.psf
zcat /usr/share/consolefonts/Uni2-TerminusBold24x12.psf.gz > $R/lib/flashr/font24.psf
# eigen kleine webserver (rustup target add x86_64-unknown-linux-musl)
rustc -O -C panic=abort -C strip=symbols --edition 2021 --target x86_64-unknown-linux-musl $S/httpd.rs -o $R/bin/flashr-httpd
# tekent het scherm van de server in het thema van de stick
rustc -O -C panic=abort -C strip=symbols --edition 2021 --target x86_64-unknown-linux-musl $S/screen.rs -o $R/bin/flashr-screen
# iPXE en menu-achtergrond
# zelfde iPXE en GRUB als de app (src-tauri/netboot), plus achtergronden en kleine letters voor het grafische menu
N=$S/../src-tauri/netboot
cp $N/undionly.kpxe $N/ipxe.efi $N/snponly.efi $R/lib/flashr/ipxe/
mkdir -p $R/lib/flashr/ipxe/sb; cp $N/sb/shimx64.efi $R/lib/flashr/ipxe/sb/snponly-shim.efi; cp $N/sb/snponly.efi $R/lib/flashr/ipxe/sb/
mkdir -p $R/lib/flashr/grub
cp $N/core.0 $N/ipxe.lkrn $N/fonts/*.pf2 $N/../theme/flashr/netpill*.png $R/lib/flashr/grub/
# UEFI: GRUB zonder netwerk; roomoff = plek waar gfx.sh het hele menu (tar) in zet
gunzip -c $N/grubmenu.efi.gz > $R/lib/flashr/grub/grubmenu.efi
grep -obUa FLASHRMENUDISK__ $R/lib/flashr/grub/grubmenu.efi | head -n 1 | cut -d: -f1 > $R/lib/flashr/grub/roomoff
mkdir -p $R/srv/www; cp $N/bg.png $R/srv/www/bg.png; cp $W/wimboot $R/srv/www/wimboot
sed -i 's/\r*$/\r/' $R/lib/flashr/flashr.cmd
chmod +x $R/init $R/lib/flashr/*.sh $R/srv/www/cgi-bin/*
# ISO
I=$W/iso; rm -rf $I; mkdir -p $I/boot/grub
cp $W/kroot/boot/vmlinuz-$V $I/boot/vmlinuz
(cd $R && find . | cpio -o -H newc --quiet | zstd -19 -T0 -q) > $I/boot/initrd.zst
cat > $I/boot/grub/grub.cfg <<'G'
set timeout=0
set default=0
insmod all_video
set modes=1920x1080,1600x900,1440x900,1366x768,1280x1024,1280x800,1024x768
if [ $grub_platform = efi ]; then set gfxpayload=$modes,auto; else set gfxpayload=$modes,text; fi
menuentry "Flashr Netboot server" {
  linux /boot/vmlinuz quiet loglevel=3 fbcon=nodefer vt.global_cursor_default=0
  initrd /boot/initrd.zst
}
G
grub-mkrescue -o $OUT $I -- -volid FLASHR_NET >/dev/null 2>&1
ls -la $OUT
