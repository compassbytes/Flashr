// Teksten van de stickset (delen en openen), in de zes talen van de app.
const en = {
  btn: "Share set", title: "Share this stick", sub: "Someone else makes the same stick with it in Flashr.", name: "Name of the set",
  in1: "1 system or tool", inN: "{n} systems and tools", look: "Look of the boot menu", own1: "1 file of your own is not included", ownN: "{n} files of your own are not included",
  priv: "Passwords, file names, user name and PC name are never in it.", save: "Save .flashr", png: "Save QR", link: "Copy link", copied: "Copied", failed: "That didn't work", saved: "Saved",
  big: "Too much for a QR code. Share the file instead.", phone: "See it on a phone", empty: "There is nothing on this stick to share yet.",
  dep: "Include Flashr-Deployer", depTake: "Use the Flashr-Deployer choice too", depNote: "This replaces your own choice in Flashr-Deployer. Your user name and PC name stay.", depHead: "Installs after Windows", depSet: "Windows settings", depOwn1: "1 installer of the maker is not included", depOwnN: "{n} installers of the maker are not included",
  open: "Open a set", openSub: "From a .flashr file or QR code", drop: "Drop a .flashr file or a photo of the QR code here", pick: "Choose file", cam: "Scan with camera", camOff: "Stop camera", camNo: "No camera available. Use a photo or the link.", camHold: "Hold the QR code in front of the camera",
  paste: "Or paste the link here", bad: "This is not a Flashr stick set.", sample: "Try an example",
  rTitle: "Stick set", newest: "Flashr gets the newest version of everything from its own catalog and checks it.", gone1: "No longer in the catalog, will be skipped: {x}", ownR1: "The maker also had 1 file of their own. Add yours in step 3.", ownRN: "The maker also had {n} files of their own. Add yours in step 3.",
  fromMs: "from Microsoft", noMs: "Flashr could not find {x} at Microsoft. Choose Windows yourself in step 3.", total: "Together", need: "Stick of at least {n} GB", make: "Make this stick", busy: "Flashr is still making a stick. Open the set again when that is done.", cancel: "Cancel", close: "Close",
  pTitle: "This is on the stick", pHow: "Make it yourself", p1: "Open Flashr on your PC", p2: "Choose “Open a set”", p3: "Show this code to the camera, or send yourself the link", pBad: "This set can't be read.",
};
export type SetTexts = typeof en;
const nl: SetTexts = {
  btn: "Set delen", title: "Deel deze stick", sub: "Een ander maakt er in Flashr dezelfde stick mee.", name: "Naam van de set",
  in1: "1 systeem of tool", inN: "{n} systemen en tools", look: "Uiterlijk van het bootmenu", own1: "1 eigen bestand gaat niet mee", ownN: "{n} eigen bestanden gaan niet mee",
  priv: "Wachtwoorden, bestandsnamen, gebruikersnaam en pc-naam zitten er nooit in.", save: ".flashr opslaan", png: "QR opslaan", link: "Link kopiëren", copied: "Gekopieerd", failed: "Dat lukte niet", saved: "Opgeslagen",
  big: "Te veel voor een QR-code. Deel het bestand.", phone: "Bekijk op een telefoon", empty: "Er staat nog niets op deze stick om te delen.",
  dep: "Flashr-Deployer meenemen", depTake: "Ook de keuze uit Flashr-Deployer overnemen", depNote: "Dit vervangt je eigen keuze in Flashr-Deployer. Je gebruikersnaam en pc-naam blijven staan.", depHead: "Installeert na Windows", depSet: "Windows-instellingen", depOwn1: "1 eigen installer van de maker gaat niet mee", depOwnN: "{n} eigen installers van de maker gaan niet mee",
  open: "Set openen", openSub: "Van een .flashr-bestand of QR-code", drop: "Sleep een .flashr-bestand of een foto van de QR-code hierheen", pick: "Bestand kiezen", cam: "Scan met camera", camOff: "Camera stoppen", camNo: "Geen camera beschikbaar. Gebruik een foto of de link.", camHold: "Houd de QR-code voor de camera",
  paste: "Of plak hier de link", bad: "Dit is geen stickset van Flashr.", sample: "Probeer een voorbeeld",
  rTitle: "Stickset", newest: "Flashr haalt van alles de nieuwste versie uit de eigen catalogus en controleert die.", gone1: "Niet meer in de catalogus, wordt overgeslagen: {x}", ownR1: "De maker had ook 1 eigen bestand. Voeg dat van jou toe in stap 3.", ownRN: "De maker had ook {n} eigen bestanden. Voeg die van jou toe in stap 3.",
  fromMs: "van Microsoft", noMs: "Flashr kon {x} niet vinden bij Microsoft. Kies Windows zelf in stap 3.", total: "Samen", need: "Stick van minstens {n} GB", make: "Maak deze stick", busy: "Flashr maakt nog een stick. Open de set opnieuw als dat klaar is.", cancel: "Annuleren", close: "Sluiten",
  pTitle: "Dit staat op de stick", pHow: "Zelf maken", p1: "Open Flashr op je pc", p2: "Kies “Set openen”", p3: "Laat deze code aan de camera zien, of stuur jezelf de link", pBad: "Deze set is niet leesbaar.",
};
const de: SetTexts = {
  btn: "Set teilen", title: "Diesen Stick teilen", sub: "Damit lässt sich in Flashr derselbe Stick erstellen.", name: "Name des Sets",
  in1: "1 System oder Tool", inN: "{n} Systeme und Tools", look: "Aussehen des Bootmenüs", own1: "1 eigene Datei ist nicht dabei", ownN: "{n} eigene Dateien sind nicht dabei",
  priv: "Passwörter, Dateinamen, Benutzername und PC-Name sind nie enthalten.", save: ".flashr speichern", png: "QR speichern", link: "Link kopieren", copied: "Kopiert", failed: "Das hat nicht geklappt", saved: "Gespeichert",
  big: "Zu viel für einen QR-Code. Teile die Datei.", phone: "Auf dem Handy ansehen", empty: "Auf diesem Stick ist noch nichts zum Teilen.",
  dep: "Flashr-Deployer mitnehmen", depTake: "Auch die Auswahl aus Flashr-Deployer übernehmen", depNote: "Das ersetzt deine eigene Auswahl in Flashr-Deployer. Benutzername und PC-Name bleiben.", depHead: "Wird nach Windows installiert", depSet: "Windows-Einstellungen", depOwn1: "1 eigener Installer ist nicht dabei", depOwnN: "{n} eigene Installer sind nicht dabei",
  open: "Set öffnen", openSub: "Aus einer .flashr-Datei oder einem QR-Code", drop: "Ziehe eine .flashr-Datei oder ein Foto des QR-Codes hierher", pick: "Datei wählen", cam: "Mit Kamera scannen", camOff: "Kamera stoppen", camNo: "Keine Kamera verfügbar. Nimm ein Foto oder den Link.", camHold: "Halte den QR-Code vor die Kamera",
  paste: "Oder füge hier den Link ein", bad: "Das ist kein Stick-Set von Flashr.", sample: "Beispiel ausprobieren",
  rTitle: "Stick-Set", newest: "Flashr holt von allem die neueste Version aus dem eigenen Katalog und prüft sie.", gone1: "Nicht mehr im Katalog, wird übersprungen: {x}", ownR1: "Auf dem Stick war auch 1 eigene Datei. Füge deine in Schritt 3 hinzu.", ownRN: "Auf dem Stick waren auch {n} eigene Dateien. Füge deine in Schritt 3 hinzu.",
  fromMs: "von Microsoft", noMs: "Flashr konnte {x} bei Microsoft nicht finden. Wähle Windows in Schritt 3 selbst.", total: "Zusammen", need: "Stick mit mindestens {n} GB", make: "Diesen Stick erstellen", busy: "Flashr erstellt noch einen Stick. Öffne das Set danach noch einmal.", cancel: "Abbrechen", close: "Schließen",
  pTitle: "Das ist auf dem Stick", pHow: "Selbst erstellen", p1: "Öffne Flashr auf deinem PC", p2: "Wähle „Set öffnen“", p3: "Zeige der Kamera diesen Code oder schicke dir den Link", pBad: "Dieses Set ist nicht lesbar.",
};
const fr: SetTexts = {
  btn: "Partager le set", title: "Partager cette clé", sub: "Pour refaire la même clé dans Flashr, sur un autre PC.", name: "Nom du set",
  in1: "1 système ou outil", inN: "{n} systèmes et outils", look: "Apparence du menu de démarrage", own1: "1 fichier personnel n'est pas inclus", ownN: "{n} fichiers personnels ne sont pas inclus",
  priv: "Mots de passe, noms de fichiers, nom d'utilisateur et nom du PC n'y figurent jamais.", save: "Enregistrer .flashr", png: "Enregistrer le QR", link: "Copier le lien", copied: "Copié", failed: "Cela n'a pas marché", saved: "Enregistré",
  big: "Trop de choses pour un code QR. Partagez le fichier.", phone: "Voir sur un téléphone", empty: "Il n'y a encore rien à partager sur cette clé.",
  dep: "Inclure Flashr-Deployer", depTake: "Reprendre aussi le choix de Flashr-Deployer", depNote: "Cela remplace votre choix dans Flashr-Deployer. Votre nom d'utilisateur et le nom du PC restent.", depHead: "S'installe après Windows", depSet: "Réglages de Windows", depOwn1: "1 installateur personnel n'est pas inclus", depOwnN: "{n} installateurs personnels ne sont pas inclus",
  open: "Ouvrir un set", openSub: "Depuis un fichier .flashr ou un code QR", drop: "Déposez ici un fichier .flashr ou une photo du code QR", pick: "Choisir un fichier", cam: "Scanner avec la caméra", camOff: "Arrêter la caméra", camNo: "Aucune caméra disponible. Utilisez une photo ou le lien.", camHold: "Présentez le code QR à la caméra",
  paste: "Ou collez le lien ici", bad: "Ce n'est pas un set Flashr.", sample: "Essayer un exemple",
  rTitle: "Set de clé", newest: "Flashr prend la dernière version de tout dans son propre catalogue et la vérifie.", gone1: "Plus dans le catalogue, sera ignoré : {x}", ownR1: "La clé contenait aussi 1 fichier personnel. Ajoutez le vôtre à l'étape 3.", ownRN: "La clé contenait aussi {n} fichiers personnels. Ajoutez les vôtres à l'étape 3.",
  fromMs: "de Microsoft", noMs: "Flashr n'a pas trouvé {x} chez Microsoft. Choisissez Windows vous-même à l'étape 3.", total: "Total", need: "Clé d'au moins {n} Go", make: "Créer cette clé", busy: "Flashr crée encore une clé. Rouvrez le set quand c'est fini.", cancel: "Annuler", close: "Fermer",
  pTitle: "Contenu de la clé", pHow: "La créer vous-même", p1: "Ouvrez Flashr sur votre PC", p2: "Choisissez « Ouvrir un set »", p3: "Montrez ce code à la caméra ou envoyez-vous le lien", pBad: "Ce set est illisible.",
};
const es: SetTexts = {
  btn: "Compartir set", title: "Compartir este USB", sub: "Sirve para hacer el mismo USB en Flashr, en otro PC.", name: "Nombre del set",
  in1: "1 sistema o herramienta", inN: "{n} sistemas y herramientas", look: "Aspecto del menú de arranque", own1: "1 archivo propio no se incluye", ownN: "{n} archivos propios no se incluyen",
  priv: "Nunca incluye contraseñas, nombres de archivos, nombre de usuario ni nombre del PC.", save: "Guardar .flashr", png: "Guardar QR", link: "Copiar enlace", copied: "Copiado", failed: "No ha funcionado", saved: "Guardado",
  big: "Demasiado para un código QR. Comparte el archivo.", phone: "Ver en un móvil", empty: "Todavía no hay nada que compartir en este USB.",
  dep: "Incluir Flashr-Deployer", depTake: "Usar también la selección de Flashr-Deployer", depNote: "Esto sustituye tu selección en Flashr-Deployer. Tu nombre de usuario y el nombre del PC se mantienen.", depHead: "Se instala después de Windows", depSet: "Ajustes de Windows", depOwn1: "1 instalador propio no se incluye", depOwnN: "{n} instaladores propios no se incluyen",
  open: "Abrir un set", openSub: "Desde un archivo .flashr o un código QR", drop: "Suelta aquí un archivo .flashr o una foto del código QR", pick: "Elegir archivo", cam: "Escanear con la cámara", camOff: "Parar la cámara", camNo: "No hay cámara disponible. Usa una foto o el enlace.", camHold: "Pon el código QR delante de la cámara",
  paste: "O pega aquí el enlace", bad: "Esto no es un set de Flashr.", sample: "Probar un ejemplo",
  rTitle: "Set de USB", newest: "Flashr toma la última versión de todo de su propio catálogo y la comprueba.", gone1: "Ya no está en el catálogo, se omitirá: {x}", ownR1: "El USB también tenía 1 archivo propio. Añade el tuyo en el paso 3.", ownRN: "El USB también tenía {n} archivos propios. Añade los tuyos en el paso 3.",
  fromMs: "de Microsoft", noMs: "Flashr no encontró {x} en Microsoft. Elige Windows en el paso 3.", total: "En total", need: "USB de al menos {n} GB", make: "Hacer este USB", busy: "Flashr todavía está haciendo un USB. Abre el set de nuevo cuando termine.", cancel: "Cancelar", close: "Cerrar",
  pTitle: "Esto hay en el USB", pHow: "Hazlo tú", p1: "Abre Flashr en tu PC", p2: "Elige «Abrir un set»", p3: "Muestra este código a la cámara o envíate el enlace", pBad: "No se puede leer este set.",
};
const it: SetTexts = {
  btn: "Condividi set", title: "Condividi questa chiavetta", sub: "Serve per rifare la stessa chiavetta in Flashr, su un altro PC.", name: "Nome del set",
  in1: "1 sistema o strumento", inN: "{n} sistemi e strumenti", look: "Aspetto del menu di avvio", own1: "1 file personale non è incluso", ownN: "{n} file personali non sono inclusi",
  priv: "Password, nomi dei file, nome utente e nome del PC non ci sono mai.", save: "Salva .flashr", png: "Salva QR", link: "Copia link", copied: "Copiato", failed: "Non ha funzionato", saved: "Salvato",
  big: "Troppo per un codice QR. Condividi il file.", phone: "Guarda su un telefono", empty: "Su questa chiavetta non c'è ancora niente da condividere.",
  dep: "Includi Flashr-Deployer", depTake: "Usa anche la scelta di Flashr-Deployer", depNote: "Sostituisce la tua scelta in Flashr-Deployer. Il nome utente e il nome del PC restano.", depHead: "Si installa dopo Windows", depSet: "Impostazioni di Windows", depOwn1: "1 installer personale non è incluso", depOwnN: "{n} installer personali non sono inclusi",
  open: "Apri un set", openSub: "Da un file .flashr o un codice QR", drop: "Trascina qui un file .flashr o una foto del codice QR", pick: "Scegli file", cam: "Scansiona con la fotocamera", camOff: "Ferma la fotocamera", camNo: "Nessuna fotocamera disponibile. Usa una foto o il link.", camHold: "Tieni il codice QR davanti alla fotocamera",
  paste: "Oppure incolla qui il link", bad: "Questo non è un set di Flashr.", sample: "Prova un esempio",
  rTitle: "Set per chiavetta", newest: "Flashr prende l'ultima versione di tutto dal proprio catalogo e la controlla.", gone1: "Non più nel catalogo, verrà saltato: {x}", ownR1: "Sulla chiavetta c'era anche 1 file personale. Aggiungi il tuo al passo 3.", ownRN: "Sulla chiavetta c'erano anche {n} file personali. Aggiungi i tuoi al passo 3.",
  fromMs: "da Microsoft", noMs: "Flashr non ha trovato {x} da Microsoft. Scegli Windows al passo 3.", total: "In tutto", need: "Chiavetta da almeno {n} GB", make: "Crea questa chiavetta", busy: "Flashr sta ancora creando una chiavetta. Riapri il set quando ha finito.", cancel: "Annulla", close: "Chiudi",
  pTitle: "Questo c'è sulla chiavetta", pHow: "Creala da te", p1: "Apri Flashr sul tuo PC", p2: "Scegli “Apri un set”", p3: "Mostra questo codice alla fotocamera o inviati il link", pBad: "Questo set non è leggibile.",
};
export const setTexts = (locale: string): SetTexts => ({ nl, de, fr, es, it } as Record<string, SetTexts>)[locale.slice(0, 2)] ?? en;
