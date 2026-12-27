import { READY, type Ready } from "./ready";
import type { Installed } from "./api";

const flat = (x: string) => x.toLowerCase().replace(/[^a-z0-9+]/g, "");
/** Naam zonder versie, taal en soort: "Mozilla Firefox (x64 en-US)" wordt "mozillafirefox". */
const bare = (x: string) => flat(x.replace(/\([^)]*\)/g, " ").split(/\s+/).filter((w) => !/^(v?\d+(\.\d+)+\S*|v?\d{3,}|x64|x86|amd64|64-?bit|32-?bit|version|user|-)$/i.test(w)).join(" "));
const ALIAS: Record<string, string> = { vlcmediaplayer: "VideoLAN.VLC", microsoftvisualstudiocode: "Microsoft.VisualStudioCode", adobeacrobat: "Adobe.Acrobat.Reader.64-bit", python: "Python.Python.3.13", puttyrelease: "PuTTY.PuTTY", zoomworkplace: "Zoom.Zoom", epicgameslauncher: "EpicGames.EpicGamesLauncher" };
const NAMES = new Map<string, Ready>();
for (const a of READY) for (const k of [flat(a.name), flat(a.id)]) if (!NAMES.has(k)) NAMES.set(k, a);
/** Onderdelen die niemand zelf kiest. */
const PARTS = /redistributable|maintenance service|python launcher|epic online services|runtime|driver|update|webview|\.net\b|\bsdk\b|microsoft edge|visual c\+\+/i;
/** Zoekt bij elk programma op de pc hetzelfde programma in de lijst. Liever geen treffer dan een verkeerde. */
export function matchInstalled(x: Installed): { found: Ready[]; other: string[] } {
  const ids = new Set(x.ids.map((i) => i.toLowerCase()).filter((i) => i !== "microsoft.edge")), found = new Set(READY.filter((a) => ids.has(a.id.toLowerCase()))), other: string[] = [];
  for (const n of x.names) {
    if (/^microsoft edge/i.test(n)) continue; // hoort al bij Windows
    const k = bare(n), a = READY.find((r) => r.id === ALIAS[k]) ?? NAMES.get(k);
    if (a) found.add(a); else if (k && !PARTS.test(n) && ![...found].some((f) => k.includes(flat(f.name)))) other.push(n);
  }
  return { found: READY.filter((a) => found.has(a)), other };
}
