import { useEffect, useRef, useState, type ReactNode } from "react";
import { Icon, Overlay, useT } from "./App";
import { READY, type Ready } from "./ready";
import { handyTexts } from "./handyTexts";
import { deployOf, readFile, saveAs, toFile, type SetDeploy, type StickSet } from "./stickset";
import { matchInstalled } from "./installed";
import * as api from "./api";
import "./handy.css";

/* Handige opties en uitleg op de Deployer-pagina. De keuze zelf blijft in WinApps. */
export const useH = () => handyTexts(useT().locale);
type Face = (p: { id: string; name: string; cat: string }) => ReactNode;
const byId = (id: string) => READY.find((a) => a.id === id)!;

const Dialog = ({ label, onClose, children }: { label: string; onClose: () => void; children: ReactNode }) => <Overlay><div className="sheet-back center" onClick={onClose}><div className="dialog wh-dialog" role="dialog" aria-label={label} onClick={(e) => e.stopPropagation()} onKeyDown={(e) => e.key === "Escape" && onClose()}>{children}</div></div></Overlay>;

/** Wat een programma is, waar het vandaan komt en hoe Flashr het nakijkt. */
export function About({ app, on, flip, show, onClose, Tile }: { app: Ready; on: boolean; flip: () => void; show: (a: Ready) => void; onClose: () => void; Tile: Face }) {
  const h = useH(); const nl = useT().locale.startsWith("nl");
  const same = READY.filter((a) => a.cat === app.cat); const i = same.indexOf(app); const near = [1, 2, 3, 4].map((d) => same[(i + d) % same.length]);
  return <Dialog label={h.info.replace("{n}", app.name)} onClose={onClose}>
    <div className="wh-head">{Tile(app)}<div><h2>{app.name}</h2><span className="muted">{nl ? app.nl : app.en}</span></div></div>
    <dl className="wh-facts">{[[h.iFrom, h.iFromB], [h.iVer, h.iVerB], [h.iSafe, h.iSafeB], [h.iHow, h.iHowB]].map(([a, b]) => <div key={a}><dt>{a}</dt><dd>{b}</dd></div>)}<div><dt>{h.iId}</dt><dd><code>{app.id}</code></dd></div></dl>
    <div className="wh-near"><b className="small">{h.more}</b><div>{near.map((a) => <button key={a.id} onClick={() => show(a)}>{Tile(a)}<span>{a.name}</span></button>)}</div></div>
    <div className="dialog-actions"><button className="btn" onClick={onClose}>{h.close}</button><button className={"btn" + (on ? "" : " primary")} onClick={flip}><Icon name={on ? "close" : "plus"} /> {on ? h.take : h.add}</button></div>
  </Dialog>;
}

/** Programma's die op deze pc staan. */
export function FromPc({ have, add, onClose, Tile }: { have: string[]; add: (ids: string[]) => void; onClose: () => void; Tile: Face }) {
  const h = useH(); const [got, setGot] = useState<ReturnType<typeof matchInstalled> | null>(null); const [err, setErr] = useState("");
  useEffect(() => { let live = true; api.deployInstalled().then((x) => live && setGot(matchInstalled(x))).catch((e) => live && setErr(String(e))); return () => { live = false; }; }, []);
  const l = got?.found ?? [], other = got?.other ?? [];
  const [off, setOff] = useState<string[]>([]); const go = l.filter((a) => !have.includes(a.id) && !off.includes(a.id));
  return <Dialog label={h.fromPc} onClose={onClose}><h2>{h.fromPc}</h2>
    {err ? <p className="warn" role="alert">{err}</p> : <p className="muted" role="status">{got ? h.fpFound.replace("{n}", String(l.length)).replace("{t}", String(l.length + other.length)) : h.fpBusy}</p>}
    {!got && !err && <div className="wa-bar run"><u /></div>}
    {l.length > 0 && <div className="wh-found">{l.map((a) => { const has = have.includes(a.id); return <label key={a.id} className="check">{Tile(a)}<span><b>{a.name}</b>{has && <small className="muted">{h.fpHave}</small>}</span><input type="checkbox" checked={has || !off.includes(a.id)} disabled={has} onChange={() => setOff(off.includes(a.id) ? off.filter((x) => x !== a.id) : [...off, a.id])} /></label>; })}</div>}
    {other.length > 0 && <p className="muted small">{h.fpNot} {other.slice(0, 12).join(", ")}{other.length > 12 && ` +${other.length - 12}`}</p>}
    <div className="dialog-actions"><button className="btn" onClick={onClose}>{h.close}</button><button className="btn primary" disabled={!go.length} onClick={() => { add(go.map((a) => a.id)); onClose(); }}><Icon name="plus" /> {h.fpAdd.replace("{n}", String(go.length))}</button></div></Dialog>;
}

/** Alleen in de demo: wat er in het bestand van een vorige stick staat. */
const SAMPLE: StickSet = { name: "Vorige stick", look: "light", items: [], win: [], own: 0, deploy: { apps: ["Google.Chrome", "Mozilla.Firefox", "7zip.7zip", "VideoLAN.VLC", "TheDocumentFoundation.LibreOffice", "Notepad++.Notepad++", "Spotify.Spotify", "Bitwarden.Bitwarden"], set: { region: "nl-NL", privacy: true, noAds: true, fewerApps: true, showExt: true }, own: 1 } };
/** De opstelling van een vorige stick ophalen uit een .flashr-bestand (of een foto van de QR-code). */
export function OpenFile({ onSet }: { onSet: (s: StickSet) => void }) {
  const h = useH(); const pick = useRef<HTMLInputElement>(null); const [bad, setBad] = useState("");
  const take = (s: StickSet | null) => { if (!s) setBad(h.ofBad); else if (!s.deploy) setBad(h.ofNone); else { setBad(""); onSet(s); } };
  return <div className="wh-open"><button className="wa-ps" onClick={() => pick.current?.click()}><Icon name="usb" /><span><b>{h.of}</b><span className="muted small">{h.ofB}</span></span></button>
    <input ref={pick} type="file" hidden accept=".flashr,image/*" onChange={async (e) => { const f = e.target.files?.[0]; e.target.value = ""; if (f) take(await readFile(f).catch(() => null)); }} />
    {api.isDemo && <button className="wh-demo" onClick={() => take(SAMPLE)}>{h.ofDemo}</button>}{bad && <p className="warn" role="alert">{bad}</p>}</div>;
}

/** Eerst laten zien wat erin staat, dan pas overnemen. */
export function TakeSet({ set, labels, have, keeps, use, onClose, Tile }: { set: StickSet; labels: Record<string, string>; have: number; keeps: boolean; use: (d: SetDeploy, all: boolean) => void; onClose: () => void; Tile: Face }) {
  const h = useH(); const d = set.deploy!; const win = [d.set.region, d.set.edition && (d.set.edition === "pro" ? "Pro" : "Home"), ...Object.keys(labels).filter((k) => d.set[k as keyof api.WinSettings] === true).map((k) => labels[k])].filter(Boolean);
  return <Dialog label={set.name} onClose={onClose}><div><span className="muted small">{h.tsT}</span><h2>{set.name}</h2></div>
    {d.apps.length > 0 && <><b className="small">{h.setN.replace("{n}", String(d.apps.length))}</b><div className="wh-found">{d.apps.map(byId).map((a) => <label key={a.id}>{Tile(a)}<span><b>{a.name}</b></span></label>)}</div></>}
    {win.length > 0 && <p className="muted small"><b>Windows:</b> {win.join(" · ")}</p>}
    {d.own > 0 && <p className="muted small">{h.tsOwn.replace("{n}", String(d.own))}</p>}
    {keeps && <p className="muted small">{h.tsKeep}</p>}<p className="muted small">{h.tsNote}</p>
    <div className="dialog-actions"><button className="btn" onClick={onClose}>{h.close}</button>{have > 0 && <button className="btn" onClick={() => use(d, false)}><Icon name="plus" /> {h.tsAdd}</button>}<button className="btn primary" onClick={() => use(d, true)}><Icon name="check" /> {have > 0 ? h.tsAll : h.use}</button></div></Dialog>;
}

/** Bewaarde keuzes, voor wie vaker een pc klaarmaakt. */
export function Mine({ now, all, save, use, onSet, onClose }: { now: Omit<api.Setup, "name">; all: api.Setup[]; save: (l: api.Setup[]) => void; use: (k: api.Setup) => void; onSet: (s: StickSet) => void; onClose: () => void }) {
  const h = useH(); const [sure, setSure] = useState(""); const [name, setName] = useState("");
  const key = (k: Omit<api.Setup, "name">) => JSON.stringify([k.list.map((p) => p.id), k.win]); const n = name.trim();
  const keep = () => { if (!n) return; save([{ name: n, ...now }, ...all.filter((k) => k.name.toLowerCase() !== n.toLowerCase())]); setName(""); };
  // Eigen installers die nergens bewaard zijn, verdwijnen bij het wisselen
  const lost = now.list.filter((p) => p.kind !== "winget" && !all.some((k) => k.list.some((q) => q.id === p.id)));
  return <Dialog label={h.mine} onClose={onClose}><h2>{h.mine}</h2><p className="muted">{h.mineB}</p>
    <form className="wh-keep" onSubmit={(e) => { e.preventDefault(); keep(); }}><input className="text-in" value={name} maxLength={40} placeholder={h.mineName} aria-label={h.mineName} onChange={(e) => setName(e.target.value)} /><button className="btn primary" disabled={!n}>{h.keep}</button></form>
    {!all.length ? <p className="muted small">{h.mineNone}</p> : <ul className="wh-kept">{all.map((k) => { const same = key(k) === key(now); return <li key={k.name}><div><b>{k.name}</b><span className="muted small">{[h.setN.replace("{n}", String(k.list.length)), k.list.slice(0, 3).map((p) => p.name).join(", ")].filter(Boolean).join(" · ")}</span></div>
      <button className="wa-b dl" aria-label={`${h.file}: ${k.name}`} title={h.file} disabled={!deployOf(k)} onClick={() => void saveAs(k.name, "flashr", toFile({ name: k.name, look: "light", items: [], win: [], own: 0, deploy: deployOf(k) }, { items: [] } as unknown as api.Catalog))}><Icon name="download" /></button><button className="btn small" disabled={same} onClick={() => lost.length && sure !== k.name ? setSure(k.name) : use(k)}>{same ? h.using : sure === k.name ? h.sure : h.use}</button><button className="wa-b x" aria-label={`${h.del}: ${k.name}`} title={h.del} onClick={() => save(all.filter((x) => x !== k))}><Icon name="close" /></button></li>; })}</ul>}
    {sure && <p className="warn" role="alert">{h.lost.replace("{n}", lost.map((p) => p.name).join(", "))}</p>}
    <OpenFile onSet={onSet} />
    <div className="dialog-actions"><button className="btn" onClick={onClose}>{h.close}</button></div></Dialog>;
}

/** Welke vragen de installatie nog stelt met deze instellingen. */
export function StillAsks({ win }: { win: api.WinSettings }) {
  const h = useH(); const s = api.winTrim(win);
  const rows: [string, string | null, string?][] = [[h.qDisk, null, h.qDiskB], [h.qRegion, s.region || null], [h.qEdition, s.edition ? (s.edition === "pro" ? "Pro" : "Home") : null], [h.qNet, s.skipWifi ? h.ok : null], [h.qUser, s.user || null], [h.qPriv, s.privacy ? h.ok : null], [h.qName, s.pc || h.qAuto]];
  const left = rows.filter((r) => r[1] === null).length;
  return <aside className="card wh-asks"><div><strong>{h.askT}</strong><p className="muted small">{left === 1 ? h.askNone : h.askB}</p></div>
    <ul>{rows.map(([a, b, c]) => <li key={a} className={b === null ? "" : "ok"}><i>{b === null ? "?" : <Icon name="check" />}</i><div><b>{a}</b><span className="muted small">{c ?? b ?? h.ask}</span></div></li>)}</ul></aside>;
}
export const winCount = (w: api.WinSettings) => { const v = Object.values(api.winTrim(w)); return [v.filter(Boolean).length, v.length]; };

/** Uitleg bij elke keuze, dicht tot je hem opent. */
export function Why({ labels }: { labels: Record<string, string> }) {
  const h = useH(); const l = { privacy: h.wPrivacy, skipWifi: h.wWifi, noEncryption: h.wCrypt, noAds: h.wAds, fewerApps: h.wApps, showExt: h.wExt, dark: h.wDark, taskbarLeft: h.wLeft, classicMenu: h.wMenu, noFastStart: h.wFast };
  return <details className="wh-why"><summary><Icon name="info" /> {h.why}</summary><dl>{Object.entries(l).map(([k, v]) => <div key={k}><dt>{labels[k]}</dt><dd>{v}</dd></div>)}</dl></details>;
}

/** Vier stappen op de nieuwe pc. */
export function HowTo() {
  const h = useH();
  return <section className="card wh-how"><strong>{h.how}</strong><ol>{[[h.h1, h.h1b], [h.h2, h.h2b], [h.h3, h.h3b], [h.h4, h.h4b]].map(([a, b], i) => <li key={a}><i>{i + 1}</i><div><b>{a}</b><span className="muted small">{b}</span></div></li>)}</ol></section>;
}

export function CopyList({ text }: { text: string }) {
  const h = useH(); const [done, setDone] = useState(false);
  return <button className="btn small wh-copy" onClick={async () => { try { await navigator.clipboard.writeText(text); } catch { const a = document.createElement("textarea"); a.value = text; document.body.append(a); a.select(); const ok = document.execCommand("copy"); a.remove(); if (!ok) return; } setDone(true); setTimeout(() => setDone(false), 1600); }}><Icon name={done ? "check" : "copy"} /> {done ? h.copied : h.copyList}</button>;
}
