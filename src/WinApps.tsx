import { useEffect, useRef, useState, useSyncExternalStore, type ReactNode } from "react";
import logo from "./assets/brand/logo-deployer.svg";
import logoDark from "./assets/brand/logo-deployer-dark.svg";
import { programLogo, programLogos } from "./logos";
import { READY, READY_CATS } from "./ready";
import { NAME, catName, winTexts, type Texts } from "./winTexts";
import { FY_STILL, Icon, Overlay, WinFields, useGb, useT, winErr, winLabel, winSummary } from "./App";
import { About, CopyList, FromPc, HowTo, Mine, OpenFile, TakeSet, StillAsks, Why, useH, winCount } from "./WinHandy";
import { FedoraPrograms, FedoraStick, FedoraTab, fedoraCount, useFedora } from "./FedoraApps";
import { linuxTexts } from "./linuxTexts";
import { throwing } from "./throwing";
import type { SetDeploy, StickSet } from "./stickset";
import * as api from "./api";

/* Programma's: Flashr bouwt zelf pakketten van gewone installers en draait ze op een nieuwe pc na de installatie van Windows. */
export const useW = () => winTexts(useT().locale);

type Prog = api.Pack;
type State = api.Deploy;
const TRY = ["/S", "/quiet /norestart", "/VERYSILENT /NORESTART", "/s"];
let state: State = api.isDemo ? { ...api.DEPLOY_EMPTY, list: [ready("Google.Chrome"), ready("7zip.7zip"), ready("VideoLAN.VLC")] } : api.DEPLOY_EMPTY;
/** Kant-en-klaar programma uit de lijst van Microsoft; de bestanden komen pas als het naar een stick gaat. */
function ready(id: string): Prog { const a = READY.find((x) => x.id === id)!; return { id, name: a.name, version: "", file: "", kind: "winget", args: "", found: "", bytes: 0, restart: false, off: false }; }
const subs = new Set<() => void>();
const tell = () => subs.forEach((f) => f());
let loading = !api.isDemo;
const put = (p: Partial<State>) => { state = { ...state, ...p }; if (!loading) void api.deploySave(state); else early = { ...early, ...p }; tell(); };
let early: Partial<State> = {};
// Keuze en opstellingen van de vorige keer. Pas daarna opslaan, anders wist een lege lijst de eigen installers.
if (loading) void api.deployLoad().then((d) => { state = { ...api.DEPLOY_EMPTY, ...d, ...early }; }).catch(() => {}).finally(() => { loading = false; if (Object.keys(early).length) void api.deploySave(state); tell(); });
const useStore = () => useSyncExternalStore((f) => { subs.add(f); return () => { subs.delete(f); }; }, () => state);
const size = (b: number, loc: string) => { const mb = Math.max(1, Math.round(b / 1048576)); return mb >= 1000 ? `${(mb / 1000).toLocaleString(loc, { maximumFractionDigits: 1 })} GB` : `${mb} MB`; };
export const winAppsLine = () => state.list.filter((p) => !p.off).map((p) => p.name).join(", ");

export const useSetup = useStore;
/** Keuze uit een stickset overnemen; gebruikersnaam en pc-naam blijven die van jezelf. */
export const setupFromSet = (apps: string[], win: Partial<api.WinSettings>) => put({ useWin: true, list: apps.filter((id) => READY.some((a) => a.id === id)).map(ready), win: { ...api.WIN_EMPTY, ...win, user: state.win.user, pc: state.win.pc } });

/** Opstelling van een vorige stick: alles vervangen of erbij zetten. */
const takeSet = (d: SetDeploy, all: boolean) => { const l = d.apps.filter((id) => all || !state.list.some((p) => p.id === id)).map(ready); put({ useWin: true, list: [...(all ? state.list.filter((p) => p.kind !== "winget") : state.list), ...l], win: { ...(all ? { ...api.WIN_EMPTY, user: state.win.user, pc: state.win.pc } : state.win), ...d.set } }); };

let lastSys: "windows" | "linux" = "windows";
/** Eerst programma's kiezen, dan Windows of Fedora, dan op een stick; een tab in de Catalogus. */
export function ProgramsPage() {
  const w = useW(); const h = useH(); const s = useStore(); const [tab, setTab] = useState(0); const [mine, setMine] = useState(false); const [got, setGot] = useState<StickSet | null>(null); const t = useT();
  const l = linuxTexts(t.locale); const f = useFedora(); const [sys, setSys] = useState(lastSys); const lin = sys === "linux";
  const n = lin ? f.apps.length : s.list.filter((p) => !p.off).length, [set, all] = lin ? [fedoraCount(f), 3] : winCount(s.win);
  const sub = [n ? h.tabN.replace("{n}", String(n)) : w.choice0, h.tabW.replace("{n}", String(set)).replace("{t}", String(all)), h.tabS];
  return <div className="wa-in-cat wa-page">
    <div className="wa-topbar"><div className="seg wa-sys" role="group" aria-label={l.system}>{(["windows", "linux"] as const).map((k) => <button key={k} className={sys === k ? "on" : ""} aria-pressed={sys === k} onClick={() => { lastSys = k; setSys(k); setTab(0); }}>{k === "linux" ? "Linux" : "Windows"}</button>)}</div>
      <div className="wh-tabs">{[w.t2, lin ? l.t1 : w.t1, w.t3].map((x, i) => <button key={x} className={tab === i ? "on" : ""} aria-pressed={tab === i} onClick={() => setTab(i)}><i>{(i === 0 && n) || (i === 1 && set) ? <Icon name="check" /> : i + 1}</i><span><b>{x}</b><small>{sub[i]}</small></span></button>)}</div>
      {!lin && <button className="btn wh-mine" onClick={() => setMine(true)}><Icon name="folder" /> {h.mine}</button>}<span className="wa-brand"><img className="on-light" src={logo} alt={NAME} /><img className="on-dark" src={logoDark} alt={NAME} /></span></div>
    {lin ? tab === 0 ? <FedoraPrograms next={() => setTab(1)} /> : tab === 1 ? <FedoraTab next={() => setTab(2)} /> : <FedoraStick />
      : tab === 0 ? <Programs next={() => setTab(1)} onSet={setGot} /> : tab === 1 ? <WindowsTab next={() => setTab(2)} /> : <StickTab />}
    {mine && <Mine now={{ list: s.list, win: s.win }} all={s.setups} save={(setups) => put({ setups })} use={(k) => { put({ list: k.list, win: { ...api.WIN_EMPTY, ...k.win } }); setMine(false); }} onSet={(x) => { setMine(false); setGot(x); }} onClose={() => setMine(false)} />}
    {got && <TakeSet set={got} labels={winLabel(t)} have={s.list.length} keeps={s.list.some((p) => p.kind !== "winget")} Tile={Tile} use={(d, all) => { takeSet(d, all); setGot(null); }} onClose={() => setGot(null)} />}
  </div>;
}

/** Winkel met kant-en-klare programma's. */
function Store({ add }: { add: () => void }) {
  const w = useW(); const loc = useT().locale; const nl = loc.startsWith("nl"); const s = useStore();
  const [cat, setCat] = useState("all"); const [q, setQ] = useState("");
  const h = useH(); const [about, setAbout] = useState<(typeof READY)[number] | null>(null); const [pc, setPc] = useState(false); const [win, setWin] = useState(navigator.userAgent.includes("Windows")); useEffect(() => { void api.platform().then((x) => setWin(x === "windows")).catch(() => {}); }, []); const ids = s.list.map((p) => p.id);
  const more = (l: string[]) => put({ list: [...s.list, ...l.filter((id) => !ids.includes(id)).map(ready)] });
  const n = q.trim().toLowerCase();
  const hits = READY.filter((a) => (n || cat === "all" || (cat === "mine" ? ids.includes(a.id) : a.cat === cat)) && (!n || `${a.name} ${a.nl} ${a.en} ${a.id}`.toLowerCase().includes(n)));
  // Wat met de zoekletters begint staat bovenaan
  if (n) hits.sort((a, b) => Number(b.name.toLowerCase().startsWith(n)) - Number(a.name.toLowerCase().startsWith(n)));
  const flip = (id: string) => put({ list: s.list.some((p) => p.id === id) ? s.list.filter((p) => p.id !== id) : [...s.list, ready(id)] });
  const card = (a: (typeof READY)[number]) => { const on = s.list.some((p) => p.id === a.id); return <div key={a.id} className="wh-app"><button className={"wa-app" + (on ? " on" : "")} aria-pressed={on} title={a.id} onClick={() => flip(a.id)}>
    <Tile id={a.id} name={a.name} cat={a.cat} /><span><b>{a.name}</b><small>{nl ? a.nl : a.en}</small></span><em aria-hidden><Icon name={on ? "check" : "plus"} /></em></button><button className="wh-i" aria-label={h.info.replace("{n}", a.name)} title={h.info.replace("{n}", a.name)} onClick={() => setAbout(a)}><Icon name="info" /></button></div>; };
  return <section className="wa-store">
    {pc && <FromPc have={ids} add={more} Tile={Tile} onClose={() => setPc(false)} />}{about && <About app={about} on={ids.includes(about.id)} flip={() => flip(about.id)} show={setAbout} Tile={Tile} onClose={() => setAbout(null)} />}
    <div className="wa-find"><label className="search"><Icon name="search" /><input value={q} onChange={(e) => setQ(e.target.value)} placeholder={w.find.replace("{n}", String(READY.length))} /></label>{win && <button className="btn" title={h.fromPcB} onClick={() => setPc(true)}><Icon name="monitor" /> {h.fromPc}</button>}<button className="btn" onClick={add}><Icon name="plus" /> {w.own}</button></div>
    <div className="wa-cats">{[{ id: "all", nl: w.everything, en: w.everything }, ...(ids.length || cat === "mine" ? [{ id: "mine", nl: "", en: "" }] : []), ...READY_CATS].map((c) => <button key={c.id} className={"chip-btn" + (!n && cat === c.id ? " on" : "")} onClick={() => { setCat(c.id); setQ(""); }}>{c.id === "all" ? c.en : c.id === "mine" ? `${h.chosen} (${ids.filter((id) => READY.some((a) => a.id === id)).length})` : catName(loc, c)}</button>)}</div>
    {!hits.length && <p className="muted">{cat === "mine" && !n ? w.choice0 : w.noHit}</p>}
    {!n && cat === "all" ? READY_CATS.map((c) => { const l = READY.filter((a) => a.cat === c.id); return <section key={c.id} className="wa-group"><h3>{catName(loc, c)}<button onClick={() => setCat(c.id)}>{w.allN.replace("{n}", String(l.length))} <Icon name="chevR" /></button></h3><div className="wa-apps">{l.slice(0, 8).map(card)}</div></section>; }) : <div className="wa-apps">{hits.map(card)}</div>}
  </section>;
}

function WindowsTab({ next }: { next: () => void }) {
  const w = useW(); const t = useT(); const s = useStore(); const bad = api.winCheck(s.win);
  return <><div className="wh-win"><section className="card wa-win0"><div><strong>{w.w1}</strong><p className="muted small">{w.w1b}</p></div>
    <WinFields s={s.win} set={(p) => put({ win: { ...s.win, ...p } })} />
    <Why labels={winLabel(t)} />{bad && <p className="warn">{winErr(t, bad)}</p>}</section><StillAsks win={s.win} /></div>
    <div className="wa-next"><button className="btn primary" disabled={!!bad} onClick={next}>{w.next2} <Icon name="arrow" /></button></div></>;
}

/** Teksten voor het venster op de nieuwe pc, in de taal van de app. */
export const helperTexts = (w: Texts): api.DeployTexts => Object.fromEntries((["inst", "hello", "helloB", "packing", "copying", "busy", "run", "retry", "retryB", "fail", "failB", "okR", "s3w", "almost", "doneNow", "restart", "later", "nowRe", "start", "of", "out", "stick"] as const).map((k) => [k, w[k]]));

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
    <div className="wa-alt"><button className="btn small" onClick={async () => { const [f] = await api.pickIsos(w.nwOwn); if (!f) return; if (!api.winIso(f.split(/[\\/]/).pop() ?? "")) { setErr(w.nwName); return; } onGet(disk, (on) => api.addIso(disk.id, f, on), "ISO"); }}>{w.nwOwn}</button><button className="btn small" onClick={onLater}>{w.nwLater}</button><button className="btn small ghost" onClick={onClose}>{w.cancel}</button></div>
  </div></div></Overlay>;
}

function StickTab() {
  const w = useW(); const t = useT(); const h = useH(); const gb = useGb(); const s = useStore(); const texts = helperTexts(w);
  const [disks, setDisks] = useState<api.UsbDisk[] | null>(null); const [busy, setBusy] = useState<{ id: string; p: number; name: string } | null>(null);
  const [has, setHas] = useState<Record<string, string>>({}); const [isos, setIsos] = useState<Record<string, string[]>>({}); const [ask, setAsk] = useState<api.UsbDisk | null>(null); const [error, setError] = useState("");
  const look = (l: api.UsbDisk[]) => Promise.all(l.map(async (d) => [d.id, await api.deployStatus(d.id, texts).catch(() => "")] as const)).then((x) => setHas(Object.fromEntries(x)));
  const readIsos = (l: api.UsbDisk[]) => Promise.all(l.map(async (d) => [d.id, (await api.ownFiles(d.id).catch(() => [])).filter((f) => api.winIso(f.split(/[\\/]/).pop() ?? f))] as const)).then((x) => setIsos(Object.fromEntries(x)));
  useEffect(() => { api.listDisks().then((d) => { const l = d.filter((x) => x.hasEngine); setDisks(l); return Promise.all([look(l), readIsos(l)]); }).catch(() => setDisks([])); }, []);
  const win = winSummary(t, api.winTrim(s.win)); const go = s.list.filter((p) => !p.off); const bad = api.winCheck(s.win);
  const write = async (id: string, on: boolean, label = "") => { setError(""); setBusy({ id, p: 0, name: label }); try { const left = await api.deployPut(id, on, { ...texts, ...(on ? await programLogos(go.map((p) => p.id)) : {}) }, (p, name) => setBusy({ id, p, name: label || name })); if (left.length) setError(`${w.left.replace("{n}", left.map((x) => x.name).join(", "))} ${w.leftB}`); } catch (e) { setError(String(e)); } await look(disks ?? []); setBusy(null); };
  // Geen Windows op de stick: eerst downloaden (of een eigen ISO), daarna pas koppelen
  const put = (d: api.UsbDisk) => isos[d.id]?.length ? write(d.id, true) : setAsk(d);
  const fetchWin = async (d: api.UsbDisk, get: (onP: (p: number) => void) => Promise<unknown>, name: string) => {
    setAsk(null); setError(""); const on = (p: number) => setBusy({ id: d.id, p, name: w.nwGet.replace("{w}", name).replace("{p}", String(Math.round(p * 100))) }); on(0);
    try { await get(on); await readIsos(disks ?? []); } catch (e) { setError(String(e)); setBusy(null); return; }
    await write(d.id, true, w.nwLink);
  };
  return <div className="wa-cols">{ask && <NoWindows disk={ask} onClose={() => setAsk(null)} onLater={() => { const d = ask; setAsk(null); write(d.id, true); }} onGet={fetchWin} />}<section className="card"><div><strong>{w.p1}</strong><p className="muted small">{w.p1b}</p></div>
    {disks && !disks.length && <p className="muted">{w.noStick}</p>}
    <ol className="wa-list wa-sticks">{disks?.map((d) => { const on = has[d.id], b = busy?.id === d.id ? busy : null; return <li key={d.id}><i><Icon name="usb" /></i><div><b>{d.name}</b><span className="muted small">{b ? b.name || w.busyS : on ? (isos[d.id]?.length ? w.nwLinked.replace("{f}", isos[d.id].map((f) => f.split(/[\\/]/).pop()).join(", ")) : w.nwWait) : isos[d.id]?.length ? isos[d.id].map((f) => f.split(/[\\/]/).pop()).join(", ") : w.nwNone}</span>{!b && d.freeBytes != null && d.freeBytes > 0 && <span className="wh-free"><u style={{ width: `${100 - d.freeBytes / d.sizeBytes * 100}%` }} /><small>{h.free.replace("{f}", gb(d.freeBytes)).replace("{t}", gb(d.sizeBytes))}</small></span>}{b && <span className="fd-bar"><u style={{ width: `${b.p * 100}%` }} /></span>}</div>
      {on && !b && <button className="btn small" disabled={!!busy} onClick={() => write(d.id, false)}>{w.takeOff}</button>}
      {on && !b && !isos[d.id]?.length && <button className="btn small primary" disabled={!!busy} onClick={() => setAsk(d)}>{w.nwGo}</button>}
      {on !== "same" && !b && !(on && !isos[d.id]?.length) && <button className="btn small primary" disabled={!!busy || !!bad || (!win && !go.length)} onClick={() => put(d)}>{on ? w.upd : w.putOn}</button>}</li>; })}</ol>
    {bad && <p className="warn">{winErr(t, bad)}</p>}{error && <p className="warn">{error}</p>}</section>
    <div className="wh-right"><section className="card"><div className="wa-ctop"><strong>{w.sum}</strong><CopyList text={[...go.map((p) => p.name), "", win].join("\n").trim()} /></div><dl className="wa-sum"><div><dt><Icon name="monitor" /> {w.t2}</dt><dd>{go.map((p) => p.name).join(" · ") || w.noProg}</dd></div><div><dt><Icon name="windows" /> {w.t1}</dt><dd>{win || w.noSet}</dd></div></dl></section><HowTo /></div></div>;
}

/** In de wizard alleen aan of uit, aanpassen doe je op de eigen pagina. */
export function WizSetup() {
  const w = useW(); const t = useT(); const s = useStore();
  const line = [winSummary(t, api.winTrim(s.win)), s.list.some((p) => !p.off) ? winAppsLine() : ""].filter(Boolean).join(" · ");
  return <div className="card wa-wiz"><label className="check"><input type="checkbox" checked={s.useWin} onChange={(e) => put({ useWin: e.target.checked })} /><span><b>{w.wizT}</b><br /><span className="muted small">{line || w.noSet}</span></span></label><button className="btn" onClick={() => window.dispatchEvent(new Event("flashr-programs"))}>{w.wizOpen}</button></div>;
}

function Programs({ next, onSet }: { next: () => void; onSet: (s: StickSet) => void }) {
  const w = useW(); const s = useStore();
  const [make, setMake] = useState(false); const [show, setShow] = useState(false); const [open, setOpen] = useState(false);
  const n = s.list.filter((p) => !p.off).length;
  const choice = <Choice show={() => setShow(true)} />;
  return <>
    <Store add={() => setMake(true)} />
    <div className="store-foot wa-foot"><span className="wa-pile">{s.list.slice(-5).map((p) => <Ic key={p.id} p={p} />)}</span><div className="grow"><strong>{n ? w.choiceN.replace("{n}", String(n)) : w.choice0}</strong></div>{n > 0 && <button className="btn" onClick={() => setOpen(true)}>{w.showIt}</button>}<button className="btn primary" onClick={next}>{w.next1} <Icon name="arrow" /></button></div>
    {open && <Overlay><div className="sheet-back center" onClick={() => setOpen(false)}><div className="dialog wa-maker" role="dialog" aria-label={w.choice} onClick={(e) => e.stopPropagation()}>{choice}<div className="dialog-actions"><button className="btn primary" onClick={() => setOpen(false)}>{w.close}</button></div></div></div></Overlay>}
    {make && <Maker onSet={(x) => { setMake(false); onSet(x); }} onClose={() => setMake(false)} />}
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

/** Hulp die in vier stappen een pakket bouwt van een gewone installer. */
function Maker({ onSet, onClose }: { onSet: (s: StickSet) => void; onClose: () => void }) {
  const w = useW();
  const [step, setStep] = useState(0); const [path, setPath] = useState(""); const [p, setP] = useState<Prog | null>(null); const [seen, setSeen] = useState(0);
  const [test, setTest] = useState<"" | "busy" | "ok" | "bad">(""); const [err, setErr] = useState(""); const [over, setOver] = useState(false); const [saving, setSaving] = useState<number | null>(null);
  const live = useRef(true); useEffect(() => { live.current = true; return () => { live.current = false; }; }, []);
  useEffect(() => { if (step !== 1) return; setSeen(0); const id = setInterval(() => setSeen((n) => n + 1), 450); return () => clearInterval(id); }, [step, p?.file]);
  const look = async (f: string | null) => { if (!f) return; setErr(""); try { const x = await api.deployLook(f); if (!live.current) return; setPath(f); setP(x); setTest(""); setStep(1); } catch (e) { setErr(String(e).includes("NOT_INSTALLER") ? w.notInst : String(e).replace(/^Error: /, "")); } };
  const at = useRef(0); at.current = step;
  useEffect(() => { let off = () => {}; let gone = false; api.onFileDrop((e) => { if (at.current) return; setOver(e.type === "over"); if (e.type === "drop") look(e.paths[0] ?? null); }).then((u) => { if (gone) u(); else off = u; }); return () => { gone = true; off(); }; }, []);
  const tryIt = async () => { setTest("busy"); setErr(""); try { const r = await api.deployTry(path, p!); if (!live.current) return; setTest(r.ok ? "ok" : "bad"); if (r.ok) setP((o) => o && ({ ...o, found: r.found, version: o.version || r.version, restart: o.restart || r.restart })); } catch (e) { setTest(""); setErr(String(e).includes("ONLY_WINDOWS") ? w.onlyWin : String(e)); } };
  const save = async () => { setErr(""); setSaving(0); try { const x = await api.deployAdd(path, p!, setSaving); put({ list: [...state.list, x] }); onClose(); } catch (e) { setErr(String(e)); setSaving(null); } };
  const ps = p?.kind === "PSADT"; const unknown = !!p && !p.kind; const busy = test === "busy" || saving !== null;
  const rows = p ? [[w.s1, p.kind || w.unk], [w.s2, `${p.name} ${p.version}`], [w.s3, ps ? "✓" : p.args || w.choose], [w.s4, p.restart ? w.yes : w.no]] : [];
  return <Overlay><div className="sheet-back center" onClick={() => !busy && onClose()}><div className="dialog wa-maker" role="dialog" aria-label={w.add} onClick={(e) => e.stopPropagation()}>
    <ol className="wa-steps four">{[w.b1, w.b2, w.b3, w.b4].map((a, i) => <li key={a} className={i < step ? "done" : i === step ? "now" : ""}><i>{i < step ? <Icon name="check" /> : i + 1}</i><b>{a}</b></li>)}</ol>
    <div className="wa-stage">
      {step === 0 && <><div className={"wa-drop" + (over ? " over" : "")}><Icon name="download" /><b>{w.drop}</b><span className="muted small">.exe · .msi</span>
        <div className="wa-files"><button className="btn primary" onClick={async () => look(await api.pickInstaller(w.b1))}><Icon name="plus" /> {w.pick}</button></div></div>
        <OpenFile onSet={onSet} /></>}
      {step === 1 && p && <><strong>{w.scan.replace("{f}", p.file)}</strong>
        <dl className="wa-scan">{rows.map(([a, b], i) => <div key={a} className={seen > i ? "in" : ""}><dt>{a}</dt><dd>{seen > i ? b : "…"}</dd></div>)}</dl>
        {seen > 3 && (unknown || (p.kind && !ps && !p.args) ? <div className="wa-try"><span className="small">{w.unknown}</span><div className="wa-files">{TRY.map((a) => <button key={a} className={"chip-btn" + (p.args === a ? " on" : "")} onClick={() => { setP({ ...p, args: a }); setTest(""); }}>{a}</button>)}</div><input className="text-in" aria-label={w.s3} value={p.args} placeholder={w.choose} onChange={(e) => { setP({ ...p, args: e.target.value }); setTest(""); }} /></div>
          : <p className="wa-good"><Icon name="check" /> {ps ? w.isPs : w.known}</p>)}</>}
      {step === 2 && p && <><strong>{w.tryT}</strong><p className="muted">{w.tryB}</p>
        <div className={"wa-testbox " + test}>{test === "" ? <button className="btn primary" onClick={tryIt}><Icon name="play" /> {w.tryGo}</button>
          : test === "busy" ? <><b>{w.trying}</b><div className="wa-bar run"><u /></div></> : test === "ok" ? <><b><Icon name="check" /> {w.tryOk}</b>{p.found && <code>{p.found}</code>}</> : <b>{w.tryBad}</b>}</div></>}
      {step === 3 && p && <><strong>{w.doneT}</strong><p className="muted">{w.doneB}</p>
        <div className="wa-form"><label><span className="small strong">{w.name}</span><input className="text-in" value={p.name} maxLength={80} onChange={(e) => setP({ ...p, name: e.target.value })} /></label><label><span className="small strong">{w.ver}</span><input className="text-in" value={p.version} maxLength={40} onChange={(e) => setP({ ...p, version: e.target.value })} /></label></div>
        {!ps && <label className="wa-wide"><span className="small strong">{w.s3}</span><input className="text-in" value={p.args} onChange={(e) => setP({ ...p, args: e.target.value })} /></label>}
        <label className="check"><input type="checkbox" checked={p.restart} onChange={(e) => setP({ ...p, restart: e.target.checked })} /><span>{w.s4} {w.yes}</span></label>
        {saving !== null && <><span className="muted small">{w.saving}</span><span className="fd-bar"><u style={{ width: `${saving * 100}%` }} /></span></>}</>}
      {err && <p className="warn">{err}</p>}
    </div>
    <div className="dialog-actions"><button className="btn" disabled={busy} onClick={() => { setErr(""); if (step) setStep(step - 1); else onClose(); }}>{step ? w.back : w.cancel}</button>
      {step === 1 && <button className="btn primary" disabled={seen < 4 || (!ps && !p!.args.trim())} onClick={() => setStep(2)}>{w.next}</button>}
      {step === 2 && <button className={"btn" + (test === "ok" ? " primary" : "")} disabled={test === "busy" || test === "bad"} onClick={() => { setErr(""); setStep(3); }}>{test === "ok" ? w.next : w.skip}</button>}
      {step === 3 && <button className="btn primary" disabled={busy || !p!.name.trim()} onClick={save}>{w.save}</button>}</div>
  </div></div></Overlay>;
}

/** Flashy gooit het programma op de pc. Bij "minder beweging" blijft de stille Flashy staan. */
function Throw({ cell, children }: { cell: number; children: ReactNode }) {
  const me = useRef<HTMLDivElement>(null), aim = useRef(cell); aim.current = cell;
  useEffect(() => { const scene = me.current!.closest<HTMLElement>(".fd-scene")!, t0 = performance.now(); let id = 0; const go = (n: number) => { throwing(scene, Math.max(0, n - t0) / 1000, aim.current); id = requestAnimationFrame(go); }; go(t0); return () => { cancelAnimationFrame(id); const pc = scene.querySelector<HTMLElement>(".fd-pc"); if (pc) pc.style.transform = ""; }; }, []);
  return <div className="fd-work" ref={me}><i className="fd-throw" style={{ backgroundImage: `url("${FY_STILL["./assets/flashy/throw.webp"]}")` }} /><span className="fd-app">{children}</span><span className="fd-app">{children}</span></div>;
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
  const sad = again > 0 && at(bad) * 4 % 1 < 0.35, busy = (!!cur || !!copy) && !over && !sad;
  return <div className={"fd" + (over ? " over" : "")} role="img" aria-label={`${NAME}: ${title}`}>
    <div className="fd-tab"><img src={logo} alt={NAME} /></div><i className="fd-min" />
    <div className="fd-body">
      <div className="fd-scene">
        <i className="fd-sq a" /><i className="fd-sq b" /><i className="fd-sq c" /><i className="fd-sq d" />
        <div className={"fd-hero" + (busy ? " busy" : "")}><img alt="" src={FY_STILL[`./assets/flashy/${over ? (failed ? "think" : "cheer") : sad ? "sad" : now < 0 && !copy ? "wave" : "happy"}.webp`]} /></div>
        {busy && <Throw cell={copy ? -1 : now}>{copy ? <Icon name="folder" /> : programLogo(cur.id) ? <s style={programLogo(cur.id)} /> : cur.name[0]}</Throw>}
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
