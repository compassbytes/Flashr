# Privacy policy

Flashr is a program that runs on your own computer. It has no account, telemetry, tracking or advertising, and it does not send your files, settings, history or error reports to Compassbytes.

## Connections Flashr makes

| When | Where | Why |
|---|---|---|
| At every start and about every two hours while Flashr is open, unless you turn this off | GitHub (`github.com`, `raw.githubusercontent.com`) | Download `version.json` (with its signature if there is a new version) and `catalog.json` to check for a new version or catalog |
| You install an update | `github.com` | Download the new version |
| You make or update a stick | `github.com` | Download the official Ventoy release |
| You choose a system, tool or driver | The official source of that item | Download it and its checksum |
| You choose Windows 10 or 11 | Microsoft | Request the download link and download Windows |
| You choose Drivers in the Catalog | Microsoft (Windows Update) | Download network drivers |
| You start the FlashrNet server in the app | Microsoft (Windows Update) | Download network drivers for Windows Setup, if they are not on your PC yet |
| You open "Update this PC" | Microsoft (Windows Update) on Windows, the LVFS (`fwupd.org`) on Linux | Your system looks for drivers and a BIOS update for this PC, and downloads the ones you choose |
| You send updates to a laptop with the Flashr Client, or press "Check now" there | Microsoft (Windows Update, the public winget list) and the maker of each app, from that laptop | Look for and download drivers, BIOS updates and the apps you chose |
| A laptop opens the Client page of a Flashr on Linux | `github.com` | Download the Windows version of Flashr, which is the Client |
| You choose programs in Windows Applications | Microsoft (the public winget list) and the maker of each program | Look up the latest version and checksum and download the program |
| You let Flashr take over the programs of this PC | Microsoft (winget), if it is on your PC | Recognise your programs; the resulting list stays on your PC |
| You turn on the FlashrNet server for a stick | `github.com` | Download the server image |
| A PC chooses netboot.xyz in the FlashrNet menu | `netboot.xyz` | That PC loads the start menu directly from the internet |
| WebView2 is missing (Windows) | Microsoft | Install the component that shows Flashr's window; Flashr tells you first |
| You ask to install QEMU | Your system's package manager | Install that package |

As with any website, these servers see your IP address and technical details of the request, such as the program name and version. Flashr adds no identifier of its own to these requests; for Windows downloads it creates a random session number that Microsoft's download service requires. The privacy policy of each source applies to its downloads.

You can turn off the automatic update check in About Flashr, and check by hand there instead. Flashr always asks before it installs an update.

## FlashrNet

The FlashrNet server works on your local network. It shows the network addresses of PCs that start from it, and keeps names and statistics on your computer only. If you turn on "Pass on the internet of this PC" (off by default, only with a PC directly on the cable), the web traffic of that PC goes through your computer. Flashr reads the name of the site to connect to it, and for unencrypted (http) downloads also the file name and whether it worked. It shows those in the server log, which stays on your computer. The rest of the content is passed on unread and not kept. A PC that starts from the network tells its brand, model and serial number; Flashr shows them until you stop the server and does not store or send them. When Windows starts for the first time after OSDCloud, a small script on that PC sets the clock of that PC to the time of your computer, sends its hardware hash for Windows Autopilot over the cable to your computer and then removes itself. The server log shows how far off the clock was. Flashr keeps the hash in memory until you stop the server, never puts it in the log, and only writes a file when you click to save one. If you turn on "Drivers and BIOS after Windows" (off by default), a PC that gets Windows 10 or 11 from FlashrNet looks for its drivers and BIOS update with Windows Update, tells your server log what it installed, and then removes the script that did it. After OSDCloud, that PC looks up missing network drivers in the Microsoft Update Catalog, by the number of the chip.

The Flashr Client on a laptop talks only to the Flashr PC you connected it with. It sends its name, maker, model, Windows version, BIOS version, battery level, the progress of updates and the apps that came through Flashr. For "Reinstall" it also sends its serial number, the addresses of its network cards, the edition and language of Windows, an identifier of the disk Windows is on, the organization the laptop belongs to and whether an old Autopilot file is on it. Your PC keeps the name, the model, the serial number and a key for each laptop until you remove it. A laptop that cannot find the Flashr PC asks for it on its own network, with a random number and nothing about itself. To look at a screen, both open Quick Assist, which is part of Windows and works through Microsoft; the person at the laptop has to agree there.

## What stays on your computer

Settings, history, health results, statistics and downloads you chose to keep are stored in your user folder, or in the `flashr-data` folder next to the portable version. Delete those folders to remove them.

## What is on your stick

If you set up Windows in advance, your choices are stored on the stick unencrypted, including the account name and PC name if you enter them. A password is never included. The programs you choose are also on the stick. An installation log may remain on the new PC.

If you share a stick with a `.flashr` file or QR code, it contains the names of systems and programs and your Windows choices, without the account name and PC name. When you open the QR link, that content is not sent to the website.
