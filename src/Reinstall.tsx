import { useState } from "react";
import { Icon, Overlay, useT } from "./App";

/* Opnieuw inspoelen: wist laptops en zet er een nieuwe Windows op. Alleen nog als ontwerp, in de demo. */
const en = { t: "Reinstall", b: "Wipes the chosen laptops and puts a new Windows on them, also when they are on and in use.", go: "Choose…", of: "Laptops: {a}", how: "How",
  net: "Through FlashrNet", netB: "New Windows from your menu, with drivers. Needs a network cable.", reset: "Reset Windows", resetB: "Keeps the same Windows version. Works on Wi-Fi too.",
  after: "After that", man: "Managed again", manB: "The laptop goes back to your organization through Autopilot.", free: "Without Autopilot", freeB: "Flashr takes the Autopilot file out, so the laptop starts as not managed.", left: "An old Autopilot file is still on {a}. Flashr removes it.",
  org: "{a} belongs to {b}", orgs: "{a} belong to {b}", orgB: "An administrator first has to remove it from Intune and Windows Autopilot, otherwise it becomes managed again.", did: "An administrator did this", serial: "Copy serial numbers", copied: "Copied",
  lose: "All files, apps and accounts on it are erased. That cannot be undone.", type: "Type {a} to confirm", word: "WIPE", ok: "Wipe and reinstall", cancel: "Cancel", stop: "Stop",
  s0: "Wipes in {a}, the user can still stop it", s1: "Restarting from the network", s1r: "Resetting Windows", s2: "Installing Windows, {a}%", s3: "New Windows is ready, managed", s3f: "New Windows is ready, not managed",
  cT: "This laptop will be reinstalled", cS: "{a} asked for this. Everything starts in {b}.", cB: "All files, apps and accounts on this laptop are erased. Save your work somewhere else first.", cNo: "Not now", cMode: "Reinstall" };
type Texts = typeof en;
const nl: Texts = { t: "Opnieuw inspoelen", b: "Wist de gekozen laptops en zet er een nieuwe Windows op, ook als ze aanstaan.", go: "Kiezen…", of: "Laptops: {a}", how: "Hoe",
  net: "Via FlashrNet", netB: "Nieuwe Windows uit jouw menu, met drivers. Netwerkkabel nodig.", reset: "Windows terugzetten", resetB: "Houdt dezelfde Windows-versie. Werkt ook via wifi.",
  after: "Daarna", man: "Weer beheerd", manB: "De laptop komt via Autopilot terug bij je organisatie.", free: "Zonder Autopilot", freeB: "Flashr haalt het Autopilot-bestand eruit, zodat de laptop onbeheerd start.", left: "Op {a} staat nog een oud Autopilot-bestand. Flashr haalt het weg.",
  org: "{a} hoort bij {b}", orgs: "{a} horen bij {b}", orgB: "Een beheerder moet hem eerst uit Intune en Windows Autopilot verwijderen, anders wordt hij weer beheerd.", did: "Dit is gedaan door een beheerder", serial: "Serienummers kopiëren", copied: "Gekopieerd",
  lose: "Alle bestanden, apps en accounts erop worden gewist. Dat kun je niet terugdraaien.", type: "Typ {a} om te bevestigen", word: "WISSEN", ok: "Wissen en inspoelen", cancel: "Annuleren", stop: "Stoppen",
  s0: "Wist over {a}, de gebruiker kan nog stoppen", s1: "Start opnieuw op via het netwerk", s1r: "Zet Windows terug", s2: "Windows installeren, {a}%", s3: "Nieuwe Windows staat klaar, beheerd", s3f: "Nieuwe Windows staat klaar, niet beheerd",
  cT: "Deze laptop wordt opnieuw ingespoeld", cS: "{a} heeft dit gevraagd. Het begint over {b}.", cB: "Alle bestanden, apps en accounts op deze laptop worden gewist. Bewaar je werk eerst ergens anders.", cNo: "Niet nu", cMode: "Opnieuw inspoelen" };
export const againTexts = (locale: string): Texts => locale.startsWith("nl") ? nl : en;
const put = (s: string, a: string | number, b: string | number = "") => s.replace("{a}", String(a)).replace("{b}", String(b));

/** Loopt deze laptop mee in het opnieuw inspoelen? `at` is de seconde waarop erom gevraagd is. */
export type Again = { at: number; net: boolean; free: boolean };
/** Wat er in de lijst staat. In de demo duurt de wachttijd van 5 minuten maar 8 seconden. */
export const againText = (x: Texts, a: Again, now: number) => {
  const t = now - a.at;
  return t < 8 ? { wait: true, text: put(x.s0, `${Math.floor((8 - t) * 37 / 60)}:${String((8 - t) * 37 % 60).padStart(2, "0")}`) } : t < 11 ? { text: a.net ? x.s1 : x.s1r } : t < 21 ? { text: put(x.s2, (t - 11) * 10 + 5), pct: (t - 10.5) / 10 } : { done: true, text: a.free ? x.s3f : x.s3 };
};

export type AgainPc = { id: string; name: string; serial: string; /** Staat er nog een oud Autopilot-bestand op, van een laptop die nergens meer bij hoort? */ left: boolean; /** Van wie de laptop is, leeg als hij nergens bij hoort. */ org: string };
export function AgainDialog({ pcs, onClose, onGo }: { pcs: AgainPc[]; onClose: () => void; onGo: (net: boolean, free: boolean) => void }) {
  const x = againTexts(useT().locale), [net, setNet] = useState(true), [free, setFree] = useState(false), [did, setDid] = useState(false), [word, setWord] = useState(""), [copied, setCopied] = useState(false);
  const owned = pcs.filter((p) => p.org), old = free ? pcs.filter((p) => p.left && !p.org) : [], block = free && owned.length > 0, good = word.trim().toUpperCase() === x.word && (!block || did);
  const opt = (on: boolean, set: () => void, icon: string, a: string, b: string) => <button type="button" className={"ag-opt" + (on ? " on" : "")} role="radio" aria-checked={on} onClick={set}><Icon name={icon} /><span><b>{a}</b><small>{b}</small></span></button>;
  return <Overlay><div className="sheet-back center" onClick={onClose}><form className="dialog ag" role="dialog" aria-label={x.t} onClick={(e) => e.stopPropagation()} onKeyDown={(e) => e.key === "Escape" && onClose()} onSubmit={(e) => { e.preventDefault(); if (good) onGo(net, free); }}>
    <div><h2>{x.t}</h2><p className="muted">{pcs.map((p) => p.name).join(", ")}</p></div><p className="ag-lose">{x.lose}</p>
    <div className="ag-scroll">
      <strong>{x.how}</strong><div className="ag-two" role="radiogroup" aria-label={x.how}>{opt(net, () => setNet(true), "globe", x.net, x.netB)}{opt(!net, () => setNet(false), "refresh", x.reset, x.resetB)}</div>
      <strong>{x.after}</strong><div className="ag-two" role="radiogroup" aria-label={x.after}>{opt(!free, () => setFree(false), "users", x.man, x.manB)}{opt(free, () => setFree(true), "monitor", x.free, x.freeB)}</div>
      {block && <div className="ag-org"><b>{[...new Set(owned.map((p) => p.org))].map((o) => { const l = owned.filter((p) => p.org === o).map((p) => p.name); return put(l.length > 1 ? x.orgs : x.org, l.join(", "), o); }).join(". ")}</b><span>{x.orgB}</span><div><label><input type="checkbox" checked={did} onChange={(e) => setDid(e.target.checked)} /> {x.did}</label>
        <button type="button" className="btn small" onClick={() => { navigator.clipboard?.writeText(owned.map((p) => p.serial).join("\n")).catch(() => {}); setCopied(true); setTimeout(() => setCopied(false), 1500); }}><Icon name={copied ? "check" : "copy"} /> {copied ? x.copied : x.serial}</button></div></div>}
      {old.length > 0 && <div className="ag-left"><Icon name="check" /><span>{put(x.left, old.map((p) => p.name).join(", "))}</span></div>}
    </div>
    <div className="dialog-actions"><label className="ag-word"><span className="muted small">{put(x.type, x.word)}</span><input value={word} maxLength={10} autoComplete="off" spellCheck={false} onChange={(e) => setWord(e.target.value)} /></label><button type="button" className="btn" onClick={onClose}>{x.cancel}</button><button className="btn danger" disabled={!good}>{x.ok}</button></div>
  </form></div></Overlay>;
}
