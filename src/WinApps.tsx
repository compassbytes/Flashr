import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import logo from "./assets/brand/logo-deployer.svg";
import logoDark from "./assets/brand/logo-deployer-dark.svg";
import { programLogo } from "./logos";
import { READY, READY_CATS } from "./ready";
import { FY_STILL, Icon, Overlay, WinFields, useT, winErr, winSummary } from "./App";
import * as api from "./api";

/* Programma's: Flashr bouwt zelf pakketten van gewone installers en draait ze op een nieuwe pc na de installatie van Windows. */
const NAME = "Flashr-Deployer";
const en = {
  nav: NAME, title: NAME, sub: "Everything for a new Windows PC in one place: your settings and your programs.",
  t1: "Windows", t2: "Programs", t3: "On a stick", all: "Popular", allB: "Always the newest version, straight from the maker.", addIt: "Add", added: "Added", own: "Own installer", find: "Search {n} programs", allN: "All {n}", noHit: "Not found. Add it yourself with “Own installer”.", choice: "Your choice", choiceN: "{n} programs chosen", choice0: "Nothing chosen yet", showIt: "View", newest: "Newest version", everything: "All", noneYet: "Pick programs on the left, or add your own installer.", clear: "Clear all", catT: "Systems and tools", tabT: "Windows Applications", w1: "Answer the questions of Windows in advance", w1b: "Leave a field empty and Windows asks it itself. You always pick the disk on the PC.",
  next1: "Next: Windows", next2: "Next: on a stick", p1: "Put it on your sticks", p1b: "Works with Windows 10 and 11 (64-bit) on the stick. The Windows ISO itself is not changed.", putOn: "Put on the stick", upd: "Update", takeOff: "Take off", isOn: "On this stick", noStick: "No Flashr stick plugged in.", noSet: "Windows asks everything itself", noProg: "No programs", sum: "This goes along", busyS: "Writing…", wizT: "Use your Windows setup", wizOpen: "Change", add: "New package", see: "See what happens on the PC",
  nwT: "There is no Windows on {s} yet", nwB: "Flashr can download it from Microsoft now and link your settings and programs to it.", nwL: "Language", nwGo: "Download and link", nwOwn: "I have my own ISO", nwLater: "Without Windows for now", nwSize: "About 8 GB. You can keep using Flashr meanwhile.", nwGet: "Downloading {w} · {p}%", nwLink: "Linking your settings and programs…", nwNone: "No Windows on this stick yet", nwWait: "Ready. Links itself as soon as Windows is on this stick", nwLinked: "Linked to {f}",
  how: "How it works", h1: "Pick an installer", h1b: "The .exe or .msi you normally double-click.", h2: "Flashr makes a package", h2b: "It finds out how the program installs without questions.", h3: "It installs by itself", h3b: "Right after Windows, while you do something else.",
  list: "Your packages", listB: "They install from top to bottom.", none: "No packages yet. Start with “New package”.", up: "Up", down: "Down", del: "Remove", on: "On the stick", total: "{n} packages, {g}",
  look: "This is what you see on the PC",
  copy: "Copy everything to the PC first, so the stick can come out sooner", reboot: "Restart at the end if a program asks for it", again3: "If a program fails, Flashr tries it 3 more times. After that it carries on with the rest.",
  b1: "Installer", b2: "Look", b3: "Try", b4: "Done", back: "Back", next: "Next", cancel: "Cancel", save: "Save package",
  drop: "Drag an installer here", dropB: "or click one of these examples", psadt: "I already have a PSADT package", psadtB: "Folder with Invoke-AppDeployToolkit.exe",
  scan: "Flashr looks at {f}", s1: "Which kind of installer is it?", s2: "What is the program called?", s3: "How does it install without questions?", s4: "Does it need a restart?", no: "No", yes: "Yes, at the end",
  known: "Flashr knows this kind. You don't have to fill in anything.", unknown: "Flashr doesn't know this one. Pick what the maker writes, or try them one by one.", unk: "Unknown", choose: "Choose an option", isPs: "This package brings its own instructions. Flashr runs it as it is.",
  tryT: "Try it on this PC", tryB: "This really installs the program here, exactly as it will go later. You can skip this.", tryGo: "Try it now", trying: "Installing without questions…", tryOk: "It worked. Flashr saw this appear and checks for it later:", tryBad: "The installer kept asking questions. Go back and choose another option.", skip: "Skip",
  name: "Name", ver: "Version", inside: "What is in the package?", in1: "the installer itself", in2: "name, version, options and what to check afterwards", in3: "the logo in the window", doneT: "Your package is ready", doneB: "It goes along with every stick you tailor Windows on.",
  s1w: "Windows is being installed", s1b: "With the answers you gave in advance", s2w: "First sign-in", s2b: "Flashr starts your programs by itself", s3w: "Done", s3b: "The PC is ready to use",
  wait: "Waiting", run: "Installing", okR: "Done, wants a restart", fail: "Failed", failB: "One program did not work, not even after 3 more tries. The rest is installed. The reason is in the log.", retry: "Try {n} of 3", retryB: "That did not work, so I'm trying again.", copying: "Copying programs to the PC…", out: "The stick may come out.", restart: "The PC restarts one more time.",
  later: "Later", nowRe: "Restart now", start: "Get started", almost: "Almost everything is ready", packing: "Packing the bags", hello: "Hi, I'm Flashy", helloB: "I'll put your programs on this PC. You don't have to do anything.", again: "Play again", close: "Close", withFail: "Let one fail", inst: "Installing programs", busy: "Please leave the PC on. You can already look around.", doneNow: "Everything is ready. You can start.", of: "{a} of {b}",
};
const nl: typeof en = {
  nav: NAME, title: NAME, sub: "Alles voor een nieuwe Windows-pc bij elkaar: je instellingen en je programma's.",
  t1: "Windows", t2: "Programma's", t3: "Op een stick", all: "Populair", allB: "Altijd de nieuwste versie, rechtstreeks van de maker.", addIt: "Toevoegen", added: "Toegevoegd", own: "Eigen installer", find: "Zoek in {n} programma's", allN: "Alle {n}", noHit: "Niet gevonden. Voeg hem zelf toe met “Eigen installer”.", choice: "Je keuze", choiceN: "{n} programma's gekozen", choice0: "Nog niets gekozen", showIt: "Bekijken", newest: "Nieuwste versie", everything: "Alles", noneYet: "Kies links programma's, of voeg een eigen installer toe.", clear: "Alles wissen", catT: "Systemen en tools", tabT: "Windows Applications", w1: "Beantwoord de vragen van Windows vooraf", w1b: "Laat je iets leeg, dan vraagt Windows het zelf. De schijf kies je altijd op de pc.",
  next1: "Verder: Windows", next2: "Verder: op een stick", p1: "Zet het op je sticks", p1b: "Werkt met Windows 10 en 11 (64-bit) op de stick. De Windows-ISO zelf verandert niet.", putOn: "Op de stick zetten", upd: "Bijwerken", takeOff: "Eraf halen", isOn: "Staat op deze stick", noStick: "Geen Flashr-stick aangesloten.", noSet: "Windows vraagt alles zelf", noProg: "Geen programma's", sum: "Dit gaat mee", busyS: "Schrijven…", wizT: "Je Windows-instellingen gebruiken", wizOpen: "Aanpassen", add: "Nieuw pakket", see: "Bekijk wat er op de pc gebeurt",
  nwT: "Er staat nog geen Windows op {s}", nwB: "Flashr kan het nu bij Microsoft downloaden en daarna je instellingen en programma's eraan koppelen.", nwL: "Taal", nwGo: "Downloaden en koppelen", nwOwn: "Ik heb zelf een ISO", nwLater: "Nu even zonder Windows", nwSize: "Ongeveer 8 GB. Je kunt Flashr intussen gewoon gebruiken.", nwGet: "{w} downloaden · {p}%", nwLink: "Je instellingen en programma's koppelen…", nwNone: "Nog geen Windows op deze stick", nwWait: "Staat klaar. Koppelt vanzelf zodra er Windows op deze stick staat", nwLinked: "Gekoppeld aan {f}",
  how: "Zo werkt het", h1: "Kies een installer", h1b: "De .exe of .msi waar je normaal op dubbelklikt.", h2: "Flashr maakt er een pakket van", h2b: "Het zoekt uit hoe het programma zonder vragen installeert.", h3: "Het installeert vanzelf", h3b: "Meteen na Windows, terwijl jij iets anders doet.",
  list: "Je pakketten", listB: "Ze installeren van boven naar beneden.", none: "Nog geen pakketten. Begin met “Nieuw pakket”.", up: "Omhoog", down: "Omlaag", del: "Verwijderen", on: "Op de stick", total: "{n} pakketten, {g}",
  look: "Dit zie je op de pc",
  copy: "Alles eerst naar de pc kopiëren, dan mag de stick er eerder uit", reboot: "Aan het eind herstarten als een programma daarom vraagt", again3: "Mislukt een programma, dan probeert Flashr het nog 3 keer. Daarna gaat het gewoon door met de rest.",
  b1: "Installer", b2: "Bekijken", b3: "Proberen", b4: "Klaar", back: "Terug", next: "Verder", cancel: "Annuleren", save: "Pakket bewaren",
  drop: "Sleep een installer hierheen", dropB: "of klik op een van deze voorbeelden", psadt: "Ik heb al een PSADT-pakket", psadtB: "Map met Invoke-AppDeployToolkit.exe",
  scan: "Flashr bekijkt {f}", s1: "Wat voor installer is het?", s2: "Hoe heet het programma?", s3: "Hoe installeert het zonder vragen?", s4: "Moet de pc herstarten?", no: "Nee", yes: "Ja, aan het eind",
  known: "Flashr kent deze soort. Je hoeft niets in te vullen.", unknown: "Deze kent Flashr niet. Kies wat de maker opgeeft, of probeer ze één voor één.", unk: "Onbekend", choose: "Kies een optie", isPs: "Dit pakket heeft zijn eigen instructies. Flashr draait het zoals het is.",
  tryT: "Probeer het op deze pc", tryB: "Dit installeert het programma hier echt, precies zoals het straks gaat. Je mag dit overslaan.", tryGo: "Nu proberen", trying: "Installeren zonder vragen…", tryOk: "Het werkt. Dit zag Flashr verschijnen, daar kijkt het straks naar:", tryBad: "De installer bleef vragen stellen. Ga terug en kies een andere optie.", skip: "Overslaan",
  name: "Naam", ver: "Versie", inside: "Wat zit er in het pakket?", in1: "de installer zelf", in2: "naam, versie, opties en wat er na afloop moet staan", in3: "het logo in het venster", doneT: "Je pakket is klaar", doneB: "Het gaat mee op elke stick waarop je Windows op maat gebruikt.",
  s1w: "Windows wordt geïnstalleerd", s1b: "Met de antwoorden die je vooraf gaf", s2w: "Eerste aanmelding", s2b: "Flashr start je programma's vanzelf", s3w: "Klaar", s3b: "De pc is klaar voor gebruik",
  wait: "Wacht", run: "Installeren", okR: "Klaar, wil herstarten", fail: "Mislukt", failB: "Eén programma lukte niet, ook niet na 3 nieuwe pogingen. De rest staat erop. De reden staat in het logboek.", retry: "Poging {n} van 3", retryB: "Dat lukte niet, ik probeer het opnieuw.", copying: "Programma's naar de pc kopiëren…", out: "De stick mag eruit.", restart: "De pc herstart nog één keer.",
  later: "Later", nowRe: "Nu herstarten", start: "Aan de slag", almost: "Bijna alles staat klaar", packing: "Even alles inladen", hello: "Hoi, ik ben Flashy", helloB: "Ik zet je programma's op deze pc. Jij hoeft niets te doen.", again: "Opnieuw afspelen", close: "Sluiten", withFail: "Laat er een mislukken", inst: "Programma's installeren", busy: "Laat de pc aan staan. Je mag alvast rondkijken.", doneNow: "Alles staat klaar. Je kunt beginnen.", of: "{a} van {b}",
};
export const useW = () => (useT().locale.startsWith("nl") ? nl : en);

type Prog = api.Pack;
type State = api.Deploy;
const TRY = ["/S", "/quiet /norestart", "/VERYSILENT /NORESTART", "/s"];
let state: State = api.isDemo ? { ...api.DEPLOY_EMPTY, list: [ready("Google.Chrome"), ready("7zip.7zip"), ready("VideoLAN.VLC")] } : api.DEPLOY_EMPTY;
/** Kant-en-klaar programma uit de lijst van Microsoft; de bestanden komen pas als het naar een stick gaat. */
function ready(id: string): Prog { const a = READY.find((x) => x.id === id)!; return { id, name: a.name, version: "", file: "", kind: "winget", args: "", found: "", bytes: 0, restart: false, off: false }; }
const subs = new Set<() => void>();
const put = (p: Partial<State>) => { state = { ...state, ...p }; void api.deploySave(state); subs.forEach((f) => f()); };
const useStore = () => useSyncExternalStore((f) => { subs.add(f); return () => { subs.delete(f); }; }, () => state);
const size = (b: number, loc: string) => { const mb = Math.max(1, Math.round(b / 1048576)); return mb >= 1000 ? `${(mb / 1000).toLocaleString(loc, { maximumFractionDigits: 1 })} GB` : `${mb} MB`; };
export const winAppsLine = () => state.list.filter((p) => !p.off).map((p) => p.name).join(", ");

export const useSetup = useStore;

/** Eerst programma's kiezen, dan Windows, dan op een stick; een tab in de Catalogus. */
export function ProgramsPage() {
  const w = useW(); const [tab, setTab] = useState(0);
  return <div className="wa-in-cat wa-page">
    <div className="wa-topbar"><div className="seg nb-tabs">{[w.t2, w.t1, w.t3].map((x, i) => <button key={x} className={tab === i ? "on" : ""} onClick={() => setTab(i)}>{i + 1}. {x}</button>)}</div>
      <span className="wa-brand"><img className="on-light" src={logo} alt={NAME} /><img className="on-dark" src={logoDark} alt={NAME} /></span></div>
    {tab === 0 ? <Programs next={() => setTab(1)} /> : tab === 1 ? <WindowsTab next={() => setTab(2)} /> : <StickTab />}
  </div>;
}

/** Winkel met kant-en-klare programma's. */
function Store({ add }: { add: () => void }) {
  const w = useW(); const nl = useT().locale.startsWith("nl"); const s = useStore();
  const [cat, setCat] = useState("all"); const [q, setQ] = useState("");
  const n = q.trim().toLowerCase();
  const hits = READY.filter((a) => (n || cat === "all" || a.cat === cat) && (!n || `${a.name} ${a.nl} ${a.en} ${a.id}`.toLowerCase().includes(n)));
  // Wat met de zoekletters begint staat bovenaan
  if (n) hits.sort((a, b) => Number(b.name.toLowerCase().startsWith(n)) - Number(a.name.toLowerCase().startsWith(n)));
  const flip = (id: string) => put({ list: s.list.some((p) => p.id === id) ? s.list.filter((p) => p.id !== id) : [...s.list, ready(id)] });
  const card = (a: (typeof READY)[number]) => { const on = s.list.some((p) => p.id === a.id); return <button key={a.id} className={"wa-app" + (on ? " on" : "")} aria-pressed={on} title={a.id} onClick={() => flip(a.id)}>
    <Tile id={a.id} name={a.name} cat={a.cat} /><span><b>{a.name}</b><small>{nl ? a.nl : a.en}</small></span><em aria-hidden><Icon name={on ? "check" : "plus"} /></em></button>; };
  return <section className="wa-store">
    <div className="wa-find"><label className="search"><Icon name="search" /><input value={q} onChange={(e) => setQ(e.target.value)} placeholder={w.find.replace("{n}", String(READY.length))} /></label><button className="btn" onClick={add}><Icon name="plus" /> {w.own}</button></div>
    <div className="wa-cats">{[{ id: "all", nl: w.everything, en: w.everything }, ...READY_CATS].map((c) => <button key={c.id} className={"chip-btn" + (!n && cat === c.id ? " on" : "")} onClick={() => { setCat(c.id); setQ(""); }}>{nl ? c.nl : c.en}</button>)}</div>
    {!hits.length && <p className="muted">{w.noHit}</p>}
    {!n && cat === "all" ? READY_CATS.map((c) => { const l = READY.filter((a) => a.cat === c.id); return <section key={c.id} className="wa-group"><h3>{nl ? c.nl : c.en}<button onClick={() => setCat(c.id)}>{w.allN.replace("{n}", String(l.length))} <Icon name="chevR" /></button></h3><div className="wa-apps">{l.slice(0, 8).map(card)}</div></section>; }) : <div className="wa-apps">{hits.map(card)}</div>}
  </section>;
}

function WindowsTab({ next }: { next: () => void }) {
  const w = useW(); const t = useT(); const s = useStore(); const bad = api.winCheck(s.win);
  return <><section className="card wa-win0"><div><strong>{w.w1}</strong><p className="muted small">{w.w1b}</p></div>
    <WinFields s={s.win} set={(p) => put({ win: { ...s.win, ...p } })} />
    {bad && <p className="warn">{winErr(t, bad)}</p>}</section>
    <div className="wa-next"><button className="btn primary" disabled={!!bad} onClick={next}>{w.next2} <Icon name="arrow" /></button></div></>;
}

/** Teksten voor het venster op de nieuwe pc, in de taal van de app. */
export const helperTexts = (w: typeof en): api.DeployTexts => Object.fromEntries((["inst", "hello", "helloB", "packing", "copying", "busy", "run", "retry", "retryB", "fail", "failB", "okR", "s3w", "almost", "doneNow", "restart", "later", "nowRe", "start", "of", "out"] as const).map((k) => [k, w[k]]));

/** Afronden zonder Windows op de stick: Windows 10 of 11 bij Microsoft halen, een eigen ISO, of later. */
function NoWindows({ disk, onClose, onLater, onGet }: { disk: api.UsbDisk; onClose: () => void; onLater: () => void; onGet: (d: api.UsbDisk, get: (onP: (p: number) => void) => Promise<unknown>, name: string) => void }) {
  const w = useW(); const [prod, setProd] = useState("win11"); const [data, setData] = useState<api.WinLangs | null>(null); const [sku, setSku] = useState(""); const [err, setErr] = useState("");
  useEffect(() => {
    let live = true; setData(null); setErr("");
    api.winLanguages(prod).then((d) => { if (!live) return; setData(d);
      const want = ({ nl: "Dutch", de: "German", fr: "French", es: "Spanish", it: "Italian" } as Record<string, string>)[document.documentElement.lang] ?? "English International";
      setSku((d.langs.find((l) => l.language === want) ?? d.langs.find((l) => l.language.startsWith("English")) ?? d.langs[0]).id); }).catch((e) => live && setErr(String(e)));
    return () => { live = false; };
  }, [prod]);
  const name = prod === "win11" ? "Windows 11" : "Windows 10";
  return <Overlay><div className="sheet-back center" onClick={onClose}><div className="dialog wa-nowin" role="dialog" aria-label={w.nwGo} onClick={(e) => e.stopPropagation()}>
    <h2>{w.nwT.replace("{s}", disk.name)}</h2><p className="muted">{w.nwB}</p>
    <div className="wa-prods">{["win11", "win10"].map((k) => <button key={k} className={prod === k ? "on" : ""} aria-pressed={prod === k} onClick={() => setProd(k)}><Icon name="windows" /><b>{k === "win11" ? "Windows 11" : "Windows 10"}</b>{prod === k && <Icon name="check" />}</button>)}</div>
    {err ? <p className="warn">{err}</p> : <label className="wa-lang"><b>{w.nwL}</b><select className="text-in" value={sku} disabled={!data} onChange={(e) => setSku(e.target.value)}>{data ? data.langs.map((l) => <option key={l.id} value={l.id}>{l.label}</option>) : <option>…</option>}</select></label>}
    <p className="muted small">{w.nwSize}</p>
    <button className="btn primary big" disabled={!data || !sku} onClick={() => data && onGet(disk, (on) => api.winDownload(disk.id, prod, data.session, sku, on), name)}><Icon name="download" /> {w.nwGo}</button>
    <div className="wa-alt"><button className="btn small" onClick={() => onGet(disk, (on) => api.winDownload(disk.id, prod, "own", "", on), "ISO")}>{w.nwOwn}</button><button className="btn small" onClick={onLater}>{w.nwLater}</button><button className="btn small ghost" onClick={onClose}>{w.cancel}</button></div>
  </div></div></Overlay>;
}

function StickTab() {
  const w = useW(); const t = useT(); const s = useStore(); const texts = helperTexts(w);
  const [disks, setDisks] = useState<api.UsbDisk[] | null>(null); const [busy, setBusy] = useState<{ id: string; p: number; name: string } | null>(null);
  const [has, setHas] = useState<Record<string, string>>({}); const [isos, setIsos] = useState<Record<string, string[]>>({}); const [ask, setAsk] = useState<api.UsbDisk | null>(null); const [error, setError] = useState("");
  const look = (l: api.UsbDisk[]) => Promise.all(l.map(async (d) => [d.id, await api.deployStatus(d.id, texts).catch(() => "")] as const)).then((x) => setHas(Object.fromEntries(x)));
  const readIsos = (l: api.UsbDisk[]) => Promise.all(l.map(async (d) => [d.id, (await api.ownFiles(d.id).catch(() => [])).filter((f) => api.winIso(f.split(/[\\/]/).pop() ?? f))] as const)).then((x) => setIsos(Object.fromEntries(x)));
  useEffect(() => { api.listDisks().then((d) => { const l = d.filter((x) => x.hasEngine); setDisks(l); return Promise.all([look(l), readIsos(l)]); }).catch(() => setDisks([])); }, []);
  const win = winSummary(t, api.winTrim(s.win)); const go = s.list.filter((p) => !p.off); const bad = api.winCheck(s.win);
  const write = async (id: string, on: boolean, label = "") => { setError(""); setBusy({ id, p: 0, name: label }); try { await api.deployPut(id, on, texts, (p, name) => setBusy({ id, p, name: label || name })); } catch (e) { setError(String(e)); } await look(disks ?? []); setBusy(null); };
  // Geen Windows op de stick: eerst downloaden (of een eigen ISO), daarna pas koppelen
  const put = (d: api.UsbDisk) => isos[d.id]?.length ? write(d.id, true) : setAsk(d);
  const fetchWin = async (d: api.UsbDisk, get: (onP: (p: number) => void) => Promise<unknown>, name: string) => {
    setAsk(null); setError(""); const on = (p: number) => setBusy({ id: d.id, p, name: w.nwGet.replace("{w}", name).replace("{p}", String(Math.round(p * 100))) }); on(0);
    try { await get(on); await readIsos(disks ?? []); } catch (e) { setError(String(e)); setBusy(null); return; }
    await write(d.id, true, w.nwLink);
  };
  return <div className="wa-cols">{ask && <NoWindows disk={ask} onClose={() => setAsk(null)} onLater={() => { const d = ask; setAsk(null); write(d.id, true); }} onGet={fetchWin} />}<section className="card"><div><strong>{w.p1}</strong><p className="muted small">{w.p1b}</p></div>
    {disks && !disks.length && <p className="muted">{w.noStick}</p>}
    <ol className="wa-list wa-sticks">{disks?.map((d) => { const on = has[d.id], b = busy?.id === d.id ? busy : null; return <li key={d.id}><i><Icon name="usb" /></i><div><b>{d.name}</b><span className="muted small">{b ? b.name || w.busyS : on ? (isos[d.id]?.length ? w.nwLinked.replace("{f}", isos[d.id].map((f) => f.split(/[\\/]/).pop()).join(", ")) : w.nwWait) : isos[d.id]?.length ? isos[d.id].map((f) => f.split(/[\\/]/).pop()).join(", ") : w.nwNone}</span>{b && <span className="fd-bar"><u style={{ width: `${b.p * 100}%` }} /></span>}</div>
      {on && !b && <button className="btn small" disabled={!!busy} onClick={() => write(d.id, false)}>{w.takeOff}</button>}
      {on && !b && !isos[d.id]?.length && <button className="btn small primary" disabled={!!busy} onClick={() => setAsk(d)}>{w.nwGo}</button>}
      {on !== "same" && !b && !(on && !isos[d.id]?.length) && <button className="btn small primary" disabled={!!busy || !!bad || (!win && !go.length)} onClick={() => put(d)}>{on ? w.upd : w.putOn}</button>}</li>; })}</ol>
    {bad && <p className="warn">{winErr(t, bad)}</p>}{error && <p className="warn">{error}</p>}</section>
    <section className="card"><strong>{w.sum}</strong><dl className="wa-sum"><div><dt><Icon name="monitor" /> {w.t2}</dt><dd>{go.map((p) => p.name).join(" · ") || w.noProg}</dd></div><div><dt><Icon name="windows" /> {w.t1}</dt><dd>{win || w.noSet}</dd></div></dl></section></div>;
}

/** In de wizard alleen aan of uit, aanpassen doe je op de eigen pagina. */
export function WizSetup() {
  const w = useW(); const t = useT(); const s = useStore();
  const line = [winSummary(t, api.winTrim(s.win)), s.list.some((p) => !p.off) ? winAppsLine() : ""].filter(Boolean).join(" · ");
  return <div className="card wa-wiz"><label className="check"><input type="checkbox" checked={s.useWin} onChange={(e) => put({ useWin: e.target.checked })} /><span><b>{w.wizT}</b><br /><span className="muted small">{line || w.noSet}</span></span></label><button className="btn" onClick={() => window.dispatchEvent(new Event("flashr-programs"))}>{w.wizOpen}</button></div>;
}

function Programs({ next }: { next: () => void }) {
  const w = useW(); const s = useStore();
  const [make, setMake] = useState(false); const [show, setShow] = useState(false); const [open, setOpen] = useState(false);
  const n = s.list.filter((p) => !p.off).length;
  const choice = <Choice show={() => setShow(true)} />;
  return <>
    <Store add={() => setMake(true)} />
    <div className="store-foot wa-foot"><span className="wa-pile">{s.list.slice(-5).map((p) => <Ic key={p.id} p={p} />)}</span><div className="grow"><strong>{n ? w.choiceN.replace("{n}", String(n)) : w.choice0}</strong></div>{n > 0 && <button className="btn" onClick={() => setOpen(true)}>{w.showIt}</button>}<button className="btn primary" onClick={next}>{w.next1} <Icon name="arrow" /></button></div>
    {open && <Overlay><div className="sheet-back center" onClick={() => setOpen(false)}><div className="dialog wa-maker" role="dialog" aria-label={w.choice} onClick={(e) => e.stopPropagation()}>{choice}<div className="dialog-actions"><button className="btn primary" onClick={() => setOpen(false)}>{w.close}</button></div></div></div></Overlay>}
    {make && <Maker onClose={() => setMake(false)} />}
    {show && <Play onClose={() => setShow(false)} />}
  </>;
}

const Tile = ({ id, name, cat }: { id: string; name: string; cat: string }) => { const l = programLogo(id); return l ? <i className="wa-ic logo"><s style={l} /></i> : <i className={"wa-ic c-" + cat}>{name[0]}</i>; };
const Ic = ({ p }: { p: Prog }) => <Tile id={p.id} name={p.name} cat={READY.find((a) => a.id === p.id)?.cat ?? "own"} />;

/** Wat er meegaat, in volgorde. */
function Choice({ show }: { show: () => void }) {
  const w = useW(); const loc = useT().locale; const s = useStore();
  const move = (i: number, d: number) => { const l = [...s.list]; [l[i], l[i + d]] = [l[i + d], l[i]]; put({ list: l }); };
  return <section className="card wa-choice"><div className="wa-ctop"><div><strong>{w.choice}</strong><p className="muted small">{s.list.length ? w.listB : w.noneYet}</p></div>{s.list.length > 0 && <button className="btn small" onClick={() => put({ list: [] })}>{w.clear}</button>}</div>
    <ol className="wa-list">{s.list.map((p, i) => <li key={p.id}><Ic p={p} /><div><b>{p.name}</b><span className="muted small">{p.kind === "winget" ? w.newest : [p.version, size(p.bytes, loc), p.kind || "EXE"].filter(Boolean).join(" · ")}</span></div>
      <button className="wa-b up" aria-label={w.up} title={w.up} disabled={!i} onClick={() => move(i, -1)}><Icon name="chevron" /></button>
      <button className="wa-b" aria-label={w.down} title={w.down} disabled={i === s.list.length - 1} onClick={() => move(i, 1)}><Icon name="chevron" /></button>
      <button className="wa-b x" aria-label={w.del} title={w.del} onClick={() => put({ list: s.list.filter((q) => q.id !== p.id) })}><Icon name="close" /></button></li>)}</ol>
    {s.list.length > 0 && <><div className="wa-opts">{(["copy", "reboot"] as const).map((k) => <label key={k} className="check"><input type="checkbox" checked={s[k]} onChange={(e) => put({ [k]: e.target.checked })} /><span>{w[k]}</span></label>)}<p className="muted small">{w.again3}</p></div>
      <button className="btn wa-seeb" onClick={show}><Icon name="play" /> {w.see}</button></>}
  </section>;
}

/** Hulp die in vier stappen een pakket bouwt. */
function Maker({ onClose }: { onClose: () => void }) {
  const w = useW(); const s = useStore();
  const [step, setStep] = useState(0); const [p, setP] = useState<Prog | null>(null); const [seen, setSeen] = useState(0);
  const [test, setTest] = useState<"" | "busy" | "ok" | "bad">("");
  useEffect(() => { if (step !== 1) return; setSeen(0); const id = setInterval(() => setSeen((n) => n + 1), 550); return () => clearInterval(id); }, [step, p?.id]);
  useEffect(() => { if (test !== "busy") return; const id = setTimeout(() => setTest(p!.id.startsWith("book") && p!.args !== TRY[1] ? "bad" : "ok"), 2600); return () => clearTimeout(id); }, [test, p]);
  const pick = (x: Prog) => { setP({ ...x }); setTest(""); setStep(1); };
  const ps = p?.kind === "PSADT"; const unknown = !!p && !p.kind;
  const PSADT = api.DEMO_PACKS[4]; const free = api.DEMO_PACKS.filter((x) => !s.list.some((q) => q.id === x.id));
  const rows = p ? [[w.s1, p.kind === "PSADT" ? "PSADT" : p.kind || w.unk], [w.s2, `${p.name} ${p.version}`], [w.s3, ps ? "✓" : p.args || w.choose], [w.s4, p.restart ? w.yes : w.no]] : [];
  return <Overlay><div className="sheet-back center" onClick={onClose}><div className="dialog wa-maker" role="dialog" aria-label={w.add} onClick={(e) => e.stopPropagation()}>
    <ol className="wa-steps four">{[w.b1, w.b2, w.b3, w.b4].map((a, i) => <li key={a} className={i < step ? "done" : i === step ? "now" : ""}><i>{i < step ? <Icon name="check" /> : i + 1}</i><b>{a}</b></li>)}</ol>
    <div className="wa-stage">
      {step === 0 && <><div className="wa-drop"><Icon name="download" /><b>{w.drop}</b><span className="muted small">{w.dropB}</span>
        <div className="wa-files">{free.filter((x) => x.kind !== "PSADT").map((x) => <button key={x.id} className="btn" onClick={() => pick(x)}>{x.file}</button>)}</div></div>
        {free.some((x) => x.kind === "PSADT") && <button className="wa-ps" onClick={() => pick(PSADT)}><Icon name="folder" /><span><b>{w.psadt}</b><span className="muted small">{w.psadtB}</span></span></button>}</>}
      {step === 1 && p && <><strong>{w.scan.replace("{f}", p.file)}</strong>
        <dl className="wa-scan">{rows.map(([a, b], i) => <div key={a} className={seen > i ? "in" : ""}><dt>{a}</dt><dd>{seen > i ? b : "…"}</dd></div>)}</dl>
        {seen > 3 && (unknown ? <div className="wa-try"><span className="small">{w.unknown}</span><div className="wa-files">{TRY.map((a) => <button key={a} className={"chip-btn" + (p.args === a ? " on" : "")} onClick={() => { setP({ ...p, args: a }); setTest(""); }}>{a}</button>)}</div><input className="text-in" aria-label={w.s3} value={p.args} placeholder={w.choose} onChange={(e) => { setP({ ...p, args: e.target.value }); setTest(""); }} /></div>
          : <p className="wa-good"><Icon name="check" /> {ps ? w.isPs : w.known}</p>)}</>}
      {step === 2 && p && <><strong>{w.tryT}</strong><p className="muted">{w.tryB}</p>
        <div className={"wa-testbox " + test}>{test === "" ? <button className="btn primary" onClick={() => setTest("busy")}><Icon name="play" /> {w.tryGo}</button>
          : test === "busy" ? <><b>{w.trying}</b><div className="wa-bar run"><u /></div></> : test === "ok" ? <><b><Icon name="check" /> {w.tryOk}</b>{p.found && <code>{p.found}</code>}</> : <b>{w.tryBad}</b>}</div></>}
      {step === 3 && p && <><strong>{w.doneT}</strong><p className="muted">{w.doneB}</p>
        <div className="wa-form"><label><span className="small strong">{w.name}</span><input className="text-in" value={p.name} onChange={(e) => setP({ ...p, name: e.target.value })} /></label><label><span className="small strong">{w.ver}</span><input className="text-in" value={p.version} onChange={(e) => setP({ ...p, version: e.target.value })} /></label></div>
        <details className="wa-in"><summary>{w.inside}</summary><dl><div><dt>{p.file}</dt><dd>{w.in1}</dd></div><div><dt>pakket.json</dt><dd>{w.in2}</dd></div><div><dt>logo.png</dt><dd>{w.in3}</dd></div></dl></details></>}
    </div>
    <div className="dialog-actions"><button className="btn" onClick={() => (step ? setStep(step - 1) : onClose())}>{step ? w.back : w.cancel}</button>
      {step === 1 && <button className="btn primary" disabled={seen < 4 || (unknown && !p!.args.trim())} onClick={() => setStep(2)}>{w.next}</button>}
      {step === 2 && <button className={"btn" + (test === "ok" ? " primary" : "")} disabled={test === "busy" || test === "bad"} onClick={() => setStep(3)}>{test === "ok" ? w.next : w.skip}</button>}
      {step === 3 && <button className="btn primary" disabled={!p!.name.trim()} onClick={() => { put({ list: [...s.list, p!] }); onClose(); }}>{w.save}</button>}</div>
  </div></div></Overlay>;
}

/** Het venster zoals het op de pc staat: Flashy brengt elk programma naar de pc. */
function Panel({ at, bad, note, copy, reboot }: { at: (i: number) => number; bad: number; note?: string; copy?: string; reboot?: boolean }) {
  const w = useW(); const s = useStore(); const packs = s.list.filter((p) => !p.off);
  const n = packs.length, broke = (i: number) => i === bad && at(i) >= 1, again = bad >= 0 && at(bad) > 0 && at(bad) < 1 ? Math.floor(at(bad) * 4) : 0;
  const over = n > 0 && at(n - 1) >= 1, now = packs.findIndex((_, i) => i < n && at(i) >= 0 && at(i) < 1);
  const good = packs.filter((_, i) => i < n && at(i) >= 1 && i !== bad).length, failed = bad >= 0 && broke(bad);
  const part = packs.reduce((a, _, i) => a + (i < n ? Math.max(0, Math.min(1, at(i))) : 0), 0) / packs.length;
  // Hooguit drie regels: het programma dat nu loopt en die eromheen; aan het eind wat mislukte
  const from = Math.max(0, Math.min((over ? (failed ? bad : packs.length) : now < 0 ? 0 : now) - 1, packs.length - 3));
  const cur = packs[now], title = over ? (failed ? w.almost : w.s3w) : copy ? w.packing : cur ? cur.name : w.hello;
  const line = copy ?? (over ? note ?? w.doneNow : cur ? (again && now === bad ? w.retryB : w.busy) : w.helloB);
  return <div className={"fd" + (over ? " over" : "")} role="img" aria-label={`${NAME}: ${title}`}>
    <div className="fd-tab"><img src={logo} alt={NAME} /></div><i className="fd-min" />
    <div className="fd-body">
      <div className="fd-scene">
        <i className="fd-sq a" /><i className="fd-sq b" /><i className="fd-sq c" /><i className="fd-sq d" />
        <div className="fd-hero"><img alt="" src={FY_STILL[`./assets/flashy/${over ? (failed ? "think" : "cheer") : again && at(bad) * 4 % 1 < 0.35 ? "sad" : now < 0 && !copy ? "wave" : "happy"}.webp`]} /></div>
        {(cur || copy) && !over && [0, 1, 2].map((k) => <span key={k} className="fd-fly" style={{ animationDelay: `${-k * 0.6}s` }}>{copy ? <Icon name="folder" /> : cur.name[0]}</span>)}
        <div className="fd-pc"><div className="fd-screen">{over && !failed ? <Icon name="check" /> : packs.slice(0, 8).map((p, i) => <u key={p.id} className={broke(i) ? "bad" : i < n && at(i) >= 1 ? "in" : ""}>{p.name[0]}</u>)}</div><i /></div>
      </div>
      <div className="fd-text"><b>{title}</b><p>{line}</p></div>
      <ol className="fd-list">{packs.map((p, i) => { if (packs.length > 3 && (i < from || i >= from + 3)) return null; const q = i < n ? at(i) : -1; const f = broke(i), d = q >= 1 && !f;
        return <li key={p.id} className={f ? "bad" : d ? "ok" : i === now ? "on" : ""}><i>{f ? "!" : d ? <Icon name="check" /> : programLogo(p.id) ? <s style={programLogo(p.id)} /> : p.name[0]}</i><span>{p.name}</span><em>{f ? w.fail : d ? (p.restart ? w.okR : "") : i === now ? (again && i === bad ? w.retry.replace("{n}", String(again)) : w.run) : ""}</em></li>; })}</ol>
      <div className="fd-foot">{over ? <><span className="grow">{reboot ? w.restart : ""}</span>{reboot && <span className="fd-btn alt">{w.later}</span>}<span className="fd-btn">{reboot ? w.nowRe : w.start}</span></>
        : <><div className="fd-bar"><u style={{ width: `${Math.max(3, part * 100)}%` }} /></div><em>{w.of.replace("{a}", String(good)).replace("{b}", String(packs.length))}</em></>}</div>
      {!over && note && <p className="fd-note"><Icon name="usb" /> {note}</p>}
    </div>
  </div>;
}

/** Laat zien hoe het op de pc gaat. */
function Play({ onClose }: { onClose: () => void }) {
  const w = useW(); const s = useStore();
  const [fail, setFail] = useState(false); const [t, setT] = useState(0); const [run, setRun] = useState(0);
  const from = useRef(0);
  useEffect(() => { from.current = performance.now(); setT(0); const id = setInterval(() => setT((performance.now() - from.current) / 1000), 80); return () => clearInterval(id); }, [run, fail]);
  const packs = s.list.filter((p) => !p.off);
  const bad = fail ? Math.min(1, packs.length - 1) : -1;
  const A = 3.2, H = 2.4, C = s.copy ? 2.4 : 0, step = 2.8;
  const end = A + H + C + (packs.length + (fail ? 2 : 0)) * step;
  const reboot = s.reboot && packs.some((p, i) => i !== bad && p.restart);
  const phase = t < A ? 0 : t < end + 0.6 ? 1 : 2;
  const at = (i: number) => (t - A - H - C - (i + (fail && i > bad ? 2 : 0)) * step) / (step * (i === bad ? 3 : 1));
  const note = t > end ? (fail ? w.failB : undefined) : s.copy && t > A + H + C && t < A + H + 2.6 + C ? w.out : undefined;
  return <Overlay><div className="sheet-back center" onClick={onClose}><div className="dialog wa-play" onClick={(e) => e.stopPropagation()}>
    <ol className="wa-steps">{[[w.s1w, w.s1b], [w.s2w, w.s2b], [w.s3w, w.s3b]].map(([a, b], i) => <li key={a} className={i < phase || phase === 2 ? "done" : i === phase ? "now" : ""}><i>{i < phase || phase === 2 ? <Icon name="check" /> : i + 1}</i><div><b>{a}</b><span className="muted small">{b}</span></div></li>)}</ol>
    <div className={"wa-pc p" + phase }>
      {phase === 0 && <div className="wa-setup"><Icon name="windows" /><b>{Math.min(100, Math.round((t / A) * 100))}%</b></div>}
      {phase > 0 && <><div className="wa-icons"><i><Icon name="folder" /></i><i><Icon name="globe" /></i></div>
        <Panel at={at} bad={bad} copy={s.copy && t > A + H && t < A + H + C ? w.copying : undefined} note={note} reboot={reboot} />
        <div className="wa-task"><Icon name="windows" /><Icon name="search" /><Icon name="folder" /></div></>}
    </div>
    <div className="dialog-actions wa-act"><label className="check"><input type="checkbox" checked={fail} onChange={(e) => setFail(e.target.checked)} /><span>{w.withFail}</span></label><span className="grow" />
      <button className="btn" onClick={() => setRun(run + 1)}>{w.again}</button><button className="btn primary" onClick={onClose}>{w.close}</button></div>
  </div></div></Overlay>;
}
