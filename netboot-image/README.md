# FlashrNet server for a stick

These files build `flashr-netserver_VTGRUB2.iso` (about 44 MB), a small Linux system that turns a PC into a FlashrNet server. Flashr puts it in the root of a stick. The `_VTGRUB2` part of the name makes the boot menu start it in GRUB 2 mode, which it needs to show a picture under UEFI.

## Build

The workflow `flashrnet.yml` does all of this on GitHub, starts the result in a virtual PC and can put it in a draft release. By hand: use Ubuntu 24.04 as root, with an empty work folder:

1. Unpack the Ubuntu 6.8 kernel packages (linux-image, linux-modules, linux-modules-extra) to `<work>/kroot` and run `depmod -b`.
2. Unpack linux-firmware-realtek and linux-firmware-misc to `<work>/fw`.
3. iPXE and GRUB come from `src-tauri/netboot`. The web server needs Rust: `rustup target add x86_64-unknown-linux-musl`. To rebuild [iPXE](https://github.com/ipxe/ipxe), use the files in `ipxe-config/` as `config/local` and `EMBED=src-tauri/netboot/embed.ipxe`.
4. Build [ksmbd-tools](https://github.com/cifsd-team/ksmbd-tools) and install it to `<work>/ksmbd`. The Ubuntu version does not match this kernel.
5. Put [wimboot](https://github.com/ipxe/wimboot) in `<work>/wimboot`.
6. Run `sh build.sh <work> flashr-netserver_VTGRUB2.iso`.

## How it works

- The start script finds the stick and mounts each ISO read-only.
- It makes an iPXE menu with a group per folder.
- A UEFI PC gets the signed iPXE from the iPXE project (`src-tauri/netboot/sb`) first. With Secure Boot on it shows the text menu, with Secure Boot off it goes on to our own iPXE. A PC that fetches the file but never starts iPXE gets our own iPXE next time.
- If the network has a router, it only adds the boot information. Without a router it hands out addresses in 10.42.0.x.
- PCs get the graphical menu (GRUB) in the style of the stick. On UEFI the whole menu travels inside GRUB (`grub/build.sh`), so GRUB never touches the network card. The choice goes back to iPXE through an EFI variable (`cgi-bin/after`). If it fails on a PC, that PC gets a safe screen mode, then the text menu (`cgi-bin/first`).
- The server screen is drawn by `screen.rs` in the theme of the stick (`ventoy/theme/flashr/netboot/server.png`), with letters from `tools/build_screen_font.py`. Without a usable screen it falls back to plain text.
- Files are served by dnsmasq and a small web server (`httpd.rs`). It keeps connections open, which the HTTP driver of UEFI needs. The same port also offers every ISO as a read-only DVD drive (iSCSI, `src-tauri/src/iscsi.rs`): WinPE and Windows Setup keep that drive until the PC restarts. A temporary read-only share is the fallback for Windows Setup.

Kernel options for testing: `flashr.debug` opens a shell on the second console, `flashr.testdhcp` acts as a router.
