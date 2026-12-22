/* Nabootsing van het echte Flashr-bootmenu (GRUB-thema "flashr"): zelfde achtergrond, iconen, selectie en
   posities als theme.txt (ontworpen voor 1920x1080). Wordt gebruikt in de demo's. */
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import bgStick from "./assets/bootmenu/bg-stick.webp";
import bgNet from "./assets/bootmenu/bg-net.webp";
import interR from "./assets/bootmenu/inter-Regular.woff2";
import interS from "./assets/bootmenu/inter-SemiBold.woff2";

const ICONS = import.meta.glob("./assets/bootmenu/icons/*.webp", { eager: true, import: "default" }) as Record<string, string>;
export const bootIcon = (name: string): string | undefined => ICONS[`./assets/bootmenu/icons/${name}.webp`];

export type BootEntry = { label: string; icon: string; dim?: boolean };

let fontDone = false;
function loadFonts() {
  if (fontDone) return; fontDone = true;
  const st = document.createElement("style");
  st.textContent = `@font-face{font-family:"FlashrBootInter";src:url(${interR}) format("woff2");font-weight:400}@font-face{font-family:"FlashrBootInter";src:url(${interS}) format("woff2");font-weight:600}`;
  document.head.appendChild(st);
}

const MENU = { left: 576, top: 351.6, width: 1200.4, height: 442.8, pitch: 70, first: 389 };

/** Het scherm. Toetsen: pijltjes, Enter, Esc (als het scherm focus heeft); muis: aanwijzen en klikken. */
export function BootScreen(p: {
  kind: "stick" | "net"; chip: string; entries: BootEntry[]; sel: number; onSel: (i: number) => void; onEnter: (i: number) => void; onBack?: () => void;
  tip?: string; line?: string; countdown?: number | null; overlay?: React.ReactNode; autoFocus?: boolean;
}) {
  loadFonts();
  const wrap = useRef<HTMLDivElement>(null);
  const [scale, setScale] = useState(0.5);
  useLayoutEffect(() => {
    const el = wrap.current; if (!el) return;
    const ro = new ResizeObserver(() => setScale(el.clientWidth / 1920)); ro.observe(el); setScale(el.clientWidth / 1920);
    return () => ro.disconnect();
  }, []);
  const vis = Math.floor(MENU.height / MENU.pitch) + 1;
  const [top, setTop] = useState(0);
  useEffect(() => { if (p.sel < top) setTop(p.sel); else if (p.sel >= top + vis) setTop(p.sel - vis + 1); }, [p.sel, vis]);
  useEffect(() => { if (p.autoFocus) wrap.current?.focus({ preventScroll: true }); }, [p.autoFocus]);
  const key = (e: React.KeyboardEvent) => {
    if (p.overlay) { if (e.key === "Escape" && p.onBack) { e.preventDefault(); p.onBack(); } return; }
    if (e.key === "ArrowDown") { e.preventDefault(); p.onSel(Math.min(p.entries.length - 1, p.sel + 1)); }
    else if (e.key === "ArrowUp") { e.preventDefault(); p.onSel(Math.max(0, p.sel - 1)); }
    else if (e.key === "Home") { e.preventDefault(); p.onSel(0); }
    else if (e.key === "End") { e.preventDefault(); p.onSel(p.entries.length - 1); }
    else if (e.key === "Enter") { e.preventDefault(); p.onEnter(p.sel); }
    else if (e.key === "Escape" && p.onBack) { e.preventDefault(); p.onBack(); }
  };
  const shown = p.entries.slice(top, top + vis);
  return (
    <div ref={wrap} className="bs-wrap" tabIndex={0} onKeyDown={key}>
      <div className="bs-screen" style={{ transform: `scale(${scale})`, backgroundImage: `url(${p.kind === "net" ? bgNet : bgStick})` }}>
        <div className="bs-chip">{p.chip}</div>
        {!p.overlay && <div className="bs-menu">
          {shown.map((e, k) => {
            const i = top + k; const on = i === p.sel;
            return <div key={i} className={"bs-item" + (on ? " on" : "") + (e.dim ? " dim" : "")} style={{ top: MENU.first - MENU.top + k * MENU.pitch - 24 }}
              onMouseEnter={() => p.onSel(i)} onClick={() => p.onEnter(i)}>
              <img src={bootIcon(e.icon) ?? bootIcon("flashr-own")} alt="" />
              <span>{e.label}</span>
            </div>;
          })}
          {p.entries.length > vis && <div className="bs-scroll"><i style={{ top: `${(top / p.entries.length) * 100}%`, height: `${(vis / p.entries.length) * 100}%` }} /></div>}
        </div>}
        {p.overlay && <div className="bs-term">{p.overlay}</div>}
        {p.line && !p.overlay && <div className="bs-line">{p.line}</div>}
        <div className="bs-tip">{p.tip ?? ""}</div>
        {p.countdown != null && !p.overlay && <div className="bs-time">Boot in {p.countdown} s</div>}
      </div>
    </div>
  );
}
