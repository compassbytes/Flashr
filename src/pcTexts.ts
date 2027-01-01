// Teksten van "Deze pc". Eerst Engels en Nederlands; de andere talen volgen als het ontwerp goed is.
const en = {
  btn: "Update this PC", btnSub: "Drivers and BIOS", title: "Update this PC", sub: "Drivers and BIOS from the official source, without installing Windows again.",
  system: "System", bios: "BIOS", source: "Source", srcWin: "Windows Update and the maker of this PC", srcLin: "LVFS, the firmware site of the makers (fwupd)",
  looking: "Looking for updates...", again: "Look again",
  drv: "Drivers", drvN: "{n} updates", drvGo: "Update {n} drivers", drvBusy: "Installing {n}...", drvDone: "Drivers are up to date", drvLin: "On Linux the drivers come with the system: update them with the normal system updates.",
  biosNew: "New version {v}", biosNow: "Now {v}", biosGo: "Update BIOS...", biosDone: "Ready. The BIOS installs at the next restart.",
  cPow: "Charger connected", cLock: "BitLocker pauses until the restart", cLockLin: "Keep your recovery key at hand if the disk is encrypted", cBat: "Battery {p}%",
  sure: "Update the BIOS?", sureB: "At the next restart this PC installs version {v}. That takes a few minutes and the screen can stay black. Do not turn it off and leave the charger in: a PC that stops halfway may not start any more.", sureC: "I saved my work and the charger stays in", cancel: "Cancel", yes: "Get it ready",
  restart: "Restart now", none: "For a PC you built yourself or a maker without updates here, Flashr only shows the version and the page of the maker.",
};
type Texts = typeof en;
const nl: Texts = {
  btn: "Deze pc bijwerken", btnSub: "Drivers en BIOS", title: "Deze pc bijwerken", sub: "Drivers en BIOS van de officiële bron, zonder Windows opnieuw te installeren.",
  system: "Systeem", bios: "BIOS", source: "Bron", srcWin: "Windows Update en de maker van deze pc", srcLin: "LVFS, de firmwaresite van de makers (fwupd)",
  looking: "Updates zoeken...", again: "Opnieuw zoeken",
  drv: "Drivers", drvN: "{n} updates", drvGo: "{n} drivers bijwerken", drvBusy: "{n} installeren...", drvDone: "Drivers zijn bijgewerkt", drvLin: "Op Linux horen de drivers bij het systeem: die komen mee met de gewone systeemupdates.",
  biosNew: "Nieuwe versie {v}", biosNow: "Nu {v}", biosGo: "BIOS bijwerken...", biosDone: "Klaar. De BIOS installeert bij de volgende herstart.",
  cPow: "Lader aangesloten", cLock: "BitLocker pauzeert tot de herstart", cLockLin: "Houd je herstelsleutel bij de hand als de schijf versleuteld is", cBat: "Batterij {p}%",
  sure: "BIOS bijwerken?", sureB: "Bij de volgende herstart installeert deze pc versie {v}. Dat duurt een paar minuten en het scherm kan zwart blijven. Zet hem niet uit en laat de lader erin: een pc die halverwege stopt, start misschien niet meer.", sureC: "Mijn werk is bewaard en de lader blijft erin", cancel: "Annuleren", yes: "Klaarzetten",
  restart: "Nu herstarten", none: "Bij een zelfgebouwde pc of een maker zonder updates hier toont Flashr alleen de versie en de pagina van de maker.",
};
export const pcTexts = (locale: string): Texts => locale.startsWith("nl") ? nl : en;
