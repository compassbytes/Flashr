// stickset: wat er op een stick staat, als klein bestand (.flashr) of als link in een QR-code.
// Er staan alleen namen uit de catalogus in, nooit downloadlinks: wie het opent, haalt alles uit zijn eigen catalogus.
import { isWinIso, winLang, winNumber } from "./winName";
import qrcode from "qrcode-generator";
import jsQR from "jsqr";
import { LOOK_GROUPS, fsImage, isDemo, openPath, pickSave, setRead, setSave, WIN_EMPTY, WIN_REGIONS, type BootStyle, type Catalog, type Deploy, type Item, type WinSettings } from "./api";
import { READY } from "./ready";

export type StickSet = { name: string; look: BootStyle; items: string[]; win: { id: string; lang: string }[]; own: number; deploy?: SetDeploy };
/** Keuze uit Flashr-Deployer. Zonder gebruikersnaam en pc-naam; eigen installers tellen alleen mee als aantal. */
export type SetDeploy = { apps: string[]; set: Partial<WinSettings>; own: number };

/** Alles staat achter het hekje: dat deel van een link stuurt een browser nooit naar de server. */
const BASE = "https://flashr.compassbytes.com/set#";
const LOOKS = Object.values(LOOK_GROUPS).flat() as string[];
const ID = /^[a-z0-9]+(-[a-z0-9]+)*$/;
export const MAX_QR = 700;

const letters = (s: string) => s.toLowerCase().replace(/[^a-z]/g, "");
export const sameLang = (a: string, b: string) => letters(a) === letters(b);
/** Talen zoals Microsoft ze schrijft: in een link staan alleen kleine letters. */
const MS_LANGS = ["Brazilian Portuguese", "Chinese (Simplified)", "Chinese (Traditional)", "English International", "French Canadian", "Spanish (Mexico)", "Serbian Latin"];
const langName = (s: string) => MS_LANGS.find((l) => sameLang(l, s)) ?? cap(letters(s));
const slug = (s: string) => s.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "");
const cap = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);

const FLAGS = (Object.keys(WIN_EMPTY) as (keyof WinSettings)[]).filter((k) => typeof WIN_EMPTY[k] === "boolean");
export function deployOf(d: Pick<Deploy, "win" | "list">): SetDeploy | undefined {
  const on = d.list.filter((p) => !p.off), apps = on.filter((p) => p.kind === "winget").map((p) => p.id);
  return cleanDeploy(apps, d.win, on.length - apps.length);
}
function cleanDeploy(apps: unknown[], win: any, own: unknown): SetDeploy | undefined {
  const set: any = {};
  for (const k of FLAGS) if (win?.[k] === true) set[k] = true;
  if (WIN_REGIONS.includes(win?.region)) set.region = win.region;
  if (win?.edition === "home" || win?.edition === "pro") set.edition = win.edition;
  const n = Number(own), d = { apps: READY.filter((a) => apps.includes(a.id)).map((a) => a.id), set, own: Number.isInteger(n) && n > 0 && n < 1000 ? n : 0 };
  return d.apps.length || d.own || Object.keys(set).length ? d : undefined;
}
const deployParts = (d?: SetDeploy) => !d ? [] : [
  ...d.apps.map((id) => "app-" + slug(id)), ...FLAGS.filter((k) => d.set[k]).map((k) => "set-" + k.toLowerCase()),
  ...(d.set.region ? ["region-" + d.set.region.toLowerCase()] : []), ...(d.set.edition ? ["edition-" + d.set.edition] : []), ...(d.own ? ["ownapps" + d.own] : [])];

/** Set van een stick. Windows van Microsoft wordt product + taal; andere eigen bestanden tellen alleen mee als aantal. */
export function stickSetOf(name: string, look: BootStyle, ids: string[], own: string[], catalog: Catalog, deploy?: SetDeploy): StickSet {
  const win: StickSet["win"] = []; let rest = 0;
  for (const f of own) {
    const lang = isWinIso(f) ? winLang(f) : null;
    if (lang) win.push({ id: "win" + winNumber(f), lang: langName(letters(lang)) }); else rest++;
  }
  return { name, look, items: catalog.items.filter((i) => ids.includes(i.id) && i.manual == null).map((i) => i.id), win, own: rest, deploy };
}

export function toLink(r: StickSet): string {
  return BASE + ["s1", slug(r.name) || "stick", r.look, ...(r.own ? ["own" + r.own] : []), ...r.win.map((w) => `${w.id}-in-${letters(w.lang)}`), ...r.items, ...deployParts(r.deploy)].join("--");
}
export function toFile(r: StickSet, catalog: Catalog): string {
  const name = (id: string) => catalog.items.find((i) => i.id === id)?.name ?? id;
  return JSON.stringify({ flashr: 1, name: r.name, look: r.look, items: r.items.map((id) => ({ id, name: name(id) })), windows: r.win.map((w) => ({ id: w.id, language: w.lang })), ownFiles: r.own, ...(r.deploy ? { deployer: { programs: r.deploy.apps, windows: r.deploy.set, ownInstallers: r.deploy.own } } : {}) }, null, 2) + "\n";
}

const clean = (name: unknown, look: unknown, items: unknown[], win: StickSet["win"], own: unknown, deploy?: SetDeploy): StickSet | null => {
  const ids = [...new Set(items.filter((x): x is string => typeof x === "string" && x.length < 60 && ID.test(x)))].slice(0, 300);
  const n = Number(own);
  const r: StickSet = {
    name: (typeof name === "string" ? name.replace(/[\x00-\x1f\x7f]/g, "").trim() : "").slice(0, 40) || "Stick",
    look: (LOOKS.includes(look as string) ? look : "light") as BootStyle, items: ids,
    win: win.filter((w) => (w.id === "win10" || w.id === "win11") && letters(w.lang)).slice(0, 10).map((w) => ({ id: w.id, lang: langName(w.lang) })), own: Number.isInteger(n) && n > 0 && n < 1000 ? n : 0, deploy,
  };
  return r.items.length || r.win.length || r.own || r.deploy ? r : null;
};
/** Leest een .flashr-bestand, of een link uit een QR-code. Geeft null als het geen stickset is. */
export function parseSet(text: string): StickSet | null {
  if (text.length > 100_000) return null;
  const link = /s1--[a-z0-9-]+/.exec(text);
  if (!text.trim().startsWith("{")) {
    if (!link) return null;
    const [, name, look, ...rest] = link[0].split("--");
    const win: StickSet["win"] = [], items: string[] = [], apps: string[] = [], set: any = {}; let own = 0, ownApps = 0;
    for (const p of rest) {
      const w = /^(win1[01])-in-([a-z]+)$/.exec(p), o = /^own(\d+)$/.exec(p);
      const d = /^(app|set|region|edition)-(.+)$/.exec(p), oa = /^ownapps(\d+)$/.exec(p);
      if (d?.[1] === "app") apps.push(READY.find((a) => slug(a.id) === d[2])?.id ?? "");
      else if (d?.[1] === "set") { const k = FLAGS.find((x) => x.toLowerCase() === d[2]); if (k) set[k] = true; }
      else if (d?.[1] === "region") set.region = WIN_REGIONS.find((x) => x.toLowerCase() === d[2]);
      else if (d?.[1] === "edition") set.edition = d[2];
      else if (oa) ownApps = +oa[1];
      else if (w) win.push({ id: w[1], lang: langName(w[2]) }); else if (o) own = +o[1]; else items.push(p);
    }
    return clean(cap((name ?? "").replace(/-/g, " ")), look, items, win, own, cleanDeploy(apps, set, ownApps));
  }
  try {
    const j = JSON.parse(text);
    if (j?.flashr !== 1) return null;
    const list = (x: unknown): any[] => Array.isArray(x) ? x : [];
    return clean(j.name, j.look, list(j.items).map((i) => i?.id), list(j.windows).map((w) => ({ id: String(w?.id), lang: String(w?.language ?? "").slice(0, 40) })), j.ownFiles, cleanDeploy(list(j.deployer?.programs), j.deployer?.windows, j.deployer?.ownInstallers));
  } catch { return null; }
}

/** Wat Flashr van de set kan maken, en wat niet meer in de catalogus staat. */
export function resolve(r: StickSet, c: Catalog) {
  const found = r.items.map((id) => c.items.find((i) => i.id === id && i.manual == null)).filter((i): i is Item => !!i);
  const win = r.win.map((w) => ({ ...w, item: c.items.find((i) => i.id === w.id) })).filter((w): w is { id: string; lang: string; item: Item } => !!w.item);
  return { found, win, gone: r.items.filter((id) => !found.some((i) => i.id === id)), bytes: found.reduce((a, i) => a + i.sizeBytes, 0) + win.reduce((a, w) => a + (w.item.sizeBytes || 8e9), 0) };
}

/** QR-code als SVG-pad, met de witrand die scanners nodig hebben. */
export function qrPath(text: string): { d: string; n: number } {
  const q = qrcode(0, "L"); q.addData(text); q.make();
  const c = q.getModuleCount(); let d = "";
  for (let y = 0; y < c; y++) for (let x = 0; x < c; x++) if (q.isDark(y, x)) d += `M${x + 4} ${y + 4}h1v1h-1z`;
  return { d, n: c + 8 };
}
export async function qrPng(text: string): Promise<Blob> {
  const { d, n } = qrPath(text), k = Math.ceil(900 / n), cv = document.createElement("canvas");
  cv.width = cv.height = n * k;
  const g = cv.getContext("2d")!;
  g.fillStyle = "#fff"; g.fillRect(0, 0, cv.width, cv.height); g.scale(k, k); g.fillStyle = "#000"; g.fill(new Path2D(d));
  return new Promise((ok, no) => cv.toBlob((b) => b ? ok(b) : no(new Error("png")), "image/png"));
}
/** Zoekt een QR-code in een foto of camerabeeld. */
export function readQr(src: CanvasImageSource, w: number, h: number): string | null {
  const k = Math.min(1, 1200 / Math.max(w, h)), cv = document.createElement("canvas");
  cv.width = Math.max(1, Math.round(w * k)); cv.height = Math.max(1, Math.round(h * k));
  const g = cv.getContext("2d", { willReadFrequently: true })!;
  g.fillStyle = "#fff"; g.fillRect(0, 0, cv.width, cv.height); g.drawImage(src, 0, 0, cv.width, cv.height);
  return jsQR(g.getImageData(0, 0, cv.width, cv.height).data, cv.width, cv.height)?.data ?? null;
}
export async function readFile(f: File): Promise<StickSet | null> {
  if (!f.type.startsWith("image/")) return f.size > 100_000 ? null : parseSet(await f.text());
  const b = await createImageBitmap(f).catch(() => null);
  const s = b && readQr(b, b.width, b.height);
  return s ? parseSet(s) : null;
}

/** Bestand op de pc (gesleept in de app): een .flashr-bestand of een foto met een QR-code. */
export async function setFromPath(path: string): Promise<StickSet | null> {
  if (isDemo) return null;
  try {
    if (/\.flashr$/i.test(path)) return parseSet(await setRead(path));
    if (!/\.(png|jpe?g|webp|gif|bmp)$/i.test(path)) return null;
    return await readFile(new File([await fsImage(path)], "qr.jpg", { type: "image/jpeg" }));
  } catch { return null; }
}

/** Opslaan op een plek naar keuze; daarna toont de app de map. null = geannuleerd. */
export async function saveAs(name: string, ext: "flashr" | "png", data: string | Blob): Promise<boolean | null> {
  const file = slug(name).slice(0, 60) || "stick", path = await pickSave(`set-${file}.${ext}`, ext);
  if (!path) return null;
  if (!isDemo) {
    const bytes = new Uint8Array(await new Blob([data]).arrayBuffer());
    const at = await setSave(path, ext, [...bytes]); await openPath(at).catch(() => {});
    return true;
  }
  const a = document.createElement("a");
  a.href = URL.createObjectURL(new Blob([data])); a.download = `${file}.${ext}`; a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 5000);
  return true;
}
