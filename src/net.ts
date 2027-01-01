/** Instellingen van FlashrNet, gedeeld door de pagina en de bewaker die ook op andere pagina's doorloopt. */
import { useEffect, useState, useSyncExternalStore } from "react";
import * as api from "./api";

type PerPc = Record<string, string>;
/** Per pc: op MAC-adres, of op IP-adres als dat onbekend is (en in instellingen van voor 0.2.24). */
export type NbPrefs = { nic: string; port: number; whole: boolean; hidden: string[]; def: string | null; timeout: number; macs: string; fw: boolean; disk: string | null; notify: api.NbNotify; win: api.NbWin[];
  favs: string[]; pin: string; banner: string; paused: boolean; autos: PerPc; styles: PerPc; look: string; stopAfter: number; winSet?: boolean;
  names: PerPc; approve: boolean; known: string[]; blocked: string[]; once: PerPc; groups: string[]; groupOf: PerPc; groupDef: PerPc; limit: number; internet: boolean; updates: boolean; client: boolean; locks: string[]; autoStart: boolean;
  hours: { on: boolean; days: number[]; from: string; to: string } };
export const NB_DEF: NbPrefs = { nic: "", port: 8080, whole: true, hidden: [], def: null, timeout: 10, macs: "", fw: true, disk: null, notify: { boot: true, dl: true, stuck: true }, win: [],
  favs: [], pin: "", banner: "", paused: false, autos: {}, styles: {}, look: "light", stopAfter: 0,
  names: api.demoNames, approve: api.isDemo, known: [], blocked: [], once: {}, groups: [...new Set(Object.values(api.demoGroups))], groupOf: api.demoGroups, groupDef: {}, limit: 0, internet: false, updates: false, client: false, locks: [], autoStart: false,
  hours: { on: false, days: [0, 1, 2, 3, 4], from: "08:00", to: "17:00" } };
const WIN_LANG: PerPc = { nl: "Dutch", de: "German", fr: "French", es: "Spanish", it: "Italian", en: "English International" };
const saved = (k: string) => { try { return JSON.parse(localStorage.getItem(k) ?? "null"); } catch { return null; } };

const load = (): NbPrefs => {
  const old = saved("flashr-nb"), v: NbPrefs = { ...NB_DEF, ...old };
  if (!old?.names) v.names = saved("flashr-nb-names") ?? NB_DEF.names; // eigen plek tot 0.2.23
  // Windows 10/11 in de taal van de app staan standaard in het menu (ook bij oude instellingen zonder Windows)
  if (!v.winSet && v.win.length === 0) { let l = "en"; try { l = localStorage.getItem("flashr-lang") ?? "en"; } catch { /* geen opslag */ } const lang = WIN_LANG[l.slice(0, 2)] ?? WIN_LANG.en; v.win = [{ product: "win11", lang }, { product: "win10", lang }]; }
  if (v.look === "navy") v.look = "dark"; // navy bestond tot 0.2.5
  v.winSet = true;
  return v;
};
let now: NbPrefs | null = null;
const heard = new Set<() => void>();
export const getNet = () => now ??= load();
export const setNet = (p: Partial<NbPrefs>) => { now = { ...getNet(), ...p }; try { localStorage.setItem("flashr-nb", JSON.stringify(now)); } catch { /* geen opslag */ } heard.forEach((f) => f()); };
export const useNet = () => useSyncExternalStore((f) => { heard.add(f); return () => { heard.delete(f); }; }, getNet);

const without = (m: PerPc, id: string) => { const x = { ...m }; delete x[id]; return x; };
export const put = (m: PerPc, id: string, v: string) => v ? { ...m, [id]: v } : without(m, id);
export const forget = (id: string) => { const p = getNet(); setNet({ names: without(p.names, id), autos: without(p.autos, id), styles: without(p.styles, id), once: without(p.once, id), groupOf: without(p.groupOf, id), known: p.known.filter((x) => x !== id), blocked: p.blocked.filter((x) => x !== id) }); };

/** Buiten de openingstijden? Loopt een tijd door tot na middernacht, dan hoort de nacht bij de dag ervoor. */
export const closed = (h: NbPrefs["hours"], d = new Date()) => {
  if (!h.on) return false;
  const min = (t: string) => { const [a, b] = t.split(":").map(Number); return a * 60 + b; };
  const day = (d.getDay() + 6) % 7, m = d.getHours() * 60 + d.getMinutes(), from = min(h.from), to = min(h.to);
  if (from < to) return !(h.days.includes(day) && m >= from && m < to);
  return !(h.days.includes(day) && m >= from || h.days.includes((day + 6) % 7) && m < to);
};
/** Wat elke pc automatisch start: zijn eigen keuze, anders die van zijn groep. */
export const autosOf = (p: NbPrefs) => {
  const o: PerPc = {};
  for (const [id, g] of Object.entries(p.groupOf)) if (p.groups.includes(g) && p.groupDef[g]) o[id] = p.groupDef[g];
  return { ...o, ...p.autos };
};
export const menuOf = (p: NbPrefs): api.NbMenu => ({ favs: p.favs, pin: p.pin, banner: p.banner, paused: p.paused || closed(p.hours), autos: autosOf(p), styles: p.styles, look: p.look,
  once: p.once, approve: p.approve, known: [...new Set([...p.known, ...Object.keys(p.names)])], blocked: p.blocked, locks: p.locks, limit: p.limit, internet: p.internet, updates: p.updates, client: p.client });

export const offlineMode = () => { try { return localStorage.getItem("flashr-offline") === "1"; } catch { return false; } };
export const NO_CARD = "no-card";
export async function startNet() {
  const p = getNet();
  const nics = await api.nbInterfaces(), nic = nics.find((x) => x.name === p.nic) ?? nics[0];
  if (!nic) throw NO_CARD;
  const keys = (await api.nbItems(p.disk, p.whole, p.win)).map((o) => o.key).filter((k) => !p.hidden.includes(k));
  await api.nbStart({ ip: nic.ip, iface: nic.name, direct: !!nic.direct, port: p.port, keys, defaultKey: p.def, timeout: p.timeout, macs: p.macs.split(/[\s,;]+/).filter(Boolean), firewall: p.fw, diskId: p.disk, whole: p.whole, offline: offlineMode(), notify: p.notify, win: p.win, menu: menuOf(p), stopAfter: p.stopAfter });
}

/** Instellingen die nog op IP-adres stonden, gaan naar het MAC-adres zodra die pc zich meldt. Gebruikte eenmalige keuzes vervallen. */
function follow(st: api.NbState) {
  const p = getNet(), n: Partial<NbPrefs> = {};
  for (const c of st.clients) for (const k of ["names", "autos", "styles", "once", "groupOf"] as const) {
    const m = n[k] ?? p[k];
    if (c.mac && c.ip !== c.mac && m[c.ip] !== undefined) n[k] = { ...without(m, c.ip), [c.mac]: m[c.mac] ?? m[c.ip] };
  }
  const used = st.onceDone.filter((id) => (n.once ?? p.once)[id]);
  if (used.length) n.once = used.reduce(without, n.once ?? p.once);
  if (Object.keys(n).length) setNet(n);
}

let started = false;
/** Loopt altijd mee: geeft wijzigingen door aan de server, bewaakt de openingstijden en start de server als dat gevraagd is. */
export function NetKeeper() {
  const p = useNet(), [, tick] = useState(0);
  const menu = menuOf(p), key = JSON.stringify(menu);
  useEffect(() => { api.nbMenu(menu).catch(() => {}); }, [key]);
  useEffect(() => { const id = setInterval(() => tick((x) => x + 1), 15000); return () => clearInterval(id); }, []);
  useEffect(() => { const id = setInterval(() => { api.nbState().then((s) => { if (s.running) follow(s); }).catch(() => {}); }, 3000); return () => clearInterval(id); }, []);
  useEffect(() => { if (started || api.isDemo) return; started = true; if (getNet().autoStart) api.nbState().then((s) => { if (!s.running && !s.starting) return startNet(); }).catch(() => {}); }, []);
  return null;
}
