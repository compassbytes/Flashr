import { useEffect, useRef, useState } from "react";
import * as api from "./api";
import { Header, Icon, NavBtn, T, Byline } from "./App";
import { Blocks, FlowShape } from "./shell";
import { programLogo } from "./logos";
import { LANGS, STRINGS, initialLang, type Lang } from "./i18n";
import { clientTexts } from "./clientTexts";
import logoDark from "./assets/brand/logo-dark.svg";
import logoLight from "./assets/brand/logo-light.svg";
import "./thispc.css";
import { againTexts } from "./againTexts";
import { minutes } from "./Reinstall";
import "./client.css";

/* Flashr-Client: de kleine versie van de app, voor op een laptop die updates krijgt van FlashrNet.
   Eén venster, twee bronnen: de agent op deze laptop (ClientApp) of voorbeeldgegevens (ClientDemo). */
type Page = "home" | "upd" | "apps" | "help";
type Act = { check: () => void; /** Niet nu, bij opnieuw inspoelen. */ keep: () => void; app: (id: string) => void; server: (a: string) => Promise<void>; helped: () => void; restart: () => void; assist: () => void };
const put = (s: string, a: string | number, b: string | number = "") => s.replace("{a}", String(a)).replace("{b}", String(b));
const MOVING = ["look", "drv", "app", "bios", "power"];

function ClientWindow({ v, err, act, lang, setLang, dark, setDark }: { /** Nog niets gehoord = null. */ v: api.ClientView | null; err: string; act: Act; lang: Lang; setLang: (l: Lang) => void; dark: boolean; setDark: (d: boolean) => void }) {
  const [page, setPage] = useState<Page>("home"), [late, setLate] = useState(false), [addr, setAddr] = useState(""), [bad, setBad] = useState(false);
  const t = STRINGS[lang], x = clientTexts(lang), g = againTexts(lang), r = v?.report, linked = !!v?.paired, help = v?.help ?? "", step = r?.step ?? "idle";
  const busy = MOVING.includes(step), ready = step === "restart", host = v?.host || v?.server || "";
  // Komt er iets binnen, dan meteen de pagina waar het staat
  useEffect(() => { if (help) setPage("help"); }, [help]);
  const job = r?.job, was = useRef({ busy, job }); useEffect(() => { const w = was.current; if (busy && !w.busy || w.job !== undefined && job !== w.job) { setPage("upd"); setLate(false); } was.current = { busy, job }; }, [busy, job]);
  const line = (icon: string, name: string, sub: string, state: "ok" | "busy" | "wait" | "new", pct = 0) => <li className={state}><span className="cl-ic"><Icon name={state === "ok" ? "check" : icon} /></span><span className="grow"><b>{name}</b><span className="muted small">{sub}</span>{state === "busy" && <span className="cl-bar"><i style={{ transform: `scaleX(${pct})` }} /></span>}</span></li>;
  const pct = r ? (r.at - .5) / Math.max(1, r.of) : 0, bar = Math.max(.04, pct), known = !!r?.checked;
  const count = r && r.of ? put(x.of, r.at, r.of) + " · " + r.name : x.wait;
  // Volgorde van het werk: drivers, apps, BIOS
  const at = ({ look: 0, drv: 0, app: 1, bios: 2, power: 2 } as Record<string, number>)[step] ?? -1;
  const drvText = at === 0 ? count : at > 0 || ready || known ? x.upTo : x.never, drvState = at === 0 ? "busy" : at > 0 || ready || known ? "ok" : "wait";
  const biosText = at === 2 ? step === "power" ? x.plug : count : at >= 0 ? x.last : ready && r?.next ? x.atRestart : known ? x.upTo : x.never;
  const biosName = r?.next ? `${x.fw} ${r.pc.bios} → ${r.next}` : `${x.fw} ${r?.pc.bios ?? ""}`;
  const title = busy ? x.busy : ready ? x.oneMore : known ? x.fine : x.upd;
  const sub = !v?.online && !busy && !ready ? x.offline : busy ? x.busySub : ready ? x.oneMoreSub : known ? put(x.fineSub, new Date(r!.checked * 1000).toLocaleString(t.locale, { dateStyle: "medium", timeStyle: "short" })) : x.never;
  const check = <button className="btn primary" disabled={busy} onClick={act.check}><Icon name="refresh" /> {x.check}</button>;
  const all = v ? [...v.apps, ...v.offer.filter((o) => !v.apps.some((a) => a.id === o.id))] : [];
  const join = (e: React.FormEvent) => { e.preventDefault(); setBad(false); act.server(addr.trim()).catch(() => setBad(true)); };
  return <T.Provider value={t}><div className="frame">
    <FlowShape page={linked ? page : "home"} />
    <div className="tab" data-tauri-drag-region><div className="brand" data-tauri-drag-region><img src={dark ? logoDark : logoLight} alt="Flashr" data-tauri-drag-region /><Byline /></div></div>
    <div className="topstrip" data-tauri-drag-region><span className="pill">Client</span></div>
    <div className="winbtns"><button className="dot-btn min" title={t.winMin} onClick={() => api.windowAction("min")}><Icon name="min" /></button><button className="dot-btn close" title={t.winClose} onClick={() => api.windowAction("close")}><Icon name="close" /></button></div>
    <nav className="dock"><span className="dock-ind" />
      <NavBtn icon="home" label={t.navHome} active={page === "home" || !linked} onClick={() => setPage("home")} />
      {linked && <><NavBtn icon="refresh" label={x.upd} active={page === "upd"} onClick={() => setPage("upd")} /><NavBtn icon="store" label={x.apps} active={page === "apps"} onClick={() => setPage("apps")} /><NavBtn icon="users" label={x.help} active={page === "help"} onClick={() => setPage("help")} /></>}
      <span className="dock-fill" />
      <div className="lang-wrap"><button className="nav-btn lang-btn" onClick={() => setLang(LANGS[(LANGS.findIndex((l) => l.id === lang) + 1) % LANGS.length].id)}><span className="lang-code">{lang.toUpperCase()}</span><span className="tip">{t.navLang}</span></button></div>
      <NavBtn icon={dark ? "sun" : "moon"} label={dark ? t.navLight : t.navDark} active={false} onClick={() => setDark(!dark)} /></nav>
    <div className="body"><Blocks /><main className="main">
      {err ? <div className="page cl" key="err"><Header title="Flashr Client" sub={err === "NO_AGENT" ? x.noAgent : err} /></div>
      : !v ? null
      : step === "wiping" ? <div className="page cl" key="wiping"><Header title={g.cNow} sub={g.cNowS} /></div>
      : step === "wipe" ? <div className="page cl" key="wipe"><Header title={g.cT} sub={put(g.cS, host, minutes(r!.at))} />
        <section className="card cl-help"><span className="tp-ic"><Icon name="refresh" /></span><p>{g.cB}</p><div className="cl-act"><button className="btn primary" onClick={act.keep}>{g.cNo}</button></div></section></div>
      : !linked && !v.server ? <form className="page cl" key="srv" onSubmit={join}><Header title={x.noSrvT} sub={x.noSrvSub} />
        <section className="card cl-srv"><label><span className="muted small">{x.addr}</span><input autoFocus value={addr} maxLength={60} spellCheck={false} onChange={(e) => { setAddr(e.target.value); setBad(false); }} /></label><button className="btn primary" disabled={!addr.trim()}>{x.go}</button></section>
        {bad && <p className="warn">{x.badAddr}</p>}</form>
      : !linked ? <div className="page cl" key="new"><Header title={x.linkT} sub={x.linkSub} />
        <section className="card cl-code"><span className="muted">{x.code}</span><strong>{v.code || "··· ···"}</strong><span className="muted small">{v.code ? put(x.found, host) : `${x.wait} ${v.server}`}</span></section>
        <p className="muted">{x.only}</p></div>
      : page === "home" ? <div className="page cl" key="home"><Header title={title} sub={sub}>{ready ? <button className="btn primary" onClick={act.restart}>{x.restart}</button> : check}</Header>
        <section className="card tp-pc"><span className="tp-ic"><Icon name="monitor" /></span><div className="grow"><h3>{[r!.pc.maker, r!.pc.model].filter(Boolean).join(" ") || "PC"}</h3><dl><div><dt>{x.sys}</dt><dd>{r!.pc.system}</dd></div><div><dt>BIOS</dt><dd>{r!.pc.bios}</dd></div><div><dt>{x.by}</dt><dd>{host}</dd></div></dl></div></section>
        <div className="cl-three">{([["upd", "refresh", x.drv, drvText], ["upd", "power", x.fw, biosText], ["apps", "store", x.apps, at === 1 ? count : put(x.placed, v.apps.length)]] as [Page, string, string, string][]).map(([p, ic, h, s]) => <button key={h} className="card" onClick={() => setPage(p)}><Icon name={ic} /><b>{h}</b><span className="muted small">{s}</span></button>)}</div></div>
      : page === "upd" ? <div className="page cl" key="upd"><Header title={x.upd} sub={busy || ready ? sub : put(x.from, host)}>{!ready && check}</Header>
        <section className="card"><ul className="cl-list">
          {line("download", x.drv, drvText, drvState, bar)}
          {line("store", x.apps, at === 1 ? count : at === 0 ? x.next : put(x.placed, v.apps.length), at === 1 ? "busy" : at === 0 ? "wait" : "ok", bar)}
          {line("power", biosName, ready && r!.next ? x.biosReady : biosText, step === "bios" ? "busy" : at >= 0 ? "wait" : ready && r!.next ? "new" : known ? "ok" : "wait", bar)}</ul></section>
        {r!.failed.length > 0 && !busy && <section className="card cl-failed"><b>{x.failed}</b>{r!.failed.map((f) => <span key={f} className="muted small">{api.whyNot(x, f)}</span>)}</section>}
        {ready && <div className="cl-act"><span className="muted grow">{late ? x.later2 : r!.next ? x.charger : ""}</span><button className="btn" disabled={late} onClick={() => setLate(true)}>{x.later}</button><button className="btn primary" onClick={act.restart}>{x.restart}</button></div>}</div>
      : page === "apps" ? <div className="page cl" key="apps"><Header title={x.apps} sub={x.appsSub} />
        <section className="card">{all.length ? <ul className="cl-list">{all.map(({ id, name }) => { const h = r!.apps.find((a) => a.id === id), has = h ? h.state === "ok" : v.apps.some((a) => a.id === id), now = step === "app" && r!.name === name; return <li key={id}><span className={"cl-app" + (programLogo(id) ? "" : " cl-none")} style={programLogo(id)}>{!programLogo(id) && <Icon name="store" />}</span><span className="grow"><b>{name}</b><span className="muted small">{h?.state === "old" ? put(x.newer, h.newest) : h?.state === "failed" ? api.whyNot(x, h.why) : h?.state === "gone" ? x.gone : h?.version || (v.offer.some((o) => o.id === id) ? x.free : x.byAdmin)}</span></span>{has ? <span className="tp-good"><Icon name="check" /> {x.on}</span> : now ? <span className="muted">{put(x.of, r!.at, r!.of)}</span> : <button className="btn" disabled={busy} onClick={() => act.app(id)}>{h?.state === "old" ? x.update : x.get}</button>}</li>; })}</ul> : <p className="muted">{x.appsNone}</p>}</section></div>
      : <div className="page cl" key="help"><Header title={help ? x.askT : x.help} sub={help ? put(x.askSub, host) : x.helpSub} />
        <section className="card cl-help"><span className="tp-ic"><Icon name={help ? "eye" : "users"} /></span><p>{help ? x.askB : x.helpB}</p>
          {help && <div className="cl-qa"><span className="muted small">{x.askCode}</span><strong>{help}</strong></div>}
          <div className="cl-act">{help ? <><button className="btn" onClick={act.helped}>{x.no}</button><button className="btn primary" onClick={act.assist}>{x.yes}</button></> : <button className="btn primary" onClick={act.assist}>{x.askGo}</button>}</div></section></div>}
    </main></div>
  </div></T.Provider>;
}

const useLook = (first: Lang, night: boolean) => {
  const [lang, setLang] = useState<Lang>(first), [dark, setDark] = useState(night);
  useEffect(() => { document.documentElement.dataset.theme = dark ? "dark" : "light"; }, [dark]);
  useEffect(() => { document.documentElement.lang = lang; if (!api.isDemo) try { localStorage.setItem("flashr-lang", lang); } catch { /* geen opslag */ } }, [lang]);
  return { lang, setLang, dark, setDark };
};

/** Het echte venster op de laptop: vraagt elke seconde de stand aan de agent. */
export function ClientApp() {
  const look = useLook(initialLang(), false), [v, setV] = useState<api.ClientView | null>(null), [err, setErr] = useState("");
  const run = (p: Promise<api.ClientView>) => p.then((n) => { setV(n); setErr(""); }, (e) => setErr(String(e)));
  useEffect(() => {
    document.documentElement.classList.add("app-win", "is-client");
    let live = true, id = 0; const f = () => run(api.clientDo("state")).finally(() => { if (live) id = window.setTimeout(f, 1000); }); f();
    const block = (e: MouseEvent) => e.preventDefault(); document.addEventListener("contextmenu", block);
    return () => { live = false; clearTimeout(id); document.removeEventListener("contextmenu", block); };
  }, []);
  const act: Act = { check: () => run(api.clientDo("check")), app: (i) => run(api.clientApp(i)), server: (a) => api.clientServer(a).then(setV), helped: () => run(api.clientDo("helped")), keep: () => run(api.clientDo("keep")),
    restart: () => api.clientRestart().catch((e) => setErr(String(e))), assist: () => api.quickAssist().catch((e) => setErr(String(e))) };
  return <ClientWindow v={v} err={err} act={act} {...look} />;
}

/* Voorbeeld voor de demo */
const DRV = ["Intel Wi-Fi 6E AX211", "Intel Iris Xe Graphics", "Realtek Audio"], APPS: api.App[] = [{ id: "7zip.7zip", name: "7-Zip" }, { id: "VideoLAN.VLC", name: "VLC" }], FREE: api.App = { id: "Google.Chrome", name: "Google Chrome" }, N = DRV.length + APPS.length;
export function ClientDemo() {
  const look = useLook(location.hash.includes("nl") ? "nl" : initialLang(), location.hash.includes("dark")), x = clientTexts(look.lang), g = againTexts(look.lang), [wipe, setWipe] = useState(0);
  useEffect(() => { if (!wipe) return; const id = setTimeout(() => setWipe(wipe - 1 || 300), 1000); return () => clearTimeout(id); }, [wipe]);
  const [linked, setLinked] = useState(false), [n, setN] = useState(-1), [ask, setAsk] = useState(false), [got, setGot] = useState(false), [scale, setScale] = useState(1), [key, setKey] = useState(0);
  useEffect(() => { const f = () => setScale(Math.min(1.25, (innerWidth - 32) / 860, (innerHeight - 110) / 560)); f(); addEventListener("resize", f); return () => removeEventListener("resize", f); }, []);
  const busy = n >= 0 && n < N, ready = n >= N, d = DRV.length;
  useEffect(() => { if (!busy) return; const id = setTimeout(() => setN(n + 1), 1800); return () => clearTimeout(id); }, [n, busy]);
  const start = () => { setWipe(0); setLinked(true); setAsk(false); setN(0); };
  const rest = () => { setWipe(0); setLinked(true); setAsk(false); setN(-1); setKey((k) => k + 1); };
  const [since] = useState(() => Date.now() / 1000);
  const report: api.ClientReport = { pc: { maker: "Lenovo", model: "ThinkPad T14 Gen 4", system: "Windows 11 Pro", bios: n < 0 ? "1.24" : "1.18", biosDate: "", battery: 80, plugged: true, locked: true }, failed: [], apps: [], job: 1, checked: since, next: n < 0 ? "" : "1.24",
    ...(wipe ? { step: "wipe", at: wipe, of: 300, name: "" } : !busy ? { step: ready ? "restart" : "idle", at: 0, of: 0, name: "" } : n < d ? { step: "drv", at: n + 1, of: d, name: DRV[n] } : { step: "app", at: n - d + 1, of: APPS.length, name: APPS[n - d].name }) };
  const v: api.ClientView = { server: "192.168.1.20:8080", host: "WERKPLAATS-PC", paired: linked, online: true, code: linked ? "" : "482 913", help: ask ? "7K3QPX" : "", report, apps: [...(n < 0 ? APPS : APPS.slice(0, Math.max(0, n - d))), ...(got ? [FREE] : [])], offer: [FREE] };
  const act: Act = { check: start, app: () => setGot(true), server: async () => {}, helped: () => setAsk(false), restart: rest, assist: () => setAsk(!ask), keep: rest };
  const MODES: [string, boolean, () => void][] = [[x.mNew, !linked && !wipe, () => { rest(); setLinked(false); }], [x.mRest, linked && n < 0 && !ask && !wipe, rest], [x.mRun, linked && n >= 0 && !ask, start], [x.mHelp, ask, () => { rest(); setAsk(true); }], [g.cMode, wipe > 0, () => { rest(); setWipe(300); }]];
  return <div className="desktop client-desk">
    <div className="cl-fit" style={{ width: 860 * scale, height: 560 * scale }}><div className="window client" style={{ transform: `scale(${scale})` }}><ClientWindow key={key} v={v} err="" act={act} {...look} /></div></div>
    <div className="seg cl-modes">{MODES.map(([l, on, f]) => <button key={l} className={on ? "on" : ""} onClick={f}>{l}</button>)}</div>
  </div>;
}
