import { useState } from "react";
import { Icon, Overlay, useT } from "./App";
import { againTexts, type AgainTexts } from "./againTexts";
import type * as api from "./api";

/* Opnieuw inspoelen: wist laptops en zet er een nieuwe Windows op. */
const put = (s: string, a: string | number, b: string | number = "") => s.replace("{a}", String(a)).replace("{b}", String(b));
export const minutes = (s: number) => `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
const WHY = ["USER", "NO_CABLE", "NO_NET_BOOT", "NO_POWER", "NO_SERVER", "NO_RECOVERY", "NO_RESET", "NOT_STARTED", "RESET_FAILED", "NO_RESTART", "JSON_STAYS"] as const;

/** Wat er in de lijst staat bij een laptop die opnieuw ingespoeld wordt. `stop` = kan nog tegengehouden worden, `done` = klaar of niet doorgegaan. Leeg = gewoon. */
export const againText = (x: AgainTexts, s: api.Seat, away: boolean): { text: string; stop?: boolean; done?: "ok" | "no"; pct?: number } | null => {
  const a = s.again, r = s.report, step = r?.step;
  if (a && s.waiting) return { text: away ? x.wait : x.ask, stop: true };
  if (a?.stage === "ready") return { text: a.free ? x.s3f : x.s3, done: "ok" };
  if (a?.stage === "boot") return { text: a.pct ? put(x.s2, a.pct) : x.s2n, pct: a.pct / 100 };
  if (step === "wipe") return { text: put(x.s0, minutes(r!.at)), stop: true };
  if (step === "wiping") return { text: a?.net === false ? x.s1r : x.s1, done: away && !a?.net ? "ok" : undefined };
  if (step === "kept") { const w = WHY.find((k) => k === r!.name); return { text: put(x.kept, w ? x[w] : r!.name), done: "no" }; }
  return null;
};

export type AgainPc = { id: string; name: string; serial: string; /** Staat er nog een oud Autopilot-bestand op, van een laptop die nergens meer bij hoort? */ left: boolean; /** Van wie de laptop is, leeg als hij nergens bij hoort. */ org: string };
/** `items`: wat er in het menu van FlashrNet een Windows op kan zetten. */
export function AgainDialog({ pcs, items, onClose, onGo }: { pcs: AgainPc[]; items: { key: string; name: string }[]; onClose: () => void; onGo: (net: boolean, free: boolean, key: string) => void }) {
  const x = againTexts(useT().locale), [key, setKey] = useState((items.find((i) => i.name.includes("11")) ?? items[0])?.key ?? ""), [net, setNet] = useState(true), [free, setFree] = useState(false), [did, setDid] = useState(false), [word, setWord] = useState(""), [copied, setCopied] = useState(false);
  const owned = pcs.filter((p) => p.org), old = free ? pcs.filter((p) => p.left && !p.org) : [], block = free && owned.length > 0, good = word.trim().toUpperCase() === x.word && (!block || did) && (!net || !!key);
  const opt = (on: boolean, set: () => void, icon: string, a: string, b: string) => <button type="button" className={"ag-opt" + (on ? " on" : "")} role="radio" aria-checked={on} onClick={set}><Icon name={icon} /><span><b>{a}</b><small>{b}</small></span></button>;
  return <Overlay><div className="sheet-back center" onClick={onClose}><form className="dialog ag" role="dialog" aria-label={x.t} onClick={(e) => e.stopPropagation()} onKeyDown={(e) => e.key === "Escape" && onClose()} onSubmit={(e) => { e.preventDefault(); if (good) onGo(net, free, key); }}>
    <div><h2>{x.t}</h2><p className="muted">{pcs.map((p) => p.name).join(", ")}</p></div><p className="ag-lose">{x.lose}</p>
    <div className="ag-scroll">
      <strong>{x.how}</strong><div className="ag-two" role="radiogroup" aria-label={x.how}>{opt(net, () => setNet(true), "globe", x.net, x.netB)}{opt(!net, () => setNet(false), "refresh", x.reset, x.resetB)}</div>
      {net && (items.length ? <label className="ag-item"><span>{x.which}</span><select className="text-in" value={key} onChange={(e) => setKey(e.target.value)}>{items.map((i) => <option key={i.key} value={i.key}>{i.name}</option>)}</select></label> : <p className="warn">{x.noItem}</p>)}
      <strong>{x.after}</strong><div className="ag-two" role="radiogroup" aria-label={x.after}>{opt(!free, () => setFree(false), "users", x.man, x.manB)}{opt(free, () => setFree(true), "monitor", x.free, x.freeB)}</div>
      {block && <div className="ag-org"><b>{[...new Set(owned.map((p) => p.org))].map((o) => { const l = owned.filter((p) => p.org === o).map((p) => p.name); return put(l.length > 1 ? x.orgs : x.org, l.join(", "), o); }).join(". ")}</b><span>{x.orgB}</span><div><label><input type="checkbox" checked={did} onChange={(e) => setDid(e.target.checked)} /> {x.did}</label>
        <button type="button" className="btn small" onClick={() => { navigator.clipboard?.writeText(owned.map((p) => p.serial).join("\n")).catch(() => {}); setCopied(true); setTimeout(() => setCopied(false), 1500); }}><Icon name={copied ? "check" : "copy"} /> {copied ? x.copied : x.serial}</button></div></div>}
      {old.length > 0 && <div className="ag-left"><Icon name="check" /><span>{put(x.left, old.map((p) => p.name).join(", "))}</span></div>}
    </div>
    <div className="dialog-actions"><label className="ag-word"><span className="muted small">{put(x.type, x.word)}</span><input value={word} maxLength={10} autoComplete="off" spellCheck={false} onChange={(e) => setWord(e.target.value)} /></label><button type="button" className="btn" onClick={onClose}>{x.cancel}</button><button className="btn danger" disabled={!good}>{x.ok}</button></div>
  </form></div></Overlay>;
}
