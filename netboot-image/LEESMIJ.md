# Flashr-Netboot (netwerkserver op de stick)

Resultaat: `flashr-netserver_VTGRUB2.iso` (~44 MB). Komt in de root van de stick.
De naam met `_VTGRUB2` laat het bootmenu de ISO in grub2-modus starten (nodig voor beeld onder UEFI).
In ventoy.json: menu_alias "Network server" voor `/flashr-netserver_VTGRUB2.iso`.

Bouwen (Ubuntu 24.04, als root):
1. Ubuntu-kernel 6.8 (linux-image, linux-modules, linux-modules-extra) uitpakken naar `<werk>/kroot`, `depmod -b`.
2. linux-firmware-realtek + -misc uitpakken naar `<werk>/fw`.
3. iPXE (github ipxe/ipxe) bouwen met `config/local` uit deze map en `EMBED=embed.ipxe`:
   bin/undionly.kpxe, bin-x86_64-efi/ipxe.efi, snponly.efi -> `<werk>/ipxe-src`.
4. ksmbd-tools uit github cifsd-team/ksmbd-tools bouwen (de Ubuntu-versie past niet bij kernel 6.8.0-155) -> `<werk>/ksmbd/usr/libexec/ksmbd.tools`.
5. wimboot (github ipxe/wimboot release) -> `<werk>/wimboot`.
6. `sh build.sh <werk> flashr-netserver_VTGRUB2.iso`

Werking: busybox-init zoekt de stick (flashr.json of ventoy/ventoy.json), koppelt elke ISO alleen-lezen,
maakt een iPXE-menu per map (Windows/Linux/Server/Tools/Eigen), vraagt DHCP aan (router = proxy-modus,
geen DHCP = zelf adressen 10.42.0.x), start dnsmasq (DHCP/TFTP), busybox httpd en voor Windows ksmbd
(share winN, gebruiker flashr/flashr, overlay omdat ksmbd 6.8 anders niets kan openen op een alleen-lezen mount).
Windows: wimboot + boot.wim, flashr.cmd koppelt de share en start setup.exe.
Test-opties op de kernelregel: flashr.debug (shell op tty2), flashr.testdhcp (gedraag als router).
