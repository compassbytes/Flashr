#!/bin/sh
# Kiest de kernelmodules voor Flashr-Netboot (+ afhankelijkheden), pakt ze uit naar $2.
# $1 = uitgepakte kernel-root (met lib/modules/<ver>), $2 = doel-root
set -e
K=$1; D=$2
V=$(ls $K/lib/modules)
M=$K/lib/modules/$V/kernel
want() { find "$M/$1" -name '*.ko*' 2>/dev/null; }
LIST=$(mktemp)
{ want drivers/net/ethernet; want drivers/net/usb; want drivers/net/phy; want drivers/net/mdio; want drivers/net/pcs
  want drivers/net/mii.ko.zst; want drivers/usb/storage; want drivers/usb/host; want drivers/usb/common
  want crypto; want arch/x86/crypto; want lib/crypto; want fs/smb/server; want fs/overlayfs; want fs/exfat; want fs/ntfs3; want fs/isofs; want fs/udf; want fs/fat; want fs/nls
  want drivers/hid/hid-generic.ko.zst; want drivers/hid/usbhid; want drivers/hid/hid.ko.zst
  want drivers/input/keyboard/atkbd.ko.zst; want drivers/input/serio
  want drivers/mmc/host/sdhci.ko.zst; want drivers/mmc/host/sdhci-pci.ko.zst; want drivers/mmc/core
} | grep -vE '/(mlx4|mlx5|mellanox|netronome|chelsio|cavium|huawei|pensando|qlogic|fungible|sfc|emulex|cisco|brocade|amazon|google|microsoft|marvell/octeontx2|marvell/prestera|intel/ice|intel/idpf)/' > $LIST
# afhankelijkheden (modules.dep van de kernel) erbij
DEP=$K/lib/modules/$V/modules.dep
n=0
while [ $n -ne $(wc -l < $LIST) ]; do
  n=$(wc -l < $LIST)
  for f in $(cat $LIST); do
    rel=${f#$K/lib/modules/$V/}
    grep "^$rel:" $DEP | cut -d: -f2 | tr ' ' '\n' | sed "/^$/d;s|^|$K/lib/modules/$V/|" 
  done | sort -u > $LIST.dep
  cat $LIST $LIST.dep | sort -u > $LIST.new; mv $LIST.new $LIST
done
for f in $(cat $LIST); do
  rel=${f#$K/lib/modules/$V/}; out=$D/lib/modules/$V/${rel%.zst}
  mkdir -p $(dirname $out); zstd -q -d -f $f -o $out
done
cp $K/lib/modules/$V/modules.builtin* $K/lib/modules/$V/modules.order $D/lib/modules/$V/ 2>/dev/null || true
depmod -b $D $V
echo "$(wc -l < $LIST) modules"
