/** FlashrNet-pagina: bovenaan het netwerk zelf (server, kabels, schermen van de andere pc's), daaronder alleen wat je nu nodig hebt. */
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { Updater } from "./Updater";
import { updaterTexts } from "./updaterTexts";
import * as api from "./api";
import type { Catalog, Item, UsbDisk } from "./api";
import { AppIcon, DemoPcScreen, Flashy, Header, Icon, LookPicker, NbCatalog, NbStats, NbSticks, Overlay, useGb, useT } from "./App";
import { Select } from "./Select";
import { fill } from "./i18n";
import { NB_DEF, NO_CARD, autosOf, closed, forget, getNet, offlineMode, put, setNet as set, startNet, useNet } from "./net";
import { netTexts, type NetTexts } from "./netTexts";
import "./flashrnet.css";

type State = "wait" | "menu" | "get" | "load" | "done" | "stuck" | "blocked" | "off";
/** pct null = onbekend hoeveel er nog komt */
type Pc = { id: string; ip: string; name: string; state: State; pct: number | null; key: string; sys: string; bios?: boolean; bytes: number; ago: number };
const useX = () => netTexts(useT().locale);
export const Switch = ({ on, set, label, disabled }: { on: boolean; set: () => void; label: string; disabled?: boolean }) =>
  <button className={"switch" + (on ? " on" : "")} aria-pressed={on} aria-label={label} disabled={disabled} onClick={set}><span /></button>;
const Line = ({ title, sub, children }: { title: string; sub?: string; children: React.ReactNode }) =>
  <div className="fn-line"><div className="grow"><strong>{title}</strong>{sub && <span className="muted small">{sub}</span>}</div>{children}</div>;
/** Bestanden voor Intune, van één pc (`id`) of van alle pc's die zich gemeld hebben. */
const Intune = ({ hw, id }: { hw: Record<string, api.NbHw>; id?: string }) => {
  const x = useX(), [note, setNote] = useState("");
  const list = Object.entries(hw).filter(([k, h]) => h.serial && (!id || k === id)).map(([, h]) => h), ready = list.filter((h) => h.hash).length;
  if (!list.length) return null;
  const save = (hash: boolean) => api.nbIntune(id ?? null, hash).then((p) => { if (!p) return; setNote(p); void api.openPath(p).catch(() => {}); }).catch((e) => setNote(String(e)));
  return <Line title="Autopilot" sub={note || (id ? ready ? x.apReady : x.apWait : fill(x.apAll, { a: ready, b: list.length }))}>
    <button className="btn small-btn" disabled={!ready} onClick={() => save(true)}><Icon name="download" /> {x.apHash}</button>
    <button className="btn small-btn" title={x.apListSub} onClick={() => save(false)}><Icon name="download" /> {x.apList}</button></Line>;
};
const stateText = (x: NetTexts, p: Pc) => { const t = { wait: x.sWait, menu: x.sMenu, get: x.sGet, load: x.sLoad, done: x.sDone, stuck: x.sStuck, blocked: x.sBlocked, off: x.sOff }[p.state]; return (p.state === "load" || p.state === "get") && p.pct !== null ? `${t} ${p.pct}%` : t; };

/** Wat er op het scherm van een pc staat, in het klein. */
function Screen({ pc, catalog, live }: { pc?: Pc; catalog: Catalog; live: boolean }) {
  const key = pc?.key ?? "", id = key.startsWith("win:") ? key.split(":")[1] : key;
  const it = catalog.items.find((i) => i.id === id) ?? (pc?.sys ? { id: key, name: pc.sys } as Item : null);
  const s = pc?.state ?? "vacant", busy = s === "load" || s === "get";
  return <span className={"fn-scr " + s}>
    {s === "vacant" && <b>{live ? "Boot" : ""}</b>}
    {s === "wait" && <b className="q">?</b>}
    {s === "blocked" && <Icon name="lock" />}
    {s === "stuck" && <b>!</b>}
    {s === "menu" && <span className="tiles">{[0, 1, 2, 3, 4, 5].map((i) => <i key={i} />)}</span>}
    {(busy || s === "done") && it && <AppIcon item={it} size={busy ? 24 : 32} />}
    {busy && <span className={"bar" + (pc!.pct === null ? " any" : "")}><i style={{ width: `${pc!.pct ?? 35}%` }} /></span>}
  </span>;
}

/** Het netwerk: server links, verdeler, en acht plekken met nette kabels ernaartoe. */
function Scene({ st, pcs, catalog, direct, open }: { st: api.NbState | null; pcs: Pc[]; catalog: Catalog; direct: boolean; open: (id: string) => void }) {
  const x = useX();
  const box = useRef<HTMLDivElement>(null); const [w, setW] = useState(690);
  useLayoutEffect(() => { const f = () => box.current && setW(box.current.clientWidth); f(); const ro = new ResizeObserver(f); ro.observe(box.current!); return () => ro.disconnect(); }, []);
  const cols = direct ? 1 : w > 680 ? 4 : w > 570 ? 3 : 2, rows = direct ? 1 : 2, seats = cols * rows, mid = 152;
  const left = 226, step = (w - left - 8) / cols;
  const live = !!st?.running, lit = live || !!st?.starting;
  const seat = (i: number) => { const c = Math.floor(i / rows), r = i % rows; return { x: left + step * (c + .5), r, y: direct ? mid - 32 : r ? 190 : 48, lane: direct ? mid : r ? mid + 4 + (cols - 1 - c) * 7 : mid - 4 - (cols - 1 - c) * 7 }; };
  const all = Array.from({ length: seats }, (_, i) => ({ ...seat(i), pc: pcs[i] }));
  const more = pcs.length - seats;
  const path = (s: typeof all[number]) => direct ? `M150 ${mid}H${s.x - 50}` : s.r ? `M190 ${s.lane}H${s.x - 9}Q${s.x} ${s.lane} ${s.x} ${s.lane + 9}V${s.y + 6}` : `M190 ${s.lane}H${s.x - 9}Q${s.x} ${s.lane} ${s.x} ${s.lane - 9}V${s.y + 60}`;
  const busy = all.some((s) => s.pc?.state === "load");
  return <div className={"fn-scene" + (lit ? " lit" : "")} ref={box}>
    <svg width={w} height="304" aria-hidden>
      {!direct && <path className="cable main" d={`M126 ${mid}H172`} />}
      {all.map((s, i) => <path key={i} className={"cable " + (s.pc?.state ?? "vacant")} pathLength={1} style={{ transitionDelay: `${i * 50}ms` }} d={path(s)} />)}
      {all.map((s, i) => s.pc?.state === "load" && <path key={"f" + i} className="flow" d={path(s)} />)}
      {busy && !direct && <path className="flow" d={`M126 ${mid}H172`} />}
      {!direct && <g className="hub"><rect x="166" y={mid - 34} width="30" height="68" rx="9" />
        {all.map((s, i) => <circle key={i} cx="181" cy={s.lane} r="2.4" className={s.pc?.state ?? "vacant"} style={{ animationDelay: `${i * 130}ms` }} />)}</g>}
    </svg>
    <div className={"fn-server" + (st?.starting ? " wait" : live ? " on" : "")}><span><svg viewBox="215 259 95 131" aria-hidden><path transform="rotate(14 258 330)" d="M237.7 264.5 L292.8 264.5 L286.6 285.3 L260.6 285.3 L256.4 301.9 L284.5 301.9 L232.5 395.5 L245.0 323.8 L223.2 323.8 Z" /></svg></span><em>{x.thisPc}</em></div>
    {all.map((s, i) => {
      const inner = <><Screen pc={s.pc} catalog={catalog} live={!!st?.running} /><span className="foot" /></>;
      const css = { left: s.x - 50, top: s.y, "--i": i } as React.CSSProperties;
      return s.pc ? <button key={s.pc.id} className={"fn-seat " + s.pc.state + (s.r ? " low" : "")} style={css} onClick={() => open(s.pc!.id)} title={x.open}>
        {inner}<span className="cap"><strong>{s.pc.name || s.pc.ip}</strong><small>{stateText(x, s.pc)}</small></span></button>
        : <div key={"e" + i} className="fn-seat vacant" style={css}>{inner}</div>;
    })}
    {more > 0 && <span className="fn-more">{fill(x.more, { n: more })}</span>}
  </div>;
}

/** Snelheid van de laatste minuut, gevuld. */
function Traffic({ data }: { data: number[] }) {
  const max = Math.max(1, ...data) * 1.12, n = Math.max(data.length - 1, 0);
  const pts = data.map((v, i) => `${600 - (n - i) * (600 / 59)},${110 - (v / max) * 104}`);
  return <svg className="fn-traffic" viewBox="0 0 600 110" preserveAspectRatio="none" aria-hidden>
    <defs><linearGradient id="fnfill" x1="0" x2="0" y1="0" y2="1"><stop offset="0" stopColor="var(--blue)" stopOpacity=".32" /><stop offset="1" stopColor="var(--blue)" stopOpacity="0" /></linearGradient></defs>
    {[28, 56, 84].map((y) => <line key={y} x1="0" x2="600" y1={y} y2={y} />)}
    {pts.length > 1 && <><polygon fill="url(#fnfill)" points={`${600 - n * (600 / 59)},110 ${pts.join(" ")} 600,110`} /><polyline points={pts.join(" ")} /></>}
  </svg>;
}

const LOG_BAD = /fail|stuck|error|could not|cannot|broke off|does not have/i;
const clock = (at: number) => new Date(at * 1000).toLocaleTimeString("en-GB");
/** Logboek als tekst om te delen: datum en tijdzone bovenaan, elke regel met de tijd. */
const logText = (log: api.NbLog[]) => [`FlashrNet log, ${new Date((log[0]?.at ?? 0) * 1000).toString().replace(/ \(.*/, "")}`, ...log.map((l) => `${clock(l.at)}  ${l.msg}`)].join("\n");

export function FlashrNetPage({ catalog }: { catalog: Catalog }) {
  const t = useT(), n = t.nb, x = useX(), gb = useGb(), pr = useNet();
  const [nics, setNics] = useState<api.NbIface[]>([]), [offers, setOffers] = useState<api.NbOffer[]>([]), [sticks, setSticks] = useState<UsbDisk[]>([]);
  const [st, setSt] = useState<api.NbState | null>(null), [err, setErr] = useState<string | null>(null);
  const [tab, setTab] = useState("over"), [sec, setSec] = useState("access"), [pcOpen, setPcOpen] = useState<string | null>(null);
  const [q, setQ] = useState(""), [copied, setCopied] = useState(""), [tech, setTech] = useState(false), [logQ, setLogQ] = useState(""), [logF, setLogF] = useState("all"), [pre, setPre] = useState<number | null>(null), [platform, setPlatform] = useState("windows");
  const [rate, setRate] = useState<number[]>([]); const last = useRef<Record<string, number> | null>(null);
  const [health, setHealth] = useState<api.NbHealth | null>(null), [stats, setStats] = useState<api.NbSession[]>([]);
  const [cleaned, setCleaned] = useState(""), [msg, setMsg] = useState("");
  const on = !!st && (st.running || st.starting), offline = offlineMode();

  useEffect(() => { let live = true; const f = () => api.nbState().then((s) => live && setSt(s)); f(); const id = setInterval(f, 1000); return () => { live = false; clearInterval(id); }; }, []);
  // Snelheid: wat er per pc bij kwam. Een pc die opnieuw begint telt weer vanaf nul.
  useEffect(() => {
    if (!st?.running) { last.current = null; return; }
    const cur = Object.fromEntries(st.clients.map((c) => [c.id, c.bytes])), old = last.current;
    if (old) { const d = Object.entries(cur).reduce((a, [id, b]) => a + (b >= (old[id] ?? 0) ? b - (old[id] ?? 0) : b), 0); setRate((r) => [...r.slice(-59), d]); }
    last.current = cur;
  }, [st]);
  useEffect(() => { if (on) return; const f = () => api.nbInterfaces().then(setNics).catch(() => {}); f(); const id = setInterval(f, 4000); return () => clearInterval(id); }, [on]);
  useEffect(() => { api.listDisks().then((d) => setSticks(d.filter((x) => x.hasEngine))).catch(() => {}); api.platform().then(setPlatform).catch(() => {}); }, []);
  const loadOffers = () => api.nbItems(pr.disk, pr.whole, pr.win).then(setOffers);
  useEffect(() => { loadOffers(); }, [pr.disk, pr.whole, JSON.stringify(pr.win)]);
  const recheck = () => api.nbHealth(pr.port).then(setHealth).catch(() => setHealth(null));
  useEffect(() => { recheck(); }, [pr.port, st?.running, sec]);
  useEffect(() => { api.nbStats().then(setStats); }, [st?.notes.length, pcOpen]);

  const nic = nics.find((x) => x.name === pr.nic) ?? nics[0];
  const names = pr.names, { once, groups, groupOf, groupDef, hours, locks } = pr, autos = autosOf(pr);
  const paused = pr.paused || closed(hours);
  const shown = offers.filter((o) => !pr.hidden.includes(o.key));
  const start = async () => { setErr(null); try { await startNet(); api.nbState().then(setSt); } catch (e) { setErr(e === NO_CARD ? n.noNic : String(e)); } };
  const missing = shown.filter((o) => !o.present && o.source === "catalog");
  const preload = async () => { setPre(0); try { await api.libraryFetch(missing.map((o) => o.key), (p) => setPre(p), "netboot"); } catch (e) { setErr(String(e)); } setPre(null); loadOffers(); };
  const clean = async () => { await api.nbClean(); await new Promise((r) => setTimeout(r, 1500)); const h = await api.nbHealth(pr.port); setHealth(h); setCleaned(h.temp > 0 ? x.inUse : x.cleaned); setTimeout(() => setCleaned(""), 4000); };
  const dhcp = st?.running ? ({ link: [n.dLink, "blue"], wait: [n.dWait, "blue"], on: [n.dOn, "ok"] } as Record<string, [string, string]>)[st.dhcp ?? ""] : undefined;
  const downs = st?.items.filter((i) => i.status === "down").length ?? 0, failed = st?.items.filter((i) => i.status === "failed").length ?? 0;
  const logRows = (st?.log ?? []).filter((l) => l.msg.toLowerCase().includes(logQ.trim().toLowerCase()) && (logF === "all" || (logF === "pc" ? /^(PC |\d+\.\d+\.\d+\.\d+|[0-9a-f]{2}:)/.test(l.msg) : LOG_BAD.test(l.msg) || /blocked|wrong|not /i.test(l.msg))));
  const fmtB = (b: number) => b >= 1_073_741_824 ? gb(b) : `${Math.round(b / 1_048_576)} MB`;
  const time = (s: number) => new Date(s * 1000).toLocaleTimeString(t.locale, { timeStyle: "short" });
  const ready = st?.running ? st.items.filter((i) => ["linux", "try", "windows", "sanboot"].includes(i.status)).length : shown.filter((o) => o.present).length;
  const addr = st?.running ? st.ip : nic?.direct ? n.dIp : nic?.ip ?? "—";
  const copy = (k: string, v: string) => { navigator.clipboard?.writeText(v).catch(() => {}); setCopied(k); setTimeout(() => setCopied(""), 1500); };
  const up = st?.running && st.since ? Math.max(0, Math.floor(Date.now() / 1000 - st.since)) : 0;
  const total = st?.clients.reduce((a, c) => a + c.bytes, 0) ?? 0;
  // Zonder eigen naam heet een pc naar zijn merk en model
  const model = (id: string) => { const h = st?.hw?.[id]; return h ? `${h.maker} ${h.model}`.trim() : ""; };
  const pcs: Pc[] = st?.running ? [
    ...st.pending.map((p): Pc => ({ id: p.id, ip: p.ip, name: names[p.id] || model(p.id), state: "wait", pct: null, key: "", sys: "", bytes: 0, ago: 0 })),
    ...st.clients.filter((c) => !st.pending.some((p) => p.id === c.id)).map((c): Pc => {
      const item = st.items.find((i) => i.key === c.key);
      return { id: c.id, ip: c.ip, name: names[c.id] || names[c.ip] || model(c.id), bios: c.bios, key: c.key, sys: c.name, bytes: c.bytes, ago: c.ago, state: pr.blocked.includes(c.id) ? "blocked" : c.state,
        pct: c.state === "get" ? Math.round((item?.pct ?? 0) * 100) : c.total ? Math.min(100, Math.floor(c.bytes / c.total * 100)) : null };
    })].sort((a, b) => a.ip.localeCompare(b.ip, undefined, { numeric: true })) : [];
  // Bekende pc's die nu niet meedoen: die kun je alvast instellen
  const away = [...new Set([...Object.keys(names), ...Object.keys(groupOf), ...pr.blocked])].filter((id) => !pcs.some((p) => p.id === id || p.ip === id)).map((id): Pc => ({ id, ip: "", name: names[id] ?? "", state: pr.blocked.includes(id) ? "blocked" : "off", pct: null, key: "", sys: "", bytes: 0, ago: 0 }));
  const all = [...pcs, ...away];
  const waiting = pcs.filter((p) => p.state === "wait"), loading = pcs.filter((p) => p.state === "load").length;
  const pc = all.find((p) => p.id === pcOpen);
  const mine = pc ? stats.filter((s) => s.id === pc.id || !s.id && s.ip === pc.ip) : [];
  const go = (s: string) => { setTab("ctl"); setSec(s); };
  const checks: [boolean, string, string?][] = [
    [!!nic, nic ? nic.direct ? `${nic.name}: ${n.dNic}` : fill(n.hNic, { nic: nic.name, ip: nic.ip }) : n.noNic, "net"],
    [!!st?.running || !!health?.portFree, fill(st?.running || health?.portFree ? n.hPort : n.hPortNo, { p: pr.port }), "net"],
    [pr.fw, pr.fw ? x.fwOk : x.fwNo, "net"],
    [ready > 0, fill(x.itemsOk, { a: ready, b: shown.length - ready })],
    [(health?.free ?? 0) > 5e9, health?.free ? fill(x.room, { g: gb(health.free) }) : x.roomNo, "store"],
  ];
  const full: [boolean, string][] = [[!!st?.running, st?.running ? n.hRun : n.hRunNo], [!!nic, checks[0][1]], [checks[1][0], fill(checks[1][0] ? n.hPort : n.hPortNo, { p: pr.port })],
    [(health?.free ?? 0) > 20e9, health?.free ? fill(health.free > 20e9 ? n.hSpace : n.hSpaceLow, { s: gb(health.free) }) : x.roomNo], [pr.fw, pr.fw ? n.hFw : n.hFwNo],
    [ready > 0, ready ? fill(n.hItems, { n: ready }) : n.hItemsNo], [(st?.requests ?? 0) > 0, st?.requests ? n.hReq : n.hReqNo], ...(failed ? [[false, fill(n.hFail, { n: failed })] as [boolean, string]] : [])];
  const okN = full.filter((c) => c[0]).length;
  const allow = (p: Pc, ok: boolean) => { if (ok) { set({ known: [...pr.known, p.id] }); setTimeout(() => setPcOpen(p.id), 600); } else set({ blocked: [...pr.blocked, p.id] }); };
  // Wie nu al meedoet hoeft niet alsnog te wachten
  const setApprove = () => set({ approve: !pr.approve, known: pr.approve ? pr.known : [...new Set([...pr.known, ...pcs.filter((p) => p.state !== "wait").flatMap((p) => [p.id, p.ip]), ...stats.flatMap((s) => s.id ? [s.id] : [])])] });
  const block = (p: Pc) => set(p.state === "blocked" ? { blocked: pr.blocked.filter((i) => i !== p.id) } : { blocked: [...pr.blocked, p.id] });
  const goBtn = <button className={"btn fn-go " + (on ? "danger" : "primary")} disabled={!!st?.starting} onClick={on ? () => api.nbStop().then(() => api.nbState()).then(setSt) : start}><Icon name={on ? "close" : "power"} /> {on ? n.stop : n.start}</button>;
  const sys = (st?.running ? st.items.map((i) => ({ key: i.key, name: i.name })) : shown.map((o) => ({ key: o.key, name: o.name })));
  const sysName = (k: string) => sys.find((s) => s.key === k)?.name ?? k;
  const part = (b: number) => `${b && health ? Math.max(1, b / (health.library + health.temp + (health.free ?? 0)) * 100) : 0}%`;
  const status = (i: api.NbItem | null, o?: api.NbOffer) => {
    const s = i?.status ?? (o?.present ? "ready" : "missing");
    const [l, c] = ({ linux: [n.stOk, "ok"], windows: [n.stOk, "ok"], ready: [n.stOk, "ok"], try: [n.stTry, "warn"], sanboot: [n.stSan, "warn"], missing: [n.stMissing, "muted"], down: [fill(n.stDown, { p: Math.round((i?.pct ?? 0) * 100) }), "blue"], checking: [n.stCheck, "blue"], failed: [n.stFail, "bad"] } as Record<string, [string, string]>)[s] ?? [s, "muted"];
    return <span className={"nb-chip " + c}>{l}{i?.temp ? ` · ${n.stTemp}` : ""}</span>;
  };
  const quick: { ic: string; l: string; v: string; on: boolean; act: () => void }[] = [
    { ic: "power", l: x.qPause, v: pr.paused ? x.qPauseOn : x.off, on: pr.paused, act: () => set({ paused: !pr.paused }) },
    { ic: "users", l: x.qNew, v: pr.approve ? x.qNewOn : x.qNewOff, on: pr.approve, act: setApprove },
    { ic: "key", l: x.qCode, v: pr.pin ? locks.length ? fill(x.qCodeN, { n: locks.length }) : x.on : x.none, on: !!pr.pin, act: () => go("access") },
    { ic: "gauge", l: x.qSpeed, v: pr.limit ? fill(x.max, { n: pr.limit }) : x.free, on: !!pr.limit, act: () => go("net") },
    { ic: "history", l: x.qStop, v: st?.running && st.stopAt > 0 ? fill(x.at, { t: time(st.stopAt) }) : pr.stopAfter ? fill(x.after, { m: pr.stopAfter }) : x.no, on: pr.stopAfter > 0, act: () => go("time") },
    { ic: "info", l: x.qMsg, v: pr.banner || x.none, on: !!pr.banner, act: () => go("look") },
  ];
  const SECS: [string, string, string][] = [["access", x.access, "shield"], ["look", x.look, "sparkle"], ["time", x.times, "history"], ["net", x.net, "globe"], ["store", x.store, "disk"], ["sticks", x.sticks, "usb"], ["stats", x.history, "chart"], ["help", x.help, "info"]];
  const how = fill(n.howText, { ip: st?.running ? st.ip : nic?.ip ?? "" }) + (pr.pin ? fill(n.howCode, { pin: pr.pin }) : "");
  const Wait = () => waiting.length ? <div className="fn-wait">{waiting.map((p) => <div key={p.id}><span className="fn-q">?</span><span className="grow"><strong>{x.newPc}</strong><span className="muted small">{p.ip}{p.id !== p.ip && ` · ${p.id}`}</span></span>
    <button className="btn small-btn" onClick={() => allow(p, false)}>{x.deny}</button><button className="btn primary small-btn" onClick={() => allow(p, true)}><Icon name="check" /> {x.allow}</button></div>)}</div> : null;

  const pcRow = (p: Pc) => <div key={p.id} className={"fn-pc " + p.state}>
    <button className="fn-pcmain" onClick={() => setPcOpen(p.id)}><Screen pc={p} catalog={catalog} live={!!st?.running} />
      <span className="grow"><strong>{p.name || p.ip || p.id}</strong><span className="muted small">{p.name ? (p.ip || p.id) + " · " : ""}{names[p.id] && model(p.id) ? model(p.id) + " · " : ""}{stateText(x, p)}{p.sys ? ` · ${p.sys}` : ""}{p.ago >= 60 ? ` · ${fill(n.cIdle, { m: Math.floor(p.ago / 60) })}` : ""}</span></span></button>
    {once[p.id] && <span className="nb-chip blue fn-next">{fill(x.nextIs, { n: sysName(once[p.id]) })}</span>}
    <span className="small muted fn-by">{p.bytes ? fmtB(p.bytes) : ""}</span>
    <button className="btn small-btn" onClick={() => block(p)}><Icon name={p.state === "blocked" ? "check" : "lock"} /> {p.state === "blocked" ? n.unblock : n.block}</button>
    <button className="round-btn" aria-label={x.open} onClick={() => setPcOpen(p.id)}><Icon name="chevR" /></button>
  </div>;

  return <div className="page nb-page fn-page">
    <Header title="FlashrNet" sub={n.sub}>
      <div className="seg fn-tabs">{([["over", x.over, "gauge"], ["pcs", x.pcs, "monitor"], ["menu", x.menu, "store"], ["upd", updaterTexts(t.locale).tab, "refresh"], ["ctl", x.admin, "gear"]] as string[][]).map(([k, l, ic]) =>
        <button key={k} className={tab === k ? "on" : ""} onClick={() => setTab(k)}><Icon name={ic} /> {l}{k === "pcs" && waiting.length > 0 && <i className="fn-badge">{waiting.length}</i>}</button>)}</div>
    </Header>
    {(err || st?.error) && <p className="warn">{err ?? st?.error}</p>}
    {st?.running && st.fwBlocked && st.requests === 0 && <p className="warn">{fill(n.dFw, { p: ({ Private: n.fwPrivate, Domain: n.fwDomain } as Record<string, string>)[st.fwBlocked] ?? n.fwPublic })}</p>}
    {st?.running && st.dhcp === "foreign" && <p className="warn">{n.dForeign}</p>}

    {tab === "over" ? <>
      <div className={"fn-stage" + (st?.running ? " on" : "")}>
        <div className="fn-ctl">
          <span className="fn-state"><i className={"nb-dot" + (st?.running ? " on" : on ? " wait" : "")} />{st?.running ? pr.paused ? x.pausedT : paused ? x.closedT : n.running : on ? n.starting : n.stopped}</span>
          <span className="fn-ip">{addr}{(st?.running || !nic?.direct) && <button className="round-btn" title={n.copy} onClick={() => copy("ip", addr)}><Icon name={copied === "ip" ? "check" : "copy"} /></button>}</span>
          <span className="muted small">{st?.running ? fill(x.live, { n: pcs.length, l: loading, m: Math.floor(up / 60) }) : nic?.direct ? n.dHow : fill(x.offLine, { n: nic?.name ?? "", s: shown.length })}</span>
          {dhcp && <span className={"nb-chip " + dhcp[1]}>{dhcp[0]}</span>}
          {goBtn}
        </div>
        <Scene st={st} pcs={pcs} catalog={catalog} direct={!!nic?.direct} open={setPcOpen} />
      </div>
      <Wait />
      {st?.running ? <>
        <div className="fn-two">
          <div className="card fn-speed">
            <div className="fn-sp"><span><b>{Math.round((rate[rate.length - 1] ?? 0) / 1e6)}</b> MB/s</span><span className="muted small">{fill(x.sent, { b: fmtB(total), r: ready, t: st.items.length })}{downs ? `, ${fill(x.downs, { n: downs })}` : ""} · {fill(x.reqs, { n: st.requests })}</span></div>
            <Traffic data={rate} />
          </div>
          <div className="fn-quick">{quick.map((b) => <button key={b.l} className={b.on ? "on" : ""} onClick={b.act}><Icon name={b.ic} /><span><strong>{b.l}</strong><small>{b.v}</small></span></button>)}</div>
        </div>
        <div className="card">
          <div className="panel-head wide"><strong className="grow">{x.happens}</strong>{tech && <input className="lib-search" placeholder={n.logSearch} value={logQ} onChange={(e) => setLogQ(e.target.value)} />}
            <div className="seg mini"><button className={tech ? "" : "on"} onClick={() => setTech(false)}>{x.short}</button><button className={tech ? "on" : ""} onClick={() => setTech(true)}>{x.tech}</button></div></div>
          {tech ? <><div className="nb-logbar"><div className="seg mini">{([["all", n.logAll], ["pc", n.logPc], ["err", n.logErr]] as const).map(([k, l]) => <button key={k} className={logF === k ? "on" : ""} onClick={() => setLogF(k)}>{l}</button>)}</div>
              <button className="btn small-btn" onClick={() => copy("log", logText(st.log))}><Icon name={copied === "log" ? "check" : "copy"} /> {copied === "log" ? n.copied : n.copyLog}</button></div><div className="nb-log">{logRows.length === 0 && <span className="muted">{n.logEmpty}</span>}{logRows.slice(-400).reverse().map((l, i) => <div key={i} className={LOG_BAD.test(l.msg) ? "bad" : ""}><span className="muted">{clock(l.at)}</span> {l.msg}</div>)}</div></>
            : <div className="fn-feed">{st.notes.length === 0 && <span className="muted">{x.noFeed}</span>}
              {[...st.notes].reverse().slice(0, 6).map((e) => { const who = names[e.id] || names[e.ip] || (model(e.id) ? `${model(e.id)} (${e.ip})` : e.ip); return <button key={e.kind + e.id + e.name + e.at} className={e.kind} onClick={() => e.id && e.kind !== "new" && setPcOpen(e.id)}><Icon name={{ stuck: "close", dl: "download", new: "users", boot: "check" }[e.kind]} />
                <span className="grow"><strong>{e.kind === "dl" ? e.name : who}</strong> {fill({ boot: x.fBoot, dl: x.fDl, stuck: x.fStuck, new: x.fNew }[e.kind], { n: e.name })}</span><span className="muted small">{time(e.at)}</span></button>; })}</div>}
        </div>
        {api.isDemo && <DemoPcScreen st={st} pr={{ ...pr, paused, autos: { ...autos, ...once } }} catalog={catalog} />}
      </> : <div className="fn-two off">
        <div className="card fn-steps"><Flashy mood="happy" size={104} />
          <ol><li><b>{x.s1}</b><span>{x.s1b}</span></li><li><b>{x.s2}</b><span>{x.s2b}</span></li><li><b>{x.s3}</b><span>{x.s3b}</span></li></ol></div>
        <div className="card"><div className="panel-head wide"><strong className="grow">{checks.every((c) => c[0]) ? x.allOk : x.nearOk}</strong></div>
          <div className="fn-checks">{checks.map(([ok, l, to]) => <button key={l} className={ok ? "ok" : "no"} disabled={!to} onClick={() => to && go(to)}><Icon name={ok ? "check" : "close"} /><span className="grow">{l}</span>{to && <Icon name="chevR" />}</button>)}</div></div>
        <p className="muted small fn-tip">{x.sbTip} {n.needs}{platform === "linux" ? " " + n.linuxPw : ""}</p>
      </div>}
    </> : <div className={"fn-bar" + (st?.running ? " on" : "")}><i className={"nb-dot" + (st?.running ? " on" : on ? " wait" : "")} /><strong>{st?.running ? n.running : on ? n.starting : n.stopped}</strong><span className="muted grow">{st?.running ? `${addr} · ${pcs.length} ${x.pcs} · ${Math.round((rate[rate.length - 1] ?? 0) / 1e6)} MB/s` : addr}</span>{goBtn}</div>}

    {tab === "pcs" && <><Wait />
      {Object.values(st?.hw ?? {}).some((h) => h.serial) && <div className="card"><Intune hw={st!.hw} /></div>}
      {all.length === 0 ? <div className="card empty with-fy"><Flashy mood="think" size={84} /><span className="muted">{st?.running ? n.noClients : x.pcsOff}</span></div> : <>
        {[...groups, ""].map((g) => { const list = all.filter((p) => p.state !== "wait" && (groups.includes(groupOf[p.id]) ? groupOf[p.id] : "") === g); if (!g && !list.length) return null;
          return <div key={g || "-"} className="card fn-group"><div className="panel-head wide"><strong className="fn-gname">{g || x.noGroup} <em>{list.length}</em></strong>
            {g && <><Select title={x.always} value={groupDef[g] ?? ""} onChange={(v) => set({ groupDef: put(groupDef, g, v) })}><option value="">{x.gChoose}</option>{sys.map((s) => <option key={s.key} value={s.key}>{fill(x.gAlways, { n: s.name })}</option>)}</Select>
              <button className="round-btn" title={x.gRemove} onClick={() => set({ groups: groups.filter((o) => o !== g), groupDef: put(groupDef, g, "") })}><Icon name="close" /></button></>}</div>
            {list.length ? list.map(pcRow) : <p className="muted small">{x.gEmpty}</p>}</div>; })}
        <form className="fn-add" onSubmit={(e) => { e.preventDefault(); const i = e.currentTarget.elements.namedItem("g") as HTMLInputElement, v = i.value.trim(); if (v && !groups.includes(v)) set({ groups: [...groups, v] }); i.value = ""; }}><input name="g" maxLength={30} aria-label={x.gName} placeholder={x.gPh} /><button className="btn"><Icon name="plus" /> {x.gMake}</button></form>
      </>}</>}

    {tab === "menu" && <>
      <div className="card fn-whole">
        <Line title={n.whole} sub={`${n.wholeSub} ${offline ? n.tmpOn : n.tmpOff}`}><Switch on={pr.whole} label={n.whole} disabled={on} set={() => set({ whole: !pr.whole })} /></Line>
        {missing.length > 0 && !on && offline && <div className="choice-row"><button className="btn small-btn" disabled={pre !== null} onClick={preload}><Icon name="download" /> {pre !== null ? fill(n.preBusy, { p: Math.round(pre * 100) }) : `${n.pre} (${missing.length})`}</button></div>}
      </div>
      <div className="card fn-menu">
        <div className="panel-head wide"><div className="grow"><strong>{x.menuT}</strong><span className="muted small">{x.menuSub}</span></div><input className="lib-search" placeholder={n.search} value={q} onChange={(e) => setQ(e.target.value)} /></div>
        <NbCatalog catalog={catalog} offers={offers} live={on && st ? st.items : null} pr={pr} set={set} locked={on} q={q.trim().toLowerCase()} winOk={platform === "windows" || platform === "linux"} status={status} fmtB={fmtB} srcName={{ offline: n.srcOffline, stick: n.srcStick, catalog: n.srcCat, microsoft: "Microsoft" }} />
      </div>
    </>}

    {tab === "upd" && <Updater items={(st?.running ? st.items : shown).filter((o) => o.folder === "Windows" || o.folder === "Own").map((o) => ({ key: o.key, name: o.name }))} windows={platform === "windows"} seats={st?.seats ?? []} url={st?.running ? `http://${addr}:${pr.port}/client` : ""} fresh={<><Line title={x.upd} sub={x.updSub}><Switch label={x.upd} on={pr.updates} set={() => set({ updates: !pr.updates })} /></Line><Line title={updaterTexts(t.locale).cli} sub={updaterTexts(t.locale).cliB}><Switch label={updaterTexts(t.locale).cli} on={pr.client} set={() => set({ client: !pr.client })} /></Line></>} />}

    {tab === "ctl" && <div className="fn-admin">
      <nav>{SECS.map(([k, l, ic]) => <button key={k} className={sec === k ? "on" : ""} onClick={() => setSec(k)}><Icon name={ic} /> {l}</button>)}</nav>
      <div className="fn-sec" key={sec}>
        {sec === "access" && <div className="card"><h3>{x.access}</h3>
          <Line title={x.qPause} sub={n.pauseSub}><Switch label={x.qPause} on={pr.paused} set={() => set({ paused: !pr.paused })} /></Line>
          <Line title={x.appr} sub={x.apprSub}><Switch label={x.appr} on={pr.approve} set={setApprove} /></Line>
          <Line title={x.qCode} sub={n.pinSub}><input maxLength={12} aria-label={x.qCode} placeholder={n.pinPh} value={pr.pin} onChange={(e) => set({ pin: e.target.value.replace(/[^a-zA-Z0-9]/g, "") })} /></Line>
          <Line title={x.lock} sub={!pr.pin ? undefined : locks.length ? x.lockSome : x.lockAll}><Select add value="" disabled={!pr.pin} onChange={(v) => v && set({ locks: [...locks, v] })}><option value="">{x.lockAdd}</option>{sys.filter((s) => !locks.includes(s.key)).map((s) => <option key={s.key} value={s.key}>{s.name}</option>)}</Select></Line>
          {locks.length > 0 && <div className="fn-chips">{locks.map((k) => <button key={k} title={x.remove} onClick={() => set({ locks: locks.filter((l) => l !== k) })}><Icon name="lock" /> {sysName(k)} <Icon name="close" /></button>)}</div>}
          <label className="nb-field">{n.macs}<textarea rows={3} placeholder={n.macsPh} value={pr.macs} disabled={on} onChange={(e) => set({ macs: e.target.value })} /></label></div>}
        {sec === "look" && <div className="card"><h3>{x.look}</h3>
          <Line title={x.msg} sub={x.msgSub}><input maxLength={80} aria-label={x.msg} className="wide" placeholder={n.bannerPh} value={pr.banner} onChange={(e) => set({ banner: e.target.value })} /></Line>
          <Line title={t.bsTitle}><LookPicker value={pr.look as api.BootStyle} set={(b) => set({ look: b })} /></Line>
          <Line title={n.dflt} sub={pr.def ? sysName(pr.def) : x.defFirst}><Select value={pr.def ? String(pr.timeout) : "x"} disabled={on || !pr.def} onChange={(v) => set({ timeout: Number(v) || 0 })}>{!pr.def && <option value="x">{n.defNone}</option>}{[0, 5, 10, 30, 60].map((s) => <option key={s} value={s}>{s === 0 ? x.never : fill(n.defAfter, { s })}</option>)}</Select></Line></div>}
        {sec === "time" && <div className="card"><h3>{x.times}</h3>
          <Line title={n.autoT} sub={n.autoSub}><Select value={pr.stopAfter} onChange={(v) => { set({ stopAfter: Number(v) }); if (st?.running) api.nbStopAfter(Number(v)); }}>{[0, 30, 60, 120, 240, 480].map((m) => <option key={m} value={m}>{m === 0 ? n.autoOff : m < 60 ? fill(n.mins, { m }) : fill(n.hours, { h: m / 60 })}</option>)}</Select></Line>
          <Line title={x.auto} sub={x.autoSub + (platform === "linux" ? " " + x.autoLinux : "")}><Switch label={x.auto} on={pr.autoStart} set={() => set({ autoStart: !pr.autoStart })} /></Line>
          <Line title={x.hours} sub={x.hoursSub}><Switch label={x.hours} on={hours.on} set={() => set({ hours: { ...hours, on: !hours.on } })} /></Line>
          <div className={"fn-hours" + (hours.on ? "" : " dim")}><div>{x.days.split(",").map((d, i) => <button key={d} disabled={!hours.on} aria-pressed={hours.days.includes(i)} className={hours.days.includes(i) ? "on" : ""} onClick={() => set({ hours: { ...hours, days: hours.days.includes(i) ? hours.days.filter((o) => o !== i) : [...hours.days, i] } })}>{d}</button>)}</div>
            <input type="time" aria-label={x.from} disabled={!hours.on} value={hours.from} onChange={(e) => set({ hours: { ...hours, from: e.target.value || hours.from } })} /> {x.to} <input type="time" aria-label={x.to} disabled={!hours.on} value={hours.to} onChange={(e) => set({ hours: { ...hours, to: e.target.value || hours.to } })} /></div></div>}
        {sec === "net" && <div className="card"><h3>{x.net}</h3>{on && <p className="muted small">{x.locked}</p>}
          <Line title={x.limit} sub={x.limitSub}><Select value={pr.limit} onChange={(v) => set({ limit: Number(v) })}>{[0, 100, 50, 25, 10].map((m) => <option key={m} value={m}>{m ? `${m} MB/s` : x.free}</option>)}</Select></Line>
          <Line title={n.nic}><Select value={nic?.name ?? ""} disabled={on} onChange={(v) => set({ nic: v })}>{nics.map((x) => <option key={x.name} value={x.name}>{`${x.name} · ${x.direct ? n.dNic : x.ip}`}</option>)}</Select></Line>
          {nic?.direct && <Line title={x.inet} sub={x.inetSub}><Switch label={x.inet} on={pr.internet} set={() => set({ internet: !pr.internet })} /></Line>}
          <Line title={n.port}><input type="number" aria-label={n.port} min={1} max={65535} value={pr.port} disabled={on} onChange={(e) => set({ port: Math.max(1, Math.min(65535, Number(e.target.value) || 8080)) })} /></Line>
          <Line title={n.fw} sub={n.fwSub}><Switch label={n.fw} on={pr.fw} disabled={on} set={() => set({ fw: !pr.fw })} /></Line></div>}
        {sec === "store" && <div className="card"><h3>{x.store}</h3>
          {health && <><div className="fn-disk"><i style={{ width: part(health.library) }} /><i className="tmp" style={{ width: part(health.temp) }} /></div>
          <div className="fn-diskkey"><span><i />{x.lib} <b>{fmtB(health.library)}</b></span><span><i className="tmp" />{x.temp} <b>{fmtB(health.temp)}</b></span><span><i className="free" />{x.freeL} <b>{health.free ? gb(health.free) : "?"}</b></span></div></>}
          <Line title={x.clean} sub={x.cleanSub}><button className="btn" disabled={!!cleaned || !health?.temp} onClick={clean}><Icon name={cleaned ? "check" : "eraser"} /> {cleaned || x.cleanGo}</button></Line>
          <Line title={n.stick}><Select value={pr.disk ?? ""} disabled={on} onChange={(v) => set({ disk: v || null })}><option value="">{n.none}</option>{sticks.map((d) => <option key={d.id} value={d.id}>{d.name}</option>)}</Select></Line></div>}
        {sec === "sticks" && <NbSticks />}
        {sec === "stats" && <NbStats names={names} />}
        {sec === "help" && <>{!on && !!st?.log.length && <div className="card"><Line title={x.lastLog} sub={x.lastLogSub}><button className="btn" onClick={() => copy("log", logText(st.log))}><Icon name={copied === "log" ? "check" : "copy"} /> {copied === "log" ? n.copied : n.copyLog}</button></Line></div>}<div className="card"><div className="panel-head wide"><strong className="grow">{n.health}</strong><span className={"nb-score" + (okN === full.length ? " ok" : okN >= full.length - 2 ? " mid" : " low")}>{fill(n.score, { n: okN, m: full.length })}</span><button className="btn small-btn" onClick={recheck}><Icon name="refresh" /> {n.recheck}</button></div>
            <div className="nb-health">{full.map(([ok, l]) => <div key={l} className={ok ? "ok" : "warn"}><Icon name={ok ? "check" : "close"} /><span>{l}</span></div>)}</div></div>
          <div className="card"><h3>{n.notesT}</h3><p className="muted small">{n.notesSub}</p>
          {(["boot", "dl", "stuck"] as const).map((k) => <Line key={k} title={{ boot: n.nBoot, dl: n.nDl, stuck: n.nStuck }[k]}><Switch label={k} on={pr.notify[k]} set={() => { const v = { ...pr.notify, [k]: !pr.notify[k] }; set({ notify: v }); api.nbSetNotify(v); }} /></Line>)}</div>
          <div className="card"><h3>{n.share}</h3><pre className="nb-howto">{how}</pre><div className="choice-row"><button className="btn small-btn" onClick={() => copy("how", how)}><Icon name={copied === "how" ? "check" : "copy"} /> {copied === "how" ? n.copied : n.copyHow}</button></div></div>
          <div className="card"><Line title={n.backup} sub={n.backupSub}><button className="btn" onClick={() => api.saveReport("flashrnet-settings", JSON.stringify({ flashrNetboot: 1, prefs: getNet() }, null, 2)).then((p) => { if (p) setMsg(fill(n.exported, { p })); }).catch((e) => setMsg(String(e)))}><Icon name="download" /> {n.exp}</button>
            <label className="btn"><Icon name="plus" /> {n.imp}<input type="file" accept=".txt,.json" hidden onChange={(e) => e.target.files?.[0]?.text().then((x) => { try { const j = JSON.parse(x); if (!j.flashrNetboot) throw 0; set({ ...NB_DEF, ...j.prefs, names: j.prefs.names ?? j.names ?? {} }); setMsg(n.impDone); } catch { setMsg(n.impBad); } })} /></label></Line>{msg && <p className="muted small">{msg}</p>}</div></>}
      </div>
    </div>}

    {pc && pc.state !== "wait" && <Overlay><div className="sheet-back center" onClick={() => setPcOpen(null)}><div className="dialog nb-dlg fn-dlg" onClick={(e) => e.stopPropagation()}>
      <div className="dialog-head"><Screen pc={pc} catalog={catalog} live={!!st?.running} /><div className="grow"><input className="fn-name" maxLength={40} aria-label={x.namePh} placeholder={model(pc.id) || x.namePh} value={names[pc.id] ?? ""} onChange={(e) => set({ names: put(names, pc.id, e.target.value) })} />
        <span className="muted small">{[pc.ip, pc.id !== pc.ip && pc.id, pc.bios === undefined ? "" : pc.bios ? "BIOS" : "UEFI"].filter(Boolean).join(" · ")}</span>{model(pc.id) && <span className="muted small fn-hw">{model(pc.id)}{st?.hw[pc.id].serial && ` · ${x.serial} ${st.hw[pc.id].serial}`}</span>}</div><button className="round-btn" aria-label={x.close} onClick={() => setPcOpen(null)}><Icon name="close" /></button></div>
      <div className="nb-dlg-body">
        {pc.state === "stuck" ? <p className="warn">{fill(x.stuckAt, { p: pc.name || pc.ip, n: pc.sys })}</p>
          : <div className="fn-now"><span className="grow"><strong>{stateText(x, pc)}{pc.sys && ` · ${pc.sys}`}</strong>{(pc.state === "load" || pc.state === "get") && pc.pct !== null && <span className="fn-prog"><i style={{ width: `${pc.pct}%` }} /></span>}</span><span className="muted">{pc.bytes ? fmtB(pc.bytes) : ""}</span></div>}
        {groups.length > 0 && <Line title={x.group}><Select value={groups.includes(groupOf[pc.id]) ? groupOf[pc.id] : ""} onChange={(v) => set({ groupOf: put(groupOf, pc.id, v) })}><option value="">{x.none}</option>{groups.map((g) => <option key={g} value={g}>{g}</option>)}</Select></Line>}
        <Line title={x.once} sub={x.onceSub}><Select value={once[pc.id] ?? ""} onChange={(v) => set({ once: put(once, pc.id, v) })}><option value="">{x.onceNo}</option>{sys.map((s) => <option key={s.key} value={s.key}>{s.name}</option>)}</Select></Line>
        <Line title={x.always}><Select value={pr.autos[pc.id] ?? ""} onChange={(v) => set({ autos: put(pr.autos, pc.id, v) })}><option value="">{autos[pc.id] && !pr.autos[pc.id] ? fill(x.alwaysGroup, { n: sysName(autos[pc.id]) }) : n.fixedNone}</option>{sys.map((s) => <option key={s.key} value={s.key}>{s.name}</option>)}</Select></Line>
        <Line title={x.kind}><Select value={pr.styles[pc.id] ?? ""} onChange={(v) => set({ styles: put(pr.styles, pc.id, v) })}><option value="">{n.mAuto}</option><option value="gfx">{n.mGfx}</option><option value="text">{n.mText}</option></Select></Line>
        {st && <Intune key={pc.id} hw={st.hw} id={pc.id} />}
        {mine.length > 0 && <div className="fn-hist"><strong>{x.before}</strong>{mine.slice(0, 4).map((s, i) => <div key={i}><span className="grow">{s.name}</span><span className={"nb-chip " + (s.result === "started" ? "ok" : s.result === "stuck" ? "bad" : "muted")}>{s.result === "started" ? n.rStarted : s.result === "stuck" ? n.rStuck : n.rStopped}</span><span className="muted small">{new Date(s.start * 1000).toLocaleString(t.locale, { dateStyle: "short", timeStyle: "short" })}</span></div>)}</div>}
      </div>
      <div className="dialog-actions">{!pc.ip && <button className="btn" onClick={() => { forget(pc.id); setPcOpen(null); }}><Icon name="eraser" /> {x.forget}</button>}<button className="btn" onClick={() => block(pc)}><Icon name={pc.state === "blocked" ? "check" : "lock"} /> {pc.state === "blocked" ? n.unblock : n.block}</button><button className="btn primary" onClick={() => setPcOpen(null)}>{n.done}</button></div>
    </div></div></Overlay>}
  </div>;
}
