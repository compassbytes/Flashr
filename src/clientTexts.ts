// Teksten van de Flashr-Client. Eerst Engels en Nederlands; de andere talen volgen als het ontwerp goed is.
const en = {
  upd: "Updates", apps: "Apps", help: "Help", drv: "Drivers", sys: "System", by: "Connected to",
  linkT: "Connect this laptop", linkSub: "On the Flashr PC, open FlashrNet, Updater, and click Connect if the code is the same.", code: "Your code", found: "Found: {a}", only: "After that, this laptop only takes updates from that PC.",
  fine: "Everything is up to date", fineSub: "Checked today.", check: "Check now", busy: "Installing updates", busySub: "You can keep working.", oneMore: "One more restart", oneMoreSub: "The BIOS installs at the restart. That takes a few minutes.",
  upTo: "Up to date", of: "{a} of {b} done", did: "{a} updated", last: "Comes last", atRestart: "At the restart", placed: "{a} installed", next: "Comes next", from: "Sent by {a}.", biosReady: "Ready, BitLocker is paused",
  charger: "Leave the charger in. The Client never restarts by itself.", later: "Later", later2: "Fine. It installs when you restart.", restart: "Restart now",
  appsSub: "What your administrator sends comes by itself. You choose the rest.", byAdmin: "From your administrator", free: "You can install this", on: "Installed", get: "Install",
  helpSub: "Let your administrator look at your screen.", helpB: "This opens Quick Assist of Windows. Nobody sees your screen until you say yes, and you can stop at any time. It needs internet.", askGo: "Ask for help", askT: "May your administrator look?", askSub: "{a} wants to see your screen to help.", askB: "This opens Quick Assist of Windows. You can stop at any time.", no: "No", yes: "Yes, show my screen",
  mNew: "Connect", mRest: "Connected", mRun: "Get updates", mHelp: "View screen",
};
type Texts = typeof en;
const nl: Texts = {
  upd: "Updates", apps: "Apps", help: "Hulp", drv: "Drivers", sys: "Systeem", by: "Gekoppeld met",
  linkT: "Koppel deze laptop", linkSub: "Ga op de Flashr-pc naar FlashrNet, Updater en klik op Koppelen als de code gelijk is.", code: "Jouw code", found: "Gevonden: {a}", only: "Daarna krijgt deze laptop alleen updates van die pc.",
  fine: "Alles is bijgewerkt", fineSub: "Vandaag gecontroleerd.", check: "Nu controleren", busy: "Updates installeren", busySub: "Je kunt gewoon doorwerken.", oneMore: "Nog één herstart", oneMoreSub: "Bij de herstart installeert de BIOS. Dat duurt een paar minuten.",
  upTo: "Bijgewerkt", of: "{a} van {b} klaar", did: "{a} bijgewerkt", last: "Komt als laatste", atRestart: "Bij de herstart", placed: "{a} geïnstalleerd", next: "Hierna", from: "Gestuurd door {a}.", biosReady: "Staat klaar, BitLocker is gepauzeerd",
  charger: "Laat de lader erin. De Client start nooit zelf opnieuw op.", later: "Later", later2: "Goed. Hij installeert zodra je herstart.", restart: "Nu herstarten",
  appsSub: "Wat je beheerder stuurt, komt vanzelf. De rest kies je zelf.", byAdmin: "Van je beheerder", free: "Mag je zelf installeren", on: "Geïnstalleerd", get: "Installeren",
  helpSub: "Laat je beheerder meekijken op je scherm.", helpB: "Dit opent Quick Assist van Windows. Niemand ziet je scherm voordat je ja zegt, en je kunt altijd stoppen. Er is internet voor nodig.", askGo: "Hulp vragen", askT: "Mag je beheerder meekijken?", askSub: "{a} wil je scherm zien om te helpen.", askB: "Dit opent Quick Assist van Windows. Je kunt op elk moment stoppen.", no: "Nee", yes: "Ja, meekijken",
  mNew: "Koppelen", mRest: "Gekoppeld", mRun: "Updates krijgen", mHelp: "Meekijken",
};
export const clientTexts = (lang: string): Texts => lang === "nl" ? nl : en;
