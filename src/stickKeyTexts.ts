// Teksten bij de stick (StickKey.tsx), in de zes talen van de app.
const en = { on: "What is on it", used: "in use", free: "free", full: "{p}% of {t} full", rest: "Flashr Core and other files", empty: "Nothing yet", fits: "One of these still fits", nothing: "The stick is full. Remove something to make room.", about: "Or about {n} systems the size of {s} ({g}).", see: "What is on it?" };
type Texts = typeof en;
const all: Record<string, Texts> = {
  en,
  nl: { on: "Dit staat erop", used: "in gebruik", free: "vrij", full: "{p}% van {t} vol", rest: "Flashr Core en andere bestanden", empty: "Nog niets", fits: "Eén hiervan past er nog bij", nothing: "De stick is vol. Haal iets weg om ruimte te maken.", about: "Of ongeveer {n} systemen zo groot als {s} ({g}).", see: "Wat staat erop?" },
  de: { on: "Das ist drauf", used: "belegt", free: "frei", full: "{p}% von {t} voll", rest: "Flashr Core und andere Dateien", empty: "Noch nichts", fits: "Eines davon passt noch", nothing: "Der Stick ist voll. Entferne etwas, um Platz zu schaffen.", about: "Oder etwa {n} Systeme so groß wie {s} ({g}).", see: "Was ist drauf?" },
  fr: { on: "Ce qu'elle contient", used: "utilisés", free: "libres", full: "{p} % de {t} utilisés", rest: "Flashr Core et autres fichiers", empty: "Encore rien", fits: "L'un de ceux-ci tient encore", nothing: "La clé est pleine. Retirez quelque chose pour faire de la place.", about: "Ou environ {n} systèmes de la taille de {s} ({g}).", see: "Que contient-elle ?" },
  es: { on: "Lo que contiene", used: "en uso", free: "libres", full: "{p} % de {t} lleno", rest: "Flashr Core y otros archivos", empty: "Todavía nada", fits: "Aún cabe uno de estos", nothing: "El USB está lleno. Quita algo para hacer sitio.", about: "O unos {n} sistemas del tamaño de {s} ({g}).", see: "¿Qué contiene?" },
  it: { on: "Cosa contiene", used: "in uso", free: "liberi", full: "{p}% di {t} pieno", rest: "Flashr Core e altri file", empty: "Ancora niente", fits: "Uno di questi ci sta ancora", nothing: "La chiavetta è piena. Togli qualcosa per fare spazio.", about: "Oppure circa {n} sistemi grandi come {s} ({g}).", see: "Cosa contiene?" },
};
export const keyTexts = (locale: string): Texts => all[locale.slice(0, 2)] ?? en;
