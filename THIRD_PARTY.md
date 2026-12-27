# Third-party parts

Rust and npm packages are listed with exact versions in `src-tauri/Cargo.lock` and `package-lock.json`; each keeps its own license.

These files are included in the repository:

| Part | Location | License | Source |
|---|---|---|---|
| iPXE | `src-tauri/netboot/ipxe.efi`, `snponly.efi`, `undionly.kpxe`, `ipxe.lkrn` | GPL-2.0-or-later, parts also under UBDL | https://github.com/ipxe/ipxe (commit `48684`), start script `src-tauri/netboot/embed.ipxe`, settings `netboot-image/ipxe-config/` |
| iPXE signed for Secure Boot v2.0.0 | `src-tauri/netboot/sb/snponly.efi` | GPL-2.0-or-later, parts also under UBDL | https://github.com/ipxe/ipxe/releases, unchanged from `ipxeboot.tar.gz` |
| shim 16.1 (signed by Microsoft for iPXE, with the keys of 2011 and 2023) | `src-tauri/netboot/sb/shimx64.efi` | BSD-2-Clause | https://github.com/ipxe/shim, unchanged from https://boot.ipxe.org/ipxeboot.tar.gz (21 December 2026) |
| shim 15.8 and GNU GRUB 2.12 of Ubuntu, signed for Secure Boot by Microsoft and Canonical | `src-tauri/secureboot/ubuntu/` | BSD-2-Clause (shim), GPL-3.0-or-later (GRUB) | Unchanged from the Ubuntu 24.04 packages shim-signed 1.58+15.8-0ubuntu1 and grub-efi-amd64-signed 1.202.5+2.12-1ubuntu7.3; source packages `shim` and `grub2-unsigned` on https://launchpad.net/ubuntu |
| shim 16.1 and GNU GRUB 2.12 of Debian, signed for Secure Boot by Microsoft and Debian | `src-tauri/secureboot/debian/` | BSD-2-Clause (shim), GPL-3.0-or-later (GRUB) | Unchanged from the Debian 13 packages shim-signed, shim-helpers-amd64-signed 1+16.1+2~deb13u1 and grub-efi-amd64-signed 1+2.12+9+deb13u4; source packages `shim` and `grub2` on https://tracker.debian.org |
| flashrwin | `src-tauri/secureboot/flashrwin.exe` | GPL-3.0, like Flashr | `tools/pe/flashrwin.c` in this repository |
| wimboot 2.9.0 | `src-tauri/netboot/wimboot` | GPL-2.0-or-later | https://github.com/ipxe/wimboot |
| flashriso | `src-tauri/netboot/flashriso.exe` | GPL-3.0, like Flashr | `tools/pe/flashriso.c` in this repository |
| GNU GRUB | `src-tauri/netboot/core.0` | GPL-3.0-or-later | https://www.gnu.org/software/grub/, start script `src-tauri/netboot/early-bios.cfg` |
| GNU GRUB (UEFI FlashrNet menu) | `src-tauri/netboot/grubmenu.efi.gz` | GPL-3.0-or-later | Ubuntu source package grub2 2.12-1ubuntu7.3, built with `netboot-image/grub/build.sh` and `flashrpick.c` |
| webview2-com-sys, modified to load an embedded loader | `src-tauri/vendor/webview2-com-sys/` | MIT (`licenses/webview2-rs-MIT.txt`) | https://github.com/wravery/webview2-rs |
| age, encrypts the Backup folder when you set a password | Rust crate | MIT or Apache-2.0 | https://github.com/str4d/rage |
| Microsoft WebView2 loader 1.0.3800.47 | `src-tauri/vendor/webview2-com-sys/x64/WebView2Loader.dll` | BSD-style license (`licenses/WebView2-BSD.txt`); binary from the WebView2 SDK, signed by Microsoft | https://www.nuget.org/packages/Microsoft.Web.WebView2 |
| Stick layout | `src-tauri/src/stick/` | GPL-3.0, like Flashr; written after Ventoy's installer (GPL-3.0-or-later), the exFAT and FAT32 layout follows FatFs R0.14, Copyright (C) 2019 ChaN (`licenses/FatFs.txt`) | https://github.com/ventoy/Ventoy, http://elm-chan.org/fsw/ff/ |
| Sora font | `src/assets/brand/Sora.ttf` | SIL OFL 1.1 (`licenses/Sora-OFL.txt`) | https://github.com/sora-xor/sora-font |
| Inter font, also converted for GRUB | `src/assets/bootmenu/inter-*.woff2`, `src-tauri/theme/*/inter-*.pf2` | SIL OFL 1.1 (`licenses/Inter-OFL.txt`) | https://github.com/rsms/inter |
| Logos of programs and systems | `src/assets/logos/`, `src/assets/programs.webp` | selfh.st/icons (CC BY 4.0), gilbarbara/logos and Simple Icons (CC0 1.0), Devicon and vscode-icons (MIT), dashboard-icons (Apache-2.0), Papirus (GPL-3.0), package icons from winget and Chocolatey and from the makers themselves; scaled down, some in one color | https://selfh.st/icons, https://github.com/gilbarbara/logos, https://simpleicons.org, https://devicon.dev, https://github.com/vscode-icons/vscode-icons |
| Flashr-Deployer | `src-tauri/deploy/flashr-deployer.exe` | GPL-3.0, like Flashr; contains Sora and Inter (SIL OFL 1.1) | `tools/deploy/` in this repository |

The logos belong to their owners and are only used to show which program or system is meant.

Downloaded when you use them, not included: Ventoy (GPL-3.0-or-later), the programs in Windows Applications (found through the public winget list of Microsoft), and the systems, tools and drivers in the catalog. Those fall under the terms of their makers.
