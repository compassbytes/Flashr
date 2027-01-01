import { useEffect, useState } from "react";
import { Header, Icon, Overlay, useT } from "./App";
import { pcTexts } from "./pcTexts";
import "./thispc.css";

/* "Deze pc": drivers en BIOS bijwerken. Nu alleen het ontwerp, met voorbeeldgegevens in de demo. */
export const usePc = () => pcTexts(useT().locale);
const PC = { name: "Lenovo ThinkPad T14 Gen 4", now: "1.18", next: "1.24", battery: 82 };
const DRIVERS = [["Intel Wi-Fi 6E AX211", "23.60.1", "23.120.0"], ["Intel Iris Xe Graphics", "31.0.101", "32.0.101"], ["Realtek Audio", "6.0.9549", "6.0.9733"]];
const put = (s: string, v: string | number) => s.replace(/\{\w\}/, String(v));

export function ThisPcPage({ onBack }: { onBack: () => void }) {
  const t = useT(); const x = usePc();
  const [os, setOs] = useState<"windows" | "linux">("windows"); const lin = os === "linux";
  const [look, setLook] = useState(0); const [busy, setBusy] = useState(true);
  const [at, setAt] = useState(-1); // -1 = nog niet begonnen
  const [ask, setAsk] = useState(false); const [ok, setOk] = useState(false); const [ready, setReady] = useState(false);
  useEffect(() => { setBusy(true); setAt(-1); setReady(false); const id = setTimeout(() => setBusy(false), 1300); return () => clearTimeout(id); }, [look, os]);
  useEffect(() => { if (at < 0 || at >= DRIVERS.length) return; const id = setTimeout(() => setAt(at + 1), 1100); return () => clearTimeout(id); }, [at]);
  const done = at >= DRIVERS.length;
  const close = () => { setAsk(false); setOk(false); };
  return <div className="page thispc">
    <Header title={x.title} sub={x.sub}>
      <div className="tp-head"><div className="seg">{(["windows", "linux"] as const).map((o) => <button key={o} className={os === o ? "on" : ""} onClick={() => setOs(o)}>{o === "windows" ? "Windows" : "Linux"}</button>)}</div>
        <button className="btn" onClick={onBack}><Icon name="chevL" /> {t.navHome}</button></div>
    </Header>
    <section className="card tp-pc"><span className="tp-ic"><Icon name="monitor" /></span>
      <div className="grow"><h3>{PC.name}</h3><dl><div><dt>{x.system}</dt><dd>{lin ? "Ubuntu 24.04" : "Windows 11 Pro 25H2"}</dd></div><div><dt>{x.bios}</dt><dd>{PC.now}</dd></div><div><dt>{x.source}</dt><dd>{lin ? x.srcLin : x.srcWin}</dd></div></dl></div>
      <button className="round-btn" title={x.again} aria-label={x.again} onClick={() => setLook(look + 1)}><Icon name="refresh" /></button></section>
    {busy ? <p className="muted tp-wait" role="status">{x.looking}</p> : <div className="tp-two">
      <section className="card tp-box"><div className="tp-top"><strong>{x.drv}</strong>{!lin && !done && <span className="pill">{put(x.drvN, DRIVERS.length)}</span>}</div>
        {lin ? <p className="muted">{x.drvLin}</p> : <>
          <ul>{DRIVERS.map(([n, a, b], i) => <li key={n}><span className="grow"><b>{n}</b><span className="muted small">{a} → {b}</span></span>{at > i ? <span className="tp-ok"><Icon name="check" /></span> : at === i ? <span className="tp-spin" /> : null}</li>)}</ul>
          {done ? <p className="tp-good"><Icon name="check" /> {x.drvDone}</p> : <button className="btn primary" disabled={at >= 0} onClick={() => setAt(0)}>{at >= 0 ? put(x.drvBusy, DRIVERS[at][0]) : put(x.drvGo, DRIVERS.length)}</button>}</>}
      </section>
      <section className="card tp-box"><div className="tp-top"><strong>{x.bios}</strong><span className="pill">{put(x.biosNew, PC.next)}</span></div>
        <p className="muted small">{put(x.biosNow, PC.now)}</p>
        <ul className="tp-checks"><li><span className="tp-ok"><Icon name="check" /></span>{x.cPow}</li><li><span className="tp-ok"><Icon name="check" /></span>{put(x.cBat, PC.battery)}</li><li><span className={lin ? "tp-note" : "tp-ok"}><Icon name={lin ? "key" : "check"} /></span>{lin ? x.cLockLin : x.cLock}</li></ul>
        {ready ? <p className="tp-good"><Icon name="check" /> {x.biosDone}</p> : <button className="btn primary" disabled={at >= 0 && !done} onClick={() => setAsk(true)}>{x.biosGo}</button>}
      </section></div>}
    <p className="muted small tp-foot">{x.none}</p>
    {ask && <Overlay><div className="sheet-back center" onClick={close}><div className="dialog" role="dialog" aria-label={x.sure} onClick={(e) => e.stopPropagation()} onKeyDown={(e) => e.key === "Escape" && close()}>
      <h2>{x.sure}</h2><p className="muted">{put(x.sureB, PC.next)}</p>
      <label className="check"><input type="checkbox" autoFocus checked={ok} onChange={() => setOk(!ok)} /><span>{x.sureC}</span></label>
      <div className="dialog-actions"><button className="btn" onClick={close}>{x.cancel}</button><button className="btn primary" disabled={!ok} onClick={() => { close(); setReady(true); }}>{x.yes}</button></div>
    </div></div></Overlay>}
  </div>;
}
