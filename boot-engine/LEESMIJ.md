# Proef: eigen opstartmotor

Let op: dit is een proef. De testimage wist de hele stick waar je hem op zet.

## Testimage proberen
1. Pak `flashr-proef.img` uit (14 GB, past op een stick vanaf 16 GB).
2. Zet hem op een lege stick met Rufus (kies "DD-image"), balenaEtcher of Fedora Media Writer.
3. Sleep `gparted-live-1.8.1-6-amd64.iso` (exact deze naam, staat in de Catalogus van Flashr) in de map `iso` op de stick.
   Die werkt met een oude BIOS, met UEFI en met Secure Boot aan.
4. Andere ISO's, ook Windows, sleep je in dezelfde map. Die werken zo met Secure Boot uit.

Zonder stick, in een VM op Fedora of Ubuntu: `./start-in-vm.sh`

## Windows of andere systemen met Secure Boot
De startbestanden moeten dan vooraf klaargezet worden. Dat doet het script, op Linux:

    ./overnemen.sh 1.1.19
    sudo ./maak-image.sh mijn.img 16 Win11.iso gparted.iso

Nodig: gdisk, cpio, mtools, dosfstools, ntfs-3g, xorriso, p7zip, wimtools, python3-pil, het lettertype Inter (fonts-inter) en grub (voor grub-editenv).
Windows staat dan twee keer op de stick: als ISO en uitgepakt. Voorlopig past er maar een Windows op via Secure Boot.

## Zo zit het in elkaar
- `overnemen.sh`: haalt de startonderdelen uit een officiele Ventoy-uitgave (GPLv3), controleert het controlegetal en
  stopt als ons menu er niet meer op past. Nieuwe Ventoy-versie = dit script opnieuw draaien plus de test.
- `eigen/menu.cfg`: ons menu. `eigen/eigen.cfg`: starten zonder een Ventoy-onderdeel.
- `eigen/secureboot.sh` en `eigen/windows.sh`: Secure Boot met de ondertekende bestanden van Microsoft en de distributies.
- `test/vmtest.py` en `.github/workflows/boot-engine.yml`: start echte ISO's in een virtuele pc en leest het scherm.

De onderdelen van Ventoy blijven GPLv3 en van hun makers: https://github.com/ventoy/Ventoy
