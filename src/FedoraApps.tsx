import { useEffect, useState, useSyncExternalStore } from "react";
import { Icon, Overlay, useGb, useT, winErr } from "./App";
import { LINUX, LINUX_NOT, linuxApp, type LinuxApp } from "./linuxApps";
import { linuxTexts } from "./linuxTexts";
import { programLogo } from "./logos";
import { READY_CATS } from "./ready";
import { catName, winTexts } from "./winTexts";
import { CopyList, useH } from "./WinHandy";
import * as api from "./api";

/* De Deployer voor Fedora: eigen keuze naast die van Windows, zodat wisselen niets kwijtmaakt. */
const useL = () => linuxTexts(useT().locale);
const useW = () => winTexts(useT().locale);

let state: api.Fedora = api.isDemo ? { ...api.FEDORA_EMPTY, apps: ["rpm:firefox", "rpm:vlc", "fh:com.rtosta.zapzap"].filter(linuxApp) } : api.FEDORA_EMPTY;
const subs = new Set<() => void>();
const tell = () => subs.forEach((f) => f());
let loading = !api.isDemo; let early: Partial<api.Fedora> = {};
if (api.isDemo) void api.fedoraSave(state);
// Een halve pc-naam tijdens het typen wordt niet bewaard, de rest wel
const keep = () => void api.fedoraSave(pcBad(state.pc) ? { ...state, pc: "" } : state).catch(() => {});
const put = (p: Partial<api.Fedora>) => { state = { ...state, ...p }; if (loading) early = { ...early, ...p }; else keep(); tell(); };
if (loading) void api.fedoraLoad().then((d) => { state = { ...api.FEDORA_EMPTY, ...d, apps: d.apps.filter(linuxApp), ...early }; }).catch(() => {}).finally(() => { loading = false; if (Object.keys(early).length) keep(); tell(); });
export const useFedora = () => useSyncExternalStore((f) => { subs.add(f); return () => { subs.delete(f); }; }, () => state);
const pcBad = (pc: string) => !!api.winCheck({ ...api.WIN_EMPTY, pc });
export const fedoraCount = (s: api.Fedora) => [s.pc, s.region, s.desktop].filter(Boolean).length;

const Tile = ({ a }: { a: { logo: string; name: string; cat: string } }) => { const l = programLogo(a.logo); return l ? <i className="wa-ic logo"><s style={l} /></i> : <i className={"wa-ic c-" + a.cat}>{a.name[0]}</i>; };
const flip = (id: string) => put({ apps: state.apps.includes(id) ? state.apps.filter((x) => x !== id) : [...state.apps, id] });

/** Apps kiezen. Zoeken kan ook op de naam van Windows. */
export function FedoraPrograms({ next }: { next: () => void }) {
  const w = useW(); const l = useL(); const h = useH(); const loc = useT().locale; const nl = loc.startsWith("nl"); const s = useFedora();
  const [cat, setCat] = useState("all"); const [q, setQ] = useState(""); const [open, setOpen] = useState(false);
  const n = q.trim().toLowerCase(); const has = (id: string) => s.apps.includes(id);
  const starts = (a: LinuxApp) => Number([a.name, ...a.instead].some((x) => x.toLowerCase().startsWith(n)));
  const hits = LINUX.filter((a) => n ? a.find.includes(n) : cat === "all" || (cat === "mine" ? has(a.id) : a.cat === cat));
  if (n) hits.sort((a, b) => starts(b) - starts(a));
  const not = n ? LINUX_NOT.filter((a) => a.name.toLowerCase().includes(n)) : [];
  const sub = (a: LinuxApp) => a.logo && !(n && !a.name.toLowerCase().includes(n) && a.instead.length) ? (nl ? a.nl : a.en) : l.instead.replace("{n}", [...a.instead].sort((x, y) => Number(!!n && y.toLowerCase().includes(n)) - Number(!!n && x.toLowerCase().includes(n))).join(", "));
  const card = (a: LinuxApp) => { const on = has(a.id); return <div key={a.id} className="wh-app"><button className={"wa-app fe-app" + (on ? " on" : "")} aria-pressed={on} title={`${nl ? a.nl : a.en} · ${a.id.startsWith("fh:") ? l.fromHub : l.fromFedora} · ${a.id.split(":")[1]}`} onClick={() => flip(a.id)}><Tile a={a} /><span><b>{a.name}</b><small>{sub(a)}</small></span><em aria-hidden><Icon name={on ? "check" : "plus"} /></em></button></div>; };
  const picked = s.apps.map((id) => linuxApp(id)!);
  return <><section className="wa-store">
    <div className="wa-find"><label className="search"><Icon name="search" /><input value={q} onChange={(e) => setQ(e.target.value)} placeholder={l.find.replace("{n}", String(LINUX.length))} /></label></div>
    <div className="wa-cats">{[{ id: "all", nl: w.everything, en: w.everything }, ...(s.apps.length || cat === "mine" ? [{ id: "mine", nl: "", en: "" }] : []), ...READY_CATS.filter((c) => LINUX.some((a) => a.cat === c.id))].map((c) => <button key={c.id} className={"chip-btn" + (!n && cat === c.id ? " on" : "")} onClick={() => { setCat(c.id); setQ(""); }}>{c.id === "all" ? c.en : c.id === "mine" ? `${h.chosen} (${s.apps.length})` : catName(loc, c)}</button>)}</div>
    {!hits.length && !not.length && <p className="muted">{cat === "mine" && !n ? w.choice0 : l.noHit}</p>}
    {!n && cat === "all" ? READY_CATS.map((c) => { const g = LINUX.filter((a) => a.cat === c.id); return g.length > 0 && <section key={c.id} className="wa-group"><h3>{catName(loc, c)}<button onClick={() => setCat(c.id)}>{w.allN.replace("{n}", String(g.length))} <Icon name="chevR" /></button></h3><div className="wa-apps">{g.slice(0, 8).map(card)}</div></section>; }) : <div className="wa-apps">{hits.map(card)}</div>}
    {not.length > 0 && <section><h3 className="fe-not">{l.notT}</h3><div className="wa-apps">{not.map((a) => <div key={a.id} className="wa-app fe-off"><Tile a={{ ...a, logo: a.id }} /><span><b>{a.name}</b><small>{l[a.why as "in" | "win" | "none" | "site" | "web"]}</small></span>{a.site && <button className="btn small" onClick={() => void api.openLink("https://" + a.site)}>{l.open}</button>}</div>)}</div></section>}
  </section>
    <div className="store-foot wa-foot"><span className="wa-pile">{picked.slice(-5).map((a) => <Tile key={a.id} a={a} />)}</span><div className="grow"><strong>{s.apps.length ? w.choiceN.replace("{n}", String(s.apps.length)) : w.choice0}</strong></div>{s.apps.length > 0 && <button className="btn" onClick={() => setOpen(true)}>{w.showIt}</button>}<button className="btn primary" onClick={next}>{l.next1} <Icon name="arrow" /></button></div>
    {open && <Overlay><div className="sheet-back center" onClick={() => setOpen(false)}><div className="dialog wa-maker" role="dialog" aria-label={w.choice} onClick={(e) => e.stopPropagation()}>
      <section className="card wa-choice"><div className="wa-ctop"><strong>{w.choice}</strong>{s.apps.length > 0 && <button className="btn small" onClick={() => put({ apps: [] })}>{w.clear}</button>}</div>
        <ol className="wa-list">{picked.map((a) => <li key={a.id}><Tile a={a} /><div><b>{a.name}</b><span className="muted small">{a.id.startsWith("fh:") ? l.fromHub : l.fromFedora} · {l.newest}</span></div><button className="wa-b x" aria-label={w.del} title={w.del} onClick={() => flip(a.id)}><Icon name="close" /></button></li>)}</ol></section>
      <div className="dialog-actions"><button className="btn primary" onClick={() => setOpen(false)}>{w.close}</button></div></div></div></Overlay>}
  </>;
}

const useRegion = () => { const loc = useT().locale; const r = new Intl.DisplayNames([loc], { type: "region" }), g = new Intl.DisplayNames([loc], { type: "language" }); return (x: string) => `${r.of(x.slice(3))} (${g.of(x.slice(0, 2))})`; };

/** Instellingen, met ernaast wat de installer altijd zelf vraagt. */
export function FedoraTab({ next }: { next: () => void }) {
  const w = useW(); const t = useT(); const l = useL(); const s = useFedora(); const region = useRegion(); const bad = pcBad(s.pc);
  const asks: [string, string, boolean][] = [[l.disk, l.diskB, false], [l.user, l.userB, false], ...(s.region ? [] : [[l.lang, "", false] as [string, string, boolean]]), [l.net, l.netB, true]];
  return <><div className="wh-win"><section className="card wa-win0"><div><strong>{l.f1}</strong><p className="muted small">{l.f1b}</p></div>
    <div className="ws-grid">
      <label><span className="small strong">{t.wsPc}</span><input className="text-in" value={s.pc} maxLength={15} placeholder={t.wsAuto.replace("Windows", "Fedora")} onChange={(e) => put({ pc: e.target.value.trim() })} /></label>
      <label><span className="small strong">{t.wsRegion}</span><select className="text-in" value={s.region} onChange={(e) => put({ region: e.target.value })}><option value="">{t.wsAsk.replace("Windows", "Fedora")}</option>{api.WIN_REGIONS.map((r) => <option key={r} value={r}>{region(r)}</option>)}</select></label></div>
    <div className="ws-group"><span className="small strong">{l.desk}</span><div className="ws-checks">{([["", l.gnome], ["kde", l.kde]] as const).map(([k, name]) => <label key={k} className="check"><input type="radio" name="desktop" checked={s.desktop === k} onChange={() => put({ desktop: k })} /><span>{name}</span></label>)}</div></div>
    {bad && <p className="warn">{winErr(t, "WIN_PC").replace("Windows", "Fedora")}</p>}</section>
    <aside className="card wh-asks"><strong>{l.askT}</strong><ul>{asks.map(([a, b, info]) => <li key={a}><i>{info ? "!" : "?"}</i><div><b>{a}</b>{b && <span className="muted small">{b}</span>}</div></li>)}</ul></aside></div>
    <div className="wa-next"><button className="btn primary" disabled={bad} onClick={next}>{w.next2} <Icon name="arrow" /></button></div></>;
}

/** Op een stick zetten; ontbreekt de kleine installer van Fedora, dan haalt Flashr die meteen op. */
export function FedoraStick() {
  const w = useW(); const t = useT(); const l = useL(); const h = useH(); const gb = useGb(); const s = useFedora(); const region = useRegion(); const bad = pcBad(s.pc);
  const [disks, setDisks] = useState<api.UsbDisk[] | null>(null); const [has, setHas] = useState<Record<string, api.FedoraStatus>>({}); const [busy, setBusy] = useState<{ id: string; p: number; name: string } | null>(null); const [error, setError] = useState("");
  const look = (d: api.UsbDisk[]) => Promise.all(d.map(async (x) => [x.id, await api.fedoraStatus(x.id).catch(() => ({ on: "", iso: null }) as api.FedoraStatus)] as const)).then((x) => setHas(Object.fromEntries(x)));
  useEffect(() => { api.listDisks().then((d) => { const k = d.filter((x) => x.hasEngine); setDisks(k); return look(k); }).catch(() => setDisks([])); }, []);
  const write = async (id: string, on: boolean) => {
    setError(""); setBusy({ id, p: 0, name: "" });
    try {
      await api.fedoraPut(id, on);
      // Het bouwen schrijft daarna het bootmenu opnieuw en koppelt de keuze aan de nieuwe ISO
      if (on && !has[id]?.iso) await api.startBuild({ diskId: id, itemIds: ["fedora-everything"], customIsos: [], mode: "update", gpt: false, secureBoot: true, filesystem: "exfat", reserveMb: 0, job: "catalog" }, (p) => { if (p.step === "downloads") setBusy({ id, p: p.progress, name: l.getting.replace("{p}", String(Math.round(p.progress * 100))) }); });
    } catch (e) { setError(String(e).replace(/^Error: /, "")); }
    await look(disks ?? []); setBusy(null);
  };
  const names = s.apps.map((id) => linuxApp(id)!.name); const set = [s.pc, s.region && region(s.region), s.desktop === "kde" ? "KDE Plasma" : "GNOME"].filter(Boolean).join(" · ");
  const line = (x?: api.FedoraStatus) => x?.on ? (x.iso ? l.ready.replace("{f}", x.iso) : l.noIsoOn) : x?.iso ?? l.noIso;
  return <div className="wa-cols"><section className="card"><div><strong>{w.p1}</strong><p className="muted small">{l.p1b}</p></div>
    {disks && !disks.length && <p className="muted">{w.noStick}</p>}
    <ol className="wa-list wa-sticks">{disks?.map((d) => { const x = has[d.id], b = busy?.id === d.id ? busy : null; return <li key={d.id}><i><Icon name="usb" /></i><div><b>{d.name}</b><span className="muted small">{b ? b.name || w.busyS : line(x)}</span>{!b && d.freeBytes != null && d.freeBytes > 0 && <span className="wh-free"><u style={{ width: `${100 - d.freeBytes / d.sizeBytes * 100}%` }} /><small>{h.free.replace("{f}", gb(d.freeBytes)).replace("{t}", gb(d.sizeBytes))}</small></span>}{b && <span className="fd-bar"><u style={{ width: `${b.p * 100}%` }} /></span>}</div>
      {x?.on && !b && <button className="btn small" disabled={!!busy} onClick={() => write(d.id, false)}>{w.takeOff}</button>}
      {x && !b && !(x.on === "same" && x.iso) && <button className="btn small primary" disabled={!!busy || bad} onClick={() => write(d.id, true)}>{!x.on ? w.putOn : x.iso ? w.upd : l.get}</button>}</li>; })}</ol>
    {bad && <p className="warn">{winErr(t, "WIN_PC").replace("Windows", "Fedora")}</p>}{error && <p className="warn">{error}</p>}</section>
    <div className="wh-right"><section className="card"><div className="wa-ctop"><strong>{w.sum}</strong><CopyList text={[...names, "", set].join("\n").trim()} /></div><dl className="wa-sum"><div><dt><Icon name="monitor" /> {w.t2}</dt><dd>{names.join(" · ") || l.noApps}</dd></div><div><dt><Icon name="gear" /> {l.t1}</dt><dd>{set}</dd></div></dl></section>
      <section className="card wh-how"><strong>{h.how}</strong><ol>{[[h.h1, h.h1b], [l.h2, h.h2b], [l.h3, l.h3b], [l.h4, l.h4b]].map(([a, b], i) => <li key={a}><i>{i + 1}</i><div><b>{a}</b><span className="muted small">{b}</span></div></li>)}</ol><p className="muted small">{l.secure}</p></section></div></div>;
}
