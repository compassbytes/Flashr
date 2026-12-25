// Balk onder de Catalogus: hoe vol de stick wordt met wat je hebt gekozen, en wat je kunt doen als het niet past.
import { AppIcon, Icon, useGb, useT } from "./App";
import type { Item, UsbDisk } from "./api";
import { fitTexts } from "./fitTexts";
import { fill } from "./i18n";
import "./stickfit.css";

export const useF = () => fitTexts(useT().locale);
const sum = (l: Item[]) => l.reduce((a, i) => a + i.sizeBytes, 0);

/** Vrije ruimte na alles wat al loopt of in de wachtrij staat. Onbekend = null. */
export const roomOn = (disk: UsbDisk | undefined, pending: Item[]) => disk?.freeBytes == null ? null : disk.freeBytes - sum(pending);

export function StickFit({ disk, others, picks, pending, onDrop, onClear, onStick, onGo }: {
  disk?: UsbDisk; others: UsbDisk[]; picks: Item[]; pending: Item[];
  onDrop: (id: string) => void; onClear: () => void; onStick: (id: string) => void; onGo: () => void;
}) {
  const t = useT(), f = useF(), gb = useGb();
  const need = sum(picks), room = roomOn(disk, pending);
  const over = room == null ? 0 : Math.max(0, need - room);
  const total = disk?.sizeBytes || 1, used = room == null ? 0 : Math.max(0, total - room);
  // Past het niet, dan loopt de balk door tot voorbij het einde van de stick
  const scale = Math.max(total, used + need);
  const pct = (b: number) => `${(b / scale) * 100}%`;
  const near = !over && room != null && (used + need) / total > .9;
  // De kleinste keuze die genoeg ruimte vrijmaakt; is er geen, dan de grootste
  const bySize = [...picks].sort((a, b) => a.sizeBytes - b.sizeBytes);
  const drop = over ? bySize.find((i) => i.sizeBytes >= over) ?? bySize[bySize.length - 1] : null;
  const bigger = over ? others.filter((d) => (d.freeBytes ?? 0) >= need).sort((a, b) => a.freeBytes! - b.freeBytes!)[0] : null;
  return (
    <div className={"fit" + (over ? " over" : near ? " near" : "")}>
      <div className="fit-list">
        {picks.map((i) => <button key={i.id} title={fill(f.drop, { n: i.name })} aria-label={fill(f.drop, { n: i.name })} onClick={() => onDrop(i.id)}><AppIcon item={i} size={22} /><span>{i.name}</span><small>{gb(i.sizeBytes)}</small><Icon name="close" /></button>)}
        <button className="fit-clear" onClick={onClear}>{f.clear}</button>
      </div>
      {room != null && <div className="fit-track" role="img" aria-label={fill(f.label, { p: Math.round((used + need) / total * 100) })}>
        <span className="fit-used" style={{ width: pct(used) }} title={`${f.used} · ${gb(used)}`} />
        {picks.map((i) => <span key={i.id} className="fit-pick" style={{ width: pct(i.sizeBytes) }} title={`${i.name} · ${gb(i.sizeBytes)}`} />)}
        {over > 0 && <><span className="fit-over" style={{ left: pct(total) }} /><i style={{ left: pct(total) }} /></>}
      </div>}
      <div className="fit-row">
        <div className="grow" role="status">
          <strong>{over ? fill(f.over, { g: gb(over) }) : fill(f.count, { n: picks.length, g: gb(need) })}</strong>
          <span className="small">{!disk ? t.pickStick : room == null ? disk.name : over ? fill(f.overB, { a: gb(need), b: gb(Math.max(0, room)), s: disk.name }) : fill(near ? f.near : f.left, { g: gb(room - need), s: disk.name })}</span>
        </div>
        {drop && <button className="btn" onClick={() => onDrop(drop.id)}>{fill(f.drop, { n: drop.name })}</button>}
        {bigger && <button className="btn" onClick={() => onStick(bigger.id)}><Icon name="usb" /> {fill(f.other, { s: bigger.name })}</button>}
        {!over && <button className="btn primary" disabled={!disk} onClick={onGo}>{f.go}</button>}
      </div>
    </div>
  );
}
