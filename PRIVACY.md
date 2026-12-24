# Privacy policy

Flashr is a program that runs on your own computer. It has no account, telemetry, tracking or advertising, and it does not send your files, settings, history or error reports to Compassbytes.

## Connections Flashr makes

| When | Where | Why |
|---|---|---|
| Every start, unless you turn this off | GitHub (`github.com`, `raw.githubusercontent.com`) | Download `version.json` (with its signature if there is a new version) and `catalog.json` to check for a new version or catalog |
| You install an update | `github.com` | Download the new version |
| You make or update a stick | `github.com` | Download the official Ventoy release |
| You choose a system, tool or driver | The official source of that item | Download it and its checksum |
| You choose Windows 10 or 11 | Microsoft | Request the download link and download Windows |
| You turn on the FlashrNet server for a stick | `flashr.compassbytes.com` | Download the server image |
| WebView2 is missing (Windows) | Microsoft | Install the component that shows Flashr's window; Flashr tells you first |
| You ask to install QEMU, or FlashrNet on Linux needs Samba | Your system's package manager | Install that package |

As with any website, these servers see your IP address and technical details of the request, such as the program name and version. Flashr adds no identifier of its own to these requests; for Windows downloads it creates a random session number that Microsoft's download service requires. The privacy policy of each source applies to its downloads.

You can turn off the check at start in About Flashr, and check by hand there instead. Flashr always asks before it installs an update.

## FlashrNet

The FlashrNet server works on your local network. It shows the network addresses of PCs that start from it, and keeps names and statistics on your computer only.

## What stays on your computer

Settings, history, health results, statistics and downloads you chose to keep are stored in your user folder, or in the `flashr-data` folder next to the portable version. Delete those folders to remove them.
