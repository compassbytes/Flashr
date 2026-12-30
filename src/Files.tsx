/** Pagina Backup (eigen bestanden naar de map Backup op de stick) en de eigen verkenner van Flashr. */
import { createPortal } from "react-dom";
import { createContext, useCallback, useContext, useEffect, useRef, useState } from "react";
import { brandOf, Icon, Overlay, useGb, usePwGate } from "./App";
import { StickView } from "./shell";
import * as api from "./api";
import type { UsbDisk } from "./api";
import * as fs from "./filesApi";
import type { Entry, Info, Place, Places, Ready } from "./filesApi";
import { fill, type Lang } from "./i18n";
import { FILES_TEXT, type FilesStrings } from "./filesText";
import { LockDialog, lockText } from "./Lock";
import "./files.css";

const Tx = createContext<{ tx: FilesStrings; lang: Lang }>({ tx: FILES_TEXT.en, lang: "en" });
const useTx = () => useContext(Tx).tx;
export const FilesText = ({ lang, children }: { lang: Lang; children: React.ReactNode }) => <Tx.Provider value={{ tx: FILES_TEXT[lang], lang }}>{children}</Tx.Provider>;
const useDay = () => { const { lang } = useContext(Tx); return (s: number, time = false) => new Date(s * 1000).toLocaleString(lang === "en" ? "en-GB" : lang, { day: "numeric", month: "short", year: "numeric", ...(time && { hour: "2-digit", minute: "2-digit" }) }); };

const ICON: Record<string, string> = { dir: "folder", image: "image", media: "film", doc: "text", boot: "disc", other: "box", desk: "monitor", docs: "text", pics: "image", dl: "download", music: "music", vids: "film", drive: "disk" };
const iconOf = (e: { name: string; kind?: string; id?: string }) => ICON[e.id ?? ""] ?? (/\.(mp3|wav|flac|ogg|m4a|aac|wma)$/i.test(e.name) ? "music" : /\.(xlsx?|ods|csv)$/i.test(e.name) ? "sheet" : ICON[e.kind ?? "other"]);
const PREVIEW = /\.(jpe?g|png|webp|gif|bmp)$/i, TEXT = /\.(txt|md|csv|log|ini|json|xml|srt|rtf)$/i;
const placeName = (tx: FilesStrings, p: Place) => p.id === "drive" ? (/^[A-Z]:$/.test(p.name) ? `${tx.drive} (${p.name})` : p.name) : (tx.k as Record<string, string>)[p.id === "vids" ? "video" : p.id] ?? p.name;

/* ---------- Verkenner ---------- */
type Node = Entry & { id?: string; label?: string };
type Sel = Map<string, Node>;
type Pick = { sel: Sel; toggle: (n: Node) => void; can?: (n: Node) => boolean };
const asNode = (tx: FilesStrings, p: Place): Node => ({ ...p, label: placeName(tx, p), dir: true, size: 0, date: 0, kind: "dir" });
/** Aan of uit; wat er al onder een gekozen map viel gaat eruit. */
const flip = (sel: Sel, n: Node): Sel => { const s = new Map(sel); if (!s.delete(n.path)) { for (const p of s.keys()) if (fs.under(p, n.path)) s.delete(p); s.set(n.path, n); } return s; };

function Thumb({ e, tick }: { e: Entry; tick: number }) {
  const box = useRef<HTMLSpanElement>(null);
  const [src, setSrc] = useState("");
  useEffect(() => {
    if (!PREVIEW.test(e.name) || !box.current) return;
    let live = true;
    const io = new IntersectionObserver((x) => { if (x.some((y) => y.isIntersecting)) { io.disconnect(); fs.image(e.path, 260, e.date).then((u) => live && setSrc(u), () => live && setSrc("")); } }, { rootMargin: "120px" });
    io.observe(box.current);
    return () => { live = false; io.disconnect(); };
  }, [e.path, e.date, tick]);
  return <span ref={box} className={"fx-pic " + e.kind}>{src ? <img src={src} alt="" /> : <Glyph name={iconOf(e)} />}</span>;
}

function Explorer({ places, drives, pick, start, tools, blank, top, onPath, tick = 0, shut }: { /** op slot: geen voorbeelden, wel deze knop */ shut?: () => void;  places: Node[]; drives: Node[]; pick: Pick; start?: string; top?: React.ReactNode; onPath?: (p: Node[], kids: Entry[]) => void; tools?: React.ReactNode; blank?: React.ReactNode; /** verhoog om opnieuw te lezen */ tick?: number }) {
  const tx = useTx(); const gb = useGb(); const day = useDay();
  const [path, setPath] = useState<Node[]>(() => [places.find((p) => p.id === start) ?? places[0] ?? drives[0]].filter(Boolean));
  const [all, setAll] = useState<{ at: string; list: Entry[]; err?: boolean } | null>(null);
  const [q, setQ] = useState(""), [grid, setGrid] = useState(true), [max, setMax] = useState(200);
  const [look, setLook] = useState<Entry | null>(null);
  const cur = path[path.length - 1], box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!cur) return;
    let live = true;
    fs.list(cur.path).then((l) => { if (live) setAll({ at: cur.path, list: l.sort((a, b) => +b.dir - +a.dir || a.name.localeCompare(b.name, undefined, { numeric: true })) }); }, () => live && setAll({ at: cur.path, list: [], err: true }));
    return () => { live = false; };
  }, [cur?.path, tick]);
  const ready = all?.at === cur?.path, list = ready ? all!.list : [];
  useEffect(() => { if (ready) onPath?.(path, list); }, [all]);
  const covered = path.some((n) => pick.sel.has(n.path));
  const some = (n: Node) => { for (const p of pick.sel.keys()) if (fs.under(p, n.path)) return true; return false; };
  const kids = list.filter((k) => k.name.toLowerCase().includes(q.toLowerCase())), views = kids.filter((k) => !k.dir);
  const enter = (p: Node[]) => { setPath(p); setQ(""); setMax(200); box.current?.scrollTo(0, 0); };
  const place = (n: Node) => <button key={n.path} className={"fx-place" + (path[0]?.path === n.path ? " on" : "")} onClick={() => enter([n])}><Glyph name={ICON[n.id ?? "dir"]} /><span>{n.label}</span>{!pick.can && (pick.sel.has(n.path) || some(n)) && <i className="fx-dot" />}</button>;
  return (
    <div className="fx">
      {places.length + drives.length > 1 && <aside className="fx-side"><small>{tx.places}</small>{places.map(place)}{drives.length > 0 && <><small>{tx.drives}</small>{drives.map(place)}</>}</aside>}
      <section className="fx-main">
        <div className="fx-bar">
          <button className="round-btn" disabled={path.length < 2} title={tx.up} aria-label={tx.up} onClick={() => enter(path.slice(0, -1))}><Icon name="arrow" /></button>
          <nav className="fx-path">{path.map((n, i) => <span key={n.path}>{i > 0 && <Icon name="chevron" />}<button onClick={() => enter(path.slice(0, i + 1))}>{n.label ?? n.name}</button></span>)}</nav>
          <label className="search fx-search"><Icon name="search" /><input value={q} placeholder={tx.search} onChange={(e) => setQ(e.target.value)} /></label>
          <button className="round-btn" title={grid ? tx.list : tx.grid} aria-label={grid ? tx.list : tx.grid} onClick={() => setGrid(!grid)}><Glyph name={grid ? "rows" : "tiles"} /></button>
          {tools}
        </div>
        {top}
        {!grid && kids.length > 0 && <div className="fx-heads"><span>{tx.name}</span><span>{tx.date}</span><span>{tx.size}</span></div>}
        <div className={grid ? "fx-grid" : "fx-rows"} ref={box} key={cur?.path} aria-busy={!ready}>
          {!ready ? null : all!.err ? <p className="fx-none muted">{tx.noRead}</p> : !list.length ? blank ?? <p className="fx-none muted">{tx.empty}</p> : !kids.length ? <p className="fx-none muted">{tx.none}</p> : kids.slice(0, max).map((n) => {
            const on = covered || pick.sel.has(n.path), part = !on && n.dir && some(n), off = !!pick.can && !n.dir && !pick.can(n);
            return (
              <div key={n.path} className={"fx-item" + (on ? " on" : "") + (off ? " off" : "")}>
                <button className="fx-open" disabled={off} onClick={() => n.dir ? enter([...path, n]) : pick.can ? pick.toggle(n) : setLook(n)}>
                  <Thumb e={n} tick={tick} />
                  <span className="fx-name" title={n.name}>{n.name}</span>
                  <span className="fx-date">{day(n.date)}</span>
                  <span className="fx-size">{!n.dir ? gb(n.size) : n.count != null ? n.count === 1 ? tx.item1 : fill(tx.items, { n: n.count }) : ""}</span>
                </button>
                {!off && !(pick.can && n.dir) && <button className={"fx-tick" + (on ? " on" : part ? " part" : "")} role="checkbox" aria-checked={on ? true : part ? "mixed" : false} aria-label={`${tx.choose}: ${n.name}`} disabled={covered} onClick={() => pick.toggle(n)}>{on ? <Icon name="check" /> : part ? <i /> : null}</button>}
              </div>
            );
          })}
          {kids.length > max && <button className="btn fx-more" onClick={() => setMax(max + 400)}>{tx.more} ({kids.length - max})</button>}
        </div>
      </section>
      {look && <Look e={look} all={views} pick={covered ? undefined : pick} go={setLook} onClose={() => setLook(null)} shut={shut} tick={tick} />}
    </div>
  );
}

function Look({ e, all, pick, go, onClose, shut, tick }: { shut?: () => void; tick: number;  e: Entry; all: Entry[]; pick?: Pick; go: (n: Entry) => void; onClose: () => void }) {
  const tx = useTx(), lx = lockText(useContext(Tx).lang); const gb = useGb(); const day = useDay();
  const i = all.findIndex((x) => x.path === e.path), move = (s: number) => go(all[(i + s + all.length) % all.length]);
  const [show, setShow] = useState<{ at: string; img?: string; text?: string } | null>(null);
  useEffect(() => {
    let live = true;
    const set = (x: { img?: string; text?: string }) => live && setShow({ at: e.path, ...x });
    if (PREVIEW.test(e.name)) fs.image(e.path, 1600, e.date).then((img) => set({ img }), () => set({}));
    else if (TEXT.test(e.name)) fs.text(e.path).then((text) => set({ text }), () => set({}));
    else set({});
    return () => { live = false; };
  }, [e.path, tick]);
  useEffect(() => {
    const key = (k: KeyboardEvent) => { if (k.key === "Escape") onClose(); if (all.length > 1 && k.key === "ArrowRight") move(1); if (all.length > 1 && k.key === "ArrowLeft") move(-1); };
    addEventListener("keydown", key); return () => removeEventListener("keydown", key);
  });
  const on = pick?.sel.has(e.path), s = show?.at === e.path ? show : null;
  return (
    <Overlay>
      <div className="sheet-back center" onClick={onClose}>
        <div className="dialog fx-look" onClick={(x) => x.stopPropagation()}>
          <div className="dialog-head"><div className="grow"><h2>{e.name}</h2><span className="muted small">{gb(e.size)} · {day(e.date)}</span></div><button className="round-btn" aria-label={tx.close} onClick={onClose}><Icon name="close" /></button></div>
          <div className="fx-stage">
            {shut ? <div className="fx-nope"><Icon name="lock" /><p className="muted">{lx.noPrev}</p><button className="btn primary" onClick={shut}>{lx.unlock}</button></div> : !s ? null : s.img ? <img key={e.path} src={s.img} alt={e.name} /> : s.text != null ? <div key={e.path} className="fx-paper">{s.text}</div> : <div className="fx-nope"><Glyph name={iconOf(e)} /><p className="muted">{tx.noPrev}</p></div>}
            {all.length > 1 && <><button className="round-btn fx-prev" aria-label={tx.prev} onClick={() => move(-1)}><Icon name="chevron" /></button><button className="round-btn fx-next" aria-label={tx.next} onClick={() => move(1)}><Icon name="chevron" /></button></>}
          </div>
          <div className="dialog-actions"><span className="muted small grow">{i + 1} / {all.length}</span>
            {["image", "media", "doc"].includes(e.kind) && !api.isDemo && <button className="btn" onClick={() => fs.open(e.path).catch(() => {})}><Glyph name="out" /> {tx.open}</button>}
            {pick && <button className={"btn" + (on ? "" : " primary")} onClick={() => pick.toggle(e)}><Icon name={on ? "check" : "plus"} /> {on ? tx.picked : tx.choose}</button>}</div>
        </div>
      </div>
    </Overlay>
  );
}

/* ---------- Slimme plek ---------- */
const LAYOUTS = ["kind", "pc", "date", "family", "work", "study", "photos", "newpc", "empty"] as const;
type Layout = (typeof LAYOUTS)[number];
const LAY_ICON: Record<Layout, string> = { kind: "tiles", pc: "monitor", date: "history", family: "users", work: "bag", study: "book", photos: "image", newpc: "copy", empty: "plus" };
const today = () => { const n = new Date(); return new Date(n.getTime() - n.getTimezoneOffset() * 60000).toISOString().slice(0, 10); };
const year = (back = 0) => String(new Date().getFullYear() - back);
/** Schooljaar loopt van augustus tot en met juli */
const term = (add = 0) => { const n = new Date(), y = n.getFullYear() - (n.getMonth() < 7 ? 1 : 0) + add; return `${y}-${y + 1}`; };
type K = FilesStrings["k"];
function layoutDirs(k: K, l: Layout, pc: string): string[][] {
  const set = (top: string, ...sub: string[]) => [[top], ...sub.map((x) => [top, x])];
  switch (l) {
    case "kind": return [...set(k.photos, year(), year(1)), ...set(k.docs, k.home, k.work), ...set(k.admin, k.tax, k.insure, k.bank), ...set(k.media, k.music, k.video)];
    case "pc": return set(pc, k.photos, k.docs, k.admin, k.media);
    case "family": return [...set(k.together, k.photos, k.admin, k.holiday), ...set(k.p1, k.photos, k.docs, k.work), ...set(k.p2, k.photos, k.docs, k.work), ...set(k.kids, k.photos, k.school)];
    case "work": return [[k.clients], ...set(k.projects, year()), ...set(k.admin, k.quotes, k.invoices, k.contracts, k.tax)];
    case "study": return [...set(term(), k.tasks, k.reports, k.notes, k.slides), [k.books], [k.diploma]];
    case "photos": return [[k.photos], [k.photos, year()], [k.photos, year(), k.holiday], [k.photos, year(), k.family], [k.photos, year(1)], [k.photos, year(2)], ...set(k.video, year())];
    case "newpc": return [k.desk, k.docs, k.pics, k.dl, k.music, k.video].map((x) => [x]);
    default: return [];
  }
}
/** Papieren herkennen aan de naam: eerste treffer telt */
const PAPERS: [RegExp, keyof K | ""][] = [
  [/loonstro|salaris|payslip|payroll|gehalt|lohn|fiche.?de.?paie|bulletin.?de.?(paie|salaire)|n[oó]mina|busta.?paga/i, "pay"], [/belasting|\btax|steuer|imp[oô]t|impuesto|tasse/i, "tax"], [/verzeker|polis|insur|versicherung|assurance|seguro|assicuraz/i, "insure"],
  [/offerte|quote|quotation|angebot|\bdevis|presupuesto|preventiv/i, "quotes"], [/factu|invoice|rechnung|fattur/i, "invoices"], [/contract|vertrag|contrat/i, "contracts"], [/garantie|bonnetje|receipt|warranty/i, "warranty"], [/bankafschr|bank/i, "bank"], [/administrat|begroting|budget/i, ""],
];
/** Kijkt naar de naam, de soort bestanden en het jaar. */
function smart(k: FilesStrings["k"], n: Node, i: Info | undefined, l: Layout, pc: string): { to: string[]; name?: string } {
  if (l === "date") return { to: [today()], name: n.id && n.id !== "drive" ? n.label : undefined };
  const pre = l === "pc" ? [pc] : l === "family" ? [k.together] : [];
  // Een hele plek (Documenten) wordt zelf de map
  if (n.id && n.id !== "drive") return { to: pre, name: n.id === "pics" && l !== "newpc" ? k.photos : n.label };
  if (l === "newpc") return { to: [{ image: k.pics, media: /\.(mp4|mov|mkv|avi)$/i.test(n.name) ? k.video : k.music, doc: k.docs }[main(n, i)] ?? k.dl] };
  const paper = PAPERS.find(([r]) => r.test(n.name));
  if (paper) return { to: [...pre, k.admin, ...(paper[1] ? [k[paper[1]] as string] : [])] };
  const film = !n.dir && /\.(mp4|mov|mkv|avi)$/i.test(n.name);
  switch (main(n, i)) {
    case "image": return { to: [...pre, k.photos, String(new Date((i?.date || n.date) * 1000).getFullYear())] };
    case "media": return { to: l === "photos" ? [k.video, String(new Date((i?.date || n.date) * 1000).getFullYear())] : [...pre, k.media, ...(n.dir ? [] : [film ? k.video : k.music])] };
    case "doc": return { to: [...pre, ...(l === "work" ? [k.projects] : l === "study" ? [term(), k.reports] : [k.docs])] };
    default: return { to: [...pre, k.other] };
  }
}
/** Soort waar het meeste van is. */
const main = (n: Node, i?: Info): string => !n.dir ? n.kind : !i?.files ? "other" : (["image", "media", "doc"] as const).find((x) => i[x] * 2 >= i.files) ?? "other";
/** Mappen die hier handig zijn: past bij de map waar je in staat, en niets dat er al is. */
function handy(k: K, at: string[], here: string[], pc: string, all: string[][] = [], l?: Layout, n = 6): string[] {
  const x = at[at.length - 1], up = at[at.length - 2], has = new Set([...here, ...at].map((h) => h.toLowerCase()));
  // Bovenaan telt ook mee wat al ergens dieper staat
  if (!x) all.forEach((d) => d.forEach((h) => has.add(h.toLowerCase())));
  const own = [k.photos, k.docs, k.admin, k.work, k.school, k.hobby, k.health, k.games], years = [year(), year(1), year(2)];
  const root: Partial<Record<Layout, string[]>> = {
    pc: [k.phone, k.laptop, k.workpc, k.together], family: [k.pets, k.home, k.car, k.hobby], work: [k.pay, k.photos, k.slides, k.letters, k.manuals], study: [term(-1), k.jobs, k.photos, k.hobby],
    photos: [k.recordings, k.media, k.other], newpc: [k.programs, k.games, k.work, k.school], date: [],
  };
  const sub: [string[], string[]][] = [
    [[k.photos, k.pics], [...years, k.holiday, k.family, k.party, k.pets]], [[k.admin], [k.tax, k.insure, k.bank, k.pay, k.invoices, k.contracts, k.warranty, k.home, k.car]],
    [[k.work], [k.pay, k.contracts, k.projects, k.jobs, k.slides, k.clients]], [[k.docs], [k.letters, k.manuals, k.diploma, k.jobs, k.home, k.work, k.school, k.health]],
    [[k.media], [k.music, k.video, k.recordings, k.books]], [[k.clients, k.projects], [...years.slice(0, 2), k.quotes, k.contracts, k.invoices]], [[k.school], [term(), term(-1), k.diploma, k.books]],
    [[k.home], [k.contracts, k.insure, k.manuals, k.warranty, k.invoices]], [[k.car], [k.insure, k.invoices, k.manuals]], [[k.health], [k.insure, k.invoices, k.letters]], [[k.pets], [k.photos, k.health, k.insure]],
    [[k.hobby], [k.recipes, k.photos, k.projects, k.music, k.manuals]], [[k.insure], [k.home, k.car, k.health, k.holiday]], [[k.contracts], [k.home, k.work, k.phone]], [[k.programs, k.games], [k.manuals]], [[k.phone], [k.photos, k.video, k.recordings, k.docs]],
    [[k.pay, k.tax, k.invoices, k.quotes, k.bank, k.holiday, k.video, k.party, k.family, k.warranty, k.letters, k.recordings, k.slides], years],
  ];
  const is = (h: string) => h.toLowerCase() === x?.toLowerCase();
  const fit = !x ? root[l ?? "kind"] ?? [...own, k.media, k.home, k.car, k.programs]
    : /^\d{4}-\d{4}$/.test(x) ? [k.tasks, k.reports, k.notes, k.slides, k.books]
    : /^\d{4}$/.test(x) ? [k.photos, k.pics, k.video].includes(up) ? [k.holiday, k.family, k.party, k.pets] : [k.clients, k.projects].includes(up) ? [k.quotes, k.invoices, k.contracts] : up ? [] : own
    : is(pc) || is(k.laptop) || is(k.workpc) ? [k.photos, k.docs, k.admin, k.media, k.dl, k.programs, k.games]
    // Een eigen naam bovenaan is meestal een persoon
    : sub.find(([h]) => h.some(is))?.[1] ?? (at.length === 1 ? own : []);
  return [...new Set(fit)].filter((y) => !has.has(y.toLowerCase())).slice(0, n);
}
/** Staat een map op een onlogische plek, zoals Loonstrookjes > Werk of Belasting naast Administratie? */
function better(k: K, dirs: string[][]): { from: string[]; to: string[] } | null {
  const rule: [string[], string[]][] = [
    [[k.pay, k.projects, k.clients, k.jobs], [k.work]], [[k.tax, k.insure, k.bank, k.pay, k.invoices, k.quotes, k.contracts, k.warranty], [k.admin]], [[k.music, k.video, k.recordings], [k.media]],
    [[k.party, k.family], [k.photos, k.pics]], [[k.tasks, k.reports, k.notes, k.diploma], [k.school]], [[k.letters, k.manuals], [k.docs]],
  ];
  const low = (a: string[]) => a.map((x) => x.toLowerCase());
  for (const [what, into] of rule) for (const from of dirs) {
    if (!low(what).includes(from[from.length - 1].toLowerCase())) continue;
    const to = dirs.find((d) => low(into).includes(d[d.length - 1].toLowerCase()) && (d.length === from.length + 1 && below(d, from) || d.length === from.length && same(d.slice(0, -1), from.slice(0, -1))));
    if (to) { const r = put(dirs, from, to); if (r && "dirs" in r) return { from, to }; }
  }
  return null;
}
const trail = (p: string[]) => ["Backup", ...p].join(" / ");

/* ---------- Lopende back-up: gaat door als je naar een andere pagina gaat ---------- */
type Run = { disk: string; back: boolean; p: number; step: "copy" | "check"; name: string };
type Done = { disk: string; back: boolean; ok?: fs.Copied; err?: string };
let run: Run | null = null, done: Done | null = null, passed = "";
const pings = new Set<() => void>();
const ping = () => pings.forEach((f) => f());
function useRun() { const [, up] = useState(0); useEffect(() => { const f = () => up((n) => n + 1); pings.add(f); return () => { pings.delete(f); }; }, []); return { run, done }; }
async function work(disk: string, back: boolean, job: (on: (s: fs.Step) => void) => Promise<fs.Copied>, log: () => void) {
  if (run) return false;
  run = { disk, back, p: 0, step: "copy", name: "" }; done = null; ping();
  try { const ok = await job((s) => { if (run) { run = { ...run, p: s.progress, step: s.step, name: s.name }; ping(); } }); done = { disk, back, ok }; log(); }
  catch (e) { done = { disk, back, err: String(e) }; }
  run = null; ping();
  return !!(done as Done).ok;
}
export function BackupPill({ go }: { go: () => void }) {
  const tx = useTx(), { run } = useRun();
  return run && <button className="hpill" onClick={go} title={run.name}><Icon name="save" /><span>Backup · {run.step === "copy" ? tx.busy : tx.check} · {Math.round(run.p * 100)}%</span></button>;
}

export function BackupReadyChip({ disk }: { disk: UsbDisk }) {
  const [on, setOn] = useState(false);
  useEffect(() => { if (disk.hasEngine) fs.state(disk.id).then((s) => setOn(!!s), () => {}); }, [disk.id]);
  return on ? <span className="pill ok-pill"><Icon name="save" />Backup Ready</span> : null;
}

const okName = (v: string) => !!v.trim() && !/[\\/:*?"<>|]|^\s*\.|\.\s*$/.test(v);
function NameIn({ start = "", label, go, stop }: { start?: string; label?: string; go: (n: string) => void; stop?: () => void }) {
  const tx = useTx(); const [v, setV] = useState(start), ok = okName(v);
  return <form className="fx-new" onSubmit={(e) => { e.preventDefault(); if (ok) { go(v.trim()); setV(""); } }}><Icon name="folder" /><input autoFocus={!!stop} value={v} maxLength={100} placeholder={tx.newName} aria-label={tx.newName} onFocus={(e) => e.target.select()} onKeyDown={(e) => { if (e.key === "Escape" && stop) { e.stopPropagation(); stop(); } }} onChange={(e) => setV(e.target.value)} /><button className="btn small" type="submit" disabled={!ok}>{label ?? tx.save}</button>{stop && <button className="round-btn" type="button" aria-label={tx.cancel} onClick={stop}><Icon name="close" /></button>}</form>;
}

/* ---------- Mappenboom ---------- */
type Move = { from: string[]; to: string[] };
const key = (p: string[]) => p.join("/").toLowerCase(), same = (a: string[], b: string[]) => key(a) === key(b);
const below = (a: string[], b: string[]) => a.length >= b.length && same(a.slice(0, b.length), b);
const kidsOf = (dirs: string[][], at: string[]) => dirs.filter((d) => d.length === at.length + 1 && below(d, at)).sort((a, b) => a[at.length].localeCompare(b[at.length], undefined, { numeric: true }));
const shift = (dirs: string[][], { from, to }: Move) => dirs.map((d) => below(d, from) ? [...to, ...d.slice(from.length - 1)] : d);
/** Map ergens in zetten. In een map die er zelf onder zit: die komt op zijn plek, en hij gaat eronder. */
function put(dirs: string[][], from: string[], to: string[]): { dirs: string[][]; moves: Move[]; at: string[] } | { taken: string } | null {
  const up = from.slice(0, -1);
  if (!from.length || same(from, to) || same(up, to)) return null;
  const turn = below(to, from), last = to[to.length - 1];
  const moves: Move[] = turn ? [{ from: to, to: up }, { from, to: [...up, last] }] : [{ from, to }];
  let now = dirs;
  for (const m of moves) {
    const n = m.from[m.from.length - 1];
    if (now.some((d) => same(d, [...m.to, n]))) return { taken: n };
    now = shift(now, m);
  }
  const end = moves[moves.length - 1];
  return { dirs: now, moves, at: [...end.to, from[from.length - 1]] };
}
/** Mappen slepen of met knoppen een niveau hoger, lager of omwisselen. */
function Branches({ dirs, on, pick, onMove, onDel, onName, note }: { onName?: (d: string[], name: string) => void; dirs: string[][]; on: string[]; pick: (d: string[]) => void; onMove: (dirs: string[][], moves: Move[]) => void; onDel?: (d: string[]) => void; note?: string }) {
  const tx = useTx(), box = useRef<HTMLDivElement>(null);
  const [drag, setDrag] = useState<{ d: string[]; x: number; y: number; over: string[] | null } | null>(null), [bad, setBad] = useState(""), [naming, setNaming] = useState(false), tip = drag ? null : better(tx.k, dirs);
  const from = useRef<{ d: string[]; x: number; y: number } | null>(null), moved = useRef(false);
  const tree = (at: string[]): string[][] => kidsOf(dirs, at).flatMap((d) => [d, ...tree(d)]);
  const rows = [[], ...tree([])], name = (d: string[]) => d[d.length - 1] ?? "Backup";
  const go = (d: string[], to: string[], stay?: string[]) => {
    const r = put(dirs, d, to); setBad("");
    if (!r) return;
    if ("taken" in r) return setBad(fill(tx.taken, { n: r.taken }));
    onMove(r.dirs, r.moves); pick(stay ?? r.at);
  };
  const up = on.slice(0, -1), mates = kidsOf(dirs, up), prev = mates[mates.findIndex((d) => same(d, on)) - 1] ?? mates.find((d) => !same(d, on));
  const end = () => { const d = drag; from.current = null; setDrag(null); if (d?.over) go(d.d, d.over); };
  return <>
    <div className={"fx-branches" + (drag ? " drag" : "")} ref={box}
      onPointerMove={(e) => {
        const f = from.current; if (!f || !drag && Math.hypot(e.clientX - f.x, e.clientY - f.y) < 6) return;
        if (!drag) { moved.current = true; box.current!.setPointerCapture(e.pointerId); }
        const r = box.current!.getBoundingClientRect(); if (e.clientY < r.top + 24) box.current!.scrollTop -= 8; else if (e.clientY > r.bottom - 24) box.current!.scrollTop += 8;
        const hit = document.elementFromPoint(e.clientX, e.clientY)?.closest<HTMLElement>("[data-row]"), to = hit && box.current!.contains(hit) ? rows[+hit.dataset.row!] : null;
        setDrag({ d: f.d, x: e.clientX, y: e.clientY, over: to && !same(to, f.d) && !same(to, f.d.slice(0, -1)) ? to : null });
      }} onPointerUp={end} onPointerCancel={() => { from.current = null; setDrag(null); }}>
      {rows.map((d, i) => <div key={key(d)} data-row={i} className={"fx-branch" + (same(d, on) ? " on" : "") + (drag && same(d, drag.d) ? " lift" : "") + (drag?.over && same(d, drag.over) ? " over" : "")} style={{ marginLeft: Math.min(d.length, 6) * 18 }}
        onPointerDown={(e) => { moved.current = false; if (d.length && e.button === 0 && !(e.target as Element).closest(".fx-x, input")) from.current = { d, x: e.clientX, y: e.clientY }; }}>
        <button onClick={() => { if (!moved.current) { setBad(""); setNaming(false); pick(d); } }}><Icon name="folder" />{d.length ? <span>{name(d)}</span> : <b>Backup</b>}</button>
        {d.length > 0 && onName && same(d, on) && <button className="fx-x pen" title={tx.rename} aria-label={`${tx.rename}: ${name(d)}`} onClick={() => setNaming(!naming)}><Glyph name="pen" /></button>}
        {d.length > 0 && onDel && <button className="fx-x" aria-label={`${tx.del}: ${name(d)}`} onClick={() => onDel(d)}><Icon name="close" /></button>}
      </div>)}
      {note && <p className="muted small">{note}</p>}
    </div>
    {drag && createPortal(<div className="fx-ghost" style={{ left: drag.x + 12, top: drag.y + 8 }}><Icon name="folder" />{name(drag.d)}</div>, document.body)}
    {tip && <button className="fx-nest" onClick={() => go(tip.from, tip.to)}><Icon name="sparkle" /><span>{fill(tx.nest, { a: name(tip.from), b: name(tip.to) })}</span><Icon name="chevron" /></button>}
    {naming && on.length ? <NameIn start={name(on)} label="OK" stop={() => setNaming(false)} go={(v) => { if (v !== name(on) && dirs.some((d) => same(d, [...up, v]) && !same(d, on))) return setBad(fill(tx.taken, { n: v })); setNaming(false); setBad(""); onName!(on, v); }} /> : null}
    <div className="fx-lvl">{bad ? <span className="warn small" role="alert">{bad}</span> : !on.length ? <span className="muted small">{tx.dragTip}</span> : <>
      {on.length > 1 && <button className="up" onClick={() => go(on, on.slice(0, -2))}><Icon name="arrow" /><span>{tx.lvlUp}</span></button>}
      {on.length > 1 && !(tip && same(tip.from, up) && same(tip.to, on)) && <button onClick={() => go(up, on, [...on.slice(0, -2), name(on)])}><Icon name="refresh" /><span>{fill(tx.swapW, { n: name(up) })}</span></button>}
      {prev && <button onClick={() => go(on, prev)}><Icon name="arrow" /><span>{fill(tx.into, { n: name(prev) })}</span></button>}
    </>}</div>
  </>;
}
/** Alle mappen op de stick, tot vier diep. */
async function dirsOf(root: string): Promise<string[][]> {
  const sep = root.includes("\\") ? "\\" : "/", all: string[][] = [];
  let level: string[][] = [[]];
  for (let deep = 0; deep < 4 && all.length < 300; deep++) {
    const next: string[][] = [];
    for (const at of level) { if (all.length >= 300) break; for (const e of await fs.list([root, ...at].join(sep)).catch(() => [])) if (e.dir) { next.push([...at, e.name]); all.push([...at, e.name]); } }
    level = next;
  }
  return all;
}
/** Later opnieuw indelen: pas bij Opslaan gaat er iets schuiven. */
function Arrange({ disk, start, onClose }: { disk: UsbDisk; start: string[][]; onClose: (moves: Move[]) => void }) {
  const tx = useTx();
  const [dirs, setDirs] = useState(start), [on, setOn] = useState<string[]>([]), [moves, setMoves] = useState<Move[]>([]);
  return (
    <Overlay><div className="sheet-back center" onClick={() => !moves.length && onClose([])}><div className="dialog fx-arrange" onClick={(e) => e.stopPropagation()}>
      <div className="dialog-head"><span className="action-icon big"><Icon name="folder" /></span><div className="grow"><h2>{tx.arrange}</h2><span className="muted small">{disk.name}</span></div></div>
      <div className="fx-tree"><Branches dirs={dirs} on={on} pick={setOn} onMove={(d, m) => { setDirs(d); setMoves([...moves, ...m]); }} /></div>
      <p className="muted small">{tx.arrangeSub}</p>
      <div className="dialog-actions"><button className="btn" onClick={() => onClose([])}>{tx.cancel}</button><button className="btn primary" disabled={!moves.length} onClick={() => onClose(moves)}>{tx.save}</button></div>
    </div></div></Overlay>
  );
}

/** Stick klaarmaken: indeling kiezen, mappen aanpassen, map Backup maken. */
function Setup({ disk, pc, gate, onClose }: { disk: UsbDisk; pc: string; gate: () => Promise<boolean>; onClose: (made: boolean) => void }) {
  const tx = useTx();
  const [l, setL] = useState<Layout>("kind"), [dirs, setDirs] = useState(() => layoutDirs(tx.k, "kind", pc)), [on, setOn] = useState<string[]>([]);
  const [st, setSt] = useState<"pick" | "busy" | "done">("pick"), [err, setErr] = useState("");
  const add = (n: string) => { const d = [...on, n]; if (!dirs.some((x) => x.join("/").toLowerCase() === d.join("/").toLowerCase())) setDirs([...dirs, d]); };
  const tips = handy(tx.k, on, kidsOf(dirs, on).map((d) => d[on.length]), pc, dirs, l, 4);
  const run = async () => {
    if (!(await gate())) return;
    setSt("busy"); setErr("");
    try { await fs.setup(disk.id, l, dirs); setSt("done"); } catch (e) { setErr(String(e)); setSt("pick"); }
  };
  return (
    <Overlay><div className="sheet-back center" onClick={() => st !== "busy" && onClose(st === "done")}><div className={"dialog fx-setup" + (st === "pick" ? "" : " slim")} onClick={(e) => e.stopPropagation()}>
      <div className="dialog-head"><span className="action-icon big"><Icon name={st === "done" ? "check" : "save"} /></span><div className="grow"><h2>{st === "done" ? tx.setDone : tx.setGo}</h2><span className="muted small">{st === "done" ? tx.setDoneSub : `${disk.name} · ${tx.setSub}`}</span></div></div>
      {st === "pick" ? <div className="fx-layouts">
        <div className="fx-opts" role="radiogroup">{LAYOUTS.map((x) => <button key={x} role="radio" aria-checked={l === x} className={l === x ? "on" : ""} onClick={() => { setL(x); setDirs(layoutDirs(tx.k, x, pc)); setOn([]); }}><Glyph name={LAY_ICON[x]} /><span><strong>{tx.lay[x][0]}{x === "kind" && <em>{tx.best}</em>}</strong><span className="muted small">{tx.lay[x][1]}</span></span></button>)}</div>
        <div className="fx-tree">
          <Branches dirs={dirs} on={on} pick={setOn} onMove={(d) => setDirs(d)} onName={(d, v) => { const to = [...d.slice(0, -1), v]; setDirs(dirs.map((x) => below(x, d) ? [...to, ...x.slice(d.length)] : x)); setOn(to); }} note={l === "date" ? tx.dateNote : ""} onDel={(d) => { setDirs(dirs.filter((x) => !below(x, d))); setOn(d.slice(0, -1)); }} />
          <div className="fx-tips"><small>{on.length ? fill(tx.handyIn, { n: on[on.length - 1] }) : tx.handy}</small>{tips.map((x) => <button key={x} className="fx-tip" onClick={() => add(x)}><Icon name="plus" />{x}</button>)}</div>
          <NameIn key={on.join("/")} label={tx.add} go={add} />
        </div>
      </div> : st === "busy" ? <div className="up-bar busy"><span style={{ width: "100%" }} /><em>{tx.making}</em></div> : <div className="fx-ok"><Icon name="check" /><span><strong>Backup Ready</strong><small>{disk.name}</small></span></div>}
      {err && <p className="warn">{err}</p>}
      {st !== "busy" && <div className="dialog-actions"><span className="grow muted small">{st === "pick" ? tx.keep : ""}</span>{st === "pick" ? <><button className="btn" onClick={() => onClose(false)}>{tx.cancel}</button><button className="btn primary" onClick={run}><Icon name="save" /> {tx.setGo}</button></> : <button className="btn primary" onClick={() => onClose(true)}>{tx.start}</button>}</div>}
    </div></div></Overlay>
  );
}

/** Kies een map in Backup: voorstel bovenaan, zelf bladeren of een nieuwe map maken. */
function Where({ all, root, what, best, skip, pc, onPick, onClose }: { all: string[][]; root: string; what: string; best?: string[]; skip: Set<string>; pc: string; onPick: (p: string[]) => void; onClose: () => void }) {
  const tx = useTx();
  const [at, setAt] = useState<string[]>([]), [extra, setExtra] = useState<string[][]>([]), [make, setMake] = useState(false);
  const [real, setReal] = useState<{ at: string; dirs: Entry[] } | null>(null);
  const key = at.join("/"), sep = root.includes("\\") ? "\\" : "/";
  useEffect(() => { let live = true; fs.list([root, ...at].join(sep)).then((l) => live && setReal({ at: key, dirs: l.filter((e) => e.dir) }), () => live && setReal({ at: key, dirs: [] })); return () => { live = false; }; }, [key]);
  const now = real?.at === key ? real.dirs : [];
  const dirs = [...new Set([...now.filter((e) => !skip.has(e.path)).map((e) => e.name), ...extra.filter((e) => e.length === at.length + 1 && at.every((a, i) => e[i] === a)).map((e) => e[at.length])])].sort((a, b) => a.localeCompare(b, undefined, { numeric: true }));
  const add = (n: string) => { setExtra((o) => [...o, [...at, n]]); setAt([...at, n]); setMake(false); };
  return (
    <Overlay><div className="sheet-back center" onClick={onClose}><div className="dialog fx-where" onClick={(e) => e.stopPropagation()}>
      <div className="dialog-head"><span className="action-icon big"><Icon name="folder" /></span><div className="grow"><h2>{tx.where}</h2><span className="muted small fx-what">{what}</span></div></div>
      {best && <button className="fx-best" onClick={() => onPick(best)}><Icon name="sparkle" /><span className="grow"><small>{tx.advice}</small><strong>{trail(best)}</strong></span><Icon name="chevron" /></button>}
      <nav className="fx-path">{["Backup", ...at].map((n, i) => <span key={i}>{i > 0 && <Icon name="chevron" />}<button onClick={() => setAt(at.slice(0, i))}>{n}</button></span>)}</nav>
      <div className="fx-dirs">{dirs.map((n) => <button key={n} onClick={() => setAt([...at, n])}><Icon name="folder" /><span className="grow">{n}</span><Icon name="chevron" /></button>)}{real?.at === key && !dirs.length && !make && <p className="muted small">{tx.noDirs}</p>}</div>
      {make ? <NameIn go={add} stop={() => setMake(false)} /> : <div className="fx-tips"><button className="fx-tip plain" onClick={() => setMake(true)}><Icon name="plus" />{tx.newDir}</button>{handy(tx.k, at, dirs, pc, all, undefined, 4).map((x) => <button key={x} className="fx-tip" onClick={() => add(x)}><Icon name="plus" />{x}</button>)}</div>}
      <div className="dialog-actions"><button className="btn" onClick={onClose}>{tx.cancel}</button><button className="btn primary" onClick={() => onPick(at)}>{tx.putHere}</button></div>
    </div></div></Overlay>
  );
}

/* ---------- Pagina ---------- */
export function BackupPage() {
  const tx = useTx(), { lang } = useContext(Tx), gb = useGb(), day = useDay(), { run, done: over } = useRun();
  const [gateFor, gateUi] = usePwGate();
  const [tab, setTab] = useState<"pc" | "stick">("pc"), [pc, setPc] = useState<Places | null>(null);
  const [sel, setSel] = useState<Sel>(new Map()), [on, setOn] = useState<Sel>(new Map());
  const [infos, setInfos] = useState<Record<string, Info>>({}), [dest, setDest] = useState<Record<string, string[]>>({});
  const [sticks, setSticks] = useState<UsbDisk[] | null>(null), [target, setTarget] = useState(run?.disk ?? "");
  const [store, setStore] = useState<{ id: string; s: Ready | null } | null>(null), [used, setUsed] = useState(0), [tick, setTick] = useState(0);
  const [setup, setSetup] = useState(false), [ask, setAsk] = useState<Node[] | "move" | null>(null), [edit, setEdit] = useState<"new" | "name" | "del" | null>(null);
  const [at, setAt] = useState<string[]>([]), [here, setHere] = useState<Entry[]>([]), [tree, setTree] = useState<string[][]>([]), [order, setOrder] = useState(false), [note, setNote] = useState(""), [err, setErr] = useState("");
  const lx = lockText(lang), [lock, setLock] = useState<{ at: "pw" | "open" | "manage" | "half"; done?: (ok: boolean) => void } | null>(null), [count, setCount] = useState(0);
  const load = useCallback(() => api.listDisks().then((l) => { const f = l.filter((s) => s.hasEngine); setSticks(f); setTarget((o) => f.some((s) => s.id === o) ? o : f[0]?.id ?? ""); }, () => setSticks([])), []);
  useEffect(() => { fs.places().then(setPc, (e) => setErr(String(e))); load(); }, []);
  const read = useCallback(async () => {
    if (!target) return;
    const s = await fs.state(target).catch(() => null);
    setStore({ id: target, s }); setTick((n) => n + 1);
    const i = s && await fs.info(s.path).catch(() => null);
    setUsed(i?.bytes ?? 0); setCount(i?.files ?? 0);
    setTree(s ? await dirsOf(s.path) : []);
  }, [target]);
  useEffect(() => { read(); }, [read]);
  // Klaar (ook als je intussen op een andere pagina was): opnieuw kijken wat er staat
  useEffect(() => { if (over && !run) { read(); load(); } }, [over]);

  const stick = sticks?.find((s) => s.id === target), state = store?.id === target ? store.s : undefined, layout = (state?.layout ?? "kind") as Layout;
  const name = pc?.pc ?? "PC", nodes = [...sel.values()], mine = [...on.values()];
  const known = nodes.every((n) => infos[n.path]), size = nodes.reduce((a, n) => a + (infos[n.path]?.bytes ?? n.size), 0);
  const free = stick?.freeBytes ?? Infinity, fits = size <= free || !!state && nodes.some((n) => Object.values(state.from).includes(n.path));
  /** Staat de voorgestelde map inmiddels ergens anders in de boom? Dan daarheen. */
  const home = (p: string[]) => { if (!p.length || tree.some((d) => same(d, p.slice(0, 1)))) return p; const d = tree.find((x) => key(x.slice(-1)) === key(p.slice(0, 1))); return d ? [...d, ...p.slice(1)] : p; };
  const best = (n: Node, i = infos[n.path]) => { const s = smart(tx.k, n, i, layout, name); return { ...s, to: home(s.to) }; }, to = (n: Node) => dest[n.path] ?? best(n).to;
  const label = (n: Node) => n.label ?? n.name;
  const gate = async () => { if (!stick) return false; if (passed === stick.id) return true; const ok = await gateFor(stick.id, stick.name); if (ok) passed = stick.id; return ok; };
  const clear = () => { setNote(""); setErr(""); done = null; };

  const pickPc = (n: Node) => { clear(); setSel((o) => flip(o, n)); if (!infos[n.path]) fs.info(n.path).then((i) => setInfos((o) => ({ ...o, [n.path]: i })), () => {}); };
  const go = async (items: fs.Pick[], detail: string) => {
    clear();
    if (!stick || !(await gate())) return;
    const ok = await work(stick.id, false, (on) => fs.backup(stick.id, items, on), () => api.addLog({ stick: stick.name, action: "files", detail: `Backup: ${detail}` }));
    if (ok) { setSel(new Map()); setDest({}); }
  };
  const again = Object.entries(state?.from ?? {});
  const redo = () => go(again.map(([rel, from]) => { const p = rel.split("/"), n = p.pop()!; if (/^\d{4}-\d\d-\d\d$/.test(p[0] ?? "")) p[0] = today(); return { from, to: p, name: n }; }), again.map(([r]) => r.split("/").pop()).join(", "));
  /** Zo nodig eerst het wachtwoord vragen. */
  const opened = () => state?.lock !== "shut" ? Promise.resolve(true) : new Promise<boolean>((done) => setLock({ at: "open", done }));
  const back = async () => { clear(); if (!(await opened())) return; const to = stick && await api.pickFolder(tx.backName); if (!stick || !to) return; await work(stick.id, true, (x) => fs.restore(stick.id, mine.map(rel), tx.backName, to, x), () => {}); setOn(new Map()); };
  /** Wijziging op de stick, met fout in beeld. */
  const change = async (f: () => Promise<void>, ok = "") => { clear(); setEdit(null); setAsk(null); if (!(await gate())) return; try { await f(); setNote(ok); } catch (e) { setErr(String(e)); } setOn(new Map()); read(); };
  const rel = (n: { path: string }) => n.path.slice(state!.path.length).split(/[\\/]/).filter(Boolean);
  const loose = at.length ? [] : here.filter((e) => !e.dir);
  const tidy = () => change(async () => { const by = new Map<string, Entry[]>(); for (const e of loose) { const k = JSON.stringify(best(e).to); by.set(k, [...(by.get(k) ?? []), e]); } for (const [k, l] of by) await fs.move(target, l.map(rel), JSON.parse(k)); }, tx.moved);
  const tips = handy(tx.k, at, here.map((e) => e.name), name, tree, layout);

  const mineRun = run?.disk === target ? run : null, end = over?.disk === target ? over : null;
  const segs = [{ id: "bk", w: used / (stick?.sizeBytes || 1), color: "#1fb6f0", label: "", title: "Backup" }].filter((s) => s.w > 0.004);
  const result = end && (end.err ? <p className="warn small">{end.err.includes("Stopped by you") ? tx.stopped : end.err.replace(/^Error: /, "")}</p> : <>
    <div className="fx-ok"><Icon name="check" /><span><strong>{end.back ? fill(tx.backDone, { n: end.ok!.folder.split(/[\\/]/).pop()! }) : tx.done}</strong>{!end.back && <small>{fill(tx.doneSub, { n: end.ok!.copied, s: end.ok!.same })}</small>}</span></div>
    {end.ok!.failed.length > 0 && <details className="fx-bad"><summary>{fill(tx.failed, { n: end.ok!.failed.length })}</summary>{end.ok!.failed.slice(0, 50).map((x, i) => <div key={i}>{x}</div>)}</details>}
  </>);
  const bar = mineRun && <><div className="up-bar"><span style={{ width: Math.round(mineRun.p * 100) + "%" }} /><em>{mineRun.step === "copy" ? tx.busy : tx.check} {Math.round(mineRun.p * 100)}%</em></div><span className="muted small fx-what">{mineRun.name}</span><button className="btn" onClick={() => api.cancelDownloads("backup")}>{tx.cancel}</button></>;
  return (
    <div className="page fx-page">
      <header className="fx-head">
        <div className="grow"><h1>Backup</h1><p className="muted">{tx.sub}</p></div>
        <div className="seg"><button className={tab === "pc" ? "on" : ""} onClick={() => setTab("pc")}><Icon name="monitor" />{tx.pc}</button><button className={tab === "stick" ? "on" : ""} onClick={() => setTab("stick")}><Icon name="usb" />{tx.stick}</button></div>
      </header>
      <div className="fx-cols">
        {tab === "pc" ? pc ? <Explorer key={"pc" + lang} places={pc.places.map((p) => asNode(tx, p))} drives={pc.drives.map((p) => asNode(tx, p))} start="pics" pick={{ sel, toggle: pickPc }} /> : <div className="fx" />
          : !state || !stick ? <div className="fx"><section className="fx-main fx-mid">{stick && state === null && <div className="fx-nope"><Icon name="save" /><strong>{tx.setNeed}</strong><p className="muted">{tx.setNeedSub}</p><button className="btn primary" onClick={() => setSetup(true)}>{tx.setGo}</button></div>}</section></div>
          : <Explorer key={"st" + target} shut={state.lock === "shut" ? () => setLock({ at: "open" }) : undefined} places={[{ name: "Backup", path: state.path, dir: true, size: 0, date: 0, kind: "dir" }]} drives={[]} tick={tick} pick={{ sel: on, toggle: (n) => { clear(); setEdit(null); setOn((o) => flip(o, n)); } }}
              onPath={(p, l) => { setAt(p.slice(1).map((n) => n.name)); setHere(l); setEdit((e) => e === "new" ? null : e); }}
              tools={<>{tree.length > 1 && <button className="btn small" disabled={!!mineRun} onClick={() => setOrder(true)}><Glyph name="tree" /> {tx.arrange}</button>}<button className="btn small" disabled={!!mineRun} onClick={() => setEdit("new")}><Icon name="plus" /> {tx.newDir}</button></>}
              top={<>
                {edit === "new" && <NameIn go={(n) => change(() => fs.mkdir(target, at, n))} stop={() => setEdit(null)} />}
                {loose.length > 0 && !mineRun && <div className="fx-advice"><Icon name="sparkle" /><span className="grow">{loose.length === 1 ? tx.loose1 : fill(tx.loose, { n: loose.length })}</span><button className="btn small" onClick={tidy}>{tx.tidy}</button></div>}
                {tips.length > 0 && !mineRun && <div className="fx-tips"><small>{tx.handy}</small>{tips.map((x) => <button key={x} className="fx-tip" onClick={() => change(() => fs.mkdir(target, at, x))}><Icon name="plus" />{x}</button>)}</div>}
              </>} />}
        <aside className="fx-card">
          {!stick ? <div className="fx-nope">{sticks && <><Icon name="usb" /><strong>{tx.noStick}</strong><p className="muted">{tx.noStickSub}</p><button className="btn" onClick={load}><Icon name="refresh" /></button></>}</div> : <>
            <StickView segs={segs} color={brandOf(stick)?.color} />
            {sticks!.length > 1 ? <div className="seg fx-sticks">{sticks!.map((s) => <button key={s.id} className={s.id === target ? "on" : ""} disabled={!!run} title={s.name} onClick={() => { clear(); setTarget(s.id); setOn(new Map()); setDest({}); setEdit(null); }}>{s.name.split(" ")[0]}</button>)}</div> : <strong>{stick.name}</strong>}
            <div className="fx-state">{state ? <span className="pill ok-pill"><Icon name="save" />Backup Ready</span> : state === null && <span className="pill fx-not">{tx.notReady}</span>}{stick.freeBytes != null && <span className="muted small">{gb(stick.freeBytes)} {tx.free}</span>}</div>
            {state && <button className={"lk-btn" + (state.lock ? " " + state.lock : "")} disabled={!!run} onClick={() => setLock({ at: !state.lock ? "pw" : state.half ? "half" : state.lock === "open" ? "manage" : "open" })}><Icon name="lock" /><span className="grow">{!state.lock ? lx.add : lx.on}</span>{state.lock && <small>{state.half ? lx.half : state.lock === "open" ? lx.open : lx.shut}</small>}<Icon name="chevron" /></button>}
            {tab === "pc" ? <>
              <div className="fx-picked">
                {!nodes.length ? !end && <div className="fx-hint">{state?.made ? <><span className="muted small">{tx.last}</span><strong>{day(state.made, true)}</strong></> : <><strong>{tx.nothing}</strong><span className="muted small">{tx.nothingSub}</span></>}</div>
                  : nodes.map((n) => <div key={n.path} className="fx-chip two" title={n.path}><Glyph name={iconOf(n)} /><span className="grow"><b>{label(n)}</b><button className="fx-to" disabled={!state || !!run} title={tx.change} onClick={() => setAsk([n])}>{!dest[n.path] && <Icon name="sparkle" />}<span>{!n.dir || infos[n.path] ? to(n).join(" / ") || "Backup" : "…"}</span><Icon name="chevron" /></button></span><button aria-label={`${tx.cancel}: ${label(n)}`} disabled={!!run} onClick={() => pickPc(n)}><Icon name="close" /></button></div>)}
                {nodes.some((n) => n.kind === "boot") && <div className="fx-advice small"><Icon name="sparkle" /><span>{tx.isoTip}</span></div>}
              </div>
              {nodes.length > 1 && state && !run && <button className="link-btn" onClick={() => setAsk(nodes)}>{tx.allTo}</button>}
              {nodes.length > 0 && <div className={"fx-sum" + (fits ? "" : " bad")}><span>{fits ? tx.total : tx.tooBig}</span><strong>{known ? gb(size) : "…"}</strong></div>}
              {!end?.back && result}
              {bar ?? (!state ? <button className="btn primary" disabled={state === undefined} onClick={() => setSetup(true)}><Icon name="save" /> {tx.setGo}</button>
                : end?.ok && !nodes.length ? <button className="btn primary" onClick={() => { clear(); setTab("stick"); }}>{tx.stick} <Icon name="chevron" /></button>
                : !nodes.length && again.length ? <button className="btn primary" disabled={!!run} onClick={redo}><Icon name="refresh" /> {fill(tx.again, { n: again.length })}</button>
                : <button className="btn primary" disabled={!nodes.length || !known || !fits || !!run} onClick={() => go(nodes.map((n) => ({ from: n.path, to: to(n), name: best(n).name })), nodes.map(label).join(", "))}><Icon name="save" /> {tx.go}</button>)}
              {!mineRun && <span className="muted small">{!state ? tx.setNeedSub : !nodes.length && again.length ? tx.againSub : tx.newOnly}</span>}
            </> : state && <>
              <div className="fx-picked">{!mine.length ? !end && !note && <div className="fx-hint"><strong>{tx.manage}</strong><span className="muted small">{tx.manageSub}</span></div> : mine.map((n) => <div key={n.path} className="fx-chip"><Glyph name={iconOf(n)} /><span className="grow">{n.name}</span><small>{n.dir ? "" : gb(n.size)}</small><button aria-label={`${tx.cancel}: ${n.name}`} onClick={() => setOn((o) => flip(o, n))}><Icon name="close" /></button></div>)}</div>
              {note && <div className="fx-ok"><Icon name="check" /><span><strong>{note}</strong></span></div>}
              {end?.back && result}
              {bar ?? <>
                {edit === "name" && mine[0] && <NameIn start={mine[0].name} go={(v) => change(() => fs.rename(target, rel(mine[0]), v))} stop={() => setEdit(null)} />}
                {edit === "del" ? <div className="fx-del"><span className="small">{tx.delAsk}</span><button className="btn small" onClick={() => setEdit(null)}>{tx.cancel}</button><button className="btn small danger" onClick={() => change(() => fs.remove(target, mine.map(rel)))}>{tx.del}</button></div>
                  : mine.length > 0 && <div className="fx-acts"><button onClick={() => setAsk("move")}><Icon name="arrow" />{tx.move}</button><button disabled={mine.length !== 1} onClick={() => setEdit("name")}><Glyph name="pen" />{tx.rename}</button><button onClick={() => setEdit("del")}><Icon name="eraser" />{tx.del}</button></div>}
                <button className="btn primary" disabled={!used || !!run} onClick={back}><Icon name="refresh" /> {mine.length ? `${tx.back} (${mine.length})` : tx.backAll}</button>
                <span className="muted small">{tx.backSub} {state.lock ? lx.hint : tx.warn}</span></>}
            </>}
            {err && <p className="warn small">{err.replace(/^Error: /, "")}</p>}
          </>}
        </aside>
      </div>
      {setup && stick && <Setup disk={stick} pc={name} gate={gate} onClose={(made) => { setSetup(false); if (made) read(); }} />}
      {ask && state && <Where all={tree} root={state.path} pc={name} what={(ask === "move" ? mine : ask).map(label).join(", ")} skip={new Set(ask === "move" ? on.keys() : [])} best={ask === "move" ? best(mine[0]).to : ask.length === 1 ? best(ask[0]).to : [today()]} onClose={() => setAsk(null)}
        onPick={(x) => { if (ask === "move") change(() => fs.move(target, mine.map(rel), x), tx.moved); else { setDest((o) => ({ ...o, ...Object.fromEntries(ask.map((n) => [n.path, x])) })); setAsk(null); } }} />}
      {order && stick && <Arrange disk={stick} start={tree} onClose={(moves) => { setOrder(false); if (moves.length) change(async () => { for (const m of moves) await fs.move(target, [m.from], m.to); }, tx.arranged); }} />}
      {lock && stick && <LockDialog disk={stick.id} name={stick.name} lang={lang} start={lock.at} files={count} gate={gate} onClose={(ok) => { lock.done?.(ok); setLock(null); read(); }} />}
      {gateUi}
    </div>
  );
}

/* ---------- Zelfde verkenner om een ISO of IMG te kiezen ---------- */
export function PickHost() {
  const tx = useTx();
  const [ask, setAsk] = useState<{ ok: (p: string[] | "native") => void } | null>(null), [sel, setSel] = useState<Sel>(new Map()), [pc, setPc] = useState<Places | null>(null);
  useEffect(() => {
    api.setPicker(async () => {
      const p = await fs.places().catch(() => null);
      if (!p || !p.places.length && !p.drives.length) return "native";
      setPc(p); setSel(new Map());
      return new Promise((ok) => setAsk({ ok }));
    });
    return () => api.setPicker(null);
  }, []);
  if (!ask || !pc) return null;
  const end = (p: string[] | "native") => { ask.ok(p); setAsk(null); };
  return (
    <Overlay>
      <div className="sheet-back center fx-over" onClick={() => end([])}>
        <div className="dialog fx-pick" onClick={(e) => e.stopPropagation()}>
          <div className="dialog-head"><span className="action-icon big"><Glyph name="disc" /></span><div className="grow"><h2>{tx.pickTitle}</h2><span className="muted small">{tx.pickSub}</span></div></div>
          <Explorer places={pc.places.map((p) => asNode(tx, p))} drives={pc.drives.map((p) => asNode(tx, p))} start="dl" pick={{ sel, toggle: (n) => setSel((o) => flip(o, n)), can: (n) => n.kind === "boot" }} />
          <div className="dialog-actions">{!api.isDemo && <button className="btn ghost" onClick={() => end("native")}>{tx.native}</button>}<span className="grow small fx-what">{[...sel.values()].map((n) => n.name).join(", ")}</span><button className="btn" onClick={() => end([])}>{tx.cancel}</button><button className="btn primary" disabled={!sel.size} onClick={() => end([...sel.keys()])}>{tx.pickGo}</button></div>
        </div>
      </div>
    </Overlay>
  );
}

/** Alleen in de demo: bootst het opslaanvenster van het systeem na. */
export function DemoSave() {
  const tx = useTx();
  const [ask, setAsk] = useState<{ name: string; folder: boolean; ok: (p: string | null) => void } | null>(null), [pc, setPc] = useState<Places | null>(null), [at, setAt] = useState<string[]>([]), [dirs, setDirs] = useState<Entry[]>([]);
  useEffect(() => { api.setSaver(async (name, folder) => { setPc(await fs.places()); setAt([]); return new Promise((ok) => setAsk({ name, folder, ok })); }); return () => api.setSaver(null); }, []);
  const here = at.join("\\");
  useEffect(() => { let live = true; setDirs([]); if (here) fs.list(here).then((l) => live && setDirs(l.filter((e) => e.dir)), () => {}); return () => { live = false; }; }, [here]);
  if (!ask || !pc) return null;
  const end = (p: string | null) => { ask.ok(p); setAsk(null); };
  const roots = pc.places.map((p) => asNode(tx, p)), label = (p: string, i: number) => i ? p : roots.find((r) => r.path === p)?.label ?? p;
  return (
    <Overlay><div className="sheet-back center fx-over" onClick={() => end(null)}><div className="dialog fx-where" onClick={(e) => e.stopPropagation()}>
      <div className="dialog-head"><span className="action-icon big"><Icon name="save" /></span><div className="grow"><h2>{tx.where}</h2><span className="muted small fx-what">{ask.name}</span></div></div>
      <nav className="fx-path">{[pc.pc, ...at].map((n, i) => <span key={i}>{i > 0 && <Icon name="chevron" />}<button onClick={() => setAt(at.slice(0, i))}>{i ? label(n, i - 1) : n}</button></span>)}</nav>
      <div className="fx-dirs">{(at.length ? dirs.map((e) => ({ ...e, label: e.name })) : roots).map((n) => <button key={n.path} onClick={() => setAt(at.length ? [...at, n.name] : [n.path])}><Icon name="folder" /><span className="grow">{n.label}</span><Icon name="chevron" /></button>)}</div>
      <div className="dialog-actions"><button className="btn" onClick={() => end(null)}>{tx.cancel}</button><button className="btn primary" disabled={!at.length} onClick={() => end(ask.folder ? here : `${here}\\${ask.name}`)}>{ask.folder ? tx.putHere : tx.save}</button></div>
    </div></div></Overlay>
  );
}

const SHAPES: Record<string, string> = {
  tree: "M4 4h7v5H4zM13 15h7v5h-7zM7 9v8.500h6",
  pen: "M4 20l1-4L16 5l3 3L8 19zM14 7l3 3", out: "M14 4h6v6M20 4l-9 9M18 14v6H4V6h6",
  image: "M5 4h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM3.5 17l5-5 4 4 3-3 5 5M15.5 9.5h.01", text: "M6 3h8l4 4v14H6zM14 3v4h4M9 12h6M9 16h6", sheet: "M6 3h8l4 4v14H6zM14 3v4h4M9 12h6v6H9zM12 12v6M9 15h6",
  music: "M9 18V6l10-2v12M9 18a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0zM19 16a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0z", film: "M4 5h16v14H4zM8 5v14M16 5v14M4 9.5h4M4 14.5h4M16 9.5h4M16 14.5h4", disc: "M12 3a9 9 0 1 1 0 18 9 9 0 0 1 0-18zM12 9.5a2.5 2.5 0 1 1 0 5 2.5 2.5 0 0 1 0-5z", box: "M4 8l8-4 8 4v8l-8 4-8-4zM4 8l8 4 8-4M12 12v8",
  rows: "M4 6h16M4 12h16M4 18h16", tiles: "M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z", bag: "M4 8h16v11H4zM9 8V5h6v3M4 13h16", book: "M5 4h6a2 2 0 0 1 1 1 2 2 0 0 1 1-1h6v14h-6a1 1 0 0 0-1 1 1 1 0 0 0-1-1H5zM12 5v14",
};
export function Glyph({ name }: { name: string }) {
  return SHAPES[name] ? <svg className="icon line" viewBox="0 0 24 24" aria-hidden><path d={SHAPES[name]} /></svg> : <Icon name={name} />;
}
