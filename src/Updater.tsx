import { useEffect, useState, type ReactNode } from "react";
import { Icon, useT } from "./App";
import { Switch } from "./FlashrNet";
import { updaterTexts } from "./updaterTexts";
import "./updater.css";

/* Tabblad Updater: laptops die al Windows hebben, tegelijk bijwerken. Nu alleen het ontwerp, met voorbeeldgegevens in de demo. */
type Row = { id: string; name: string; bios: string; next: string; drivers: number; step: "look" | "drv" | "power" | "restart" | "done"; at: number };
const DEMO: (Omit<Row, "step" | "at"> & { from: number; power?: boolean })[] = [
  { id: "1", name: "Lenovo ThinkPad T14 Gen 4", bios: "1.18", next: "1.24", drivers: 3, from: 0 }, { id: "2", name: "Lenovo ThinkPad L13 Gen 3", bios: "1.30", next: "", drivers: 2, from: 1 },
  { id: "3", name: "Lenovo ThinkPad E14 Gen 5", bios: "1.12", next: "1.21", drivers: 5, from: 3 }, { id: "4", name: "Lenovo ThinkBook 14 G6", bios: "LNCN38WW", next: "LNCN45WW", drivers: 4, from: 5, power: true }];
const demoRow = (d: typeof DEMO[number], s: number, bios: boolean): Row => {
  const t = s - d.from - 3, at = Math.floor(t / 2) + 1, next = bios ? d.next : "", step = t < 0 ? "look" : at <= d.drivers ? "drv" : !next ? "done" : d.power && at < d.drivers + 5 ? "power" : "restart";
  return { id: d.id, name: d.name, bios: d.bios, next, drivers: d.drivers, step, at };
};
const put = (s: string, a: string | number, b: string | number = "") => s.replace("{a}", String(a)).replace("{b}", String(b));

export function Updater({ url, fresh }: { /** Leeg zolang de server uit staat. */ url: string; /** Schakelaar voor nieuwe installaties. */ fresh: ReactNode }) {
  const x = updaterTexts(useT().locale); const [bios, setBios] = useState(true), [s, setS] = useState(0), [copied, setCopied] = useState(false);
  useEffect(() => { setS(0); if (!url) return; const id = setInterval(() => setS((n) => n + 1), 1000); return () => clearInterval(id); }, [url]);
  const rows = url ? DEMO.filter((d) => s >= d.from + 1).map((d) => demoRow(d, s, bios)) : [];
  const ready = rows.filter((r) => r.step === "done" || r.step === "restart").length;
  const text = (r: Row) => r.step === "drv" ? put(x.drv, r.at, r.drivers) : x[r.step];
  const pct = (r: Row) => r.step === "look" ? 4 : r.step === "drv" ? (r.at - .5) / r.drivers * 100 : 100;
  return <div className="up">
    <section className="card up-join"><div><h3>{x.t}</h3><p className="muted">{x.sub}</p></div>
      {url ? <div className="up-url"><Icon name="globe" /><b>{url}</b><button className="btn small" onClick={() => { navigator.clipboard?.writeText(url).catch(() => {}); setCopied(true); setTimeout(() => setCopied(false), 1500); }}><Icon name={copied ? "check" : "copy"} /> {x.copy}</button></div>
        : <div className="up-url off"><span className="muted">{x.off}</span></div>}
      <ol>{[[x.s1, ""], [x.s2, x.s2b], [x.s3, x.s3b]].map(([a, b], i) => <li key={a}><i>{i + 1}</i><span><b>{a}</b>{b && <span className="muted small">{b}</span>}</span></li>)}</ol>
      <div className="up-opt"><span className="grow"><b>{x.bios}</b><span className="muted small">{x.biosSub}</span></span><Switch label={x.bios} on={bios} set={() => setBios(!bios)} /></div></section>
    <div className="up-side"><section className="card up-list"><div className="up-top"><strong>{x.list}</strong>{rows.length > 0 && <span className="pill">{put(x.sum, ready, rows.length)}</span>}</div>
      {!rows.length ? <p className="muted">{x.none}</p> : <ul aria-live="polite">{rows.map((r) => <li key={r.id} className={r.step}><span className="up-ic"><Icon name={r.step === "done" ? "check" : r.step === "restart" ? "refresh" : r.step === "power" ? "power" : "monitor"} /></span>
        <span className="grow"><b>{r.name}</b><span className="small">{text(r)}</span><span className="up-bar"><i style={{ transform: `scaleX(${pct(r) / 100})` }} /></span></span>
        <span className="muted small up-v">{r.next ? put(x.biosV, r.bios, r.next) : put(x.biosOk, r.bios)}</span></li>)}</ul>}</section>
    <section className="card up-fresh"><strong>{x.fresh}</strong>{fresh}</section></div>
  </div>;
}
