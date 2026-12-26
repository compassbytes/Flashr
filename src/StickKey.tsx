// Wat staat er op de stick, en wat past er nog bij: het venster in de stick met daaronder de uitleg per kleur.
import { useEffect, useState } from "react";
import { AppIcon, brandOf, ownName, useGb, useT } from "./App";
import * as api from "./api";
import type { Item, UsbDisk } from "./api";
import { fill } from "./i18n";
import { logoOf } from "./logos";
import { StickView, type Seg } from "./shell";
import { keyTexts } from "./stickKeyTexts";
import "./stickkey.css";

type Part = { id: string; name: string; size: number; color: string; logo?: string; item?: Item };
const GREY = "#7b889c";
/** Bekende systemen om te laten zien wat er nog bij past. */
const IDEAS = ["win11", "ubuntu-desktop", "mint-cinnamon", "fedora-workstation", "zorin-core", "win10", "systemrescue", "gparted", "clonezilla", "memtest86plus"];

/** Alles op de stick van groot naar klein, de rest onderaan. */
export function useParts(disk: UsbDisk, items: Item[], own = true): { parts: Part[]; free: number | null; total: number } {
  const w = keyTexts(useT().locale);
  const [files, setFiles] = useState<Record<string, number>>({});
  useEffect(() => { let on = true; setFiles({}); if (own && disk.hasEngine) api.ownSizes(disk.id).then((x) => on && setFiles(x)).catch(() => {}); return () => { on = false; }; }, [disk.id, disk.hasEngine, disk.freeBytes, own]);
  const total = disk.sizeBytes || 1, free = disk.freeBytes ?? null;
  const parts: Part[] = items.map((i) => ({ id: i.id, name: i.name, size: i.sizeBytes, color: i.color ?? "#0b63e5", logo: logoOf(i.id), item: i }));
  for (const [f, size] of Object.entries(files)) { const name = ownName(f), win = name.startsWith("Windows "); parts.push({ id: f, name, size, color: win ? "#0078d4" : "#6d5bd0", logo: win ? logoOf(name.includes("10") ? "win10" : "win11") : undefined }); }
  parts.sort((a, b) => b.size - a.size);
  const rest = free == null ? 0 : total - free - parts.reduce((a, p) => a + p.size, 0);
  if (rest > total * .01) parts.push({ id: "rest", name: w.rest, size: rest, color: GREY });
  return { parts, free, total };
}

/** De stick zelf: elk blok zo breed als het ruimte kost, met de vrije ruimte erin geschreven. */
export function StickFill({ disk, items, own, hot, onHot }: { disk: UsbDisk; items: Item[]; own?: boolean; hot?: string | null; onHot?: (id: string | null) => void }) {
  const gb = useGb(), w = keyTexts(useT().locale), { parts, free, total } = useParts(disk, items, own);
  const min = .022, raw = parts.map((p) => Math.max(min, p.size / total)), sum = raw.reduce((a, x) => a + x, 0), k = sum > 1 ? 1 / sum : 1;
  const segs: Seg[] = parts.map((p, i) => ({ id: p.id, w: raw[i] * k, color: p.color, label: "", logo: p.logo, title: `${p.name} · ${gb(p.size)}`, soft: p.id === "rest" }));
  return <StickView color={brandOf(disk)?.color} segs={segs} hot={hot} onHot={onHot} free={free == null || 1 - sum * k < .05 ? undefined : { big: gb(free), small: w.free, wide: 1 - sum * k > .24 }} />;
}

/** Stick met uitleg. `more`: ook laten zien wat er nog bij past. */
export function StickKey({ disk, items, catalog, more, onPick }: { disk: UsbDisk; items: Item[]; catalog?: Item[]; more?: boolean; onPick?: (i: Item) => void }) {
  const gb = useGb(), w = keyTexts(useT().locale), { parts, free, total } = useParts(disk, items);
  const [hot, setHot] = useState<string | null>(null);
  const names = parts.map((p) => p.name);
  const ideas = more && catalog && free != null ? IDEAS.map((id) => catalog.find((i) => i.id === id)).filter((i): i is Item => !!i && i.sizeBytes <= free && !items.includes(i) && !names.some((n) => n.startsWith(i.name))).slice(0, 4) : [];
  const usual = catalog?.find((i) => i.id === "mint-cinnamon"), n = usual && free ? Math.floor(free / usual.sizeBytes) : 0;
  const full = free == null ? 0 : Math.round((1 - free / total) * 100);
  return (
    <div className="sk">
      <StickFill disk={disk} items={items} hot={hot} onHot={setHot} />
      <div className="sk-sum">
        <span><b>{gb(free == null ? parts.reduce((a, p) => a + p.size, 0) : total - free)}</b>{w.used}</span>
        {free != null && <span className="free"><b>{gb(free)}</b>{w.free}</span>}
        <span className="end">{fill(w.full, { p: full, t: gb(total) })}</span>
      </div>
      <h3>{w.on}</h3>
      <ul className="sk-list" onMouseLeave={() => setHot(null)}>
        {parts.map((p) => <li key={p.id} className={hot === p.id ? "hot" : ""} onMouseEnter={() => setHot(p.id)}>
          <i style={{ background: p.color }} />{p.logo ? <img src={p.logo} alt="" /> : <s />}<span>{p.name}</span><em><u style={{ width: `${Math.max(2, p.size / total * 100)}%`, background: p.color }} /></em><b>{gb(p.size)}</b></li>)}
        {parts.length === 0 && <li className="none">{w.empty}</li>}
      </ul>
      {more && free != null && <div className="sk-more">
        <h3>{w.fits}</h3>
        {ideas.length > 0 ? <div>{ideas.map((i) => <button key={i.id} disabled={!onPick} onClick={() => onPick?.(i)}><AppIcon item={i} size={30} /><span>{i.name}<small>{gb(i.sizeBytes)}</small></span></button>)}</div> : <p>{w.nothing}</p>}
        {n > 1 && usual && <p>{fill(w.about, { n, s: usual.name, g: gb(usual.sizeBytes) })}</p>}
      </div>}
    </div>
  );
}
