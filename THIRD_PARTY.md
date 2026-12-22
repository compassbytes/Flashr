# Third-party parts

Rust and npm packages are listed with exact versions in `src-tauri/Cargo.lock` and `package-lock.json`; each keeps its own license.

These files are included in the repository:

| Part | Location | License | Source |
|---|---|---|---|
| iPXE | `src-tauri/netboot/ipxe.efi`, `snponly.efi`, `undionly.kpxe`, `ipxe.lkrn` | GPL-2.0-or-later, parts also under UBDL | https://github.com/ipxe/ipxe (commit `48684`), start script `src-tauri/netboot/embed.ipxe`, settings `netboot-image/ipxe-config/` |
| wimboot 2.9.0 | `src-tauri/netboot/wimboot` | GPL-2.0-or-later | https://github.com/ipxe/wimboot |
| GNU GRUB | `src-tauri/netboot/grubx64.efi`, `core.0` | GPL-3.0-or-later | https://www.gnu.org/software/grub/, start scripts `src-tauri/netboot/early-*.cfg` |
| webview2-com-sys, modified to load an embedded loader | `src-tauri/vendor/webview2-com-sys/` | MIT | https://github.com/wravery/webview2-rs |
| Microsoft WebView2 loader 1.0.3800.47 | `src-tauri/vendor/webview2-com-sys/x64/WebView2Loader.dll` | BSD-style license of the WebView2 SDK; Microsoft binary, signed by Microsoft | https://www.nuget.org/packages/Microsoft.Web.WebView2 |
| Sora font | `src/assets/brand/Sora.ttf` | SIL OFL 1.1 (`Sora-OFL.txt`) | https://github.com/sora-xor/sora-font |
| Inter font, converted for GRUB | `src-tauri/theme/*/inter-*.pf2` | SIL OFL 1.1 | https://github.com/rsms/inter |

Downloaded when you use them, not included: Ventoy (GPL-3.0-or-later), and the systems, tools and drivers in the catalog. Those fall under the terms of their makers.
