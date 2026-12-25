#!/bin/bash
# Haalt de door Microsoft en Canonical ondertekende shim en GRUB uit de Ubuntu-pakketten (voor Secure Boot).
set -euo pipefail
cd "$(dirname "$0")"; T=$(mktemp -d); trap 'rm -rf "$T"' EXIT; chmod 755 "$T"
(cd "$T"; apt-get download shim-signed grub-efi-amd64-signed >/dev/null; for d in *.deb; do dpkg-deb -x "$d" x; done)
mkdir -p eigen/efi; R=$T/x/usr/lib
cp "$R/shim/shimx64.efi.signed.latest" eigen/efi/BOOTX64.EFI
cp "$R/shim/mmx64.efi" eigen/efi/ 2>/dev/null || cp /usr/lib/shim/mmx64.efi eigen/efi/
cp "$R/grub/x86_64-efi-signed/grubx64.efi.signed" eigen/efi/grubx64.efi
echo "Ondertekende bestanden klaar"
