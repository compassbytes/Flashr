// Teksten van het tabblad Updater in FlashrNet. Eerst Engels en Nederlands; de andere talen volgen als het ontwerp goed is.
const en = {
  tab: "Updater", list: "Laptops", all: "Select all", nobody: "Select none", off: "Start the server to see the laptops with the Flashr Client.",
  new: "Wants to connect, code {a}", link: "Connect", away: "Turned off", wait: "Starts when this laptop is on again", idle: "Ready for updates",
  look: "Looking for updates", drv: "Driver {a} of {b}", app: "Installing {a}", power: "Connect the charger for the BIOS", restart: "BIOS installs at the next restart", done: "Up to date", biosV: "BIOS {a} → {b}", biosOk: "BIOS {a}",
  what: "What do you want to send?", wDrv: "Drivers", wDrvB: "From Windows Update, made for each laptop", wBios: "BIOS", wBiosB: "Only with the charger connected. BitLocker pauses until the restart.", wApps: "Apps", wAppsB: "Your choice from Flashr Deployer",
  send: "Send to {a} laptops", send0: "Choose laptops first", send1: "Send to 1 laptop",
  join: "Add a laptop", joinB: "Open this address on the laptop and install the Flashr Client. Check that the code is the same, then click Connect.", copy: "Copy",
  help: "View screen", helpB: "This opens Quick Assist of Windows on both sides. The person at the laptop has to say yes first, and both need internet.", helpGo: "Ask to view", cancel: "Cancel", fresh: "New installations",
};
type Texts = typeof en;
const nl: Texts = {
  tab: "Updater", list: "Laptops", all: "Alles kiezen", nobody: "Niets kiezen", off: "Start de server, dan zie je hier de laptops met de Flashr-Client.",
  new: "Wil koppelen, code {a}", link: "Koppelen", away: "Staat uit", wait: "Begint zodra deze laptop weer aan is", idle: "Klaar voor updates",
  look: "Zoekt updates", drv: "Driver {a} van {b}", app: "{a} installeren", power: "Sluit de lader aan voor de BIOS", restart: "BIOS installeert bij de volgende herstart", done: "Helemaal bijgewerkt", biosV: "BIOS {a} → {b}", biosOk: "BIOS {a}",
  what: "Wat wil je sturen?", wDrv: "Drivers", wDrvB: "Van Windows Update, passend bij elke laptop", wBios: "BIOS", wBiosB: "Alleen met de lader aangesloten. BitLocker pauzeert tot de herstart.", wApps: "Apps", wAppsB: "Jouw keuze uit Flashr Deployer",
  send: "Naar {a} laptops sturen", send0: "Kies eerst laptops", send1: "Naar 1 laptop sturen",
  join: "Laptop toevoegen", joinB: "Open dit adres op de laptop en installeer de Flashr-Client. Kijk of de code gelijk is en klik dan op Koppelen.", copy: "Kopiëren",
  help: "Scherm bekijken", helpB: "Dit opent Quick Assist van Windows aan beide kanten. Wie achter de laptop zit, moet eerst ja zeggen, en beide hebben internet nodig.", helpGo: "Vragen om mee te kijken", cancel: "Annuleren", fresh: "Nieuwe installaties",
};
export const updaterTexts = (locale: string): Texts => locale.startsWith("nl") ? nl : en;
