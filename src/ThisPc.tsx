import { useEffect, useState } from "react";
import { Header, Icon, Overlay, useT } from "./App";
import * as api from "./api";
import { pcTexts } from "./pcTexts";
import "./thispc.css";

/* "Deze pc": drivers en BIOS bijwerken van de pc waar Flashr op draait. Zoeken verandert niets; installeren pas na een klik. */
export const usePc = () => pcTexts(useT().locale);
const put = (s: string, v: string | number, d = "") => s.replace("{d}", d).replace(/\{\w\}/, String(v));
/** Supportpagina's van de makers, voor een BIOS die zij alleen daar aanbieden. */
const MAKERS: [RegExp, string][] = [[/lenovo/i, "https://support.lenovo.com"], [/dell|alienware/i, "https://www.dell.com/support"], [/^hp|hewlett/i, "https://support.hp.com"], [/asus/i, "https://www.asus.com/support"], [/acer/i, "https://www.acer.com/support"],
  [/micro-star|msi/i, "https://www.msi.com/support"], [/gigabyte/i, "https://www.gigabyte.com/Support"], [/asrock/i, "https://www.asrock.com/support"], [/microsoft/i, "https://support.microsoft.com/surface"], [/framework/i, "https://knowledgebase.frame.work"]];

type Step = "wait" | "busy" | "ok" | "bad";
export function ThisPcPage({ onBack }: { onBack: () => void }) {
  const t = useT(), x = usePc();
  const [lin, setLin] = useState(false), [look, setLook] = useState(0);
  const [pc, setPc] = useState<api.PcInfo | null>(null), [list, setList] = useState<api.PcUpdate[] | null>(null), [err, setErr] = useState("");
  const [step, setStep] = useState<Record<string, Step>>({}), [busy, setBusy] = useState(""), [again, setAgain] = useState(false), [why, setWhy] = useState("");
  const [ask, setAsk] = useState(false), [ok, setOk] = useState(false);
  useEffect(() => { if (!api.isDemo) api.platform().then((p) => setLin(p === "linux")).catch(() => {}); }, []);
  // De lader kan er tussendoor in of uit gaan
  useEffect(() => { let live = true; const f = () => api.pcInfo(lin).then((i) => live && setPc(i)).catch((e) => live && setErr(String(e))); f(); const id = setInterval(f, 15000); return () => { live = false; clearInterval(id); }; }, [lin]);
  useEffect(() => { let live = true; setList(null); setErr(""); setStep({}); setWhy(""); api.pcUpdates(lin).then((l) => live && setList(l)).catch((e) => live && setErr(String(e))); return () => { live = false; }; }, [lin, look]);

  const say = (e: string) => e === "POWER" ? x.power : e === "GONE" ? x.gone : e === "NO_FWUPD" ? x.noFwupd : e;
  const drivers = (list ?? []).filter((u) => !u.bios), bios = (list ?? []).filter((u) => u.bios);
  const run = async (l: api.PcUpdate[]) => {
    setWhy("");
    for (const u of l) {
      setBusy(u.id); setStep((s) => ({ ...s, [u.id]: "busy" }));
      try { const r = await api.pcInstall(u.id); if (r.restart && !u.bios) setAgain(true); setStep((s) => ({ ...s, [u.id]: "ok" })); }
      catch (e) { setStep((s) => ({ ...s, [u.id]: "bad" })); setWhy(`${put(x.drvFail, u.name)}. ${say(String(e))}`); }
    }
    setBusy("");
  };
  const todo = (l: api.PcUpdate[]) => l.filter((u) => step[u.id] !== "ok");
  const isBusy = (l: api.PcUpdate[]) => l.find((u) => u.id === busy);
  const low = pc?.battery != null && pc.battery < 30, power = !!pc && pc.plugged && !low;
  const maker = MAKERS.find(([r]) => r.test(pc?.maker ?? ""))?.[1];
  const close = () => { setAsk(false); setOk(false); };
  const rows = (l: api.PcUpdate[]) => <ul>{l.map((u) => <li key={u.id}><span className="grow"><b>{u.name}</b><span className="muted small">{u.now ? `${u.now} → ${u.version}` : u.version}</span></span>
    {step[u.id] === "ok" ? <span className="tp-ok"><Icon name="check" /></span> : step[u.id] === "busy" ? <span className="tp-spin" /> : step[u.id] === "bad" ? <span className="tp-bad"><Icon name="close" /></span> : null}</li>)}</ul>;
  const check = (good: boolean, text: string) => <li><span className={good ? "tp-ok" : "tp-bad"}><Icon name={good ? "check" : "close"} /></span>{text}</li>;
  return <div className="page thispc">
    <Header title={x.title} sub={x.sub}>
      <div className="tp-head">{api.isDemo && <div className="seg">{[false, true].map((l) => <button key={String(l)} className={lin === l ? "on" : ""} disabled={!!busy} onClick={() => setLin(l)}>{l ? "Linux" : "Windows"}</button>)}</div>}
        <button className="btn" onClick={onBack}><Icon name="chevL" /> {t.navHome}</button></div>
    </Header>
    <section className="card tp-pc"><span className="tp-ic"><Icon name="monitor" /></span>
      <div className="grow"><h3>{pc ? `${pc.model.toLowerCase().startsWith(pc.maker.toLowerCase()) ? "" : pc.maker + " "}${pc.model}`.trim() || t.navHome : "…"}</h3><dl><div><dt>{x.system}</dt><dd>{pc?.system ?? "…"}</dd></div><div><dt>{x.bios}</dt><dd>{pc ? pc.biosDate ? put(x.biosDated, pc.bios, pc.biosDate) : pc.bios : "…"}</dd></div><div><dt>{x.source}</dt><dd>{lin ? x.srcLin : x.srcWin}</dd></div></dl></div>
      <button className="round-btn" title={x.again} aria-label={x.again} disabled={!!busy || !list && !err} onClick={() => setLook(look + 1)}><Icon name="refresh" /></button></section>
    {err ? <p className="warn" role="alert">{err === "NO_FWUPD" ? x.noFwupd : `${put(x.failed, err)}\n${x.noNet}`}</p> : !list ? <p className="muted tp-wait" role="status"><span className="tp-spin" /> {x.looking}</p> : <div className="tp-two">
      <section className="card tp-box"><div className="tp-top"><strong>{x.drv}</strong>{todo(drivers).length > 0 && <span className="pill">{put(x.drvN, todo(drivers).length)}</span>}</div>
        {lin ? <p className="muted">{x.drvLin}</p> : !drivers.length ? <p className="tp-good"><Icon name="check" /> {x.drvNone}</p> : <>{rows(drivers)}
          {again && !busy && <p className="muted">{x.restartDrv}</p>}
          {!todo(drivers).length ? <p className="tp-good"><Icon name="check" /> {x.drvDone}</p> : <button className="btn primary" disabled={!!busy} onClick={() => run(todo(drivers))}>{isBusy(drivers) ? put(x.drvBusy, isBusy(drivers)!.name) : put(x.drvGo, todo(drivers).length)}</button>}</>}
      </section>
      <section className="card tp-box"><div className="tp-top"><strong>{x.bios}</strong>{todo(bios).length > 0 && <span className="pill">{x.biosNew}</span>}</div>
        {!bios.length ? <><p className="muted">{x.biosNone}</p>{maker && <button className="btn" onClick={() => api.openLink(maker)}><Icon name="globe" /> {x.maker}</button>}</> : <>{rows(bios)}
          <ul className="tp-checks">{check(!!pc?.plugged, pc?.plugged ? x.cPow : x.cPowNo)}{pc?.battery != null && check(!low, put(low ? x.cBatLow : x.cBat, pc.battery))}{pc?.locked && check(true, x.cLock)}{lin && <li><span className="tp-note"><Icon name="key" /></span>{x.cLockLin}</li>}</ul>
          {!todo(bios).length ? <p className="tp-good"><Icon name="check" /> {x.biosDone}</p> : <button className="btn primary" disabled={!!busy || !power} onClick={() => setAsk(true)}>{isBusy(bios) ? x.biosBusy : x.biosGo}</button>}</>}
      </section></div>}
    {why && <p className="warn" role="alert">{why}</p>}
    {ask && <Overlay><div className="sheet-back center" onClick={close}><div className="dialog" role="dialog" aria-label={x.sure} onClick={(e) => e.stopPropagation()} onKeyDown={(e) => e.key === "Escape" && close()}>
      <h2>{x.sure}</h2><p className="muted">{x.sureB}</p>
      <label className="check"><input type="checkbox" autoFocus checked={ok} onChange={() => setOk(!ok)} /><span>{x.sureC}</span></label>
      <div className="dialog-actions"><button className="btn" onClick={close}>{x.cancel}</button><button className="btn primary" disabled={!ok || !power} onClick={() => { close(); run(todo(bios)); }}>{x.yes}</button></div>
    </div></div></Overlay>}
  </div>;
}
