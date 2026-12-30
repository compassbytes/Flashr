// Vensters voor het stickset: delen, openen, bekijken, en de pagina die een telefoon toont na het scannen.
import { useEffect, useMemo, useRef, useState } from "react";
import * as api from "./api";
import type { Catalog, UsbDisk } from "./api";
import { AppIcon, Icon, Overlay, useGb, useT, winSummary } from "./App";
import { useSetup } from "./WinApps";
import { programLogo } from "./logos";
import { READY } from "./ready";
import { MAX_QR, deployOf, parseSet, qrPath, qrPng, readFile, readQr, stickSetOf, resolve, saveAs, toFile, toLink, type StickSet, type SetDeploy } from "./stickset";
import logoLight from "./assets/brand/logo-light.svg";
import { setTexts } from "./setTexts";
import "./stickset.css";

export const useR = () => setTexts(useT().locale);
const f = (s: string, n: number | string) => s.replace(/\{\w\}/, String(n));
const SIZES = [8, 16, 32, 64, 128, 256, 512, 1000, 2000];
const needGb = (bytes: number) => SIZES.find((s) => s * 0.93e9 > bytes + 3e8) ?? 4000;

function Qr({ text }: { text: string }) {
  const q = useMemo(() => qrPath(text), [text]);
  return <svg className="rc-qr" viewBox={`0 0 ${q.n} ${q.n}`} role="img" aria-label="QR" shapeRendering="crispEdges"><path d={q.d} fill="currentColor" /></svg>;
}
/** Knop die even laat zien of het gelukt is. */
function DoBtn({ icon, label, run, ok, primary }: { icon: string; label: string; run: () => Promise<boolean | null>; ok: string; primary?: boolean }) {
  const r = useR(); const [s, setS] = useState<"" | "ok" | "no">("");
  useEffect(() => { if (!s) return; const id = setTimeout(() => setS(""), 2200); return () => clearTimeout(id); }, [s]);
  return <button className={"btn" + (primary ? " primary" : "")} onClick={async () => { const v = await run().catch(() => false); setS(v ? "ok" : v === null ? "" : "no"); }}><Icon name={s === "ok" ? "check" : icon} /> {s === "ok" ? ok : s === "no" ? r.failed : label}</button>;
}
const copy = async (s: string) => { await navigator.clipboard.writeText(s); return true; };

function DeployList({ d }: { d: SetDeploy }) {
  const r = useR(); const t = useT(); const set = winSummary(t, { ...api.WIN_EMPTY, ...d.set });
  return <div className="rc-dep">
    {d.apps.length > 0 && <><span className="muted small">{r.depHead}</span><div className="rc-apps">{d.apps.map((id) => { const l = programLogo(id); return <span key={id}>{l && <i style={l} />}{READY.find((a) => a.id === id)?.name}</span>; })}</div></>}
    {set && <><span className="muted small">{r.depSet}</span><span className="rc-set">{set}</span></>}
    {d.own > 0 && <span className="muted small">{d.own === 1 ? r.depOwn1 : f(r.depOwnN, d.own)}</span>}
  </div>;
}
function SetList({ set, catalog, deploy = true }: { set: StickSet; catalog: Catalog; deploy?: boolean }) {
  const r = useR(); const gb = useGb(); const x = resolve(set, catalog);
  return <div className="rc-list">
    {x.win.map((w) => <div className="sp-row" key={w.id + w.lang}><AppIcon item={w.item} size={34} /><div className="grow"><strong>{w.item.name}</strong><span className="muted small">{w.lang} · {r.fromMs}</span></div></div>)}
    {x.found.map((i) => <div className="sp-row" key={i.id}><AppIcon item={i} size={34} /><div className="grow"><strong>{i.name}</strong><span className="muted small">{i.version} · {gb(i.sizeBytes)}</span></div></div>)}
    {deploy && set.deploy && <DeployList d={set.deploy} />}
  </div>;
}

export function ShareSet({ disk, ids, own, catalog, onClose }: { disk: UsbDisk; ids: string[]; own: string[]; catalog: Catalog; onClose: () => void }) {
  const r = useR();
  const [name, setName] = useState(disk.name);
  const [look, setLook] = useState<api.BootStyle>("light");
  const [phone, setPhone] = useState(false);
  useEffect(() => { api.stickStatus(disk.id).then((s) => { if (s.style) setLook(s.style); }).catch(() => {}); }, [disk.id]);
  // Programma's en instellingen hebben alleen zin als er Windows 10 of 11 op de stick staat
  const setup = useSetup(); const [withDep, setWithDep] = useState(true);
  const dep = own.some(api.winIso) ? deployOf(setup) : undefined;
  const set = stickSetOf(name, look, ids, own, catalog, withDep ? dep : undefined), link = toLink(set);
  const n = set.items.length + set.win.length, fits = link.length <= MAX_QR;
  return <Overlay><div className="sheet-back center" onClick={onClose}>
    <div className="dialog rc-share" onClick={(e) => e.stopPropagation()}>
      <div className="dialog-head"><span className="action-icon big"><Icon name="qr" /></span><div className="grow"><h2>{r.title}</h2><span className="muted small">{r.sub}</span></div></div>
      {n === 0 ? <p className="muted">{r.empty}</p> : <div className="rc-two">
        <div className="rc-code">
          {fits ? <Qr text={link} /> : <p className="muted small">{r.big}</p>}
          {fits && <button className="btn" onClick={() => setPhone(true)}><Icon name="eye" /> {r.phone}</button>}
        </div>
        <div className="rc-info">
          <label className="rc-name"><span className="muted small">{r.name}</span><input id="set-name" className="text-in" value={name} maxLength={40} onChange={(e) => setName(e.target.value)} /></label>
          <strong className="rc-count">{n === 1 ? r.in1 : f(r.inN, n)}</strong>
          <SetList set={set} catalog={catalog} deploy={false} />
          {dep && <label className="check"><input id="set-deployer" type="checkbox" checked={withDep} onChange={(e) => setWithDep(e.target.checked)} /><span>{r.dep}</span></label>}
          {dep && withDep && <DeployList d={dep} />}
          {set.own > 0 && <p className="muted small">{set.own === 1 ? r.own1 : f(r.ownN, set.own)}</p>}
        </div>
      </div>}
      {n > 0 && <p className="muted small rc-priv"><Icon name="shield" /> {r.priv}</p>}
      <div className="dialog-actions rc-acts">
        <button className="btn ghost" onClick={onClose}>{r.close}</button>
        {n > 0 && <>
          {fits && <DoBtn icon="copy" label={r.link} ok={r.copied} run={() => copy(link)} />}
          {fits && <DoBtn icon="qr" label={r.png} ok={r.saved} run={async () => saveAs(name, "png", await qrPng(link))} />}
          <DoBtn primary icon="download" label={r.save} ok={r.saved} run={() => saveAs(name, "flashr", toFile(set, catalog))} />
        </>}
      </div>
    </div>
    {phone && <div className="rc-over" onClick={(e) => { e.stopPropagation(); setPhone(false); }}><div className="rc-phone" onClick={(e) => e.stopPropagation()}><PhoneBody link={link} catalog={catalog} /></div>
      <button className="round-btn rc-phone-x" title={r.close} onClick={() => setPhone(false)}><Icon name="close" /></button></div>}
  </div></Overlay>;
}

function Camera({ onText }: { onText: (s: string) => boolean }) {
  const r = useR(); const v = useRef<HTMLVideoElement>(null); const [no, setNo] = useState(false);
  const cb = useRef(onText); cb.current = onText;
  useEffect(() => {
    let stream: MediaStream | null = null, off = false, id = 0;
    (async () => {
      try {
        const s = await navigator.mediaDevices.getUserMedia({ video: { facingMode: "environment", width: { ideal: 1280 } } });
        if (off) return s.getTracks().forEach((x) => x.stop());
        stream = s; const el = v.current!; el.srcObject = s; await el.play();
        id = window.setInterval(() => { if (!el.videoWidth) return; const q = readQr(el, el.videoWidth, el.videoHeight); if (q && cb.current(q)) clearInterval(id); }, 220);
      } catch { if (!off) setNo(true); }
    })();
    return () => { off = true; clearInterval(id); stream?.getTracks().forEach((x) => x.stop()); };
  }, []);
  return no ? <p className="muted">{r.camNo}</p> : <><video ref={v} muted playsInline /><span className="muted small">{r.camHold}</span></>;
}

export function OpenSet({ onSet, onClose }: { onSet: (r: StickSet) => void; onClose: () => void }) {
  const r = useR();
  const [cam, setCam] = useState(false), [bad, setBad] = useState(false), [text, setText] = useState("");
  const pick = useRef<HTMLInputElement>(null);
  const take = (x: StickSet | null) => { setBad(!x); if (x) onSet(x); return !!x; };
  const file = async (x?: File | null) => { if (x) take(await readFile(x)); };
  useEffect(() => {
    const on = (e: ClipboardEvent) => { const img = [...(e.clipboardData?.files ?? [])][0]; if (img) { e.preventDefault(); void file(img); } };
    window.addEventListener("paste", on); return () => window.removeEventListener("paste", on);
  });
  return <Overlay><div className="sheet-back center" onClick={onClose}>
    <div className="dialog rc-open" onClick={(e) => e.stopPropagation()}>
      <div className="dialog-head"><span className="action-icon big"><Icon name="qr" /></span><div className="grow"><h2>{r.open}</h2><span className="muted small">{r.openSub}</span></div></div>
      <div className="rc-drop">{cam ? <Camera onText={(s) => take(parseSet(s))} /> : <><Icon name="download" /><span>{r.drop}</span></>}
        <div className="choice-row center">
          <button className="btn" onClick={() => pick.current?.click()}><Icon name="folder" /> {r.pick}</button>
          <button className="btn" onClick={() => { setCam(!cam); setBad(false); }}><Icon name="eye" /> {cam ? r.camOff : r.cam}</button>
        </div>
        <input ref={pick} type="file" hidden accept=".flashr,image/*" onChange={(e) => { void file(e.target.files?.[0]); e.target.value = ""; }} />
      </div>
      <input id="set-link" className="text-in rc-link" value={text} placeholder={r.paste} aria-label={r.paste} onChange={(e) => { const s = e.target.value; setText(s); const x = parseSet(s); if (x) onSet(x); else setBad(s.trim().length > 12); }} />
      {bad && <p className="rc-bad" role="alert">{r.bad}</p>}
      <div className="dialog-actions rc-acts">
        {api.isDemo && <button className="btn ghost rc-left" onClick={() => onSet(SAMPLE)}>{r.sample}</button>}
        <button className="btn" onClick={onClose}>{r.cancel}</button>
      </div>
    </div>
  </div></Overlay>;
}
// Alleen in de demo
const SAMPLE: StickSet = { name: "Repair stick", look: "aurora", items: ["mint-cinnamon", "systemrescue", "gparted", "clonezilla", "memtest86plus", "old-tool"], win: [{ id: "win11", lang: "Dutch" }], own: 1,
  deploy: { apps: ["Mozilla.Firefox", "7zip.7zip", "VideoLAN.VLC", "Notepad++.Notepad++"].filter((id) => READY.some((a) => a.id === id)), set: { region: "nl-NL", privacy: true, noAds: true, showExt: true }, own: 0 } };

export function ReviewSet({ set, catalog, busy, onMake, onClose }: { set: StickSet; catalog: Catalog; busy: boolean; onMake: (deploy: boolean) => void; onClose: () => void }) {
  const r = useR(); const t = useT(); const gb = useGb(); const x = resolve(set, catalog); const n = x.found.length + x.win.length; const [take, setTake] = useState(true);
  return <Overlay><div className="sheet-back center" onClick={onClose}>
    <div className="dialog rc-review" onClick={(e) => e.stopPropagation()}>
      <div className="dialog-head"><span className="action-icon big"><Icon name="usb" /></span><div className="grow"><span className="muted small">{r.rTitle}</span><h2>{set.name}</h2></div></div>
      <SetList set={set} catalog={catalog} deploy={false} />
      {set.deploy && <label className="check"><input id="set-take" type="checkbox" checked={take} onChange={(e) => setTake(e.target.checked)} /><span>{r.depTake}<br /><span className="muted small">{r.depNote}</span></span></label>}
      {set.deploy && take && <DeployList d={set.deploy} />}
      <div className="rc-sum"><span>{r.total} <b>{gb(x.bytes)}</b></span><span>{f(r.need, needGb(x.bytes))}</span><span>{r.look}: <b>{(t.skin as Record<string, string>)[set.look] ?? (set.look === "dark" ? t.navDark : t.navLight)}</b></span></div>
      {(x.gone.length > 0 || set.own > 0) && <p className="rc-note">{x.gone.length > 0 && <span>{f(r.gone1, x.gone.join(", "))}</span>}{set.own > 0 && <span>{set.own === 1 ? r.ownR1 : f(r.ownRN, set.own)}</span>}</p>}
      <p className="muted small">{busy ? r.busy : r.newest}</p>
      <div className="dialog-actions rc-acts"><button className="btn" onClick={onClose}>{r.cancel}</button><button className="btn primary" disabled={busy || (!n && !set.own)} onClick={() => onMake(take)}><Icon name="plus" /> {r.make}</button></div>
    </div>
  </div></Overlay>;
}

/** Voorbeeld van de pagina die een telefoon toont na het scannen (set.html op de site). */
function PhoneBody({ link, catalog }: { link: string; catalog: Catalog }) {
  const r = useR(); const gb = useGb(); const set = parseSet(link);
  if (!set) return <div className="rc-page"><img className="rc-logo" src={logoLight} alt="Flashr" /><p>{r.pBad}</p></div>;
  const x = resolve(set, catalog);
  return <div className="rc-page">
    <img className="rc-logo" src={logoLight} alt="Flashr" />
    <h1>{set.name}</h1>
    <p className="muted">{r.pTitle} · {gb(x.bytes)}</p>
    <SetList set={set} catalog={catalog} />
    <h2>{r.pHow}</h2>
    <ol><li>{r.p1}</li><li>{r.p2}</li><li>{r.p3}</li></ol>
    <Qr text={link} />
  </div>;
}
/** Demo in de browser: een .flashr-bestand of QR-foto die in het venster wordt losgelaten. In de app gaat dat via setFromPath. */
export function useSetDrop(on: (r: StickSet) => void, clear: () => void) {
  const cb = useRef({ on, clear }); cb.current = { on, clear };
  useEffect(() => {
    if (!api.isDemo) return;
    const drop = async (e: DragEvent) => {
      const x = e.dataTransfer?.files?.[0];
      if (!x || !(/\.flashr$/i.test(x.name) || x.type.startsWith("image/"))) return;
      e.preventDefault(); e.stopImmediatePropagation(); cb.current.clear();
      const r = await readFile(x); if (r) cb.current.on(r);
    };
    window.addEventListener("drop", drop, true); return () => window.removeEventListener("drop", drop, true);
  }, []);
}
