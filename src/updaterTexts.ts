// Teksten van het tabblad Updater in FlashrNet. Eerst Engels en Nederlands; de andere talen volgen als het ontwerp goed is.
const en = {
  tab: "Updater", t: "Update several laptops at once", sub: "For laptops that already run Windows 10 or 11, on the same network as this PC (cable or Wi-Fi).",
  s1: "Open this address on each laptop", s2: "Start the small file that it gives", s2b: "Windows asks for permission once. Nothing is installed.", s3: "Follow them all here", s3b: "Drivers go by themselves. The BIOS follows at the next restart.",
  off: "Start the server to get the address.", copy: "Copy",
  bios: "Update the BIOS too", biosSub: "Only with the charger connected. BitLocker pauses until the restart.",
  list: "Laptops", none: "No laptop yet. Open the address on a laptop and it appears here.", sum: "{a} of {b} ready",
  look: "Looking for updates", drv: "Driver {a} of {b}", power: "Connect the charger for the BIOS", restart: "Restart to install the BIOS", done: "Up to date", biosV: "BIOS {a} → {b}", biosOk: "BIOS {a}",
  fresh: "New installations",
};
type Texts = typeof en;
const nl: Texts = {
  tab: "Updater", t: "Meerdere laptops tegelijk bijwerken", sub: "Voor laptops die al Windows 10 of 11 hebben, op hetzelfde netwerk als deze pc (kabel of wifi).",
  s1: "Open dit adres op elke laptop", s2: "Start het kleine bestand dat je krijgt", s2b: "Windows vraagt één keer om toestemming. Er wordt niets geïnstalleerd.", s3: "Volg ze hier allemaal", s3b: "Drivers gaan vanzelf. De BIOS volgt bij de volgende herstart.",
  off: "Start de server, dan zie je hier het adres.", copy: "Kopiëren",
  bios: "Ook de BIOS bijwerken", biosSub: "Alleen met de lader aangesloten. BitLocker pauzeert tot de herstart.",
  list: "Laptops", none: "Nog geen laptop. Open het adres op een laptop, dan verschijnt hij hier.", sum: "{a} van {b} klaar",
  look: "Zoekt updates", drv: "Driver {a} van {b}", power: "Sluit de lader aan voor de BIOS", restart: "Herstart om de BIOS te installeren", done: "Helemaal bijgewerkt", biosV: "BIOS {a} → {b}", biosOk: "BIOS {a}",
  fresh: "Nieuwe installaties",
};
export const updaterTexts = (locale: string): Texts => locale.startsWith("nl") ? nl : en;
