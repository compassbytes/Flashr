// Teksten van de vulbalk in de Catalogus, in de zes talen van de app.
const en = {
  pick: "Chosen", noFit: "no longer fits", clear: "Clear all", drop: "Remove {n}", go: "Put on stick", used: "Already in use", label: "Stick {p}% full",
  count: "{n} chosen · {g}", left: "{g} left on {s} after this", near: "Almost full: {g} left on {s}",
  over: "{g} too much", overB: "You chose {a}, but {s} has {b} free", other: "Fits on {s}",
};
type Texts = typeof en;
const all: Record<string, Texts> = {
  en,
  nl: {
    pick: "Gekozen", noFit: "past niet meer", clear: "Alles wissen", drop: "Haal {n} weg", go: "Zet op stick", used: "Al in gebruik", label: "Stick {p}% vol",
    count: "{n} gekozen · {g}", left: "Daarna nog {g} vrij op {s}", near: "Bijna vol: nog {g} vrij op {s}",
    over: "{g} te veel", overB: "Je koos {a}, maar {s} heeft {b} vrij", other: "Past wel op {s}",
  },
  de: {
    pick: "Gewählt", noFit: "passt nicht mehr", clear: "Alle entfernen", drop: "{n} entfernen", go: "Auf den Stick", used: "Schon belegt", label: "Stick zu {p}% voll",
    count: "{n} gewählt · {g}", left: "Danach noch {g} frei auf {s}", near: "Fast voll: noch {g} frei auf {s}",
    over: "{g} zu viel", overB: "Gewählt sind {a}, auf {s} sind {b} frei", other: "Passt auf {s}",
  },
  fr: {
    pick: "Choisi", noFit: "ne tient plus", clear: "Tout effacer", drop: "Retirer {n}", go: "Mettre sur la clé", used: "Déjà utilisé", label: "Clé remplie à {p} %",
    count: "{n} choisis · {g}", left: "Il restera {g} sur {s}", near: "Presque pleine : il restera {g} sur {s}",
    over: "{g} en trop", overB: "Vous avez choisi {a}, mais {s} a {b} libres", other: "Tient sur {s}",
  },
  es: {
    pick: "Elegido", noFit: "ya no cabe", clear: "Quitar todo", drop: "Quitar {n}", go: "Poner en el USB", used: "Ya en uso", label: "USB al {p} %",
    count: "{n} elegidos · {g}", left: "Quedarán {g} en {s}", near: "Casi lleno: quedarán {g} en {s}",
    over: "Sobran {g}", overB: "Has elegido {a}, pero {s} tiene {b} libres", other: "Cabe en {s}",
  },
  it: {
    pick: "Scelto", noFit: "non entra più", clear: "Togli tutto", drop: "Togli {n}", go: "Metti sulla chiavetta", used: "Già in uso", label: "Chiavetta piena al {p}%",
    count: "{n} scelti · {g}", left: "Resteranno {g} su {s}", near: "Quasi piena: resteranno {g} su {s}",
    over: "{g} di troppo", overB: "Hai scelto {a}, ma {s} ha {b} liberi", other: "Entra su {s}",
  },
};
export const fitTexts = (locale: string): Texts => all[locale.slice(0, 2)] ?? en;
