import { useEffect, useState, type ReactNode } from "react";
import { Icon, Overlay, useT } from "./App";
import { Switch } from "./FlashrNet";
import * as api from "./api";
import { READY, READY_CATS } from "./ready";
import { Tile } from "./WinApps";
import { catName } from "./winTexts";
import { updaterTexts } from "./updaterTexts";
import { AgainDialog, againText } from "./Reinstall";
import { againTexts } from "./againTexts";
import "./updater.css";

/* Tabblad Updater: stuurt drivers, BIOS en apps naar laptops met de Flashr-Client. */
type Want = { drivers: boolean; bios: boolean; update: boolean };
type Step = "new" | "away" | "wait" | "sent" | "idle" | "look" | "drv" | "app" | "bios" | "power" | "restart" | "done";
const put = (s: string, a: string | number, b: string | number = "", c = "") => s.replace("{a}", String(a)).replace("{b}", String(b)).replace("{c}", c);
/** Een laptop meldt zich elke 10 seconden. */
const AWAY = 35;
const stepOf = (s: api.Seat): Step => {
  const away = s.ago === null || s.ago > AWAY, r = s.report?.step as Step | undefined;
  return s.code ? "new" : away ? s.waiting ? "wait" : "away" : s.waiting ? "sent" : r || "idle";
};
const MOVING: Step[] = ["look", "drv", "app", "bios"];
const ICON: Record<Step, string> = { new: "plus", away: "moon", wait: "history", sent: "share", idle: "monitor", look: "search", drv: "download", app: "download", bios: "power", power: "power", restart: "refresh", done: "check" };
const title = (s: api.Seat) => [s.pc.maker, s.pc.model].filter(Boolean).join(" ") || s.name || s.ip;

/* Voorbeeldlaptops voor de demo: drivers, dan apps, de BIOS als laatste. */
type Demo = { id: string; model: string; bios: string; next: string; drivers: number; code?: string; away?: boolean; power?: boolean; has?: string[]; /** Al bijgewerkt. */ done?: string[]; sent?: { at: number; want: Want; apps: string[] }; /** Opnieuw inspoelen, gevraagd op `at`. */ again?: { at: number; net: boolean; free: boolean } };
const DEMO: Demo[] = [
  { id: "1", model: "ThinkPad T14 Gen 4", bios: "1.18", next: "1.24", drivers: 3 }, { id: "2", model: "ThinkPad L13 Gen 3", bios: "1.30", next: "", drivers: 2 },
  { id: "3", model: "ThinkBook 14 G6", bios: "LNCN38WW", next: "LNCN45WW", drivers: 4, power: true }, { id: "4", model: "ThinkPad X13 Gen 4", bios: "1.09", next: "1.15", drivers: 1, away: true },
  { id: "5", model: "ThinkPad E14 Gen 5", bios: "1.12", next: "1.21", drivers: 5, code: "482 913" }];
const DRV = ["Intel Wi-Fi 6E AX211", "Intel Iris Xe Graphics", "Realtek Audio", "Synaptics Fingerprint", "Intel Bluetooth"];
const DEMO_APPS = ["7zip.7zip", "VideoLAN.VLC", "Google.Chrome"];
const DEMO_HAS: Record<string, string[]> = { "1": ["Google.Chrome"], "2": ["7zip.7zip", "Google.Chrome", "VideoLAN.VLC"], "4": ["Mozilla.Firefox"] };
const DEMO_OLD: Record<string, [string, string]> = { "1Google.Chrome": ["142.0", "143.0"], "27zip.7zip": ["25.00", "25.01"] }, DEMO_V: Record<string, string> = { "7zip.7zip": "25.01", "VideoLAN.VLC": "3.0.21", "Google.Chrome": "143.0", "Mozilla.Firefox": "146.0" };
const nameOf = (id: string) => READY.find((a) => a.id === id)?.name ?? id;
/** In de demo duren de vijf minuten maar 8 seconden. */
const demoAgain = (s: api.Seat, g: NonNullable<Demo["again"]>, now: number): api.Seat => {
  const t = now - g.at, a = { net: g.net, free: g.free, stage: "", pct: 0 }, rep = (step: string, at = 0) => ({ ...s.report!, step, at, apps: [] });
  return t < 8 ? { ...s, again: a, report: rep("wipe", 300 - t * 37) } : !g.net ? { ...s, again: a, report: rep("wiping"), ago: t < 14 ? 1 : 60 } : t < 11 ? { ...s, again: a, report: rep("wiping") }
    : { ...s, ago: 60, report: rep("wiping"), again: { ...a, stage: t < 21 ? "boot" : "ready", pct: Math.min(95, (t - 11) * 10 + 5) } };
};
const demoSeat = (r: Demo, now: number): api.Seat => {
  const pc: api.PcInfo = { maker: "Lenovo", model: r.model, system: "Windows 11 Pro", bios: r.bios, biosDate: "", battery: 80, plugged: !r.power, locked: false };
  const had = [...(DEMO_HAS[r.id] ?? []), ...(r.has ?? [])], w = r.sent?.want, old = (id: string) => DEMO_OLD[r.id + id];
  const todo = [...(r.sent?.apps ?? []).filter((i) => !had.includes(i) || old(i)), ...(w?.update ? had.filter((i) => old(i) && !r.sent!.apps.includes(i)) : [])];
  const d = w?.drivers ? r.drivers : 0, a = todo.length, t = Math.floor((now - (r.sent?.at ?? 0)) / 2) - 1, got = r.away || !w ? [] : todo.slice(0, Math.max(0, t - d));
  const step: Partial<api.ClientReport> = !w || r.away ? {} : t < 0 ? { step: "look" } : t < d ? { step: "drv", at: t + 1, of: d, name: DRV[t] } : t < d + a ? { step: "app", at: t - d + 1, of: a, name: nameOf(todo[t - d]) }
    : { step: !w.bios || !r.next ? "done" : r.power && t < d + a + 5 ? "power" : "restart" };
  const apps: api.Has[] = [...new Set([...had, ...got])].map((id) => { const o = got.includes(id) || r.done?.includes(id) ? undefined : old(id); return { id, name: nameOf(id), version: o?.[0] ?? DEMO_V[id] ?? "1.0", newest: o?.[1] ?? "", state: o ? "old" : "ok", why: "", mine: true }; });
  const seat: api.Seat = { id: r.id, name: "", ip: "", code: r.code ?? "", pc, report: { pc, step: "idle", at: 0, of: 0, name: "", next: r.next, failed: [], job: 0, checked: 0, ...step, apps, about: { serial: `PF4XK${r.id}7${r.id}`, org: r.id === "1" ? "Contoso" : "", left: r.id === "3" } }, ago: r.away ? null : 1, waiting: !!r.away && !!w };
  return r.again ? demoAgain(seat, r.again, now) : seat;
};

export function Updater({ url, seats, windows, items, fresh }: { /** Leeg zolang de server uit staat. */ url: string; seats: api.Seat[]; /** Quick Assist bestaat alleen op Windows. */ windows: boolean; /** Wat er in het menu een Windows op kan zetten. */ items: { key: string; name: string }[]; /** Schakelaar voor nieuwe installaties. */ fresh: ReactNode }) {
  const x = updaterTexts(useT().locale);
  const [now, setNow] = useState(0), [demo, setDemo] = useState<Demo[]>(DEMO);
  const [copied, setCopied] = useState(false), [pick, setPick] = useState<string[]>(api.isDemo ? ["1", "2", "3"] : []), [err, setErr] = useState("");
  const [want, setWant] = useState<Want>({ drivers: true, bios: true, update: true }), [mine, setMine] = useState<string[]>(api.isDemo ? DEMO_APPS : []), [apps, setApps] = useState<string[]>([]), [choose, setChoose] = useState(false);
  const [help, setHelp] = useState<api.Seat | null>(null), [code, setCode] = useState(""), [gone, setGone] = useState<api.Seat | null>(null), [open, setOpen] = useState("");
  const g = againTexts(useT().locale), [ask, setAsk] = useState<string[]>([]);
  useEffect(() => { if (!url || !api.isDemo) return; const id = setInterval(() => setNow((n) => n + 1), 1000); return () => clearInterval(id); }, [url]);
  // De keuze uit de Deployer mogen laptops ook zelf installeren
  useEffect(() => { if (api.isDemo) return; api.readyApps().then((a) => { setMine(a.map((p) => p.id)); if (url) return api.clientOffer(a); }).catch((e) => setErr(String(e))); }, [url]);
  // Elke laptop kijkt of de gekozen apps er al op staan
  useEffect(() => { if (url) api.clientLook(apps.map((id) => ({ id, name: nameOf(id) }))).catch(() => {}); }, [url, apps]);
  const list = api.isDemo ? demo.map((r) => demoSeat(r, now)) : seats;
  const re = (s: api.Seat) => againText(g, s, s.ago === null || s.ago > AWAY);
  const free = (s: api.Seat) => { const a = re(s); return a ? a.done === "no" : !["new", "sent", ...MOVING].includes(stepOf(s)); };
  const on = list.filter((s) => pick.includes(s.id) && free(s)).map((s) => s.id);
  const any = want.drivers || want.bios || want.update || apps.length > 0, nApps = apps.length === 1 ? x.apps1 : put(x.appsN, apps.length);
  const what = [want.drivers && x.wDrv, want.bios && x.wBios, want.update && x.appUpd, apps.length > 0 && nApps].filter(Boolean).join(" · ");
  const act = (real: () => Promise<void>, pretend: () => void) => { setErr(""); if (api.isDemo) pretend(); else real().catch((e) => setErr(String(e))); };
  const send = () => { act(() => api.clientSend(on, { ...want, apps: apps.map((id) => ({ id, name: nameOf(id) })) }), () => setDemo(demo.map((r) => on.includes(r.id) ? { ...r, has: [...(r.has ?? []), ...(r.sent?.apps ?? [])], done: r.sent ? demoSeat(r, now).report!.apps.filter((a) => a.state === "ok").map((a) => a.id) : r.done, sent: { at: now, want, apps } } : r))); setPick([]); };
  const again = (net: boolean, off: boolean, key: string) => { act(() => api.clientAgain(ask, net, off, key), () => setDemo(demo.map((r) => ask.includes(r.id) ? { ...r, sent: undefined, again: { at: now, net, free: off } } : r))); setAsk([]); setPick([]); };
  const hold = (id: string) => act(() => api.clientStop(id), () => setDemo(demo.map((r) => r.id === id ? { ...r, again: undefined } : r)));
  const link = (id: string) => { act(() => api.clientAccept(id), () => setDemo(demo.map((r) => r.id === id ? { ...r, code: undefined } : r))); setPick([...pick, id]); };
  const forget = (id: string) => { act(() => api.clientForget(id), () => setDemo(demo.filter((r) => r.id !== id))); setGone(null); };
  const assist = (s: api.Seat) => { setCode(""); setHelp(s); act(api.quickAssist, () => {}); };
  const count = (s: api.Seat, state: string) => s.report?.apps.filter((a) => a.mine && a.state === state).length ?? 0;
  const text = (s: api.Seat, step: Step) => { const r = s.report, calm = ["idle", "done", "restart", "away"].includes(step), old = count(s, "old"), bad = count(s, "failed"), rest = (r?.failed.length ?? 0) - bad;
    const f = !calm ? "" : [old && put(x.nOld, old), bad && put(x.nBad, bad), rest > 0 && step !== "idle" && put(x.failed, rest)].filter(Boolean).map((l) => " · " + l).join("");
    return (step === "new" ? put(x.new, s.code) : step === "drv" ? put(x.drv, r!.at, r!.of, r!.name) : step === "app" ? put(x.app, "", "", r!.name) : x[step]) + f; };
  const toggle = (k: keyof Want, a: string, b: string) => <div className="up-opt"><span className="grow"><b>{a}</b><span className="muted small">{b}</span></span><Switch label={a} on={want[k]} set={() => setWant({ ...want, [k]: !want[k] })} /></div>;
  // Van de gekozen laptops, of anders van alle
  const among = list.filter((s) => !s.code && (!on.length || on.includes(s.id))), onIt = (id: string) => among.filter((s) => s.report?.apps.some((a) => a.id === id && (a.state === "ok" || a.state === "old"))).length;
  const shown = list.find((s) => s.id === open);
  const good = code.length >= 6;
  return <div className="up">
    <div className="up-side"><section className="card up-list"><div className="up-top"><strong>{x.list}</strong>{url && list.some(free) && <button className="btn small ghost" onClick={() => setPick(on.length ? [] : list.filter(free).map((s) => s.id))}>{on.length ? x.nobody : x.all}</button>}</div>
      {!url ? <p className="muted">{x.off}</p> : !list.length ? <p className="muted">{x.none}</p> : <ul>{list.map((s) => { const step = stepOf(s), is = on.includes(s.id), r = s.report, name = title(s), ag = s.code ? null : re(s), has = ag ? [] : r?.apps.filter((a) => a.mine) ?? []; return <li key={s.id} className={"s-" + (ag ? ag.done ? ag.done === "ok" ? "done" : "idle" : "drv" : step)}>
        {step === "new" ? <span className="up-ic"><Icon name="plus" /></span> : <button className={"up-ic" + (is ? " on" : "")} role="checkbox" aria-checked={is} aria-label={name} disabled={!free(s)} onClick={() => setPick(is ? pick.filter((i) => i !== s.id) : [...pick, s.id])}><Icon name={is ? "check" : ag ? ag.done ? ag.done === "ok" ? "check" : "monitor" : "refresh" : ICON[step]} /></button>}
        <span className="grow"><b>{name}</b><span className="small muted" title={r?.failed.map((f) => api.whyNot(x, f)).join("\n")}>{ag ? ag.text : <>{s.name && s.name !== name ? s.name + " · " : ""}{text(s, step)}</>}</span>{!!ag?.pct && <span className="up-bar"><i style={{ transform: `scaleX(${ag.pct})` }} /></span>}{!ag && (step === "drv" || step === "app") && <span className="up-bar"><i style={{ transform: `scaleX(${(r!.at - .5) / Math.max(1, r!.of)})` }} /></span>}{has.length > 0 && <button className="up-has" title={x.appsOn} aria-label={`${x.appsOn}: ${name}`} onClick={() => setOpen(s.id)}>{has.slice(0, 7).map((a) => <span key={a.id} className={"st-" + a.state}><Tile id={a.id} name={a.name} cat={READY.find((p) => p.id === a.id)?.cat ?? "own"} /></span>)}{has.length > 7 && <em>+{has.length - 7}</em>}</button>}</span>
        {step === "new" ? <button className="btn small primary" onClick={() => link(s.id)}>{x.link}</button> : ag?.stop ? <button className="btn small" onClick={() => hold(s.id)}>{g.stop}</button> : <>{!ag && s.pc.bios && <span className="muted small up-v">{r?.next && step !== "done" ? put(x.biosV, s.pc.bios, r.next) : put(x.biosOk, s.pc.bios)}</span>}
          {windows && (!ag || ag.done === "no") && step !== "away" && step !== "wait" && <button className="round-btn" title={x.help} aria-label={`${x.help}: ${name}`} onClick={() => assist(s)}><Icon name="eye" /></button>}
          <button className="round-btn" title={x.remove} aria-label={`${x.remove}: ${name}`} onClick={() => setGone(s)}><Icon name="close" /></button></>}</li>; })}</ul>}
      {err && <p className="warn">{err}</p>}</section>
    </div>
    <div className="up-side"><section className="card up-send"><strong>{x.what}</strong>
      {toggle("drivers", x.wDrv, x.wDrvB)}{toggle("bios", x.wBios, x.wBiosB)}{toggle("update", x.appUpd, x.appUpdB)}
      <div className="up-opt up-apps"><div className="up-top"><b>{x.wApps}</b><button className={"btn small" + (apps.length ? " ghost" : "")} onClick={() => setChoose(true)}>{!apps.length && <Icon name="plus" />} {apps.length ? x.change : x.pick}</button></div>
        {apps.length > 0 && <div className="up-chips">{apps.map((id) => <span key={id}><Tile id={id} name={nameOf(id)} cat={READY.find((a) => a.id === id)?.cat ?? "own"} />{nameOf(id)}{onIt(id) > 0 && <small title={put(x.onN, onIt(id), among.length)}>{onIt(id)}/{among.length}</small>}<button aria-label={put(x.off1, nameOf(id))} onClick={() => setApps(apps.filter((i) => i !== id))}><Icon name="close" /></button></span>)}</div>}</div>
      <button className="btn primary" disabled={!url || !on.length || !any} onClick={send}><Icon name="share" /> {!on.length ? x.send0 : on.length === 1 ? x.send1 : put(x.send, on.length)}</button>{on.length > 0 && any && <p className="muted small up-sum">{what}</p>}</section>
    <section className="card"><div><strong>{x.join}</strong><p className="muted small">{x.joinB}</p></div>
      {url && <div className="up-url"><Icon name="globe" /><b>{url}</b><button className="btn small" onClick={() => { navigator.clipboard?.writeText(url).catch(() => {}); setCopied(true); setTimeout(() => setCopied(false), 1500); }}><Icon name={copied ? "check" : "copy"} /> {x.copy}</button></div>}</section>
    <section className="card"><div className="up-opt"><span className="grow"><strong>{g.t}</strong><span className="muted small">{g.b}</span></span><button className="btn small" disabled={!url || !on.length} onClick={() => setAsk(on)}>{g.go}</button></div></section>
    <section className="card up-fresh"><strong>{x.fresh}</strong>{fresh}</section></div>
    {choose && <PickApps mine={mine} got={apps} set={setApps} onClose={() => setChoose(false)} />}
    {ask.length > 0 && <AgainDialog items={items} pcs={list.filter((s) => ask.includes(s.id)).map((s) => { const a = s.report?.about; return { id: s.id, name: title(s), serial: a?.serial ?? "", org: a?.org ?? "", left: !!a?.left }; })} onClose={() => setAsk([])} onGo={again} />}
    {shown && <Overlay><div className="sheet-back center" onClick={() => setOpen("")}><div className="dialog up-on" role="dialog" aria-label={x.appsOn} onClick={(e) => e.stopPropagation()} onKeyDown={(e) => e.key === "Escape" && setOpen("")}>
      <div><h2>{x.appsOn}</h2><p className="muted">{title(shown)}</p></div>
      <ul>{shown.report?.apps.filter((a) => a.mine).map((a) => <li key={a.id} className={"st-" + a.state}><Tile id={a.id} name={a.name} cat={READY.find((p) => p.id === a.id)?.cat ?? "own"} /><span className="grow"><b>{a.name}</b><span className="muted small">{a.state === "ok" ? put(x.stOk, a.version) : a.state === "old" ? put(x.stOld, a.version, a.newest) : a.state === "gone" ? x.stGone : api.whyNot(x, a.why)}</span></span><i><Icon name={a.state === "ok" ? "check" : a.state === "old" ? "refresh" : a.state === "gone" ? "moon" : "close"} /></i></li>)}</ul>
      <div className="dialog-actions"><button className="btn primary" autoFocus onClick={() => setOpen("")}>{x.close}</button></div></div></div></Overlay>}
    {help && <Overlay><div className="sheet-back center" onClick={() => setHelp(null)}><form className="dialog" role="dialog" aria-label={x.help} onClick={(e) => e.stopPropagation()} onKeyDown={(e) => e.key === "Escape" && setHelp(null)}
      onSubmit={(e) => { e.preventDefault(); if (!good) return; act(() => api.clientHelp(help.id, code), () => {}); setHelp(null); }}>
      <h2>{x.help}</h2><p className="muted">{title(help)}</p><p>{x.helpB}</p>
      <label className="up-code"><span className="small muted">{x.helpCode}</span><input autoFocus value={code} maxLength={12} autoComplete="off" spellCheck={false} onChange={(e) => setCode(e.target.value.replace(/[^a-z0-9]/gi, "").toUpperCase())} /></label>
      <div className="dialog-actions"><button type="button" className="btn" onClick={() => setHelp(null)}>{x.cancel}</button><button className="btn primary" disabled={!good}>{x.helpGo}</button></div></form></div></Overlay>}
    {gone && <Overlay><div className="sheet-back center" onClick={() => setGone(null)}><div className="dialog" role="dialog" aria-label={x.remove} onClick={(e) => e.stopPropagation()} onKeyDown={(e) => e.key === "Escape" && setGone(null)}>
      <h2>{x.remove}</h2><p className="muted">{title(gone)}</p><p>{x.removeB}</p>
      <div className="dialog-actions"><button className="btn" autoFocus onClick={() => setGone(null)}>{x.cancel}</button><button className="btn danger" onClick={() => forget(gone.id)}>{x.remove}</button></div></div></div></Overlay>}
  </div>;
}

/** Apps kiezen uit dezelfde lijst als de Deployer: zoeken, op soort, of in één keer je eigen keuze. */
function PickApps({ mine, got, set, onClose }: { mine: string[]; got: string[]; set: (ids: string[]) => void; onClose: () => void }) {
  const loc = useT().locale, x = updaterTexts(loc), nl = loc.startsWith("nl"), [cat, setCat] = useState("all"), [q, setQ] = useState(""), n = q.trim().toLowerCase();
  const own = mine.filter((id) => READY.some((a) => a.id === id)), all = own.length > 0 && own.every((id) => got.includes(id));
  const hits = READY.filter((a) => n ? `${a.name} ${a.nl} ${a.en} ${a.id}`.toLowerCase().includes(n) : cat === "all" || (cat === "got" ? got.includes(a.id) : a.cat === cat));
  if (n) hits.sort((a, b) => Number(b.name.toLowerCase().startsWith(n)) - Number(a.name.toLowerCase().startsWith(n)));
  return <Overlay><div className="sheet-back center" onClick={onClose}><div className="dialog up-pick" role="dialog" aria-label={x.pick} onClick={(e) => e.stopPropagation()} onKeyDown={(e) => e.key === "Escape" && onClose()}>
    <div><h2>{x.pick}</h2><p className="muted small">{x.appsB}</p></div>
    <div className="wa-find"><label className="search"><Icon name="search" /><input autoFocus value={q} onChange={(e) => setQ(e.target.value)} placeholder={put(x.find, READY.length)} /></label>{own.length > 0 && <button className={"btn" + (all ? " primary" : "")} aria-pressed={all} onClick={() => set(all ? got.filter((id) => !own.includes(id)) : [...new Set([...got, ...own])])}><Icon name={all ? "check" : "store"} /> {x.from}</button>}</div>
    <div className="wa-cats">{[["all", x.all2], ["got", `${x.chosen} (${got.length})`], ...READY_CATS.map((c) => [c.id, catName(loc, c)])].map(([id, l]) => <button key={id} className={"chip-btn" + (!n && cat === id ? " on" : "")} onClick={() => { setCat(id); setQ(""); }}>{l}</button>)}</div>
    <div className="up-scroll">{hits.length ? <div className="wa-apps">{hits.map((a) => { const on = got.includes(a.id); return <button key={a.id} className={"wa-app" + (on ? " on" : "")} aria-pressed={on} title={a.id} onClick={() => set(on ? got.filter((i) => i !== a.id) : [...got, a.id])}><Tile id={a.id} name={a.name} cat={a.cat} /><span><b>{a.name}</b><small>{nl ? a.nl : a.en}</small></span><em aria-hidden><Icon name={on ? "check" : "plus"} /></em></button>; })}</div> : <p className="muted">{x.noHit}</p>}</div>
    <div className="dialog-actions"><span className="muted grow">{got.length === 1 ? x.apps1 : put(x.appsN, got.length)}</span><button className="btn primary" onClick={onClose}>{x.close}</button></div></div></div></Overlay>;
}
