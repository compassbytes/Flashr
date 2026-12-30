/** Verzonnen pc en sticks voor de demo in de browser. */
import { demoStopped } from "./api";
import { STRINGS, type Lang } from "./i18n";
import { FILES_TEXT } from "./filesText";
import type { Copied, Entry, Info, Kind, Pick, Places, Ready, Step } from "./filesApi";

type Node = { size: number; date: number; kids?: Map<string, Node>; seed?: number; text?: string };
const day = (s: string) => Date.parse(s) / 1000, MB = 1048576;
const f = (mb: number, date: string, x: Partial<Node> = {}): Node => ({ size: mb * MB, date: day(date), ...x });
const d = (date: string, kids: Record<string, Node>): Node => ({ size: 0, date: day(date), kids: new Map(Object.entries(kids)) });
const photos = (n: number, from: number, date: string) => Object.fromEntries(Array.from({ length: n }, (_, i) => [`IMG_${from + i}.jpg`, f(3 + ((i * 7) % 5), date, { seed: from + i })]));
const letter = "Beste huurder,\n\nHierbij bevestigen wij de afspraak van dinsdag 14 januari om 10.00 uur.\n\nMet vriendelijke groet,\nDe verhuurder";
const L = () => FILES_TEXT[(document.documentElement.lang as Lang) in STRINGS ? (document.documentElement.lang as Lang) : "en"];
const HOME = "C:\\Users\\Jij\\";
const roots: Record<string, Node> = {
  [HOME + "Desktop"]: d("2026-12-22", { "Boodschappen.txt": f(0.01, "2026-12-22", { text: "Melk\nBrood\nKoffie\nUSB-stick 128 GB" }), "Oud werk": d("2025-08-02", { "Presentatie 2025.pptx": f(18, "2025-08-02") }) }),
  [HOME + "Documents"]: d("2026-12-20", {
    Administratie: d("2026-12-20", { "Belasting 2025.pdf": f(1.4, "2026-03-11"), "Begroting.xlsx": f(0.3, "2026-12-01"), "Verzekeringen.pdf": f(2.1, "2026-01-14") }),
    Huis: d("2026-11-30", { "Huurcontract.pdf": f(3.2, "2026-01-14"), "Brief verhuurder.txt": f(0.01, "2026-01-10", { text: letter }) }),
    "CV.docx": f(0.2, "2026-10-04"), "Notities.txt": f(0.01, "2026-12-20", { text: "Idee voor zondag:\n- foto's uitzoeken\n- backup maken\n- stick in de la leggen" }),
  }),
  [HOME + "Pictures"]: d("2026-12-21", { "Vakantie 2026": d("2026-08-19", { ...photos(14, 2101, "2026-08-12"), "Strand.mp4": f(412, "2026-08-14") }), Verjaardag: d("2026-05-03", photos(8, 1840, "2026-05-03")), ...photos(5, 2290, "2026-12-21") }),
  [HOME + "Downloads"]: d("2026-12-23", { "Win11_25H2_Dutch_x64.iso": f(7420, "2026-12-02"), "raspios-lite-arm64.img": f(2790, "2026-11-18"), "ubuntu-26.04.1-desktop-amd64.iso": f(6150, "2026-12-10"), "factuur-december.pdf": f(0.4, "2026-12-19"), "lettertypes.zip": f(24, "2026-09-09") }),
  [HOME + "Music"]: d("2026-07-07", { "Eigen opnames": d("2026-07-07", { "Gitaar 01.mp3": f(7, "2026-07-01"), "Gitaar 02.mp3": f(9, "2026-07-07") }) }),
  [HOME + "Videos"]: d("2026-06-15", { "Kleine stappen.mp4": f(880, "2026-06-15"), "Tuin.mp4": f(340, "2026-04-20") }),
  "D:\\": d("2026-12-01", { ISO: d("2026-12-01", { "debian-13.2-netinst.iso": f(790, "2026-12-01"), "Win10_22H2_Dutch_x64.iso": f(5830, "2025-10-14") }), "Oude pc": d("2024-02-11", { "Foto-archief.zip": f(5400, "2024-02-11") }) }),
};
const states: Record<string, Omit<Ready, "path">> = {};
const rootOf = (id: string) => `USB${id}:\\Backup`;
/** De tweede Flashr-stick van de demo is al klaargemaakt. */
function seed() {
  if (states["4"]) return;
  const k = L().k;
  roots[rootOf("4")] = d("2026-12-01", { [k.photos]: d("2025-12-30", { "2025": d("2025-07-19", photos(6, 1501, "2025-07-19")) }), [k.docs]: d("2026-01-14", { "Huurcontract.pdf": f(3.2, "2026-01-14") }), [k.admin]: d("2026-01-14", {}), "CV oud.docx": f(0.2, "2025-10-04"), "factuur november.pdf": f(1.1, "2025-11-02") });
  states["4"] = { layout: "kind", made: day("2026-12-01T19:30"), from: {} };
}
/** Wachtwoorden van de demo: alleen in het geheugen van deze pagina */
const locks: Record<string, { pw: string; key: string; on: boolean; open: boolean }> = {};
const KEY = "qpzry9x8gf2tvdw0s3jn54khce6mua7l";
const isShut = (path: string) => Object.keys(locks).some((id) => locks[id].on && !locks[id].open && path.startsWith(rootOf(id)));
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));
function find(path: string): Node {
  const root = Object.keys(roots).filter((r) => path === r || path.startsWith(r.endsWith("\\") ? r : r + "\\")).sort((a, b) => b.length - a.length)[0];
  let n = roots[root];
  for (const x of path.slice(root?.length ?? 0).split("\\").filter(Boolean)) n = n?.kids?.get(x) as Node;
  if (!n) throw new Error("Not found");
  return n;
}
const kindOf = (name: string): Kind => /\.(jpe?g|png)$/i.test(name) ? "image" : /\.(mp3|mp4)$/i.test(name) ? "media" : /\.(pdf|txt|docx|xlsx|pptx)$/i.test(name) ? "doc" : /\.(iso|img)$/i.test(name) ? "boot" : "other";
const files = (name: string, n: Node): [string, Node][] => n.kids ? [...n.kids].flatMap(([k, v]) => files(k, v)) : [[name, n]];
const last = (p: string) => p.split("\\").filter(Boolean).pop() ?? p;
const copy = (n: Node): Node => ({ ...n, kids: n.kids && new Map([...n.kids].map(([k, v]) => [k, copy(v)])) });
const bak = (id: string, at: string[]) => find([rootOf(id), ...at].join("\\"));
function make(id: string, at: string[]) { let n = bak(id, []); for (const x of at) { if (!n.kids!.has(x)) n.kids!.set(x, d("2026-12-23", {})); n = n.kids!.get(x)!; } return n; }

export async function places(): Promise<Places> { const p = (id: string, name: string) => ({ id, name, path: HOME + name }); return { pc: "LAPTOP-THUIS", places: [p("desk", "Desktop"), p("docs", "Documents"), p("pics", "Pictures"), p("dl", "Downloads"), p("music", "Music"), p("vids", "Videos")], drives: [{ id: "drive", name: "D:", path: "D:\\" }] }; }
export async function list(path: string): Promise<Entry[]> { await wait(60); return [...(find(path).kids ?? [])].map(([name, n]) => ({ name, path: path.replace(/\\$/, "") + "\\" + name, dir: !!n.kids, size: n.kids ? 0 : n.size, date: n.date, kind: n.kids ? "dir" : kindOf(name), count: n.kids?.size })); }
export async function info(path: string): Promise<Info> { const i: Info = { files: 0, bytes: 0, image: 0, media: 0, doc: 0, boot: 0, date: 0 }; for (const [name, n] of files(last(path), find(path))) { i.files++; i.bytes += n.size; i.date = Math.max(i.date, n.date); const k = kindOf(name); if (k !== "dir" && k !== "other") i[k]++; } return i; }
export async function text(path: string) { if (isShut(path)) throw new Error("Locked"); const t = find(path).text; if (!t) throw new Error("No preview"); return t; }
export async function image(path: string) {
  if (isShut(path)) throw new Error("Locked");
  const s = find(path).seed ?? 1, r = (n: number) => { const x = Math.sin(s * 12.9898 + n * 78.233) * 43758.5453; return x - Math.floor(x); }, y = (n: number, b: number) => b + r(n) * 26;
  const sky = [["#8ec9f5", "#e9f5fd"], ["#f7b267", "#fdeccf"], ["#6f9fd8", "#f6d7c3"], ["#93d3c9", "#f1faf6"], ["#33507f", "#e89f86"]][Math.floor(r(1) * 5)], land = [["#3f7f6a", "#24584b"], ["#d9b073", "#b98645"], ["#4a6fa0", "#2b4569"], ["#7aa655", "#4d7a35"]][Math.floor(r(2) * 4)];
  return "data:image/svg+xml," + encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 240 180"><linearGradient id="a" x2="0" y2="1"><stop stop-color="${sky[0]}"/><stop offset="1" stop-color="${sky[1]}"/></linearGradient><path fill="url(#a)" d="M0 0h240v180H0z"/><circle cx="${40 + r(3) * 160}" cy="${40 + r(4) * 30}" r="${10 + r(5) * 9}" fill="#fff8e2"/><path fill="${land[0]}" d="M0 ${y(6, 96)}Q60 ${y(7, 66)} 120 ${y(8, 96)}T240 ${y(9, 86)}V180H0z"/><path fill="${land[1]}" d="M0 ${y(10, 126)}Q80 ${y(11, 106)} 150 ${y(12, 130)}T240 ${y(13, 118)}V180H0z"/></svg>`);
}
export async function state(id: string): Promise<Ready | null> { seed(); return states[id] ? { ...states[id], from: { ...states[id].from }, path: rootOf(id), lock: locks[id]?.on ? locks[id].open ? "open" : "shut" : undefined } : null; }
export async function setup(id: string, layout: string, dirs: string[][]) { await wait(1300); roots[rootOf(id)] ??= d("2026-12-23", {}); dirs.forEach((x) => make(id, x)); states[id] = { made: states[id]?.made ?? 0, from: states[id]?.from ?? {}, layout }; }
export async function lockKey(id: string, pw: string) { await wait(500); const key = "AGE-SECRET-KEY-PQ-1" + Array.from(crypto.getRandomValues(new Uint8Array(58)), (b) => KEY[b % 32]).join("").toUpperCase(); locks[id] = { pw, key, on: false, open: true }; return key; }
export async function lockRun(id: string, on: boolean, step: (s: Step) => void, pw = "") { if (!on && pw !== locks[id].pw) { await wait(500); throw new Error("That password is not right."); } for (let i = 1; i <= 30; i++) { await wait(60); step({ step: "copy", progress: i / 30, name: "" }); } if (on) locks[id].on = true; else delete locks[id]; }
export async function unlock(id: string, secret: string, isKey: boolean) { await wait(500); const l = locks[id], ok = isKey ? secret.toUpperCase() === l.key : secret === l.pw; if (ok) l.open = true; return ok; }
export async function shut(id: string) { locks[id].open = false; }
export async function lockPassword(id: string, secret: string, isKey: boolean, pw: string) { await wait(400); if (!(await unlock(id, secret, isKey))) throw new Error("That password is not right."); locks[id].pw = pw; }
export async function mkdir(id: string, at: string[], name: string) { make(id, [...at, name]); }
export async function rename(id: string, at: string[], name: string) { const p = bak(id, at.slice(0, -1)), n = p.kids!.get(at[at.length - 1])!; p.kids!.delete(at[at.length - 1]); p.kids!.set(name, n); }
export async function move(id: string, items: string[][], to: string[]) { for (const at of items) { const p = bak(id, at.slice(0, -1)), k = at[at.length - 1], n = p.kids!.get(k)!; p.kids!.delete(k); make(id, to).kids!.set(k, n); } }
export async function remove(id: string, items: string[][]) { for (const at of items) bak(id, at.slice(0, -1)).kids!.delete(at[at.length - 1]); }
async function run(name: string, on: (s: Step) => void) { demoStopped("backup", true); for (let i = 1; i <= 50; i++) { await wait(60); if (demoStopped("backup")) throw new Error("Stopped by you."); on({ step: i < 31 ? "copy" : "check", progress: i / 50, name }); } }
export async function backup(id: string, items: Pick[], on: (s: Step) => void): Promise<Copied> {
  await run(last(items[0].from), on);
  let copied = 0, same = 0, bytes = 0;
  for (const i of items) { const n = find(i.from), name = i.name ?? last(i.from), key = [...i.to, name].join("/"), all = files(name, n); if (states[id].from[key] === i.from) same += all.length; else { copied += all.length; bytes += all.reduce((a, x) => a + x[1].size, 0); } make(id, i.to).kids!.set(name, copy(n)); states[id].from[key] = i.from; }
  states[id].made = Date.now() / 1000;
  return { copied, same, bytes, failed: [], folder: rootOf(id) };
}
export async function restore(items: string[][], name: string, to: string, on: (s: Step) => void): Promise<Copied> { await run(name, on); return { copied: items.length || 1, same: 0, bytes: 0, failed: [], folder: to + "\\" + name }; }
