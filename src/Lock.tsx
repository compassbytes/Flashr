/** Wachtwoord op de map Backup: instellen, ontgrendelen en beheren. */
import { useState } from "react";
import { Icon, Overlay } from "./App";
import * as fs from "./filesApi";
import { fill, type Lang } from "./i18n";
import { LOCK_TEXT } from "./lockText";

export const lockText = (lang: Lang) => LOCK_TEXT[lang];
type Step = "pw" | "key" | "busy" | "done" | "open" | "forgot" | "manage" | "off" | "new" | "changed" | "half";
const MIN = 10;

function Pw({ v, set, ph, go, focus }: { v: string; set: (v: string) => void; ph: string; go: () => void; focus?: boolean }) {
  return <input className="text-in" type="password" autoFocus={focus} placeholder={ph} aria-label={ph} value={v} onChange={(e) => set(e.target.value)} onKeyDown={(e) => e.key === "Enter" && go()} />;
}

/** `start`: "pw" = instellen, "open" = ontgrendelen, "manage" = beheren. `files`: hoeveel er al op de stick staan. */
export function LockDialog({ disk, name, lang, start, files, gate, onClose }: { disk: string; name: string; lang: Lang; start: "pw" | "open" | "manage" | "half"; files: number; gate: () => Promise<boolean>; onClose: (ok: boolean) => void }) {
  const lx = lockText(lang);
  const [st, setSt] = useState<Step>(start), [a, setA] = useState(""), [b, setB] = useState(""), [now, setNow] = useState(""), [byKey, setByKey] = useState(false), [key, setKey] = useState("");
  const [have, setHave] = useState(false), [did, setDid] = useState<"" | "copy" | "save">(""), [err, setErr] = useState(""), [p, setP] = useState(0), [off, setOff] = useState(false), [wait, setWait] = useState(false);
  const good = a.length >= MIN && a === b, close = () => st !== "busy" && !wait && onClose(["done", "changed"].includes(st));
  const go = (s: Step) => { setErr(""); setA(""); setB(""); setNow(""); setByKey(false); setSt(s); };
  /** Doet het werk en toont een fout in het venster. */
  const run = async (f: () => Promise<void>, back: Step) => { setErr(""); setWait(true); try { await f(); } catch (e) { const m = String(e).replace(/^Error: /, ""); setErr(m === fs.WRONG ? lx.wrong : m); setSt(back); } setWait(false); };
  const prepare = () => good && !wait && run(async () => { if (!(await gate())) return; setKey(await fs.lockKey(disk, a)); setSt("key"); }, "pw");
  const encrypt = () => run(async () => { setOff(false); setP(0); setSt("busy"); await fs.lockRun(disk, true, (s) => setP(s.progress)); setSt("done"); }, st);
  const decrypt = () => now && !wait && run(async () => { if (!(await gate())) return; setOff(true); setP(0); await fs.lockRun(disk, false, (s) => { setSt("busy"); setP(s.progress); }, now); onClose(true); }, "off");
  const open = (secret: string, byKey: boolean) => secret && !wait && run(async () => { if (await fs.unlock(disk, secret.trim(), byKey)) { if (byKey) { go("new"); setNow(secret.trim()); setByKey(true); } else onClose(true); } else setErr(byKey ? lx.wrongKey : lx.wrong); }, st);
  const change = () => good && now && !wait && run(async () => { await fs.lockPassword(disk, now, byKey, a); setSt("changed"); }, "new");
  const head: Record<Step, [string, string, string]> = {
    pw: ["lock", lx.title, lx.sub], key: ["key", lx.keyTitle, lx.keySub], busy: ["lock", off ? lx.busyOff : lx.busy, lx.busySub], done: ["check", lx.done, lx.doneSub],
    open: ["lock", lx.unTitle, lx.unSub], forgot: ["key", lx.unKey, lx.unKeySub], manage: ["lock", lx.manage, lx.manageSub], off: ["lock", lx.off, lx.offAsk], new: ["key", lx.newPw, lx.tip], changed: ["check", lx.changed, ""], half: ["lock", lx.halfTitle, lx.halfSub],
  };
  const [ico, title, sub] = head[st], cut = key.indexOf("1") + 1;
  const current = (next: () => void) => <Pw focus v={now} set={(v) => { setNow(v); setErr(""); }} ph={lx.nowPw} go={next} />;
  const twice = (next: () => void, focus = true) => <><Pw focus={focus} v={a} set={setA} ph={lx.pw} go={next} /><Pw v={b} set={setB} ph={lx.pw2} go={next} /><span className={"small " + (b.length >= a.length && b && a !== b ? "warn" : "muted")} role="status">{b.length >= a.length && b && a !== b ? lx.differ : st === "pw" ? lx.tip : ""}</span></>;
  return (
    <Overlay><div className="sheet-back center" onClick={close}><div className={"dialog lk" + (err ? " shake" : "")} key={st} role="dialog" aria-label={title} onClick={(e) => e.stopPropagation()}>
      <div className="dialog-head"><span className="action-icon big"><Icon name={ico} /></span><div className="grow"><h2>{title}</h2><span className="target-chip"><Icon name="usb" />{name}</span></div></div>
      {sub && <p className="muted lk-sub">{sub}</p>}
      {st === "pw" && <><div className="lk-what"><div><Icon name="lock" /><span><b>{lx.safe}</b>{lx.safeText}</span></div><div><Icon name="eye" /><span><b>{lx.seen}</b>{lx.seenText}</span></div></div>{twice(prepare)}</>}
      {st === "key" && <>
        <code className="lk-key"><span>{key.slice(0, cut)}</span>{key.slice(cut).match(/.{1,10}/g)!.map((x, i) => <span key={i}>{x}</span>)}</code>
        <div className="lk-row"><button className="btn" onClick={() => fs.copyText(key).then(() => setDid("copy"), () => {})}><Icon name={did === "copy" ? "check" : "copy"} /> {did === "copy" ? lx.copied : lx.copy}</button><button className="btn" onClick={() => fs.saveKey(disk).then((ok) => { if (ok) setDid("save"); }, (e) => setErr(String(e)))}><Icon name={did === "save" ? "check" : "download"} /> {did === "save" ? lx.saved : lx.saveFile}</button></div>
        <p className="small muted">{lx.notStick}</p>
        <p className="lk-warn">{lx.lost}</p>
        <label className="lk-have"><input type="checkbox" checked={have} onChange={(e) => setHave(e.target.checked)} />{lx.have}</label>
      </>}
      {st === "busy" && <div className="up-bar"><span style={{ width: Math.round(p * 100) + "%" }} /><em>{Math.round(p * 100)}%</em></div>}
      {st === "done" && files > 0 && <p className="small muted">{fill(lx.old, { n: files })}</p>}
      {st === "open" && <Pw focus v={a} set={(v) => { setA(v); setErr(""); }} ph={lx.manage} go={() => open(a, false)} />}
      {st === "forgot" && <input className="text-in lk-in" autoFocus spellCheck={false} placeholder={lx.keyPh} aria-label={lx.unKey} value={a} onChange={(e) => { setA(e.target.value); setErr(""); }} onKeyDown={(e) => e.key === "Enter" && open(a.replace(/\s/g, ""), true)} />}
      {st === "new" && <>{!byKey && current(change)}{twice(change, byKey)}</>}
      {st === "off" && current(decrypt)}
      {st === "manage" && <div className="lk-list"><button onClick={() => fs.shut(disk).then(() => onClose(true))}><Icon name="lock" /><span className="grow">{lx.shutNow}</span><Icon name="chevron" /></button><button onClick={() => go("new")}><Icon name="key" /><span className="grow">{lx.change}</span><Icon name="chevron" /></button><button className="bad" onClick={() => go("off")}><Icon name="eraser" /><span className="grow">{lx.off}</span><Icon name="chevron" /></button></div>}
      {err && <p className="warn" role="alert">{err}</p>}
      {st !== "busy" && <div className="dialog-actions">
        <span className="grow">{(st === "open" || st === "off" || (st === "new" && !byKey)) && <button className="link-btn" disabled={wait} onClick={() => go("forgot")}>{lx.forgot}</button>}{st === "forgot" && <button className="link-btn" onClick={() => go("open")}>{lx.usePw}</button>}</span>
        {!["done", "changed"].includes(st) && <button className="btn" disabled={wait} onClick={close}>{lx.cancel}</button>}
        {st === "pw" && <button className="btn primary" disabled={!good || wait} onClick={prepare}>{lx.next}</button>}
        {st === "key" && <button className="btn primary" disabled={!have || wait} onClick={encrypt}><Icon name="lock" /> {lx.go}</button>}
        {st === "half" && <button className="btn primary" disabled={wait} onClick={encrypt}><Icon name="lock" /> {lx.go}</button>}
        {st === "open" && <button className="btn primary" disabled={!a || wait} onClick={() => open(a, false)}>{lx.unlock}</button>}
        {st === "forgot" && <button className="btn primary" disabled={!a || wait} onClick={() => open(a.replace(/\s/g, ""), true)}>{lx.unlock}</button>}
        {st === "new" && <button className="btn primary" disabled={!good || !now || wait} onClick={change}>{lx.save}</button>}
        {st === "off" && <button className="btn danger" disabled={!now || wait} onClick={decrypt}>{lx.offGo}</button>}
        {["done", "changed"].includes(st) && <button className="btn primary" autoFocus onClick={() => onClose(true)}>{lx.ready}</button>}
      </div>}
    </div></div></Overlay>
  );
}
