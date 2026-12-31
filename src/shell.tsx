// Venstervorm "Vloei": de rand van het venster stroomt naar de knop van de pagina waar je bent.
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import markUrl from "./assets/brand/mark.svg";
import { createLogo } from "./logo3d";

export const reducedMotion = () => window.matchMedia("(prefers-reduced-motion: reduce)").matches;

/** Bovenkant van de zijbalk; daarboven loopt het venster door tot in de hoek, met het logo erin. */
const RAIL = 86;
/** Omtrek van het venster: W×H groot, met de bolling op hoogte y. `b` = halve hoogte van de bolling. */
const outline = (W: number, H: number, y: number, b: number) => {
  // Bij de bovenste knop is er minder ruimte tot de hoek: bolling en binnenbocht worden dan kleiner
  const u = Math.max(b + 9, Math.min(b + 37, y - 84)), r = Math.max(6, Math.min(26, y - u - 70));
  // Onderaan net zo: niet voorbij de onderste hoek
  const d = Math.max(b + 6, Math.min(b + 37, H - 38 - y));
  return `M35 0H${W - 212}A30 30 0 0 1 ${W - 182} 30V34A32 32 0 0 0 ${W - 150} 66H${W - 38}A38 38 0 0 1 ${W} 104V${H - 38}A38 38 0 0 1 ${W - 38} ${H}H136A38 38 0 0 1 98 ${H - 38}` +
  `V${y + d}C98 ${y + b + 5} 80 ${y + b} 44 ${y + b}A${b} ${b} 0 0 1 44 ${y - b}C80 ${y - b} 98 ${y - b - 5} 98 ${y - u}V${70 + r}A${r} ${r} 0 0 0 ${98 - r} 70H35A35 35 0 0 1 35 0Z`;
};

/** Tekent venster en zijbalk achter de inhoud en zet de blauwe stip onder de actieve knop. */
export function FlowShape({ page }: { page: string }) {
  const svg = useRef<SVGSVGElement>(null);
  const pos = useRef({ y: 0, v: 0, raf: 0 });
  const [size, setSize] = useState({ w: 1180, h: 760 });
  useLayoutEffect(() => {
    const frame = svg.current?.parentElement;
    if (!frame) return;
    const read = () => setSize({ w: frame.clientWidth, h: frame.clientHeight });
    read();
    const ro = new ResizeObserver(read);
    ro.observe(frame);
    return () => ro.disconnect();
  }, []);
  const lastPage = useRef("");
  useLayoutEffect(() => {
    const el = svg.current, dock = el?.parentElement?.querySelector<HTMLElement>(".dock"), btn = dock?.querySelector<HTMLElement>(".nav-btn.active");
    if (!el || !dock || !btn) return;
    const dot = dock.querySelector<HTMLElement>(".dock-ind"), path = el.querySelector("path")!, p = pos.current;
    const half = btn.offsetHeight / 2, mid = btn.offsetTop + half, to = dock.offsetTop + mid;
    if (dot) dot.style.transform = `translateY(${mid - half}px)`;
    const put = () => {
      const d = outline(size.w, size.h, p.y, half + 8);
      path.setAttribute("d", d);
      // Dezelfde vorm voor de grauwsluier achter een venster (alleen als hij stilstaat)
      if (p.y === to) el.parentElement!.style.setProperty("--shape", `path("${d}M0 ${RAIL + 44}A44 44 0 0 1 88 ${RAIL + 44}V${size.h - 44}A44 44 0 0 1 0 ${size.h - 44}Z")`);
    };
    cancelAnimationFrame(p.raf);
    // Andere grootte of eerste keer: meteen goed zetten; andere pagina: verend erheen
    if (lastPage.current === page || !lastPage.current || reducedMotion()) { p.y = to; p.v = 0; lastPage.current = page; put(); return; }
    lastPage.current = page;
    let t0 = performance.now();
    const step = (now: number) => {
      const dt = Math.min(0.032, Math.max(0, now - t0) / 1000); t0 = now;
      p.v += ((to - p.y) * 210 - p.v * 20) * dt; p.y += p.v * dt;
      if (Math.abs(to - p.y) < 0.3 && Math.abs(p.v) < 3) { p.y = to; p.v = 0; }
      put();
      if (p.y !== to) p.raf = requestAnimationFrame(step);
    };
    p.raf = requestAnimationFrame(step);
    return () => { cancelAnimationFrame(p.raf); p.y = to; p.v = 0; put(); };
  }, [page, size]);
  return (
    <svg ref={svg} className="win-shape" width={size.w} height={size.h} viewBox={`0 0 ${size.w} ${size.h}`} aria-hidden>
      <rect className="win-rail" x="0" y={RAIL} width="88" height={size.h - RAIL} rx="44" /><path />
    </svg>
  );
}

const TILES = "ndnwbndnkwnnhnnwndbnwnndknwnnhnknnndnwnnnnnnwnnnkdnwndnbhknwdnnnnwnbdk";

/** Blokjes zoals in de footer van de site: ze golven rustig, sommige randen lichten op en ze maken ruimte voor de muis. */
export function Blocks({ kind = "page" }: { kind?: "page" | "small" | "hero" }) {
  const box = useRef<HTMLDivElement>(null);
  const cols = kind === "small" ? 6 : 9, rows = kind === "small" ? 5 : 6;
  useEffect(() => {
    const grid = box.current?.firstElementChild as HTMLElement | null;
    if (!grid || reducedMotion()) return;
    let raf = 0, lit = false, ev: PointerEvent;
    const move = () => {
      raf = 0;
      const b = grid.getBoundingClientRect(), x = ev.clientX - b.left, y = ev.clientY - b.top;
      const near = x > -90 && y > -90 && x < b.width + 90 && y < b.height + 90;
      if (!near && !lit) return;
      lit = near;
      const w = b.width / cols, h = b.height / rows;
      [...grid.children].forEach((el, i) => {
        const dx = (i % cols + .5) * w - x, dy = (Math.floor(i / cols) + .5) * h - y, d = Math.hypot(dx, dy);
        const n = near ? Math.exp(-((d / 80) ** 2)) : 0, st = (el as HTMLElement).style;
        st.setProperty("--n", n.toFixed(3));
        st.setProperty("--tx", (dx / (d + 20) * n * 7).toFixed(1) + "px");
        st.setProperty("--ty", (dy / (d + 20) * n * 7).toFixed(1) + "px");
      });
    };
    const on = (e: PointerEvent) => { ev = e; raf ||= requestAnimationFrame(move); };
    window.addEventListener("pointermove", on, { passive: true });
    return () => { window.removeEventListener("pointermove", on); cancelAnimationFrame(raf); };
  }, [cols, rows]);
  return (
    <div ref={box} className={"blocks " + kind} aria-hidden>
      <div style={{ gridTemplateColumns: `repeat(${cols}, var(--c))` }}>
        {[...Array(cols * rows)].map((_, i) => (
          <i key={i} className={"t" + TILES[i % TILES.length]} style={{ "--d": (i * 7) % 9, "--w": (i % cols) + Math.floor(i / cols) } as React.CSSProperties} />
        ))}
      </div>
    </div>
  );
}

/** Het Flashr-logo als 3D-stick: volgt de muis, een klik draait hem rond. Zonder WebGL het gewone logo. */
export function Logo3D({ size = 330 }: { size?: number }) {
  const cv = useRef<HTMLCanvasElement>(null);
  const logo = useRef<ReturnType<typeof createLogo>>(null);
  const [flat, setFlat] = useState(false);
  useEffect(() => {
    const c = cv.current;
    if (!c) return;
    try { logo.current = createLogo(c); } catch { logo.current = null; }
    if (!logo.current) { setFlat(true); return; }
    logo.current.play();
    return () => { logo.current?.dispose(); logo.current = null; };
  }, []);
  return (
    <button className="logo3d" style={{ width: size, height: size }} onClick={() => logo.current?.spin()} tabIndex={-1} aria-hidden>
      <span className="l3-back" /><span className="l3-shadow" />
      {flat ? <img src={markUrl} alt="" /> : <canvas ref={cv} />}
    </button>
  );
}

export type Seg = { id: string; w: number; color: string; label: string; title: string; logo?: string; soft?: boolean };
let nr = 0;
/** The fine grain of matt plastic, a tile of 48 pixels. */
const GRAIN = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAADAAAAAwCAQAAAD9CzEMAAADa0lEQVR42m1YiY3DMAzTOBxH43D73qGVJVI2CtyliWO9pOjGJ74ffvD/ifrgk3WVfRW90r+x1v32yN6h7p5tWItQi9TceYVlkHV9jKEMQVb+DLaBaD/SttRnvHxHOXZc8+hrpxBPzzKshEx8KUk469lvoONGRQU3MHax7uR3I1YUaDdSomF7z04dfimaG7lSgtoal8ljZkxMhNB7Z9tcr5/rCVoLn/2MlYyQ2FITbC1lvZHdD+MCrDa7Mr//49R3x+mXbizxkp0OXhjIR7RcVflGkOUNpCu8g7LQMR2Sa9O0+ymoiRCo4EJtVK9n/d01utuZnb6Cn2Z/OkEhA/E2revPFR+N3nFMQBS4Z+c+F2rZ1LITetrdneTZJhv2YfTlBJJ23+tF4SEo0LJeU3hNBdCvYYWvvcf1bHqO0UCJi2eGsCmdz9WyXsFdeB6vlWwPXNK835+JG5KBiw20OOiCnnhgswCXM9oOYY2cg2TnkJ1lWn1+m7w2ChtTk65URonP/qbkzZUKXENVZ0PXaE+qrPzPIKWRRiwD+WjobMiGzmSY31nf0b2dbX6gxn7zpg2MAV6aAasbaE1IGYlcE0BJBMpFDpHNRTcP3cQIqcG56oGT7ZfmEqvjKeJmukZNczxXHGhORxWd4FMIZFCdpoBeJC9kpxCax7nm1ZC20vfQB1ctKqowboQx4xl7R1ts0ZUNUBgHq7YLf0B9JEjlmrwvakvrJwxVzCjhpRsO7F0OZqulMLmik+HESGdLLn7R/vLcTioowxNioPZS5G1ZDmHTWKoDUi9ccmDmI8YWjTmxZPBdTF4kgYWhooo01NLgg+tgMbU6YoY2biks1lyUi09yCVw2MniJFTx1lfTSPnzAlKdSMKYzDC/4uPRR8dhDPy/f08C2tQQv+cvHTF50TUmJLtFjXgodhqkJNjqmhjg40Ll0FFuaiPU+kgSIPA4pNAdur0Mrn4fWFO/C1NtRc1viVw386IfFJdmH1zFxir0ZCY+r1JGINfLicVbe54doLORi5TwpGnKCbJIyH3YS94kY61RkzLs1fhplaVuGkJhiFSIeIejvFDkNhIgTSGG5CGN4lJZY7h8fwtICE7Q0XsyeDGjU4iHEBjdQ6ThzCtc8iCUZR1ukiWReR3X5MSQEj9OW+yUuqRtG7vw8KvoHab5h73JfKawAAAAASUVORK5CYII=";

/** Liggende Flashr-stick met een venster waarin je ziet wat erop staat. */
export function StickView({ color, segs = [], children, hot, onHot, free }: { color?: string; segs?: Seg[]; children?: React.ReactNode; hot?: string | null; onHot?: (id: string | null) => void; free?: { big: string; small: string; wide: boolean } }) {
  const [id] = useState(() => "sv" + ++nr);
  const c = color ?? "#0b0e14";
  const body = "M218 200H294Q306 200 306 212V236C306 252 334 250 334 270V344C334 364 306 362 306 378V452Q306 470 288 470H224Q206 470 206 452V212Q206 200 218 200Z";
  return (
    <div className="stick-view">
      {!color && <svg className="halo" viewBox="85 218 362 152" aria-hidden><filter id={id + "b"} x="-40%" y="-40%" width="180%" height="180%"><feGaussianBlur stdDeviation="8" /></filter><path transform="rotate(90 265 294)" d={body} fill="#2f7bff" stroke="#4c9bff" strokeWidth="5" filter={`url(#${id}b)`} /></svg>}
      <svg viewBox="85 218 362 152" aria-hidden>
        <defs>
          <linearGradient id={id + "m"} x1="0" x2="1"><stop offset="0" stopColor="#9aa5b5" /><stop offset=".1" stopColor="#d3dae3" /><stop offset=".38" stopColor="#f4f6f9" /><stop offset=".75" stopColor="#d0d8e2" /><stop offset="1" stopColor="#a9b4c3" /></linearGradient>
          <linearGradient id={id + "s"} x1="0" x2="1"><stop offset="0" stopColor="#fff" stopOpacity=".34" /><stop offset=".12" stopColor="#fff" stopOpacity=".05" /><stop offset=".6" stopColor="#000" stopOpacity=".05" /><stop offset="1" stopColor="#000" stopOpacity=".38" /></linearGradient>
          <linearGradient id={id + "q"} x1="0" y1="0" x2="0" y2="1"><stop stopColor="#0a1020" stopOpacity="0" /><stop offset="1" stopColor="#0a1020" stopOpacity=".45" /></linearGradient>
          <linearGradient id={id + "e"} gradientUnits="userSpaceOnUse" x1="0" y1="204" x2="0" y2="470"><stop stopColor={color ? "#fff" : "#c4d3fb"} stopOpacity={color ? .4 : .5} /><stop offset=".3" stopColor={color ? "#fff" : "#7fa2f8"} stopOpacity={color ? .3 : .55} /><stop offset=".65" stopColor={color ? "#000" : "#4c78ee"} stopOpacity={color ? .12 : .42} /><stop offset="1" stopColor={color ? "#000" : "#3e63d0"} stopOpacity={color ? .3 : .34} /></linearGradient>
          <pattern id={id + "o"} width="24" height="24" patternUnits="userSpaceOnUse"><image width="24" height="24" href={GRAIN} /></pattern>
          <clipPath id={id + "k"}><path d={body} /></clipPath>
          <filter id={id + "t"} x="-40%" y="-20%" width="180%" height="140%"><feGaussianBlur stdDeviation="2.2" /></filter>
        </defs>
        <g transform="rotate(90 265 294)">
          <g className="sv-plug">
          <rect x="214" y="118" width="84" height="92" rx="5" fill={`url(#${id}m)`} /><path d="M214 182h84v24h-84z" fill={`url(#${id}q)`} /><rect x="215" y="119" width="82" height="90" rx="4" fill="none" stroke="#fff" strokeWidth="1.4" opacity=".5" />
          <rect x="228" y="136" width="20" height="21" rx="2" fill="#1b2130" /><rect x="264" y="136" width="20" height="21" rx="2" fill="#1b2130" /><path d="M228.5 157.6H247.5M264.5 157.6H283.5" stroke="#fff" strokeWidth="1.3" opacity=".8" />
          </g>
          {/* knopje op de rand, zoals in het logo */}
          <rect x="199.5" y="300" width="12" height="58" rx="4" fill="#232833" />
          <path d={body} fill={c} /><path d={body} fill={`url(#${id}s)`} />
          <g clipPath={`url(#${id}k)`} fill="none">
            <path d={body} fill={`url(#${id}o)`} opacity=".16" />
            <path d="M299 212V236C299 250 324 256 326 272V342C324 358 299 360 299 378V456" stroke={color ? "#fff" : "#a9beee"} strokeWidth="7" opacity=".22" filter={`url(#${id}t)`} />
            <path d="M212 212V462" stroke={color ? "#fff" : "#8fa6dc"} strokeWidth="8" opacity=".2" filter={`url(#${id}t)`} />
            <path d="M306 246V368" stroke="#000" strokeWidth="1.6" opacity=".55" /><path d="M307.5 246V368" stroke="#8fa6dc" opacity=".28" />
          </g>
          <path d={body} fill="none" stroke={`url(#${id}e)`} strokeWidth="1.3" />
        </g>
      </svg>
      <div className={"sv-win" + (hot ? " pick" : "")} onMouseLeave={() => onHot?.(null)}>
        {children ?? segs.map((s) => <span key={s.id} className={"sv-seg" + (s.w < 0.07 ? " tiny" : "") + (s.soft ? " soft" : "") + (hot === s.id ? " hot" : "")} onMouseEnter={() => onHot?.(s.id)} title={s.title} style={{ width: `${s.w * 100}%` }}><i style={{ background: s.color }}>{s.logo ? <img src={s.logo} alt="" /> : s.label}</i></span>)}
        {free && <span className={"sv-free" + (free.wide ? "" : " slim")} title={`${free.big} ${free.small}`}><b>{free.big}</b><small>{free.small}</small></span>}
      </div>
    </div>
  );
}
