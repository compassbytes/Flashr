import { useEffect, useState, type ReactNode } from "react";
import { Icon, Overlay, useT } from "./App";
import { Switch } from "./FlashrNet";
import { updaterTexts } from "./updaterTexts";
import "./updater.css";

/* Tabblad Updater: stuurt drivers, BIOS en apps naar laptops met de Flashr-Client. Nu alleen het ontwerp, met voorbeeldgegevens in de demo. */
type Want = { drv: boolean; bios: boolean; apps: boolean };
type Row = { id: string; name: string; bios: string; next: string; drivers: number; code?: string; away?: boolean; power?: boolean; sent?: { at: number; want: Want } };
const DEMO: Row[] = [
  { id: "1", name: "Lenovo ThinkPad T14 Gen 4", bios: "1.18", next: "1.24", drivers: 3 }, { id: "2", name: "Lenovo ThinkPad L13 Gen 3", bios: "1.30", next: "", drivers: 2 },
  { id: "3", name: "Lenovo ThinkBook 14 G6", bios: "LNCN38WW", next: "LNCN45WW", drivers: 4, power: true }, { id: "4", name: "Lenovo ThinkPad X13 Gen 4", bios: "1.09", next: "1.15", drivers: 1, away: true },
  { id: "5", name: "Lenovo ThinkPad E14 Gen 5", bios: "1.12", next: "1.21", drivers: 5, code: "482 913" }];
const APPS = ["7-Zip", "VLC", "Google Chrome"];
type Step = "new" | "away" | "wait" | "idle" | "look" | "drv" | "app" | "power" | "restart" | "done";
const put = (s: string, a: string | number, b: string | number = "") => s.replace("{a}", String(a)).replace("{b}", String(b));
/** Waar een laptop nu is: eerst zoeken, dan drivers, dan apps, en de BIOS als laatste. */
const where = (r: Row, now: number): { step: Step; at: number; pct: number } => {
  if (r.code) return { step: "new", at: 0, pct: 0 };
  if (!r.sent) return { step: r.away ? "away" : "idle", at: 0, pct: 0 };
  if (r.away) return { step: "wait", at: 0, pct: 0 };
  const w = r.sent.want, d = w.drv ? r.drivers : 0, a = w.apps ? APPS.length : 0, t = Math.floor((now - r.sent.at) / 2) - 1, pct = Math.max(4, Math.min(100, (t + .5) / (d + a || 1) * 100));
  if (t < 0) return { step: "look", at: 0, pct: 4 };
  if (t < d) return { step: "drv", at: t + 1, pct };
  if (t < d + a) return { step: "app", at: t - d, pct };
  return { step: !w.bios || !r.next ? "done" : r.power && t < d + a + 5 ? "power" : "restart", at: 0, pct: 100 };
};

export function Updater({ url, fresh }: { /** Leeg zolang de server uit staat. */ url: string; /** Schakelaar voor nieuwe installaties. */ fresh: ReactNode }) {
  const x = updaterTexts(useT().locale);
  const [now, setNow] = useState(0), [copied, setCopied] = useState(false), [list, setList] = useState<Row[]>(DEMO), [pick, setPick] = useState<string[]>(["1", "2", "3"]);
  const [want, setWant] = useState<Want>({ drv: true, bios: true, apps: false }), [help, setHelp] = useState<Row | null>(null);
  useEffect(() => { if (!url) return; const id = setInterval(() => setNow((n) => n + 1), 1000); return () => clearInterval(id); }, [url]);
  const busy = (r: Row) => ["look", "drv", "app"].includes(where(r, now).step);
  const on = pick.filter((id) => list.some((r) => r.id === id && !r.code && !busy(r)));
  const any = want.drv || want.bios || want.apps;
  const send = () => { setList(list.map((r) => on.includes(r.id) ? { ...r, sent: { at: now, want } } : r)); setPick([]); };
  const link = (id: string) => { setList(list.map((r) => r.id === id ? { ...r, code: undefined } : r)); setPick([...pick, id]); };
  const text = (r: Row) => { const { step, at } = where(r, now); return step === "drv" ? put(x.drv, at, r.drivers) : step === "app" ? put(x.app, APPS[at]) : step === "new" ? put(x.new, r.code!) : x[step]; };
  const toggle = (k: keyof Want, a: string, b: string) => <div className="up-opt"><span className="grow"><b>{a}</b><span className="muted small">{b}</span></span><Switch label={a} on={want[k]} set={() => setWant({ ...want, [k]: !want[k] })} /></div>;
  const ICON: Record<Step, string> = { new: "plus", away: "moon", wait: "history", idle: "monitor", look: "search", drv: "download", app: "download", power: "power", restart: "refresh", done: "check" };
  return <div className="up">
    <div className="up-side"><section className="card up-list"><div className="up-top"><strong>{x.list}</strong>{url && <button className="btn small ghost" onClick={() => setPick(on.length ? [] : list.filter((r) => !r.code && !busy(r)).map((r) => r.id))}>{on.length ? x.nobody : x.all}</button>}</div>
      {!url ? <p className="muted">{x.off}</p> : <ul>{list.map((r) => { const { step, pct } = where(r, now), moving = busy(r); return <li key={r.id} className={"s-" + step}>
        {step === "new" ? <span className="up-ic"><Icon name="plus" /></span> : <button className={"up-ic" + (on.includes(r.id) ? " on" : "")} role="checkbox" aria-checked={on.includes(r.id)} aria-label={r.name} disabled={moving} onClick={() => setPick(on.includes(r.id) ? pick.filter((i) => i !== r.id) : [...pick, r.id])}><Icon name={on.includes(r.id) ? "check" : ICON[step]} /></button>}
        <span className="grow"><b>{r.name}</b><span className="small muted">{text(r)}</span>{moving && <span className="up-bar"><i style={{ transform: `scaleX(${pct / 100})` }} /></span>}</span>
        {step === "new" ? <button className="btn small primary" onClick={() => link(r.id)}>{x.link}</button> : <><span className="muted small up-v">{r.next && step !== "done" ? put(x.biosV, r.bios, r.next) : put(x.biosOk, r.bios)}</span>{!r.away && <button className="round-btn" title={x.help} aria-label={`${x.help}: ${r.name}`} onClick={() => setHelp(r)}><Icon name="eye" /></button>}</>}</li>; })}</ul>}</section>
    </div>
    <div className="up-side"><section className="card up-send"><strong>{x.what}</strong>
      {toggle("drv", x.wDrv, x.wDrvB)}{toggle("bios", x.wBios, x.wBiosB)}{toggle("apps", x.wApps, want.apps ? APPS.join(", ") : x.wAppsB)}
      <button className="btn primary" disabled={!url || !on.length || !any} onClick={send}><Icon name="share" /> {!on.length ? x.send0 : on.length === 1 ? x.send1 : put(x.send, on.length)}</button></section>
    <section className="card"><div><strong>{x.join}</strong><p className="muted small">{x.joinB}</p></div>
      {url && <div className="up-url"><Icon name="globe" /><b>{url}</b><button className="btn small" onClick={() => { navigator.clipboard?.writeText(url).catch(() => {}); setCopied(true); setTimeout(() => setCopied(false), 1500); }}><Icon name={copied ? "check" : "copy"} /> {x.copy}</button></div>}</section>
    <section className="card up-fresh"><strong>{x.fresh}</strong>{fresh}</section></div>
    {help && <Overlay><div className="sheet-back center" onClick={() => setHelp(null)}><div className="dialog" role="dialog" aria-label={x.help} onClick={(e) => e.stopPropagation()} onKeyDown={(e) => e.key === "Escape" && setHelp(null)}>
      <h2>{x.help}</h2><p className="muted">{help.name}</p><p>{x.helpB}</p>
      <div className="dialog-actions"><button className="btn" onClick={() => setHelp(null)}>{x.cancel}</button><button className="btn primary" autoFocus onClick={() => setHelp(null)}>{x.helpGo}</button></div></div></div></Overlay>}
  </div>;
}
