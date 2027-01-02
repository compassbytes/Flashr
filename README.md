<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="src/assets/brand/logo-dark.svg">
    <img src="src/assets/brand/logo-light.svg" alt="Flashr" width="320">
  </picture>
</p>

# Flashr

Flashr makes a bootable USB stick with several operating systems and rescue tools on it. Pick a stick, choose systems from the catalog, and boot any PC from one clean menu.

<p align="center"><img src="docs/screenshots/home.png" alt="The Flashr home page with your sticks" width="820"></p>

- **Multiboot:** many Linux, server and rescue systems on one stick, plus your own ISO files. Your other files can stay on the same stick.
- **Secure Boot can stay on:** systems with a signed loader, such as Windows, Ubuntu, Fedora, Mint and Debian, start from the stick without changing the PC.
- **Checked downloads:** files come from their official sources, and Flashr reads them back from the stick to compare the SHA-256 checksum.
- **Stick care:** health check, cloning, wiping and updating.
- **FlashrNet:** start other PCs over your own network (PXE), without a stick.
- **No account, no telemetry, no advertising.** See [PRIVACY.md](PRIVACY.md).

The engine of Flashr is called Flashr Core. It is built on the boot files of the official, unmodified [Ventoy](https://www.ventoy.net), which Flashr downloads from Ventoy's own releases. Flashr sets up the stick itself, in the same layout as Ventoy, and puts Ventoy's boot files on it unchanged. For PCs with Secure Boot, it adds signed loaders from Debian and Ubuntu (see [THIRD_PARTY.md](THIRD_PARTY.md)). Flashr is not affiliated with Ventoy, Microsoft or the makers of the systems in the catalog, and does not host or distribute Windows.

## Download

Get Flashr from [flashr.compassbytes.com](https://flashr.compassbytes.com) or from this repository's Releases page.

- Windows 10 and 11: installer, or one portable `.exe`
- Linux: `.rpm`, `.deb` and AppImage

**Uninstall:** Windows Settings > Apps > Flashr, or remove the `flashr` package on Linux. For the portable version, delete the file and the `flashr-data` folder next to it. Saved downloads and settings can remain in your user folder.

## Before you start

Making or wiping a stick **erases it**. Flashr shows the selected stick and asks for confirmation, but make a backup first. Flashr needs administrator rights to write to USB drives.

While the FlashrNet server runs, Flashr can add firewall rules and, for Windows setup, a temporary network share and a local user called `flashrnet`. It removes them when you stop the server.

## Code signing policy

Windows releases are to be signed through SignPath. Until then, releases are unsigned. See the [Code signing policy](CODE_SIGNING_POLICY.md).

## Build

You need Node.js 22, a stable Rust toolchain and the [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/).

```sh
npm ci
npm run tauri dev
```

The Windows version is cross-built on Ubuntu:

```sh
sudo apt install nsis gcc-mingw-w64-x86-64 g++-mingw-w64-x86-64
rustup target add x86_64-pc-windows-gnu
npx tauri build --target x86_64-pc-windows-gnu --bundles nsis --config src-tauri/tauri.release.conf.json
```

Linux packages: `npx tauri build --bundles rpm,deb,appimage`.

### Release

1. `python3 tools/set_version.py 27.1.0` and update `release-notes.json`. FlashrNet gets 27.1; a fix like 27.1.1 keeps it.
2. Push to `main` and run the **Release** workflow with `draft_release` on.
3. Test the files in the draft release and publish it. The app and the website then find it by themselves.
4. New FlashrNet? Run `python3 tools/set_flashrnet.py <checksum of the ISO>` and push the catalog to `main`.

The app reads `src-tauri/catalog.json` from `main`, so a change there reaches users right away.

| Folder | Contents |
|---|---|
| `src/` | User interface (React, TypeScript) |
| `src-tauri/src/` | Application (Rust) |
| `src-tauri/catalog.json` | Built-in catalog |
| `src-tauri/theme/` | Boot menu themes |
| `netboot-image/` | Sources of the FlashrNet server image for a stick |
| `tools/` | Scripts for the version, themes, icons and QR code |
| `brand/` | Source images for the logo and app icon |
| `licenses/` | License texts of third-party parts |

## Help out

Found a problem or have an idea? [Open an issue](https://github.com/compassbytes/Flashr/issues). See [CONTRIBUTING.md](CONTRIBUTING.md) to change the code, and [SECURITY.md](SECURITY.md) to report a security problem.

## License

Flashr is licensed under the [GNU General Public License v3.0 or later](LICENSE). Third-party parts keep their own licenses, see [THIRD_PARTY.md](THIRD_PARTY.md). The name Flashr and its logos belong to Compassbytes and are not covered by the GPL, see [TRADEMARK.md](TRADEMARK.md).
