// Brug naar de Rust-kant. Buiten de app (in een browser-demo) draait een nep-versie.
import { invoke } from "@tauri-apps/api/core";
import { emit, listen } from "@tauri-apps/api/event";

export type Item = {
  id: string; name: string; version: string; category: "os" | "tool"; group: string;
  summary: string; sizeBytes: number; url: string; sha256: string; file: string; license: string; homepage: string; color?: string;
  /** Geen directe download: officiële pagina (of "" als die er niet meer is). */ manual?: string; sha256Url?: string; family?: string; variant?: string; sub?: string;
};
export type Problem = { id: string; icon: string; items: string[]; ownIso?: boolean; links?: { label: string; url: string }[] };
export type Catalog = { version: number; updated: string; engine: { version: string; license: string }; items: Item[]; problems?: Problem[] };
export type UsbDisk = {
  id: string; name: string; sizeBytes: number; hasEngine: boolean; mount: string | null;
  vendor?: string | null; model?: string | null; serial?: string | null; freeBytes?: number | null; health?: string | null; filesystem?: string | null; usbMbps?: number | null;
};
export type Outdated = { id: string; oldVersion: string; newVersion: string };
/** unsure = niet te beoordelen (oudere uitgave, of de lijst van de maker was niet bereikbaar) */
export type FileCheck = { name: string; ok: boolean; unsure?: boolean; /** eigen bestand, nu voor het eerst vastgelegd */ first?: boolean };
export const isDamaged = (f: FileCheck) => !f.ok && !f.unsure && !f.first;
export type SpeedResult = { writeMbps: number; readMbps: number; dataOk: boolean };
export type Progress = { disk?: string; step: string; state: "running" | "done" | "skipped" | "error"; progress: number; message: string };
export type BuildRequest = {
  diskId: string; itemIds: string[]; customIsos: string[]; mode: "fresh" | "keep" | "update"; gpt: boolean; secureBoot: boolean;
  filesystem: "exfat" | "ntfs" | "fat32"; reserveMb: number; cloneFrom?: string; useLibrary?: boolean; windows?: { product: string; session: string; sku: string; label: string }[]; fromDir?: string; extraDir?: string; bootStyle?: BootStyle; deploy?: Record<string, string>;
  /** Naam van de taak, voor de knop Annuleren. */
  job: Job;
};
/** Grootte van het verborgen deel met startbestanden in MB, precies zoals start_mb in stick/mod.rs. */
export const startMb = (bytes: number, os: string) => {
  const mb = Math.floor(bytes / 1024 ** 2);
  const n = os === "linux" ? Math.max(Math.floor(mb / 16), Math.min(Math.floor(mb / 8), 2048)) : 1300 + Math.floor(mb / 160);
  return Math.min(4096, Math.max(1024, Math.ceil(n / 256) * 256));
};
export type Job = "wizard" | "catalog" | "update" | "netboot" | "repair" | "clone" | "files" | "backup";

export const isDemo = !("__TAURI_INTERNALS__" in window);

export let lastCatalog: Catalog | null = null;
export async function getCatalog(): Promise<Catalog> {
  const c = isDemo ? (await import("../src-tauri/catalog.json")).default as unknown as Catalog : await invoke<Catalog>("get_catalog");
  if (isDemo) c.items = [...c.items, ...[...((c as { moreItems?: Item[] }).moreItems ?? []), ...((c as { drivers?: Item[] }).drivers ?? [])].filter((p) => !c.items.some((i) => i.id === p.id))];
  lastCatalog = c;
  return c;
}

const demoWiped = new Set<string>();
export async function listDisks(): Promise<UsbDisk[]> {
  if (isDemo) {
    await sleep(500);
    return [
      { id: "2", name: "SanDisk Ultra USB 3.0", sizeBytes: 64_023_257_088, hasEngine: false, mount: "E:\\", vendor: "SanDisk", model: "Ultra", serial: "4C530001230715119384", freeBytes: 63_900_000_000, health: "Healthy", usbMbps: 5000 },
      { id: "3", name: "Kingston DataTraveler", sizeBytes: 31_914_983_424, hasEngine: !demoWiped.has("3"), filesystem: "exFAT", mount: "F:\\", vendor: "Kingston", model: "DataTraveler 3.0", serial: "E0D55EA574F5E7B0A9370F2B", freeBytes: 30_960_000_000, health: "Healthy", usbMbps: 5000 },
      { id: "4", name: "Generic Flash Disk", sizeBytes: 15_728_640_000, hasEngine: !demoWiped.has("4"), filesystem: "exFAT", mount: "G:\\", vendor: null, model: "Flash Disk", serial: null, freeBytes: 13_100_000_000, health: "Healthy", usbMbps: 480 },
    ];
  }
  return invoke("list_disks");
}

const demoInstalled: Record<string, Set<string>> = { "3": new Set(["ubuntu-desktop"]), "4": new Set(["ubuntu-server"]) };
const demoOutdated: Record<string, Outdated[]> = { "4": [{ id: "ubuntu-server", oldVersion: "24.04.5 LTS", newVersion: "26.04.1 LTS" }] };

export async function installedItems(diskId: string): Promise<string[]> {
  if (isDemo) return [...(demoInstalled[diskId] ?? [])];
  return invoke("installed_items", { diskId });
}

export async function removeItem(diskId: string, itemId: string): Promise<void> {
  if (isDemo) { await sleep(400); demoInstalled[diskId]?.delete(itemId); return; }
  return invoke("remove_item", { diskId, itemId });
}

export type PersistInfo = { id: string; name: string; gb: number };
const demoPersist: PersistInfo[] = [{ id: "ubuntu-desktop", name: "Ubuntu 26.04.1", gb: 0 }, { id: "mint-cinnamon", name: "Linux Mint 27", gb: 4 }];
export async function persistList(diskId: string): Promise<PersistInfo[]> {
  if (isDemo) { await sleep(150); return demoPersist.map((p) => ({ ...p })); }
  return invoke("persist_list", { diskId });
}
export async function persistSet(diskId: string, id: string, gb: number): Promise<void> {
  if (isDemo) { await sleep(gb ? 1400 : 300); const p = demoPersist.find((x) => x.id === id); if (p) p.gb = gb; return; }
  return invoke("persist_set", { diskId, id, gb });
}
/** Windows op maat: antwoorden die de Windows-installatie vooraf krijgt. */
export type WinSettings = { user: string; pc: string; region: string; privacy: boolean; noEncryption: boolean; edition: "" | "home" | "pro"; skipWifi: boolean; noAds: boolean; fewerApps: boolean; showExt: boolean; dark: boolean; taskbarLeft: boolean; classicMenu: boolean; noFastStart: boolean };
export const WIN_EMPTY: WinSettings = { user: "", pc: "", region: "", privacy: false, noEncryption: false, edition: "", skipWifi: false, noAds: false, fewerApps: false, showExt: false, dark: false, taskbarLeft: false, classicMenu: false, noFastStart: false };
export const WIN_REGIONS = ["nl-NL", "nl-BE", "fr-BE", "de-DE", "de-AT", "de-CH", "fr-FR", "es-ES", "it-IT", "en-GB", "en-IE", "en-US"];
const WIN_KEYS = Object.keys(WIN_EMPTY) as (keyof WinSettings)[];
export const winSame = (a: WinSettings, b: WinSettings) => WIN_KEYS.every((k) => a[k] === b[k]);
export const winTrim = (s: WinSettings): WinSettings => ({ ...s, user: s.user.trim(), pc: s.pc.trim(), skipWifi: s.skipWifi && !!s.user.trim() });
/** Zelfde regel als supported() in unattend.rs. */
export function winIso(file: string) {
  const p = file.toLowerCase().replace(/[^a-z0-9]/g, "");
  return /\.iso$/i.test(file) && /^win(dows)?1[01]/.test(p) && !/arm64|x32|x86|32bit/.test(p);
}
/** Zelfde regels als validate() in unattend.rs, zodat de wizard het meteen laat zien. */
export function winCheck(raw: WinSettings): string | null {
  const { user, pc } = winTrim(raw);
  const taken = ["administrator", "administrateur", "administrador", "guest", "gast", "defaultaccount", "wdagutilityaccount", "helpassistant", "krbtgt", "local", "none", "system", "defaultuser0", "public"];
  if (user && (/[\x00-\x1f\x7f-\x9f"/\\[\]:;|=,+*?<>@%&$^'`]/.test(user) || user.endsWith(".") || user.length > 20 || taken.includes(user.toLowerCase()))) return "WIN_USER";
  if (pc && (!/^[a-z0-9-]{1,15}$/i.test(pc) || /^-|-$|^\d+$/.test(pc))) return "WIN_PC";
  return pc && pc.toLowerCase() === user.toLowerCase() ? "WIN_SAME" : null;
}
/** Flashr-Deployer: programma's die na Windows vanzelf installeren. */
export type Pack = { id: string; name: string; version: string; file: string; kind: string; args: string; found: string; bytes: number; restart: boolean; off: boolean };
export type Deploy = { win: WinSettings; useWin: boolean; list: Pack[]; copy: boolean; reboot: boolean; setups: Setup[]; /** Flashr-Client mee op de nieuwe pc. */ client: boolean };
/** Bewaarde keuze voor een volgende pc. */
export type Setup = { name: string; list: Pack[]; win: WinSettings };
export type Tried = { ok: boolean; code: number; found: string; version: string; restart: boolean; already: boolean };
export type DeployTexts = Record<string, string>;
const PF = "C:\\Program Files\\", mb = 1 << 20;
const pack = (id: string, name: string, version: string, file: string, kind: string, args: string, found: string, size: number, restart = false): Pack => ({ id, name, version, file, kind, args, found, bytes: size * mb, restart, off: false });
export const DEMO_PACKS = [
  pack("7z", "7-Zip", "25.01", "7z2501-x64.msi", "MSI", "/qn /norestart", PF + "7-Zip\\7zFM.exe", 2),
  pack("npp", "Notepad++", "8.8.8", "npp.8.8.8.Installer.x64.exe", "NSIS", "/S", PF + "Notepad++\\notepad++.exe", 7),
  pack("git", "Git", "2.52.0", "Git-2.52.0-64-bit.exe", "Inno Setup", "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART", PF + "Git\\git-cmd.exe", 66),
  pack("book", "Boekhouding", "4.2", "boekhouding-setup.exe", "", "", PF + "Boekhouding\\app.exe", 210, true),
  pack("office", "Microsoft 365 Apps", "16.0", "Microsoft-365-Apps", "PSADT", "", "", 3200, true),
];
let demoDeploy: Deploy = { win: WIN_EMPTY, useWin: true, list: [DEMO_PACKS[0], DEMO_PACKS[2]], copy: true, reboot: true, setups: [], client: false };
const demoOn: Record<string, string> = {};
/** Namen van programma's op deze pc, en de namen in de lijst van Microsoft die winget zelf herkent. */
export type Installed = { names: string[]; ids: string[] };
export async function deployInstalled(): Promise<Installed> {
  if (isDemo) { await sleep(900); return { ids: [], names: ["Google Chrome", "Mozilla Firefox (x64 en-US)", "7-Zip 25.01 (x64)", "VLC media player", "Spotify", "Notepad++ (64-bit x64)", "Microsoft Teams", "Steam", "Bitwarden", "Boekhouding 4.2", "Printer Software"] }; }
  return invoke("deploy_installed");
}
export const DEPLOY_EMPTY: Deploy = { win: WIN_EMPTY, useWin: true, list: [], copy: true, reboot: true, setups: [], client: false };
export async function deployLoad(): Promise<Deploy> { return isDemo ? demoDeploy : invoke("deploy_load"); }
export async function deploySave(state: Deploy): Promise<void> { if (isDemo) { demoDeploy = state; return; } return invoke("deploy_save", { state }); }
export async function deployLook(path: string): Promise<Pack> {
  if (isDemo) { const f = baseOf(path); const p = DEMO_PACKS.find((x) => x.file === f); if (!p && !/\.(exe|msi)$/i.test(f)) throw new Error("NOT_INSTALLER"); return { ...(p ?? { ...DEMO_PACKS[3], name: f.replace(/\.\w+$/, ""), version: "", file: f, found: "", restart: false }), found: "", restart: false }; }
  return invoke("deploy_look", { path });
}
const baseOf = (p: string) => p.split(/[\\/]/).pop() ?? p;
const stepsOf = (onP: (p: number, name: string) => void) => listen<{ progress: number; message: string }>("deploy-progress", (e) => onP(e.payload.progress, e.payload.message));
export async function deployAdd(path: string, p: Pack, onP: (p: number) => void): Promise<Pack> {
  if (isDemo) { for (let i = 1; i <= 8; i++) { await sleep(90); onP(i / 8); } return { ...p, id: p.id + Date.now() }; }
  const un = await stepsOf(onP); try { return await invoke("deploy_add", { path, pack: p }); } finally { un(); }
}
export async function deployTry(path: string, p: Pack): Promise<Tried> {
  if (isDemo) { await sleep(2600); const d = DEMO_PACKS.find((x) => x.file === p.file); const ok = p.file !== "boekhouding-setup.exe" || p.args === "/quiet /norestart"; return { ok, code: ok ? 0 : 1, found: ok ? d?.found ?? "" : "", version: "", restart: !!d?.restart, already: false }; }
  return invoke("deploy_try", { path, pack: p });
}
export async function deployStatus(diskId: string, texts: DeployTexts): Promise<"" | "same" | "old"> {
  if (isDemo) { await sleep(100); const d = demoOn[diskId]; return !d ? "" : d === JSON.stringify({ ...demoDeploy, setups: [] }) ? "same" : "old"; }
  return invoke("deploy_status", { diskId, texts });
}
export async function deployPut(diskId: string, on: boolean, texts: DeployTexts, onP: (p: number, name: string) => void): Promise<{ name: string; why: string }[]> {
  if (isDemo) { const l = demoDeploy.list.filter((p) => !p.off); if (on) for (let i = 0; i <= 10; i++) { await sleep(120); onP(i / 10, l[Math.min(l.length - 1, Math.floor(i / 10 * l.length))]?.name ?? ""); } else await sleep(400); if (on) demoOn[diskId] = JSON.stringify({ ...demoDeploy, setups: [] }); else delete demoOn[diskId]; return []; }
  const un = await stepsOf(onP); try { return await invoke("deploy_put", { diskId, on, texts }); } finally { un(); }
}
/** Een installer of de map van een PSADT-pakket kiezen. */
export async function pickInstaller(label: string, folder = false): Promise<string | null> {
  if (isDemo) return folder ? DEMO_PACKS[4].file : DEMO_PACKS[1].file;
  const { open } = await import("@tauri-apps/plugin-dialog");
  const r = folder ? await open({ directory: true }) : await open({ filters: [{ name: label, extensions: ["exe", "msi"] }] });
  return typeof r === "string" ? r : null;
}
export type NetStatus = { ready: boolean; on: boolean; version: string | null; latest: string | null; sizeBytes: number };
const demoNet: Record<string, { ready: boolean; on: boolean }> = {};
export async function netserverStatus(diskId: string): Promise<NetStatus> {
  if (isDemo) { await sleep(150); const d = demoNet[diskId] ?? { ready: false, on: false }; return { ...d, version: d.ready ? "1.0" : null, latest: "1.0", sizeBytes: 45 << 20 }; }
  return invoke("netserver_status", { diskId });
}
/** Netwerkserver op de stick zetten (on) of helemaal weghalen; onP krijgt 0..1 (download, dan naar de stick). */
export async function netserverSet(diskId: string, on: boolean, onP: (step: string, f: number) => void): Promise<void> {
  if (isDemo) {
    if (on) { for (let i = 1; i <= 24; i++) { await sleep(110); onP(i <= 12 ? "download" : "copy", i <= 12 ? i / 12 : (i - 12) / 12); } }
    else await sleep(300);
    demoNet[diskId] = { ready: on, on }; return;
  }
  const un = await listen<{ step: string; done: number; total: number }>("netserver-progress", (e) => onP(e.payload.step, e.payload.done / Math.max(1, e.payload.total)));
  try { await invoke("netserver_set", { diskId, on }); } finally { un(); }
}
/** FlashrNet op een ingestelde stick aan/uit (alleen in het bootmenu tonen of verbergen). */
export async function netserverToggle(diskId: string, on: boolean): Promise<void> {
  if (isDemo) { await sleep(500); const d = demoNet[diskId]; if (d) d.on = on; return; }
  return invoke("netserver_toggle", { diskId, on });
}
export async function removeOwn(diskId: string, name: string): Promise<void> {
  if (isDemo) { await sleep(400); return; }
  return invoke("remove_own", { diskId, name });
}

/** Eigen verkenner van Flashr om een ISO of IMG te kiezen (gezet door Files.tsx). */
let picker: null | (() => Promise<string[] | "native">) = null;
export const setPicker = (p: typeof picker) => { picker = p; };
export async function pickIsos(label = "Bootable files"): Promise<string[]> {
  const own = await picker?.();
  if (own && own !== "native") return own;
  if (isDemo) return ["C:\\Users\\Jij\\Downloads\\Win11_24H2_Dutch_x64.iso"];
  const { open } = await import("@tauri-apps/plugin-dialog");
  const r = await open({ multiple: true, filters: [{ name: label, extensions: ["iso", "img", "wim", "vhd", "vhdx", "efi"] }] });
  return r ? (Array.isArray(r) ? r : [r]) : [];
}

/** Vragen waar een bestand moet komen, met het venster van het systeem. In de demo een nagebootst venster (gezet door Files.tsx). */
let saver: null | ((name: string, folder: boolean) => Promise<string | null>) = null;
export const setSaver = (s: typeof saver) => { saver = s; };
export async function pickSave(name: string, ext: string): Promise<string | null> {
  if (isDemo) return saver?.(name, false) ?? null;
  const { save } = await import("@tauri-apps/plugin-dialog");
  return save({ defaultPath: name, filters: [{ name: ext.toUpperCase(), extensions: [ext] }] });
}

/** Vragen in welke map iets moet komen; `name` is wat er komt te staan. */
export async function pickFolder(name: string): Promise<string | null> {
  if (isDemo) return saver?.(name, true) ?? null;
  const { open } = await import("@tauri-apps/plugin-dialog");
  const r = await open({ directory: true });
  return typeof r === "string" ? r : null;
}
/** Datum van vandaag als 2026-12-30, voor in een bestandsnaam. */
const day = () => { const d = new Date(); return new Date(d.getTime() - d.getTimezoneOffset() * 60000).toISOString().slice(0, 10); };

export async function openLink(url: string) {
  // Alleen gewone https-links openen (links komen deels uit de online catalogus)
  try { if (new URL(url).protocol !== "https:") return; } catch { return; }
  if (isDemo) return void window.open(url, "_blank");
  const { openUrl } = await import("@tauri-apps/plugin-opener");
  await openUrl(url);
}

export type Prefetched = { dir: string; windows: string[]; skipped: string[]; failed: { id: string; reason: "failed" | "offline" | "leftout" }[] };
export type PrefetchP = { progress: number; message: string; done: number; total: number };
/** Meerdere sticks: alles één keer downloaden en controleren op de pc. */
export async function prefetch(ids: string[], windows: NonNullable<BuildRequest["windows"]>, keep: boolean, onP: (p: PrefetchP) => void): Promise<Prefetched> {
  if (isDemo) { const total = 6e9; for (let i = 1; i <= 30; i++) { await sleep(130); onP({ progress: i / 30, message: "Ubuntu 26.04.1 (1 of 1)", done: total * i / 30, total }); } return { dir: "demo", windows: windows.map((w) => w.label + ".iso"), skipped: [], failed: [] }; }
  const un = await listen<PrefetchP>("prefetch-progress", (e) => onP(e.payload));
  try { return await invoke("prefetch", { ids, windows, keep, job: "wizard" }); } finally { un(); }
}
export async function prefetchClean(): Promise<void> {
  if (isDemo) return;
  return invoke("prefetch_clean");
}
export async function startBuild(req: BuildRequest, onProgress: (p: Progress) => void): Promise<void> {
  if (isDemo) return demoBuild(req, onProgress);
  const un = await listen<Progress>("build-progress", (e) => { if (!e.payload.disk || e.payload.disk === req.diskId) onProgress(e.payload); });
  try {
    await invoke("start_build", { req });
  } finally {
    un();
  }
}

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

export type WinLangs = { session: string; langs: { id: string; language: string; label: string }[] };
/** Talen van de nieuwste Windows-ISO, rechtstreeks bij Microsoft. */
export async function winLanguages(product: string): Promise<WinLangs> {
  if (isDemo) { await sleep(700); return { session: "demo", langs: ["Arabic", "Dutch", "English", "English International", "French", "German", "Italian", "Spanish", "Turkish"].map((l, i) => ({ id: String(i), language: l, label: l })) }; }
  return invoke("win_languages", { product });
}
/** Downloadt de Windows-ISO van Microsoft naar de cache; geeft het pad terug. */
/** Grootte van elk eigen bestand op de stick. */
export async function ownSizes(diskId: string): Promise<Record<string, number>> {
  if (isDemo) return Object.fromEntries((await ownFiles(diskId)).map((f) => [f, 7_800_000_000]));
  return invoke("own_sizes", { diskId });
}
const demoWinIso: Record<string, string[]> = {};
export async function ownFiles(diskId: string): Promise<string[]> {
  if (isDemo) return [...(diskId === "3" && !demoWiped.has("3") ? ["Windows11_Client_x64_nl-nl_26300.9457.iso"] : []), ...(demoWinIso[diskId] ?? [])];
  return invoke("own_files", { diskId });
}
export async function winDownload(diskId: string, product: string, session: string, sku: string, onP: (p: number) => void, toLibrary = false): Promise<string> {
  if (isDemo) { demoStop.delete("catalog"); for (let i = 1; i <= 20; i++) { await sleep(250); if (demoStop.has("catalog")) throw new Error("Stopped by you."); onP(i / 20); }
    if (toLibrary) { const file = product === "win11" ? "Win11_26H2_Dutch_x64.iso" : "Win10_22H2_Dutch_x64.iso"; demoLibrary.push({ id: product, file, path: file, sizeBytes: 7_800_000_000 }); }
    else (demoWinIso[diskId] ??= []).push(product === "win11" ? "Win11_25H2_Dutch_x64.iso" : "Win10_22H2_Dutch_x64.iso");
    return product === "win11" ? "Win11_25H2_Dutch_x64.iso" : "Win10_22H2_Dutch_x64.iso"; }
  const un = await listen<{ done: number; total: number }>("win-progress", (e) => onP(e.payload.done / Math.max(1, e.payload.total)));
  try { return await invoke("win_download", { diskId, product, session, sku, toLibrary, job: "catalog" }); } finally { un(); }
}

/** Eigen ISO op een stick zetten en teruglezen. */
export async function addIso(diskId: string, path: string, onP: (p: number) => void): Promise<void> {
  if (isDemo) { for (let i = 1; i <= 20; i++) { await sleep(180); onP(i / 20); } (demoWinIso[diskId] ??= []).push(baseOf(path)); return; }
  let bad = "";
  await startBuild({ diskId, itemIds: [], customIsos: [path], mode: "update", gpt: false, secureBoot: true, filesystem: "exfat", reserveMb: 0, job: "files" }, (p) => { if (p.step === "miscopied") bad = p.message; else onP(p.progress); });
  if (bad) throw new Error(`Not copied correctly: ${bad}`);
}

/** Geannuleerd in de demo: een taak ("catalog") of één systeem daaruit ("catalog/mint"). */
const demoStop = new Set<string>();
export const demoStopped = (job: Job, reset = false) => reset ? (demoStop.delete(job), false) : demoStop.has(job);
async function demoBuild(req: BuildRequest, on: (p: Progress) => void) {
  demoWiped.delete(req.diskId);
  [...demoStop].filter((k) => k.split("/")[0] === req.job).forEach((k) => demoStop.delete(k)); const before = new Set(demoInstalled[req.diskId] ?? []);
  (demoInstalled[req.diskId] ??= new Set());
  if (req.cloneFrom) demoInstalled[req.cloneFrom]?.forEach((id) => demoInstalled[req.diskId].add(id));
  if (req.mode !== "update") demoInstalled[req.diskId] = new Set([...(req.cloneFrom ? demoInstalled[req.cloneFrom] ?? [] : []), ...req.itemIds]);
  req.itemIds.forEach((id) => demoInstalled[req.diskId].add(id));
  const run = async (step: string, msg: string, ms: number) => {
    for (let i = 0; i <= 20; i++) {
      if (demoStop.has(req.job)) { demoInstalled[req.diskId] = before; throw new Error("Stopped by you"); }
      on({ step, state: "running", progress: i / 20, message: msg });
      await sleep(ms / 20);
    }
    on({ step, state: "done", progress: 1, message: msg });
  };
  if (req.mode !== "update") {
    await run("engine", "Flashr Core ophalen", 1200);
    await run("prepare", req.mode === "keep" ? "Flashr installeren zonder te wissen" : "Stick wissen en indelen", 2000);
  } else {
    on({ step: "engine", state: "skipped", progress: 1, message: "Bestaande stick wordt aangevuld" });
    on({ step: "prepare", state: "skipped", progress: 1, message: "Niet gewist" });
  }
  await run("theme", "Flashr-bootmenu en thema plaatsen", 700);
  if (req.itemIds.length || req.cloneFrom) await run("downloads", "Ubuntu Desktop 24.04 (1 of 1) · demo", 4000);
  else on({ step: "downloads", state: "skipped", progress: 1, message: "Niets gekozen" });
  if (req.customIsos.length) await run("custom", "Copying Win11.iso", 1500);
  else on({ step: "custom", state: "skipped", progress: 1, message: "Geen eigen bestanden" });
  const out = req.itemIds.filter((id) => demoStop.has(`${req.job}/${id}`));
  out.forEach((id) => demoInstalled[req.diskId].delete(id));
  if (out.length) on({ step: "leftout", state: "done", progress: 1, message: lastCatalog?.items.filter((i) => out.includes(i.id)).map((i) => i.name).join(", ") ?? "" });
  await run("finish", "Menu bijwerken", 500);
}

export async function windowAction(action: "min" | "max" | "close") {
  if (isDemo) return;
  const { getCurrentWindow } = await import("@tauri-apps/api/window");
  const w = getCurrentWindow();
  if (action === "min") await w.minimize();
  else if (action === "max") await w.toggleMaximize();
  else await w.close();
}

/** Het opstartscherm is klaar: het hoofdvenster mag openklappen. */
export function onSplashOpen(f: () => void): () => void {
  if (isDemo) return () => {};
  const un = listen("splash-open", f);
  return () => { un.then((u) => u()).catch(() => {}); };
}
export async function splashDone() {
  if (isDemo) return;
  await emit("splash-open").catch(() => {});
  await invoke("splash_done");
}

export async function outdatedItems(diskId: string): Promise<Outdated[]> {
  if (isDemo) return demoOutdated[diskId] ?? [];
  return invoke("outdated_items", { diskId });
}

export type StickStatus = { engine: string | null; engineLatest: string; theme: string | null; themeLatest: string; style?: BootStyle };
/** Uiterlijk van het bootmenu. */
export const LOOKS = ["light", "dark"] as const;
export type BootStyle = (typeof LOOKS)[number];
const demoStatus: Record<string, StickStatus> = { "3": { engine: "1.1.18", engineLatest: "1.1.19", theme: "3", themeLatest: "4" }, "4": { engine: "1.1.19", engineLatest: "1.1.19", theme: "4", themeLatest: "4" } };
export async function stickStatus(diskId: string): Promise<StickStatus> {
  if (isDemo) return demoStatus[diskId] ?? { engine: null, engineLatest: "1.1.19", theme: null, themeLatest: "4" };
  return invoke("stick_status", { diskId });
}
/** Nieuwste motor en thema op de stick, zonder bestanden te wissen. */
export async function updateStick(diskId: string, style?: BootStyle): Promise<void> {
  if (isDemo) { await sleep(2500); const s = demoStatus[diskId] ?? (demoStatus[diskId] = { engine: "1.1.19", engineLatest: "1.1.19", theme: "4", themeLatest: "4" }); s.engine = s.engineLatest; s.theme = s.themeLatest; if (style) s.style = style; return; }
  return invoke("update_stick", { diskId, style: style ?? null });
}
export const stickNeedsUpdate = (s: StickStatus | null) => !!s && (s.engine !== s.engineLatest || s.theme !== s.themeLatest);

export async function removeOld(diskId: string, itemId: string): Promise<void> {
  if (isDemo) { demoOutdated[diskId] = (demoOutdated[diskId] ?? []).filter((o) => o.id !== itemId); return; }
  return invoke("remove_old", { diskId, itemId });
}

let demoCancel = false;
export async function speedTest(diskId: string, onP: (p: number) => void = () => {}): Promise<SpeedResult> {
  if (isDemo) {
    demoCancel = false;
    for (let i = 0; i <= 20; i++) { if (demoCancel) throw "cancelled"; onP(i / 20); await sleep(220); }
    return diskId === "4" ? { writeMbps: 9.4, readMbps: 31.2, dataOk: true } : { writeMbps: 48.6, readMbps: 142.3, dataOk: true };
  }
  const un = await listen<{ step: string; progress: number }>("check-progress", (e) => { if (e.payload.step === "speed") onP(e.payload.progress); });
  try { return await invoke("speed_test", { diskId }); } finally { un(); }
}

/** Annuleren: deze taak netjes stoppen, of met `item` alleen dat systeem (halve bestanden worden opgeruimd). */
export async function cancelDownloads(job: Job, item?: string) {
  if (isDemo) { demoStop.add(item ? `${job}/${item}` : job); return; }
  return invoke("cancel_downloads", { job, item: item ?? null });
}
/** Stopt een lopende snelheidstest of bestandscontrole. */
export async function cancelCheck() {
  if (isDemo) { demoCancel = true; return; }
  return invoke("cancel_check");
}

export async function verifyFiles(diskId: string, onFile: (name: string, p: number) => void): Promise<FileCheck[]> {
  if (isDemo) {
    demoCancel = false;
    const ids = [...(demoInstalled[diskId] ?? [])];
    for (let i = 0; i < ids.length * 10; i++) { if (demoCancel) throw "cancelled"; onFile(ids[Math.floor(i / 10)], i / (ids.length * 10)); await sleep(250); }
    return ids.map((id) => ({ name: id, ok: true }));
  }
  const un = await listen<{ step: string; message: string; progress: number }>("check-progress", (e) => { if (e.payload.step === "files") onFile(e.payload.message, e.payload.progress); });
  try { return await invoke("verify_files", { diskId }); } finally { un(); }
}

/** Bestanden die in het venster worden gesleept (alleen in de echte app; de demo gebruikt HTML-drop). */
export async function onFileDrop(cb: (e: { type: "over" | "drop" | "leave"; paths: string[] }) => void): Promise<() => void> {
  if (isDemo) {
    const over = (e: DragEvent) => { e.preventDefault(); cb({ type: "over", paths: [] }); };
    const leave = (e: DragEvent) => { if (!e.relatedTarget) cb({ type: "leave", paths: [] }); };
    const drop = (e: DragEvent) => { e.preventDefault(); cb({ type: "drop", paths: [...(e.dataTransfer?.files ?? [])].map((f) => "C:\\Users\\Jij\\Downloads\\" + f.name) }); };
    window.addEventListener("dragover", over); window.addEventListener("dragleave", leave); window.addEventListener("drop", drop);
    return () => { window.removeEventListener("dragover", over); window.removeEventListener("dragleave", leave); window.removeEventListener("drop", drop); };
  }
  const { getCurrentWebview } = await import("@tauri-apps/api/webview");
  return getCurrentWebview().onDragDropEvent((e) => {
    const p = e.payload;
    if (p.type === "enter" || p.type === "over") cb({ type: "over", paths: [] });
    else if (p.type === "drop") cb({ type: "drop", paths: p.paths });
    else cb({ type: "leave", paths: [] });
  });
}

export type Smart = { supported: boolean; temperature?: number | null; wear?: number | null; readErrors?: number | null; writeErrors?: number | null; powerOnHours?: number | null };
export type LibraryFile = { id: string | null; file: string; path: string; sizeBytes: number };

export async function smartInfo(diskId: string): Promise<Smart> {
  if (isDemo) { await sleep(700); return diskId === "3" ? { supported: true, temperature: 34, wear: 6, readErrors: 0, writeErrors: 0, powerOnHours: 412 } : { supported: false }; }
  return invoke("smart_info", { diskId });
}

export async function wipeDisk(diskId: string, filesystem: string, label: string, gpt: boolean, passes = 0, onP: (pass: number, p: number) => void = () => {}): Promise<void> {
  if (isDemo) {
    for (let pass = 1; pass <= passes; pass++) for (let i = 0; i <= 20; i++) { onP(pass, i / 20); await sleep(90); }
    await sleep(1200); demoInstalled[diskId] = new Set(); demoWiped.add(diskId); return;
  }
  const un = await listen<{ pass: number; progress: number }>("wipe-progress", (e) => onP(e.payload.pass, e.payload.progress));
  try { return await invoke("wipe_disk", { diskId, filesystem, label, gpt, passes }); } finally { un(); }
}

/** Tekst opslaan op een plek naar keuze; null = geannuleerd. */
export async function saveReport(name: string, content: string): Promise<string | null> {
  const path = await pickSave(`${name}.txt`, "txt");
  return path && !isDemo ? invoke("save_report", { path, content }) : path;
}
export async function openPath(path: string) {
  if (isDemo) return;
  const { revealItemInDir } = await import("@tauri-apps/plugin-opener");
  await revealItemInDir(path);
}

/** Stickset (.flashr): lezen, opslaan op een plek naar keuze, en het bestand waarmee Flashr is gestart. */
export const setRead = (path: string) => invoke<string>("set_read", { path });
export const setSave = (path: string, ext: string, data: number[]) => invoke<string>("set_save", { path, ext, data });
export const setStarted = async () => isDemo ? null : invoke<string | null>("set_started");
export const fsImage = (path: string) => invoke<ArrayBuffer>("fs_image", { path, max: 1600 });

const demoLibrary: LibraryFile[] = [
  { id: "debian", file: "debian-13.8.0-amd64-netinst.iso", path: "debian-13.8.0-amd64-netinst.iso", sizeBytes: 800_000_000 },
];
export async function libraryList(): Promise<LibraryFile[]> {
  if (isDemo) return [...demoLibrary];
  return invoke("library_list");
}
/** Vooruit downloaden naar de offline map. */
export async function libraryFetch(ids: string[], onP: (p: number, msg?: string) => void, job: Job = "catalog"): Promise<void> {
  if (isDemo) { for (let i = 1; i <= 16; i++) { await sleep(200); onP(i / 16); } ids.forEach((id) => demoLibrary.push({ id, file: id + ".iso", path: id + ".iso", sizeBytes: 2_000_000_000 })); return; }
  const un = await listen<{ progress: number; message: string }>("lib-progress", (e) => onP(e.payload.progress, e.payload.message));
  try { await invoke("library_fetch", { ids, job }); } finally { un(); }
}
/** Eigen Windows-ISO (7 of 8.1) in de offline map zetten. */
export async function libraryAdd(product: string, path: string, onP: (p: number) => void): Promise<void> {
  if (isDemo) { demoStop.delete("catalog"); for (let i = 1; i <= 16; i++) { await sleep(200); if (demoStop.has("catalog")) throw new Error("Stopped by you."); onP(i / 16); } const file = product + "_own.iso"; demoLibrary.push({ id: product, file, path: file, sizeBytes: 3_200_000_000 }); return; }
  const un = await listen<{ done: number; total: number }>("win-progress", (e) => onP(e.payload.done / Math.max(1, e.payload.total)));
  try { await invoke("library_add", { product, path, job: "catalog" }); } finally { un(); }
}
export async function libraryRemove(file: string): Promise<void> {
  if (isDemo) { const i = demoLibrary.findIndex((f) => f.file === file); if (i >= 0) demoLibrary.splice(i, 1); return; }
  return invoke("library_remove", { file });
}

const demoPw: Record<string, string> = {};
export async function setPassword(diskId: string, password: string | null): Promise<void> {
  if (isDemo) { await sleep(500); if (password) demoPw[diskId] = password; else delete demoPw[diskId]; return; }
  return invoke("set_password", { diskId, password });
}
export async function hasPassword(diskId: string): Promise<boolean> {
  if (isDemo) return !!demoPw[diskId];
  return invoke("has_password", { diskId });
}

export type Entry = { name: string; isDir: boolean; size: number };
export async function diskContents(diskId: string): Promise<Entry[]> {
  if (isDemo) {
    await sleep(300);
    if (diskId === "2") return [{ name: "Foto's vakantie", isDir: true, size: 0 }, { name: "Offerte_2026.pdf", isDir: false, size: 2_400_000 }, { name: "backup-laptop.zip", isDir: false, size: 3_100_000_000 }];
    return [{ name: "eigen", isDir: true, size: 0 }, { name: "flashr", isDir: true, size: 0 }, { name: "ventoy", isDir: true, size: 0 }];
  }
  return invoke("disk_contents", { diskId });
}
export type Junk = { name: string; size: number; kind: "old" | "partial" };
const demoJunk: Record<string, Junk[]> = { "4": [{ name: "clonezilla-live-3.2.2-15-amd64.iso", size: 498_000_000, kind: "old" }, { name: "systemrescue-13.03-amd64.iso.part", size: 212_000_000, kind: "partial" }] };
export async function stickJunk(diskId: string): Promise<Junk[]> {
  if (isDemo) { await sleep(500); return demoJunk[diskId] ?? []; }
  return invoke("stick_junk", { diskId });
}
export async function stickClean(diskId: string, names: string[]): Promise<number> {
  if (isDemo) { await sleep(900); const l = demoJunk[diskId] ?? []; const freed = l.filter((j) => names.includes(j.name)).reduce((a, j) => a + j.size, 0); demoJunk[diskId] = l.filter((j) => !names.includes(j.name)); return freed; }
  return invoke("stick_clean", { diskId, names });
}
export type PcUsage = { cache: number; library: number; partial: number };
const demoPc: PcUsage = { cache: 48_000_000, library: 0, partial: 131_000_000 };
export async function pcUsage(): Promise<PcUsage> {
  if (isDemo) { await sleep(300); return { ...demoPc, library: demoLibrary.reduce((a, f) => a + f.sizeBytes, 0) }; }
  return invoke("pc_usage");
}
export async function pcClean(what: "cache" | "library" | "partial"): Promise<void> {
  if (isDemo) { await sleep(700); if (what === "library") demoLibrary.length = 0; else if (what === "cache") demoPc.cache = 0; else demoPc.partial = 0; return; }
  return invoke("pc_clean", { what });
}
export async function ejectDisk(diskId: string): Promise<void> {
  if (isDemo) { await sleep(900); return; }
  return invoke("eject_disk", { diskId });
}
export async function checkPassword(diskId: string, password: string): Promise<boolean> {
  if (isDemo) { await sleep(400); return !demoPw[diskId] || demoPw[diskId] === password; }
  return invoke("check_password", { diskId, password });
}

/* Logboek: wat er op welke stick is gezet, bewaard op deze pc. */
export type LogEntry = { at: number; stick: string; action: "make" | "add" | "remove" | "update" | "clone" | "wipe" | "files" | "check" | "password" | "persistence" | "netserver" | "winsetup"; detail: string; bytes?: number; health?: unknown };
export function readLog(): LogEntry[] {
  try {
    const raw = localStorage.getItem("flashr-log");
    if (raw === null && isDemo) return demoLog();
    return JSON.parse(raw ?? "[]");
  } catch { return []; }
}
// Voorbeeldgeschiedenis voor de demo, zodat het dashboard iets laat zien
function demoLog(): LogEntry[] {
  const d = (days: number) => Date.now() - days * 86_400_000 - 3_600_000;
  return [
    { at: d(0), stick: "Kingston DataTraveler", action: "add", detail: "GParted Live 1.8.1", bytes: 640_000_000 },
    { at: d(1), stick: "Generic Flash Disk", action: "check", detail: "" },
    { at: d(1), stick: "Generic Flash Disk", action: "make", detail: "Clonezilla Live 3.3.5, SystemRescue 13.03", bytes: 1_900_000_000 },
    { at: d(2), stick: "SanDisk Ultra USB 3.0", action: "wipe", detail: "EXFAT · USB" },
    { at: d(3), stick: "Kingston DataTraveler", action: "make", detail: "Ubuntu Desktop 24.04.5, GParted Live 1.8.1", bytes: 6_400_000_000 },
    { at: d(3), stick: "Kingston DataTraveler", action: "clone", detail: "Generic Flash Disk", bytes: 6_400_000_000 },
    { at: d(5), stick: "Generic Flash Disk", action: "password", detail: "on" },
    { at: d(6), stick: "Generic Flash Disk", action: "make", detail: "Ubuntu Desktop 24.04.5", bytes: 6_100_000_000 },
  ];
}
export function clearLog() {
  try { localStorage.setItem("flashr-log", "[]"); } catch { /* geen opslag */ }
  window.dispatchEvent(new Event("flashr-log"));
}
export function removeLog(at: number) {
  try { localStorage.setItem("flashr-log", JSON.stringify(readLog().filter((e) => e.at !== at))); } catch { /* geen opslag */ }
  window.dispatchEvent(new Event("flashr-log"));
}
export function addLog(e: Omit<LogEntry, "at">) {
  const list = [{ ...e, at: Date.now() }, ...readLog()].slice(0, 300);
  try { localStorage.setItem("flashr-log", JSON.stringify(list)); } catch { /* geen opslag */ }
  window.dispatchEvent(new Event("flashr-log"));
}

/** Start de stick in een virtuele pc. Geeft "QEMU_MISSING" terug als QEMU niet gevonden is. */
export async function testBoot(diskId: string): Promise<void> {
  if (isDemo) { await sleep(800); throw "DEMO"; }
  return invoke("test_boot", { diskId });
}

/** Installeert QEMU via winget (Windows) of de pakketbeheerder (Linux). */
export async function installQemu(): Promise<void> {
  if (isDemo) { await sleep(1500); return; }
  return invoke("install_qemu");
}

let demoLibDir = "C:\\Users\\Jij\\AppData\\Roaming\\com.compassbytes.flashr\\library";
export async function libraryLocation(): Promise<string> {
  if (isDemo) return demoLibDir;
  return invoke("library_location");
}
/** Kies een eigen map (ook een gesynchroniseerde cloudmap). null = standaardmap. */
export async function pickLibraryLocation(reset = false): Promise<string | null> {
  if (isDemo) { demoLibDir = reset ? "C:\\Users\\Jij\\AppData\\Roaming\\com.compassbytes.flashr\\library" : "C:\\Users\\Jij\\OneDrive\\Flashr"; return demoLibDir; }
  let dir: string | null = null;
  if (!reset) {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const r = await open({ directory: true });
    if (!r || Array.isArray(r)) return null;
    dir = r;
  }
  return invoke("set_library_location", { dir });
}

// ---- App- en catalogus-updates (bij het opstartscherm) ----
export interface AppUpdate { version: string; notes: string; url: string; sha256: string; file: string; portable: boolean; page: string; auto?: boolean; notesI18n?: Record<string, string[]> }
export interface StartupResult { catalog: "updated" | "same" | "offline" | "off"; update: AppUpdate | null; checked: boolean; blocked: string | null }

export async function startupCheck(): Promise<StartupResult> {
  if (isDemo) { await sleep(1200); return { catalog: "same", update: null, checked: true, blocked: null }; }
  return invoke<StartupResult>("startup_check");
}

/** Automatisch op updates controleren bij het opstarten (standaard aan). */
let demoAutoUpd = true;
export async function autoUpdate(): Promise<boolean> { return isDemo ? demoAutoUpd : invoke("auto_update"); }
export async function setAutoUpdate(on: boolean): Promise<void> {
  if (isDemo) { demoAutoUpd = on; return; }
  return invoke("set_auto_update", { on });
}
export async function checkUpdates(): Promise<StartupResult> {
  if (isDemo) { await sleep(900); return { catalog: "same", update: null, checked: true, blocked: null }; }
  return invoke<StartupResult>("check_updates");
}

/** Het opstartscherm kon de update niet doen (overgeslagen of mislukt): het hoofdvenster biedt hem later nog aan. */
export function updateLater(u: AppUpdate) { if (!isDemo) emit("update-later", u).catch(() => {}); }
export function onUpdateLater(cb: (u: AppUpdate) => void): () => void {
  if (isDemo) return () => {};
  let off: (() => void) | null = null; let dead = false;
  listen<AppUpdate>("update-later", (e) => cb(e.payload)).then((u) => { if (dead) u(); else off = u; });
  return () => { dead = true; off?.(); };
}
export async function pendingUpdate(): Promise<AppUpdate | null> {
  if (isDemo) return null;
  return invoke<AppUpdate | null>("pending_update");
}

/** Staat Smart App Control van Windows 11 aan? Dan start een nieuwe Flashr niet en werken we niet bij. */
export async function smartAppControl(): Promise<boolean> { return isDemo ? false : invoke<boolean>("smart_app_control"); }

/** Downloadt de nieuwe versie (https + sha256 uit de ondertekende version.json) en start de installatie. */
export async function installUpdate(onP: (f: number) => void, onNote?: (n: string) => void): Promise<string> {
  const un = await listen<number>("app-update", (e) => onP(e.payload));
  const un2 = await listen<string>("app-update-note", (e) => onNote?.(e.payload));
  try { return await invoke<string>("install_update"); } finally { un(); un2(); }
}

// ---- Echte-capaciteitstest (nepsticks en defecte cellen) ----
export type CapResult = { testedBytes: number; okBytes: number; badBytes: number; writeError: string | null; firstBadGb: number | null; cancelled: boolean };
export async function capacityTest(diskId: string, onP: (phase: "write" | "read", p: number) => void): Promise<CapResult> {
  if (isDemo) {
    demoCancel = false;
    for (let i = 0; i <= 40; i++) { if (demoCancel) throw "cancelled"; onP(i < 20 ? "write" : "read", (i % 20) / 20); await sleep(150); }
    const G = 1e9;
    return diskId === "4"
      ? { testedBytes: 13 * G, okBytes: 3.9 * G, badBytes: 9.1 * G, writeError: null, firstBadGb: 3.9, cancelled: false }
      : { testedBytes: 30 * G, okBytes: 30 * G, badBytes: 0, writeError: null, firstBadGb: null, cancelled: false };
  }
  const un = await listen<{ step: string; phase: "write" | "read"; progress: number }>("check-progress", (e) => { if (e.payload.step === "cap") onP(e.payload.phase, e.payload.progress); });
  try { return await invoke("capacity_test", { diskId }); } finally { un(); }
}

// ---- Slimme herkenning van eigen ISO/IMG ----
export type ImageInfo = { kind: "iso" | "img" | "unknown"; label: string | null; name: string | null; version: string | null; bios: boolean; uefi: boolean; bootable: boolean; sizeBytes: number };
export async function inspectImage(path: string): Promise<ImageInfo> {
  if (isDemo) {
    await sleep(300);
    const f = path.toLowerCase();
    const known: [string, string][] = [["ubuntu", "Ubuntu"], ["fedora", "Fedora"], ["mint", "Linux Mint"], ["debian", "Debian"], ["win11", "Windows 11"], ["win10", "Windows 10"], ["memtest", "Memtest86+"]];
    const name = known.find(([k]) => f.includes(k))?.[1] ?? null;
    const version = f.match(/(\d+\.\d+(?:\.\d+)?)/)?.[1] ?? null;
    const iso = f.endsWith(".iso");
    return { kind: iso ? "iso" : f.endsWith(".img") ? "img" : "unknown", label: null, name, version, bios: iso, uefi: iso || f.endsWith(".img"), bootable: iso || f.endsWith(".img"), sizeBytes: 0 };
  }
  return invoke("inspect_image", { path });
}

export async function hashFile(path: string, algo: "md5" | "sha256" | "sha512", onP: (p: number) => void): Promise<string> {
  if (isDemo) {
    for (let i = 0; i <= 20; i++) { onP(i / 20); await sleep(80); }
    const item = lastCatalog?.items.find((x) => x.file && path.endsWith(x.file) && x.sha256);
    return item?.sha256 ?? "3f0a6c1e9d4b2a7c8e5f1d0b9a8c7e6f5d4c3b2a1908f7e6d5c4b3a291807f6e";
  }
  const un = await listen<number>("hash-progress", (e) => onP(e.payload));
  try { return await invoke("hash_file", { path, algo }); } finally { un(); }
}

/* ---------- FlashrNet-pagina: deze pc als netwerkserver ---------- */
export interface NbOffer { key: string; name: string; folder: string; present: boolean; size: number; windows: boolean; source: string }
export interface NbItem { key: string; name: string; folder: string; status: string; pct: number; temp: boolean; size: number }
/** `id` = MAC-adres (of IP als dat onbekend is), `total` = zoveel laadt hij ongeveer (0 = onbekend). */
export interface NbClient { id: string; ip: string; mac: string; bios: boolean; key: string; name: string; state: "menu" | "get" | "load" | "done" | "stuck"; bytes: number; total: number; file: string; ago: number }
export interface NbState { running: boolean; starting: boolean; ip: string; port: number; error: string | null; items: NbItem[]; clients: NbClient[]; log: NbLog[]; requests: number; notes: NbNote[]; pending: { id: string; ip: string }[]; onceDone: string[]; since: number; stopAt: number; seats?: Seat[]; dhcp?: string; fwBlocked?: string; /** Merk, model en serienummer per pc, zolang de server aanstaat. */ hw: Record<string, NbHw> }
export interface NbHw { maker: string; model: string; serial: string; /** Heeft de pc zijn hash voor Autopilot al gestuurd? */ hash: boolean }
export interface NbLog { at: number; msg: string }
export interface NbNote { kind: "boot" | "dl" | "stuck" | "new"; id: string; ip: string; name: string; at: number }
export interface NbSession { id?: string; ip: string; name: string; start: number; secs: number; bytes: number; result: string }
export interface NbNotify { boot: boolean; dl: boolean; stuck: boolean }
export interface NbIface { name: string; ip: string; /** Kabel zonder router: Flashr deelt zelf adressen uit. */ direct?: boolean; up?: boolean }
export interface NbStart { ip: string; iface: string | null; direct: boolean; port: number; keys: string[] | null; defaultKey: string | null; timeout: number; macs: string[]; firewall: boolean; diskId: string | null; whole: boolean; offline: boolean; notify: NbNotify; win: NbWin[]; menu: NbMenu; stopAfter: number }
export interface NbMenu { favs: string[]; pin: string; banner: string; paused: boolean; autos: Record<string, string>; styles: Record<string, string>; look: string; once: Record<string, string>; approve: boolean; known: string[]; blocked: string[]; locks: string[]; limit: number; internet: boolean; updates: boolean; client: boolean }
export interface NbHealth { free: number | null; portFree: boolean; cache: string; library: number; temp: number }
export interface NbWin { product: "win10" | "win11"; lang: string }

const GBy = 1_073_741_824;
/** Demo: dezelfde catalogus als de app, plus een eigen Windows-ISO in de offline map. */
const DEMO_PRESENT = ["ubuntu-desktop", "gparted"];
const demoOffers = (): NbOffer[] => {
  const items = (lastCatalog?.items ?? []).filter((i) => i.manual === undefined && i.file.toLowerCase().endsWith(".iso"));
  const lib = (id: string) => demoLibrary.some((f) => f.id === id) || DEMO_PRESENT.includes(id);
  const list: NbOffer[] = items.map((i) => ({ key: i.id, name: i.version && !i.name.includes(i.version) ? `${i.name} ${i.version}` : i.name,
    folder: i.group === "Windows" || i.id === "hirens" ? "Windows" : i.group === "Server & NAS" ? "Server" : i.group === "Tools" ? "Tools" : "Linux",
    present: lib(i.id), size: i.sizeBytes, windows: i.group === "Windows" && i.id !== "hirens", source: lib(i.id) ? "offline" : "catalog" }));
  const win = demoWin.map((w) => ({ key: `win:${w.product}:${w.lang}`, name: `${w.product === "win10" ? "Windows 10" : "Windows 11"} · ${w.lang}`, folder: "Windows",
    present: w.product === "win11" && w.lang === "Dutch", size: 6.5 * GBy, windows: true, source: w.product === "win11" && w.lang === "Dutch" ? "offline" : "microsoft" }));
  return [...win, ...list];
};
let demoWin: NbWin[] = [];
let demoNb: { t0: number; st: NbState; offline: boolean; pick: { n: number; t: number } | null; menu: NbMenu } | null = null;
/** Demo: huidige beheeropties (pauze, vaste keuzes, toegangscode...). */
export const demoMenu = (): NbMenu | null => demoNb?.menu ?? null;
/** Demo: de "andere pc" kiest een item uit het netwerkmenu. */
const demoHw: Record<string, NbHw> = Object.fromEntries([["00:d8:61:9e:22:b1", "MSI", "PRO DP21"], ["a4:bb:6d:11:c0:3f", "Dell", "Latitude 5450"], ["f4:4d:30:7b:05:12", "Lenovo", "ThinkBook 14 G7"], ["f4:4d:30:7b:05:19", "Lenovo", "ThinkBook 14 G7"], ["00:1f:16:aa:90:4c", "HP", "EliteDesk 800"], ["d8:bb:c1:3e:77:08", "MSI", "Modern 14"], ["3c:52:82:4a:10:7e", "HP", "EliteBook 840"]].map(([id, maker, model], i) => [id, { maker, model, serial: `DEMO-000${i + 1}`, hash: i % 2 === 0 }]));
const logLine = (msg: string): NbLog => ({ at: Math.floor(Date.now() / 1000), msg });
export function nbDemoPick(n: number) {
  const d = demoNb; if (!d || !d.st.running) return;
  d.pick = { n, t: Date.now() };
  const i = d.st.items[n];
  d.st.log.push(logLine(i.status === "missing" ? `192.168.1.63 asks for ${i.name}: downloading it first` : `192.168.1.63 starts ${i.name}`));
  if (i.status === "missing") { i.status = "down"; i.pct = 0; i.temp = !d.offline; }
}
const demoStats: NbSession[] = [
  { ip: "192.168.1.41", name: "GParted Live 1.8.1-6", start: Date.now() / 1000 - 86400 * 2, secs: 48, bytes: 640e6, result: "started" },
  { ip: "192.168.1.52", name: "Win11 24H2 Dutch x64", start: Date.now() / 1000 - 86400, secs: 95, bytes: 690e6, result: "started" },
  { ip: "192.168.1.57", name: "Ubuntu Desktop 26.04.1 LTS", start: Date.now() / 1000 - 3600 * 5, secs: 0, bytes: 310e6, result: "stuck" },
];
/** Demo: pc's die vanzelf meedoen. */
const DEMO_PCS: { ip: string; mac: string; bios?: boolean; at: number; want: string; mbs: number; stuck?: number; t0?: number }[] = [
  { ip: "192.168.1.41", mac: "00:d8:61:9e:22:b1", bios: true, at: 2.5, want: "GParted", mbs: 32 },
  { ip: "192.168.1.52", mac: "a4:bb:6d:11:c0:3f", at: 5, want: "Windows 11", mbs: 58 },
  { ip: "192.168.1.57", mac: "f4:4d:30:7b:05:12", at: 7, want: "Ubuntu Desktop", mbs: 66 },
  { ip: "192.168.1.58", mac: "f4:4d:30:7b:05:19", at: 9, want: "Ubuntu Desktop", mbs: 41 },
  { ip: "192.168.1.60", mac: "00:1f:16:aa:90:4c", bios: true, at: 12, want: "Ubuntu Desktop", mbs: 24, stuck: .06 },
  { ip: "192.168.1.66", mac: "d8:bb:c1:3e:77:08", at: 15, want: "GParted", mbs: 30 },
];
export const demoNames: Record<string, string> = isDemo ? { "00:d8:61:9e:22:b1": "Bench 1", "a4:bb:6d:11:c0:3f": "Front desk", "f4:4d:30:7b:05:12": "Room 2, PC 1", "f4:4d:30:7b:05:19": "Room 2, PC 2", "00:1f:16:aa:90:4c": "Old laptop", "3c:52:82:4a:10:7e": "Test PC" } : {};
export const demoGroups: Record<string, string> = isDemo ? { "f4:4d:30:7b:05:12": "Room 2", "f4:4d:30:7b:05:19": "Room 2", "00:d8:61:9e:22:b1": "Workshop", "00:1f:16:aa:90:4c": "Workshop", "3c:52:82:4a:10:7e": "Workshop" } : {};
let demoLast = 0;
export const DEMO_ME = "3c:52:82:4a:10:7e";
const demoNoted = new Set<string>();
function demoNote(s: NbState, kind: NbNote["kind"], id: string, ip: string, name: string, secs: number, bytes: number) {
  const k = kind + id + name; if (demoNoted.has(k)) return; demoNoted.add(k);
  s.notes.push({ kind, id, ip, name, at: Date.now() / 1000 });
  if (kind === "boot" || kind === "stuck") demoStats.push({ id, ip, name, start: Date.now() / 1000 - secs, secs, bytes, result: kind === "boot" ? "started" : "stuck" });
}
function demoTick() {
  const d = demoNb; if (!d) return;
  const s = d.st; const t = (Date.now() - d.t0) / 1000;
  if (s.running && s.stopAt && Date.now() / 1000 >= s.stopAt) { s.stopAt = 0; s.log.push(logLine("Stopped automatically (timer)")); nbStop(); return; }
  const say = (m: string) => { if (!s.log.some((l) => l.msg === m)) s.log.push(logLine(m)); };
  if (t > 1.5 && s.starting) { s.starting = false; s.running = true; say(`Server started on ${s.ip}:${s.port}`); }
  if (!s.running) return;
  s.items.forEach((i) => { if (i.status === "checking" && !i.temp && t > 2.5 && i.pct === 0) { i.status = i.folder === "Windows" ? "windows" : "linux"; say(`${i.name}: ready (${i.status})`); } });
  const client = (id: string, ip: string) => s.clients.find((x) => x.id === id) ?? (s.clients.push({ id, ip, mac: id, bios: false, key: "", name: "", state: "menu", bytes: 0, total: 0, file: "", ago: 0 }), s.clients[s.clients.length - 1]);
  const now = Date.now(), dt = Math.min(2, (now - (demoLast || now)) / 1000), m = d.menu; demoLast = now;
  const busy = DEMO_PCS.filter((p) => s.clients.find((x) => x.id === p.mac)?.state === "load").reduce((x, p) => x + p.mbs, 0), slow = m.limit && busy > m.limit ? m.limit / busy : 1;
  s.pending = []; s.onceDone = s.onceDone.filter((id) => m.once[id]);
  for (const p of DEMO_PCS) {
    if (t < p.at || m.blocked.includes(p.mac)) continue;
    say(`PC ${p.mac} asks for FlashrNet (${p.bios ? "BIOS" : "UEFI"})`);
    if (m.approve && !m.known.includes(p.mac)) { s.pending.push({ id: p.mac, ip: p.ip }); demoNote(s, "new", p.mac, p.ip, "", 0, 0); continue; }
    if (!s.clients.some((c) => c.id === p.mac)) { s.requests++; say(`${p.ip} loaded the Flashr menu`); p.t0 = now; }
    const c = client(p.mac, p.ip); c.bios = !!p.bios;
    if (c.state === "done" || c.state === "stuck") { c.ago += dt; continue; }
    if (c.state === "menu") {
      const k = m.once[p.mac] ?? m.autos[p.mac], it = s.items.find((i) => k ? i.key === k : i.name.startsWith(p.want));
      if (!it || m.paused || now - (p.t0 ?? now) < 3500) continue;
      if (m.once[p.mac]) s.onceDone.push(p.mac);
      say(`${p.ip} starts ${it.name}`); Object.assign(c, { key: it.key, name: it.name, state: "load", total: it.size, file: "ISO" });
    }
    c.bytes = Math.min(c.total, c.bytes + p.mbs * 1e6 * dt * slow * (.88 + Math.random() * .24)); c.ago = 0;
    if (p.stuck && c.bytes > c.total * p.stuck) { c.state = "stuck"; c.file = ""; say(`${p.ip} is stuck while loading ${c.name}`); demoNote(s, "stuck", p.mac, p.ip, c.name, 0, c.bytes); }
    else if (c.bytes >= c.total) { c.state = "done"; c.file = ""; demoNote(s, "boot", p.mac, p.ip, c.name, Math.round(now / 1000 - s.since), c.total); }
  }
  const ME = "192.168.1.63";
  if (t > 4 && !m.blocked.includes(DEMO_ME)) { say(`${ME} loaded the Flashr menu`); const c = client(DEMO_ME, ME); if (!d.pick) Object.assign(c, { state: "menu", key: "", name: "", bytes: 0, file: "" }); }
  const pk = d.pick; if (!pk) return;
  const it = s.items[pk.n]; const e = (Date.now() - pk.t) / 1000;
  if (it.status === "down") {
    it.pct = Math.min(1, e / 20);
    if (e > 20) { it.status = "checking"; say(`${it.name} downloaded and checked`); demoNote(s, "dl", "", "", it.name, 0, 0); }
  } else if (it.status === "checking" && e > 22) { it.status = it.folder === "Windows" ? "windows" : "linux"; say(`${it.name}: ready (${it.status})`); say(`192.168.1.63 starts ${it.name}`); }
  const ready = ["linux", "windows", "try", "sanboot"].includes(it.status);
  if (!ready) Object.assign(client(DEMO_ME, ME), { key: it.key, name: it.name, state: "get", bytes: 0 });
  if (m.once[DEMO_ME] === it.key && !s.onceDone.includes(DEMO_ME)) s.onceDone.push(DEMO_ME);
  if (ready) {
    const st0 = (pk as { ready?: number }).ready ?? ((pk as { ready?: number }).ready = Date.now());
    const b = Math.min(it.size, ((Date.now() - st0) / 1000) * 90e6);
    Object.assign(client(DEMO_ME, "192.168.1.63"), { key: it.key, name: it.name, total: it.size, state: b >= it.size ? "done" : "load", bytes: b, file: b >= it.size ? "" : "ISO", ago: 0 });
    if (b >= it.size) demoNote(s, "boot", DEMO_ME, "192.168.1.63", it.name, Math.round(it.size / 90e6), it.size);
    if (it.temp && b >= it.size && (Date.now() - st0) / 1000 > it.size / 90e6 + 15) {
      say(`${it.name}: no PC uses it any more, temporary download removed`); it.status = "missing"; it.temp = false; it.pct = 0;
    }
  }
}
export async function nbInterfaces(): Promise<NbIface[]> {
  if (isDemo) return [{ name: "Ethernet", ip: "192.168.1.20" }, { name: "Wi-Fi", ip: "192.168.1.34" }, { name: "Ethernet 2", ip: "", direct: true, up: true }];
  return invoke("nb_interfaces");
}
export async function nbItems(diskId: string | null, whole: boolean, win: NbWin[]): Promise<NbOffer[]> {
  if (isDemo) { demoWin = win; return demoOffers().filter((o) => whole || o.present || o.key.startsWith("win:")); }
  return invoke("nb_items", { diskId, whole, win });
}
export async function nbStart(opts: NbStart): Promise<void> {
  if (isDemo) {
    demoWin = opts.win;
    const list = demoOffers().filter((o) => (opts.whole || o.present || o.key.startsWith("win:")) && (!opts.keys || opts.keys.includes(o.key)));
    demoNb = { t0: Date.now(), offline: opts.offline, pick: null, menu: opts.menu, st: { running: false, starting: true, ip: opts.direct ? "10.42.0.1" : opts.ip, dhcp: opts.direct ? "on" : "", port: opts.port, error: null, clients: [], hw: demoHw, log: [], requests: 0, notes: [], pending: [], onceDone: [], since: Date.now() / 1000 + 1.5,
      stopAt: opts.stopAfter ? Date.now() / 1000 + opts.stopAfter * 60 : 0,
      items: list.map((o) => ({ key: o.key, name: o.name, folder: o.folder, status: o.present ? "checking" : "missing", pct: 0, temp: false, size: o.size })) } };
    return;
  }
  return invoke("nb_start", { opts });
}
export async function nbStop(): Promise<void> {
  if (isDemo) { if (demoNb) { demoNb.st.running = false; demoNb.st.clients = []; demoNb.st.log.push(logLine("Server stopped")); demoNb.st.items.forEach((i) => { if (i.temp) { i.temp = false; i.status = "missing"; } }); } return; }
  return invoke("nb_stop");
}
export async function nbState(): Promise<NbState> {
  if (isDemo) { demoTick(); return demoNb ? JSON.parse(JSON.stringify(demoNb.st)) : { running: false, starting: false, ip: "", port: 0, error: null, items: [], clients: [], hw: {}, log: [], requests: 0, notes: [], pending: [], onceDone: [], since: 0, stopAt: 0 }; }
  return invoke("nb_state");
}
export async function platform(): Promise<string> {
  if (isDemo) return "windows";
  return invoke("platform");
}
export async function nbSetNotify(n: NbNotify): Promise<void> { if (isDemo) return; return invoke("nb_set_notify", { n }); }
export async function nbStats(): Promise<NbSession[]> { if (isDemo) return [...demoStats].reverse(); return invoke("nb_stats"); }
export async function nbStatsClear(): Promise<void> { if (isDemo) { demoStats.length = 0; return; } return invoke("nb_stats_clear"); }
export async function nbStatsExport(): Promise<string | null> {
  const path = await pickSave(`flashrnet-stats-${day()}.csv`, "csv"); if (!path) return null;
  if (isDemo) {
    const csv = "start;pc;system;load_seconds;megabytes;result\n" + demoStats.map((x) => `${new Date(x.start * 1000).toISOString()};${x.ip};${x.name};${x.secs};${Math.round(x.bytes / 1048576)};${x.result}`).join("\n");
    const a = document.createElement("a"); a.href = URL.createObjectURL(new Blob([csv], { type: "text/csv" })); a.download = "flashrnet-stats.csv"; a.click();
    return path;
  }
  return invoke("nb_stats_export", { path });
}
/** Tijdelijke downloads die geen pc nu gebruikt meteen weghalen. */
export async function nbClean(): Promise<void> { if (isDemo) { demoTemp = 0; return; } return invoke("nb_clean"); }
let demoTemp = 8.7e9;

export async function nbMenu(menu: NbMenu): Promise<void> {
  if (isDemo) { if (demoNb) { if (menu.paused !== demoNb.menu.paused) demoNb.st.log.push(logLine(menu.paused ? "Paused: PCs start from their own disk" : "Running again")); demoNb.menu = menu; } return; }
  return invoke("nb_menu", { menu });
}
/** Bestand voor Intune, van één pc of van alle: de Autopilot-hash, of merk, model en serienummer. De gebruiker kiest de plek; null = geannuleerd, dan is er niets opgeslagen. */
export async function nbIntune(id: string | null, hash: boolean): Promise<string | null> {
  const path = await pickSave(`${hash ? "autopilot" : "corporate-identifiers"}-${day()}.csv`, "csv");
  return path && !isDemo ? invoke("nb_intune", { id, hash, path }) : path;
}
export async function nbStopAfter(mins: number): Promise<void> {
  if (isDemo) { if (demoNb) demoNb.st.stopAt = mins ? Date.now() / 1000 + mins * 60 : 0; return; }
  return invoke("nb_stop_after", { mins });
}
export async function nbHealth(port: number): Promise<NbHealth> {
  if (isDemo) return { free: 182 * GBy, portFree: true, cache: "C:/Users/you/AppData/Local/Flashr/cache/netboot", library: 19.4e9, temp: demoTemp };
  return invoke("nb_health", { port });
}

// ---------- Deze pc: drivers en BIOS ----------
export type PcInfo = { maker: string; model: string; system: string; bios: string; biosDate: string; battery: number | null; plugged: boolean; locked: boolean };
export type PcUpdate = { id: string; name: string; title: string; version: string; now: string; bios: boolean };
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));
const DEMO_PC: PcInfo = { maker: "Lenovo", model: "ThinkPad T14 Gen 4", system: "Windows 11 Pro", bios: "1.18", biosDate: "2026-03-11", battery: 82, plugged: true, locked: true };
const DEMO_UPD: PcUpdate[] = [["Intel Wi-Fi 6E AX211", "23.60.1", "23.120.0"], ["Intel Iris Xe Graphics", "31.0.101", "32.0.101"], ["Realtek Audio", "6.0.9549", "6.0.9733"], ["Lenovo System Firmware", "1.18", "1.24"]].map(([name, now, version], i) => ({ id: String(i), name, title: name, now, version, bios: i === 3 }));
/** In de demo kun je ook zien hoe het op Linux is. */
export async function pcInfo(linux = false): Promise<PcInfo> { if (isDemo) return linux ? { ...DEMO_PC, system: "Ubuntu 24.04 LTS", locked: false } : DEMO_PC; return invoke("pc_info"); }
export async function pcUpdates(linux = false): Promise<PcUpdate[]> { if (isDemo) { await wait(1300); return DEMO_UPD.filter((u) => !linux || u.bios); } return invoke("pc_updates"); }
export async function pcInstall(id: string): Promise<{ restart: boolean }> { if (isDemo) { await wait(1100); return { restart: id === "3" }; } return invoke("pc_install", { id }); }

// ---------- Flashr-Client ----------
export type App = { id: string; name: string };
/** Een programma op een laptop. ok = nieuw genoeg, old = `newest` is er, gone = weggehaald, failed = `why`. mine = via Flashr. */
export type Has = App & { version: string; newest: string; state: "ok" | "old" | "gone" | "failed"; why: string; mine: boolean };
/** Redenen die Flashr zelf geeft, in gewone taal. */
export const whyNot = (x: { eUser: string; eThere: string; eList: string }, e: string) => e.replace("ONLY_USER", x.eUser).replace("NOT_THERE", x.eThere).replace(/NOT_LISTED|NO_INSTALLER/, x.eList);
/** idle, look, drv, app, bios, power, restart of done; bij opnieuw inspoelen wipe (nog `at` seconden), wiping of kept (`name` zegt waarom niet) */
export type ClientReport = { pc: PcInfo; step: string; at: number; of: number; name: string; next: string; failed: string[]; job: number; checked: number; apps: Has[]; about?: About };
/** Wat een laptop over zichzelf vertelt voor opnieuw inspoelen. `org` = van wie hij is, `left` = er staat nog een Autopilot-bestand op. */
export type About = { serial: string; org: string; left: boolean };
/** `stage`: leeg = nog bij de laptop, boot = nieuwe Windows wordt geïnstalleerd, ready = klaar. */
export type Again = { net: boolean; free: boolean; stage: string; pct: number };
/** Een laptop zoals FlashrNet hem ziet. `code` is leeg als hij gekoppeld is. */
export type Seat = { id: string; name: string; ip: string; code: string; pc: PcInfo; report: ClientReport | null; ago: number | null; waiting: boolean; again?: Again | null };
export type ClientView = { server: string; host: string; paired: boolean; online: boolean; code: string; help: string; report: ClientReport; apps: App[]; offer: App[] };
export const clientAccept = (id: string): Promise<void> => invoke("client_accept", { id });
export const clientSend = (ids: string[], job: { drivers: boolean; bios: boolean; apps: App[]; update: boolean }): Promise<void> => invoke("client_send", { ids, job });
export const clientAgain = (ids: string[], net: boolean, free: boolean, key: string): Promise<void> => invoke("client_again", { ids, wipe: { net, free }, key });
export const clientStop = (id: string): Promise<void> => invoke("client_stop", { id });
export const clientHelp = (id: string, code: string): Promise<void> => invoke("client_help", { id, code });
export const clientForget = (id: string): Promise<void> => invoke("client_forget", { id });
/** Vraagt elke laptop of deze apps er al op staan. */
export const clientLook = (apps: App[]): Promise<void> => isDemo ? Promise.resolve() : invoke("client_look", { apps });
export const clientOffer = (apps: App[]): Promise<void> => invoke("client_offer", { apps });
export const quickAssist = async (): Promise<void> => { if (!isDemo) await invoke("quick_assist"); };
/** In de Client zelf: de stand, en wat de gebruiker vraagt. */
export const clientDo = (what: "state" | "check" | "helped" | "keep"): Promise<ClientView> => invoke(`client_${what}`);
export const clientApp = (id: string): Promise<ClientView> => invoke("client_app", { id });
export const clientServer = (addr: string): Promise<ClientView> => invoke("client_server", { addr });
export const clientRestart = (): Promise<void> => invoke("client_restart");
/** Kant-en-klare programma's uit Flashr Deployer: alleen die kunnen naar een laptop. */
export async function readyApps(): Promise<App[]> { return (await deployLoad()).list.filter((p) => p.kind === "winget" && !p.off).map((p) => ({ id: p.id, name: p.name })); }
