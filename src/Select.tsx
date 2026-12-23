/** Keuzelijst in de stijl van de app. Gebruik je zoals een gewone select, met <option> als inhoud. */
import { Children, isValidElement, useEffect, useLayoutEffect, useRef, useState, type ReactElement, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { Icon } from "./App";

type Opt = { value?: string | number; children?: ReactNode };
const words = (n: ReactNode): string => Children.toArray(n).filter((x) => typeof x !== "object").join("");

export function Select({ value, onChange, children, className = "", add, disabled, title, label }: { value: string | number; onChange: (v: string) => void; children: ReactNode; className?: string; add?: boolean; disabled?: boolean; title?: string; label?: string }) {
  const opts = Children.toArray(children).filter((c): c is ReactElement<Opt> => isValidElement(c)).map(({ props }) => ({ v: String(props.value ?? words(props.children)), name: words(props.children) }));
  /** Lege keuze is hier alleen het opschrift van de knop */
  const face = opts.find((o) => o.v === String(value))?.name ?? ""; if (add) opts.splice(0, opts.length, ...opts.filter((o) => o.v));
  const now = opts.findIndex((o) => o.v === String(value));
  const [open, setOpen] = useState(false), [at, setAt] = useState(0), [pos, setPos] = useState<React.CSSProperties>({});
  const btn = useRef<HTMLButtonElement>(null), list = useRef<HTMLDivElement>(null), typed = useRef({ s: "", t: 0 });
  const show = () => { if (disabled || !opts.length) return; setAt(Math.max(now, 0)); setOpen(true); };
  const hide = () => { setOpen(false); btn.current?.focus({ preventScroll: true }); };
  const take = (i: number) => { hide(); if (opts[i] && opts[i].v !== String(value)) onChange(opts[i].v); };
  useLayoutEffect(() => {
    if (!open) return;
    const place = () => {
      const r = btn.current!.getBoundingClientRect(), under = innerHeight - r.bottom - 14, over = r.top - 14, want = Math.min(opts.length * 40 + 12, 320), up = under < want && over > under;
      const width = Math.max(r.width, 180);
      setPos({ minWidth: width, maxWidth: Math.max(width, 340), maxHeight: Math.min(320, up ? over : under), ...(r.left + 340 > innerWidth ? { right: Math.max(8, innerWidth - r.right) } : { left: r.left }), ...(up ? { bottom: innerHeight - r.top + 6 } : { top: r.bottom + 6 }) });
    };
    place(); list.current?.focus({ preventScroll: true });
    // Schuift de pagina nog even door, dan schuift de lijst mee
    const scroll = (e: Event) => { if (!list.current?.contains(e.target as globalThis.Node)) place(); };
    addEventListener("resize", place); addEventListener("scroll", scroll, true);
    return () => { removeEventListener("resize", place); removeEventListener("scroll", scroll, true); };
  }, [open]);
  useEffect(() => { if (open) list.current?.children[at]?.scrollIntoView({ block: "nearest" }); }, [open, at]);
  const keys = (e: React.KeyboardEvent) => {
    e.stopPropagation();
    const go = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: opts.length - 1 }[e.key];
    if (go != null) { e.preventDefault(); setAt(Math.max(0, Math.min(opts.length - 1, go))); }
    else if (e.key === "Enter" || e.key === " ") { e.preventDefault(); take(at); }
    else if (e.key === "Escape" || e.key === "Tab") { e.preventDefault(); e.nativeEvent.stopImmediatePropagation(); hide(); }
    else if (e.key.length === 1) {
      const w = typed.current; w.s = e.timeStamp - w.t > 800 ? e.key : w.s + e.key; w.t = e.timeStamp;
      const i = opts.findIndex((o) => o.name.toLowerCase().startsWith(w.s.toLowerCase())); if (i >= 0) setAt(i);
    }
  };
  return <>
    <button ref={btn} type="button" className={"sel " + (add ? "add " : "") + className} disabled={disabled} title={title} aria-label={label} aria-haspopup="listbox" aria-expanded={open} onClick={show} onKeyDown={(e) => { if (e.key === "ArrowDown" || e.key === "ArrowUp") { e.preventDefault(); show(); } }}>
      <span>{face}</span><Icon name="chevron" />
    </button>
    {open && createPortal(<div className="sel-back" onClick={(e) => { e.stopPropagation(); hide(); }}>
      <div ref={list} className="sel-list" style={pos} role="listbox" tabIndex={-1} aria-activedescendant={"sel-" + at} onKeyDown={keys} onClick={(e) => e.stopPropagation()}>
        {opts.map((o, i) => <div key={o.v} id={"sel-" + i} role="option" aria-selected={i === now} className={(i === at ? "at" : "") + (i === now ? " on" : "")} onPointerMove={() => i !== at && setAt(i)} onClick={() => take(i)}><span>{o.name}</span>{i === now && <Icon name="check" />}</div>)}
      </div>
    </div>, document.body)}
  </>;
}
