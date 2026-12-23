/** Teksten van het wachtwoord op de map Backup. */
import type { Lang } from "./i18n";

const en = {
  add: "Add a password", on: "Password on", open: "Unlocked", shut: "Locked",
  title: "Password on your backup", sub: "Your files are encrypted. Without the password nobody can open them, not even on another PC.",
  safe: "Protected", safeText: "The contents of all your files: photos, documents, everything.",
  seen: "Still visible", seenText: "The names of files and folders, and how large they are.",
  pw: "Password, at least 10 characters", pw2: "Type it again", differ: "The two passwords are not the same.", tip: "Tip: four random words are strong and easy to remember.",
  next: "Next", keyTitle: "Keep your recovery key", keySub: "Forgot your password? This key is then the only way back to your files.",
  copy: "Copy", copied: "Copied", saveFile: "Save on this PC", saved: "Saved on your desktop", notStick: "Do not keep the key on this stick. Print it, or put it in your password manager.",
  lost: "Lose both the password and the key, and your files on the stick are gone for good. Flashr cannot recover them either.", have: "I have kept the recovery key somewhere safe",
  go: "Encrypt the backup", busy: "Encrypting", busyOff: "Decrypting", busySub: "Leave the stick in the PC until this is done.",
  done: "Your backup is encrypted", doneSub: "Making a backup works without the password. You need it to view files or put them back.",
  old: "The {n} files already on the stick are encrypted now. Recovery software can sometimes still find traces of the old versions. For very private files, start with an empty stick.",
  ready: "Done", unlock: "Unlock", unTitle: "Backup is locked", unSub: "Type the password to view files or put them back.", wrong: "That password is not right.",
  forgot: "Forgot your password?", unKey: "Use your recovery key", unKeySub: "Type or paste the key you saved. After that, pick a new password.", keyPh: "AGE-SECRET-KEY-1…", wrongKey: "That key does not belong to this backup.", usePw: "Use the password instead",
  noPrev: "Locked. Unlock to view this file.", manage: "Password", manageSub: "Unlocked until you close Flashr or lock it yourself.",
  shutNow: "Lock now", change: "Change password", off: "Remove password", offAsk: "Remove the encryption? After that anyone with the stick can open the files.", offGo: "Remove encryption", newPw: "Choose a new password", changed: "Your password has been changed. The recovery key stays the same.", save: "Save", cancel: "Cancel",
  hint: "Encrypted. Only the password or recovery key opens these files.",
};
export type LockStrings = typeof en;
const nl: LockStrings = {
  add: "Wachtwoord instellen", on: "Wachtwoord aan", open: "Ontgrendeld", shut: "Op slot",
  title: "Wachtwoord op je backup", sub: "Je bestanden worden versleuteld. Zonder wachtwoord kan niemand ze openen, ook niet op een andere pc.",
  safe: "Beveiligd", safeText: "De inhoud van al je bestanden: foto's, documenten, alles.",
  seen: "Blijft zichtbaar", seenText: "De namen van bestanden en mappen, en hoe groot ze zijn.",
  pw: "Wachtwoord, minstens 10 tekens", pw2: "Typ het nog een keer", differ: "De twee wachtwoorden zijn niet gelijk.", tip: "Tip: vier willekeurige woorden zijn sterk en goed te onthouden.",
  next: "Volgende", keyTitle: "Bewaar je herstelsleutel", keySub: "Wachtwoord vergeten? Dan is deze sleutel de enige weg terug naar je bestanden.",
  copy: "Kopiëren", copied: "Gekopieerd", saveFile: "Opslaan op deze pc", saved: "Opgeslagen op je bureaublad", notStick: "Bewaar de sleutel niet op deze stick. Print hem, of zet hem in je wachtwoordkluis.",
  lost: "Ben je het wachtwoord én de sleutel kwijt, dan zijn je bestanden op de stick voorgoed weg. Ook Flashr kan ze dan niet terughalen.", have: "Ik heb de herstelsleutel veilig bewaard",
  go: "Backup versleutelen", busy: "Versleutelen", busyOff: "Ontsleutelen", busySub: "Laat de stick in de pc tot dit klaar is.",
  done: "Je backup is versleuteld", doneSub: "Een backup maken kan zonder wachtwoord. Je hebt het nodig om bestanden te bekijken of terug te zetten.",
  old: "De {n} bestanden die al op de stick stonden zijn nu ook versleuteld. Herstelsoftware vindt soms nog resten van de oude versie. Begin voor heel privé bestanden met een lege stick.",
  ready: "Klaar", unlock: "Ontgrendelen", unTitle: "Backup is op slot", unSub: "Typ het wachtwoord om bestanden te bekijken of terug te zetten.", wrong: "Dat wachtwoord klopt niet.",
  forgot: "Wachtwoord vergeten?", unKey: "Gebruik je herstelsleutel", unKeySub: "Typ of plak de sleutel die je hebt bewaard. Daarna kies je een nieuw wachtwoord.", keyPh: "AGE-SECRET-KEY-1…", wrongKey: "Die sleutel hoort niet bij deze backup.", usePw: "Toch het wachtwoord gebruiken",
  noPrev: "Op slot. Ontgrendel om dit bestand te bekijken.", manage: "Wachtwoord", manageSub: "Ontgrendeld tot je Flashr sluit of hem zelf op slot zet.",
  shutNow: "Nu op slot", change: "Wachtwoord wijzigen", off: "Wachtwoord verwijderen", offAsk: "Versleuteling eraf halen? Daarna kan iedereen met de stick de bestanden openen.", offGo: "Versleuteling eraf", newPw: "Kies een nieuw wachtwoord", changed: "Je wachtwoord is gewijzigd. De herstelsleutel blijft dezelfde.", save: "Opslaan", cancel: "Annuleren",
  hint: "Versleuteld. Alleen het wachtwoord of de herstelsleutel opent deze bestanden.",
};
export const LOCK_TEXT: Partial<Record<Lang, LockStrings>> & { en: LockStrings } = { en, nl };
