import { useEffect, useState } from "react";
import { Header, Icon, NavBtn, T, Byline } from "./App";
import { Blocks, FlowShape } from "./shell";
import { programLogo } from "./logos";
import { LANGS, STRINGS, initialLang, type Lang } from "./i18n";
import { clientTexts } from "./clientTexts";
import logoDark from "./assets/brand/logo-dark.svg";
import logoLight from "./assets/brand/logo-light.svg";
import "./thispc.css";
import "./client.css";

/* Flashr-Client: de kleine versie van de app, voor op een laptop die updates krijgt van FlashrNet. Nu alleen het ontwerp, met voorbeeldgegevens. */
type Page = "home" | "upd" | "apps" | "help";
const PC = "WERKPLAATS-PC", DRV = ["Intel Wi-Fi 6E AX211", "Intel Iris Xe Graphics", "Realtek Audio"], APPS: [string, string][] = [["7zip.7zip", "7-Zip"], ["VideoLAN.VLC", "VLC"], ["Google.Chrome", "Google Chrome"]], SENT = 2, N = DRV.length + SENT;
const put = (s: string, a: string | number, b: string | number = "") => s.replace("{a}", String(a)).replace("{b}", String(b));

export function ClientDemo() {
  const [lang, setLang] = useState<Lang>(() => location.hash.includes("nl") ? "nl" : initialLang()), [dark, setDark] = useState(() => location.hash.includes("dark"));
  const [page, setPage] = useState<Page>("home"), [linked, setLinked] = useState(false), [n, setN] = useState(-1), [ask, setAsk] = useState(false), [late, setLate] = useState(false), [got, setGot] = useState(0), [scale, setScale] = useState(1);
  const t = STRINGS[lang], x = clientTexts(lang);
  useEffect(() => { document.documentElement.dataset.theme = dark ? "dark" : "light"; }, [dark]);
  useEffect(() => { const f = () => setScale(Math.min(1.25, (innerWidth - 32) / 860, (innerHeight - 110) / 560)); f(); addEventListener("resize", f); return () => removeEventListener("resize", f); }, []);
  const busy = n >= 0 && n < N, ready = n >= N;
  useEffect(() => { if (!busy) return; const id = setTimeout(() => setN(n + 1), 1800); return () => clearTimeout(id); }, [n, busy]);
  const start = () => { setLinked(true); setAsk(false); setLate(false); setN(0); setPage("upd"); };
  const rest = (p: Page = "home") => { setLinked(true); setAsk(false); setN(-1); setPage(p); };
  const d = n < 0 ? DRV.length : Math.min(n, DRV.length), a = n < 0 ? SENT : Math.max(0, n - DRV.length);
  const line = (icon: string, name: string, sub: string, state: "ok" | "busy" | "wait" | "new", pct = 0) => <li className={state}><span className="cl-ic"><Icon name={state === "ok" ? "check" : icon} /></span><span className="grow"><b>{name}</b><span className="muted small">{sub}</span>{state === "busy" && <span className="cl-bar"><i style={{ transform: `scaleX(${pct})` }} /></span>}</span></li>;
  const MODES: [string, boolean, () => void][] = [[x.mNew, !linked, () => { rest(); setLinked(false); }], [x.mRest, linked && n < 0 && !ask, () => rest()], [x.mRun, linked && n >= 0 && !ask, start], [x.mHelp, ask, () => { rest("help"); setAsk(true); }]];
  return <T.Provider value={t}><div className="desktop client-desk">
    <div className="cl-fit" style={{ width: 860 * scale, height: 560 * scale }}><div className="window client" style={{ transform: `scale(${scale})` }}><div className="frame">
      <FlowShape page={linked ? page : "home"} />
      <div className="tab"><div className="brand"><img src={dark ? logoDark : logoLight} alt="Flashr" /><Byline /></div></div>
      <div className="topstrip"><span className="pill">Client</span></div>
      <div className="winbtns"><button className="dot-btn min" title={t.winMin}><Icon name="min" /></button><button className="dot-btn close" title={t.winClose}><Icon name="close" /></button></div>
      <nav className="dock"><span className="dock-ind" />
        <NavBtn icon="home" label={t.navHome} active={page === "home" || !linked} onClick={() => setPage("home")} />
        {linked && <><NavBtn icon="refresh" label={x.upd} active={page === "upd"} onClick={() => setPage("upd")} /><NavBtn icon="store" label={x.apps} active={page === "apps"} onClick={() => setPage("apps")} /><NavBtn icon="users" label={x.help} active={page === "help"} onClick={() => setPage("help")} /></>}
        <span className="dock-fill" />
        <div className="lang-wrap"><button className="nav-btn lang-btn" onClick={() => setLang(LANGS[(LANGS.findIndex((l) => l.id === lang) + 1) % LANGS.length].id)}><span className="lang-code">{lang.toUpperCase()}</span><span className="tip">{t.navLang}</span></button></div>
        <NavBtn icon={dark ? "sun" : "moon"} label={dark ? t.navLight : t.navDark} active={false} onClick={() => setDark(!dark)} /></nav>
      <div className="body"><Blocks /><main className="main">
        {!linked ? <div className="page cl" key="new"><Header title={x.linkT} sub={x.linkSub} />
          <section className="card cl-code"><span className="muted">{x.code}</span><strong>482 913</strong><span className="muted small">{put(x.found, PC)}</span></section>
          <p className="muted">{x.only}</p></div>
        : page === "home" ? <div className="page cl" key="home"><Header title={busy ? x.busy : ready ? x.oneMore : x.fine} sub={busy ? x.busySub : ready ? x.oneMoreSub : x.fineSub}>{ready ? <button className="btn primary" onClick={() => rest()}>{x.restart}</button> : <button className="btn primary" disabled={busy} onClick={start}><Icon name="refresh" /> {x.check}</button>}</Header>
          <section className="card tp-pc"><span className="tp-ic"><Icon name="monitor" /></span><div className="grow"><h3>Lenovo ThinkPad T14 Gen 4</h3><dl><div><dt>{x.sys}</dt><dd>Windows 11 Pro</dd></div><div><dt>BIOS</dt><dd>{n < 0 ? "1.24" : "1.18"}</dd></div><div><dt>{x.by}</dt><dd>{PC}</dd></div></dl></div></section>
          <div className="cl-three">{([["upd", "refresh", x.drv, n < 0 ? x.upTo : put(x.of, d, DRV.length)], ["upd", "power", "BIOS", n < 0 ? x.upTo : ready ? x.atRestart : x.last], ["apps", "store", x.apps, put(x.placed, a + got)]] as [Page, string, string, string][]).map(([p, ic, h, s]) => <button key={h} className="card" onClick={() => setPage(p)}><Icon name={ic} /><b>{h}</b><span className="muted small">{s}</span></button>)}</div></div>
        : page === "upd" ? <div className="page cl" key="upd"><Header title={x.upd} sub={busy ? x.busySub : ready ? x.oneMoreSub : put(x.from, PC)}>{n < 0 && <button className="btn primary" onClick={start}><Icon name="refresh" /> {x.check}</button>}</Header>
          <section className="card"><ul className="cl-list">
            {d < DRV.length ? line("download", x.drv, DRV[d], "busy", (d + .5) / DRV.length) : line("download", x.drv, n < 0 ? x.upTo : put(x.did, DRV.length), "ok")}
            {a >= SENT ? line("store", x.apps, put(x.placed, SENT), "ok") : d < DRV.length ? line("store", x.apps, x.next, "wait") : line("store", x.apps, APPS[a][1], "busy", (a + .5) / SENT)}
            {n < 0 ? line("power", "BIOS 1.24", x.upTo, "ok") : line("power", "BIOS 1.18 → 1.24", ready ? x.biosReady : x.last, ready ? "new" : "wait")}</ul></section>
          {ready && <div className="cl-act"><span className="muted grow">{late ? x.later2 : x.charger}</span><button className="btn" disabled={late} onClick={() => setLate(true)}>{x.later}</button><button className="btn primary" onClick={() => rest()}>{x.restart}</button></div>}</div>
        : page === "apps" ? <div className="page cl" key="apps"><Header title={x.apps} sub={x.appsSub} />
          <section className="card"><ul className="cl-list">{APPS.map(([id, name], i) => <li key={id}><span className="cl-app" style={programLogo(id)} /><span className="grow"><b>{name}</b><span className="muted small">{i < SENT ? x.byAdmin : x.free}</span></span>{i < a || i >= SENT && got ? <span className="tp-good"><Icon name="check" /> {x.on}</span> : i < SENT ? <span className="muted">{x.next}</span> : <button className="btn" onClick={() => setGot(1)}>{x.get}</button>}</li>)}</ul></section></div>
        : <div className="page cl" key="help"><Header title={ask ? x.askT : x.help} sub={ask ? put(x.askSub, PC) : x.helpSub} />
          <section className="card cl-help"><span className="tp-ic"><Icon name={ask ? "eye" : "users"} /></span><p>{ask ? x.askB : x.helpB}</p>
            <div className="cl-act">{ask ? <><button className="btn" onClick={() => setAsk(false)}>{x.no}</button><button className="btn primary" onClick={() => setAsk(false)}>{x.yes}</button></> : <button className="btn primary" onClick={() => setAsk(true)}>{x.askGo}</button>}</div></section></div>}
      </main></div>
    </div></div></div>
    <div className="seg cl-modes">{MODES.map(([l, on, f]) => <button key={l} className={on ? "on" : ""} onClick={f}>{l}</button>)}</div>
  </div></T.Provider>;
}
