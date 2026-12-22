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
# iPXE en menu-achtergrond
cp $W/ipxe-src/src/bin/undionly.kpxe $W/ipxe-src/src/bin-x86_64-efi/ipxe.efi $W/ipxe-src/src/bin-x86_64-efi/snponly.efi $R/lib/flashr/ipxe/
mkdir -p $R/srv/www; cp $S/assets/bg.png $R/srv/www/bg.png; cp $W/wimboot $R/srv/www/wimboot
sed -i 's/\r*$/\r/' $R/lib/flashr/flashr.cmd
chmod +x $R/init $R/lib/flashr/*.sh
# ISO
I=$W/iso; rm -rf $I; mkdir -p $I/boot/grub
cp $W/kroot/boot/vmlinuz-$V $I/boot/vmlinuz
(cd $R && find . | cpio -o -H newc --quiet | zstd -19 -T0 -q) > $I/boot/initrd.zst
cat > $I/boot/grub/grub.cfg <<'G'
set timeout=0
set default=0
insmod all_video
menuentry "Flashr network server" {
  linux /boot/vmlinuz quiet loglevel=3 vt.global_cursor_default=0
  initrd /boot/initrd.zst
}
G
grub-mkrescue -o $OUT $I -- -volid FLASHR_NET >/dev/null 2>&1
ls -la $OUT
