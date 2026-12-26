import { logoOf } from "./logos";
import { isWinIso, winLang, winNumber } from "./winName";
import { BootScreen, bootIcon, type BootEntry } from "./BootScreen";
import { addFlashy, type FlashyHandle, type Mood } from "./flashy3d";
import { createContext, useContext, useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import "./App.css";
import "./flow.css";
import { Blocks, FlowShape, Logo3D, StickView, reducedMotion } from "./shell";
import logoDark from "./assets/brand/logo-dark.svg";
import logoLight from "./assets/brand/logo-light.svg";
import mark from "./assets/brand/mark.svg";
import word from "./assets/brand/word-dark.svg";
import notes from "../release-notes.json";
import lookLight from "./assets/bootmenu/look-light.webp";
import lookDark from "./assets/bootmenu/look-dark.webp";
import qrDonate from "./assets/qr-donate.svg";
import qrDonateWhite from "./assets/qr-donate-white.svg";
import qrFlashr from "./assets/qr-flashr.svg";
import { ProgramsPage, setupFromSet, WizSetup, helperTexts, useSetup, useW } from "./WinApps";
import * as api from "./api";
import { OpenSet, ReviewSet, ShareSet, useR, useSetDrop } from "./SetDialogs";
import { parseSet, sameLang, setFromPath, type StickSet } from "./stickset";
import { Select } from "./Select";
import { StickFit, roomOn, useF } from "./StickFit";
import { StickFill, StickKey, useParts } from "./StickKey";
import { keyTexts } from "./stickKeyTexts";
import { BackupPage, BackupPill, BackupReadyChip, FilesText, PickHost } from "./Files";
import type { Catalog, Item, Progress, UsbDisk } from "./api";
import { LANGS, STRINGS, fill, initialLang, type Lang, type Strings } from "./i18n";

type Page = "home" | "wizard" | "catalog" | "backup" | "repair" | "netboot" | "about" | "log";
const BUILD_STEPS = ["engine", "prepare", "theme", "downloads", "custom", "finish"] as const;
const BUILD_LABEL: Record<string, keyof Strings> = { engine: "bEngine", prepare: "bPrepare", theme: "bTheme", downloads: "bDownloads", custom: "bCustom", finish: "bFinish" };

/** Toont overlays boven het hele venster-lichaam, los van het scrollen. */
export const Overlay = ({ children }: { children: React.ReactNode }) => {
  const host = document.querySelector(".body");
  return host ? createPortal(children, host) : <>{children}</>;
};

const setOffline = (v: boolean) => { try { localStorage.setItem("flashr-offline", v ? "1" : "0"); } catch { /* geen opslag */ } };
const offline = () => { try { return localStorage.getItem("flashr-offline") === "1"; } catch { return false; } };

const T = createContext<Strings>(STRINGS.en);
export const useT = () => useContext(T);
const baseName = (p: string) => p.split(/[\\/]/).pop() ?? p;
export const useGb = () => { const t = useT(); return (b: number) => b > 0 && b < 107_374_182 ? Math.max(1, Math.round(b / 1_048_576)) + " MB" : (b / 1_073_741_824).toLocaleString(t.locale, { maximumFractionDigits: 1 }) + " GB"; };
const summary = (t: Strings, i: Item) => t.sum[i.id] ?? i.summary;
const TOOL_SUBS = ["test", "disks", "backup", "repair", "wipe", "drivers", "net"];
const TOOL_ICON: Record<string, string> = { test: "gauge", disks: "disk", backup: "copy", repair: "wrench", wipe: "eraser", drivers: "key", net: "download" };
const group = (t: Strings, i: Item) => t.grp[i.group] ?? i.group;

export default function App() {
  // Muispositie (-1..1) voor het meebewegende tegelveld
  useEffect(() => {
    let raf = 0;
    const on = (e: MouseEvent) => {
      cancelAnimationFrame(raf);
      raf = requestAnimationFrame(() => {
        const r = document.documentElement.style;
        r.setProperty("--mx", ((e.clientX / window.innerWidth) * 2 - 1).toFixed(3));
        r.setProperty("--my", ((e.clientY / window.innerHeight) * 2 - 1).toFixed(3));
      });
    };
    window.addEventListener("mousemove", on);
    return () => { window.removeEventListener("mousemove", on); cancelAnimationFrame(raf); };
  }, []);
  // Venster geminimaliseerd of verborgen: alle animaties pauzeren (scheelt CPU/GPU tijdens lange taken)
  useEffect(() => {
    const set = () => { document.documentElement.toggleAttribute("data-idle", document.hidden); };
    document.addEventListener("visibilitychange", set);
    return () => document.removeEventListener("visibilitychange", set);
  }, []);
  if (location.hash === "#splash") return <StickSplash onDone={() => api.splashDone()} />;
  return <MainApp />;
}


function MainApp() {
  const [page, setPage] = useState<Page>("home");
  const [catalog, setCatalog] = useState<Catalog | null>(null);
  useEffect(() => { api.getCatalog().then(setCatalog); }, []);
  useEffect(() => { const f = () => { setProfile(null); go("catalog"); }; window.addEventListener("flashr-programs", f); return () => window.removeEventListener("flashr-programs", f); });
  // Start altijd licht; donker geldt alleen voor deze sessie.
  const [dark, setDark] = useState(false);
  useEffect(() => { document.documentElement.dataset.theme = dark ? "dark" : "light"; }, [dark]);
  const [lang, setLang] = useState<Lang>(initialLang);
  useEffect(() => {
    document.documentElement.lang = lang;
    try { localStorage.setItem("flashr-lang", lang); } catch { /* geen opslag */ }
  }, [lang]);
  const t = STRINGS[lang];
  const [langOpen, setLangOpen] = useState(false);
  // Het venster klapt open zodra het opstartscherm klaar is
  const [unfold, setUnfold] = useState(api.isDemo);
  useEffect(() => api.onSplashOpen(() => setUnfold(true)), []);
  useEffect(() => { if (!unfold) return; const id = setTimeout(() => setUnfold(false), 1100); return () => clearTimeout(id); }, [unfold]);
  const [profile, setProfile] = useState<UsbDisk | null>(null);
  const [profileTab, setProfileTab] = useState<"info" | "health" | "tools">("info");
  const [build, setBuild] = useState<BuildStatus>(null);
  const [wizKey, setWizKey] = useState(0);
  const go = (p: Page) => {
    // Weg van de maak-pagina terwijl er niets meer loopt: de volgende keer opnieuw beginnen
    if (page === "wizard" && p !== "wizard" && build && build.state !== "busy") { setBuild(null); setWizKey((k) => k + 1); }
    if (page === "wizard" && p !== "wizard" && preset && build?.state !== "busy") setPreset(null);
    setPage(p);
  };
  const [allSticks, setAllSticks] = useState<UsbDisk[]>([]);
  const [dragging, setDragging] = useState(false);
  const [dropped, setDropped] = useState<string[] | null>(null);
  const [homeKey, setHomeKey] = useState(0);
  // Stickset: openen, bekijken en daarna het stappenplan met alles al gekozen
  const [setsOpen, setSetsOpen] = useState(false);
  const [incoming, setIncoming] = useState<StickSet | null>(null);
  const [preset, setPreset] = useState<StickSet | null>(null);
  const gotSet = (r: StickSet) => { setSetsOpen(false); setDropped(null); setIncoming(r); };
  useSetDrop(gotSet, () => setDragging(false));
  // Flashr gestart door dubbelklik op een .flashr-bestand
  useEffect(() => { api.setStarted().then((s) => { const r = s && parseSet(s); if (r) setIncoming(r); }).catch(() => {}); }, []);
  // "Wat is nieuw" opent alleen via Over Flashr, nooit vanzelf bij het starten
  const [news, setNews] = useState(false);
  const [appUpd, setAppUpd] = useState<api.AppUpdate | null>(null);
  // Blijft staan na "Later": stip bij Over en een knop op die pagina
  const [waiting, setWaiting] = useState<api.AppUpdate | null>(null);
  useEffect(() => { if (appUpd) setWaiting(appUpd); }, [appUpd]);
  // Het hoofdvenster laadt al tijdens het opstartscherm, vóórdat de updatecheck klaar is.
  // Daarom ook luisteren naar het moment dat de check iets vindt (anders verscheen de update nooit).
  // De update gebeurt in het opstartscherm. Lukte dat niet (overgeslagen of fout), dan hier nog aanbieden.
  useEffect(() => { api.pendingUpdate().then((u) => { if (u) setAppUpd(u); }).catch(() => {}); return api.onUpdateLater((u) => setAppUpd(u)); }, []);
  const openProfile = (d: UsbDisk, list: UsbDisk[]) => { setAllSticks(list); setProfile(d); };
  useEffect(() => {
    let un: (() => void) | undefined;
    api.onFileDrop(async (e) => {
      if (e.type === "over") setDragging(true);
      else if (e.type === "leave") setDragging(false);
      else {
        setDragging(false);
        const r = e.paths.length === 1 ? await setFromPath(e.paths[0]) : null;
        if (r) return gotSet(r);
        setAllSticks(await api.listDisks().catch(() => [])); setDropped(e.paths);
      }
    }).then((f) => { un = f; });
    return () => un?.();
  }, []);


  // Echte app: zachte schaduw rond het venster, weg bij maximaliseren
  useEffect(() => {
    if (api.isDemo) return;
    document.documentElement.classList.add("app-win");
    let un: (() => void) | undefined;
    import("@tauri-apps/api/window").then(async ({ getCurrentWindow }) => {
      const w = getCurrentWindow();
      const upd = async () => document.documentElement.classList.toggle("maxed", await w.isMaximized());
      await upd();
      un = await w.onResized(upd);
    });
    return () => un?.();
  }, []);

  useEffect(() => {
    if (api.isDemo) return;
    const block = (e: MouseEvent) => e.preventDefault();
    document.addEventListener("contextmenu", block);
    return () => document.removeEventListener("contextmenu", block);
  }, []);

  const app = (
    <T.Provider value={t}>
      <div className={"frame" + (unfold ? " unfold" : "")}>
        <FlowShape page={page} />
        <div className="tab" data-tauri-drag-region>
          <div className="brand" data-tauri-drag-region>
            <img src={dark ? logoDark : logoLight} alt="Flashr" data-tauri-drag-region />
            <Byline />
          </div>
        </div>
        <div className="topstrip" data-tauri-drag-region>{page !== "backup" && <FilesText lang={lang}><BackupPill go={() => go("backup")} /></FilesText>}<TaskStrip build={build} page={page} go={(p) => go(p as typeof page)} openHealth={(d) => { setProfileTab("health"); openProfile(d, [d]); }} /></div>
        <div className="winbtns">
          <button className="dot-btn min" title={t.winMin} onClick={() => api.windowAction("min")}><Icon name="min" /></button>
          <button className="dot-btn max" title={t.winMax} onClick={() => api.windowAction("max")}><Icon name="max" /></button>
          <button className="dot-btn close" title={t.winClose} onClick={() => api.windowAction("close")}><Icon name="close" /></button>
        </div>
        <nav className="dock">
          <span className="dock-ind" />
          <NavBtn icon="home" label={t.navHome} active={page === "home"} onClick={() => go("home")} />
          <NavBtn icon="usb" label={t.navNew} active={page === "wizard"} onClick={() => go("wizard")} />
          <NavBtn icon="store" label={t.navStore} active={page === "catalog"} onClick={() => go("catalog")} />
          <NavBtn icon="share" label={t.nb.nav} active={page === "netboot"} onClick={() => go("netboot")} />
          <NavBtn icon="save" label="Backup" active={page === "backup"} onClick={() => go("backup")} />
          <NavBtn icon="wrench" label={t.navRepair} active={page === "repair"} onClick={() => go("repair")} />
          <span className="dock-fill" />
          <NavBtn icon="history" label={t.navLog} active={page === "log"} onClick={() => go("log")} />
          <NavBtn icon="info" dot={!!waiting} label={waiting ? `${t.navAbout} · ${fill(t.spNew, { v: waiting.version })}` : t.navAbout} active={page === "about"} onClick={() => go("about")} />
          <div className="lang-wrap">
            <button className={"nav-btn lang-btn" + (langOpen ? " open" : "")} onClick={() => setLangOpen(!langOpen)}>
              <span className="lang-code">{lang.toUpperCase()}</span>{!langOpen && <span className="tip">{t.navLang}</span>}
            </button>
            {langOpen && (
              <div className="lang-menu" onMouseLeave={() => setLangOpen(false)}>
                {LANGS.map((l) => (
                  <button key={l.id} className={l.id === lang ? "on" : ""} onClick={() => { setLang(l.id); setLangOpen(false); }}>
                    <span className="lang-code">{l.id.toUpperCase()}</span>{l.label}
                  </button>
                ))}
              </div>
            )}
          </div>
          <NavBtn icon={dark ? "sun" : "moon"} label={dark ? t.navLight : t.navDark} active={false} onClick={() => setDark(!dark)} />
        </nav>
        <div className="body">
          {page !== "home" && <Blocks />}
          <main className="main">
            {page === "home" && <Home key={homeKey} onStart={() => go("wizard")} onCatalog={() => go("catalog")} catalog={catalog} onStick={openProfile} onSet={() => setSetsOpen(true)} />}
            {page === "backup" && <FilesText lang={lang}><BackupPage /></FilesText>}
            {page === "log" && <LogPage />}
            {page === "netboot" && catalog && <NetbootPage catalog={catalog} />}
            {page === "repair" && catalog && <RepairPage catalog={catalog} onNew={() => go("wizard")} />}
            {catalog && (page === "wizard" || build) && <div className="wiz-keep" hidden={page !== "wizard"}><Wizard key={wizKey} preset={preset} catalog={catalog} onExit={() => go("home")} onMore={() => go("catalog")} onStatus={setBuild} /></div>}
            {page === "catalog" && catalog && <CatalogPage catalog={catalog} onNew={() => go("wizard")} onOwn={async () => { setAllSticks(await api.listDisks().catch(() => [])); setDropped([]); }} />}
            {page === "about" && catalog && <About waiting={waiting} onUpdate={() => setAppUpd(waiting)} catalog={catalog} onNews={() => setNews(true)} lang={lang} setLang={setLang} />}
          </main>
          <FilesText lang={lang}><PickHost /></FilesText>
          {catalog && <CatWatch catalog={catalog} />}
          {dragging && <div className="drop-zone"><div><Icon name="plus" /><h2>{t.dropTitle}</h2><span>{t.dropSub}</span></div></div>}
          {dropped && <DropFlow paths={dropped} sticks={allSticks} onClose={() => { setDropped(null); setHomeKey((k) => k + 1); }} />}
          {setsOpen && <OpenSet onSet={gotSet} onClose={() => setSetsOpen(false)} />}
          {incoming && catalog && <ReviewSet set={incoming} catalog={catalog} busy={build?.state === "busy"} onClose={() => setIncoming(null)} onMake={(withDeploy) => { if (withDeploy && incoming.deploy) setupFromSet(incoming.deploy.apps, incoming.deploy.set); setPreset(incoming); setIncoming(null); setProfile(null); setBuild(null); setWizKey((k) => k + 1); setPage("wizard"); }} />}
          {appUpd && <AppUpdateDialog u={appUpd} onClose={() => setAppUpd(null)} />}
          {news && <WhatsNew onClose={() => { setNews(false); try { localStorage.setItem("flashr-seen", APP_VERSION); } catch { /* */ } }} />}
          {profile && catalog && <StickProfile disk={profile} all={allSticks} catalog={catalog} startTab={profileTab} onClose={() => { setProfile(null); setProfileTab("info"); }} onChanged={() => { setHomeKey((k) => k + 1); api.listDisks().then((l) => { setAllSticks(l); setProfile((p) => p && (l.find((d) => d.id === p.id) ?? p)); }).catch(() => {}); }} />}
        </div>
      </div>
    </T.Provider>
  );
  return api.isDemo ? <DemoFrame note={t.demoNote}>{app}</DemoFrame> : app;
}

/** "by Compassbytes": Compass in inkt, bytes in het blauw van het logo. */
const Byline = () => <span className="byline">by <b>Compass</b><i>bytes</i></span>;

/** Alleen in de browser-demo: toont de app als venster op een bureaublad. */
function DemoFrame({ children, note }: { children: React.ReactNode; note: string }) {
  const [scale, setScale] = useState(1);
  const [intro, setIntro] = useState(true);
  useEffect(() => {
    const fit = () => setScale(Math.min(1, (window.innerWidth - 32) / 1180, (window.innerHeight - 64) / 760));
    fit();
    window.addEventListener("resize", fit);
    return () => window.removeEventListener("resize", fit);
  }, []);
  return (
    <div className="desktop">
      {intro
        ? <StickSplash onDone={() => setIntro(false)} />
        : <div className="window" style={{ transform: `scale(${scale})` }}>{children}</div>}
      <p className="desktop-note">{note}</p>
    </div>
  );
}

/** Klein opstartschermpje in de vorm van een liggende Flashr-stick, zoals bij games. */
export function StickSplash({ onDone }: { onDone: () => void }) {
  const [leaving, setLeaving] = useState(false);
  const [status, setStatus] = useState("");
  const t = STRINGS[initialLang()];
  useEffect(() => {
    const quick = reducedMotion();
    let alive = true;
    const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));
    // De balk loopt in stappen vol (flow.css, .sp-fill); de tekst in de lip loopt daarmee gelijk.
    const steps = t.bootSteps.split("|");
    const timers = steps.map((s, i) => setTimeout(() => { if (alive) setStatus(s); }, quick ? 0 : 500 + i * 950));
    // Online kijken naar nieuwe catalogus en app-versie; offline of traag = gewoon doorstarten.
    let found: api.AppUpdate | null = null;
    let result = t.bootReady;
    const check = Promise.race([
      api.startupCheck().then((r) => {
        if (r.update) { found = r.update; result = fill(t.bootNew, { v: r.update.version }); }
        else if (r.catalog === "updated") result = t.bootCat;
        else if (r.catalog === "offline" || (r.catalog !== "off" && !r.checked)) result = t.bootOff;
      }).catch(() => { result = t.bootOff; }),
      wait(7000),
    ]);
    Promise.all([wait(quick ? 300 : 5300), check]).then(() => {
      if (!alive) return;
      setStatus(result);
      // Update niet hier installeren: de app zelf vraagt "Nu bijwerken" of "Later"
      if (found) api.updateLater(found);
      setTimeout(() => {
        if (!alive) return;
        setLeaving(true);
        setTimeout(onDone, quick ? 200 : 450);
      }, 700);
    });
    return () => { alive = false; timers.forEach(clearTimeout); };
  }, []);
  return (
    <div className={"stick-splash" + (leaving ? " leaving" : "")} data-tauri-drag-region>
      <StickView>
        <span className="sp-fill" />
        <span className="sp-word"><svg viewBox="215 258 86 144" aria-hidden><path transform="rotate(14 258 330)" d="M237.7 264.5 L292.8 264.5 L286.6 285.3 L260.6 285.3 L256.4 301.9 L284.5 301.9 L232.5 395.5 L245.0 323.8 L223.2 323.8 Z" /></svg><img src={word} alt="Flashr" /></span>
      </StickView>
      <span className="sp-status" role="status">{status}</span>
    </div>
  );
}

function NavBtn(p: { icon: string; label: string; active: boolean; dot?: boolean; onClick: () => void }) {
  return (
    <button className={"nav-btn" + (p.active ? " active" : "")} onClick={p.onClick}>
      <Icon name={p.icon} />{p.dot && <span className="nav-badge">1</span>}<span className="tip">{p.label}</span>
    </button>
  );
}

const LINE: Record<string, string> = {
  qr: "M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h2.500v2.500H14zM20 14v2.500M17.500 20H20v-1M14 20v-.5",
  home: "M4 11l8-7 8 7v8a1.5 1.5 0 0 1-1.5 1.5h-13A1.5 1.5 0 0 1 4 19zM9.5 20v-6h5v6",
  plus: "M12 5v14M5 12h14",
  store: "M4 4h6.5v6.5H4zM13.5 4H20v6.5h-6.5zM4 13.5h6.5V20H4zM13.5 13.5H20V20h-6.5z",
  wrench: "M14.5 6.5a4 4 0 0 1 5-1l-2.8 2.8 1 2 2.2.2L22 8a4.5 4.5 0 0 1-6.3 5L8 20.5a2 2 0 0 1-3-3L12.5 10a4.5 4.5 0 0 1 2-3.5z",
  share: "M9.5 3h5v5h-5zM3 16h5v5H3zM16 16h5v5h-5zM12 8v4M5.5 16v-2.5h13V16",
  history: "M4 12a8 8 0 1 0 2.5-5.8M4 4v4h4M12 8v4.5l3 2",
  info: "M12 3.5a8.5 8.5 0 1 0 0 17 8.5 8.5 0 0 0 0-17zM12 11v5.5M12 7.5v.1",
  moon: "M20 14.5A8.5 8.5 0 1 1 9.5 4 6.8 6.8 0 0 0 20 14.5z",
  copy: "M8 8h12v12H8zM16 8V4H4v12h4",
  users: "M9 11a3.5 3.5 0 1 0 0-7 3.5 3.5 0 0 0 0 7zM2.5 20c0-4 3-6 6.5-6s6.5 2 6.5 6M16 4.5a3.5 3.5 0 0 1 0 6M18 14.5c2.3.8 3.5 2.8 3.5 5.5",
  gift: "M4 10h16v10H4zM3 7h18v3H3zM12 7v13M12 7c-5 0-5-4-2.5-4S12 7 12 7s0-4 2.5-4S17 7 12 7",
  usb: "M8 9h8v9a3 3 0 0 1-3 3h-2a3 3 0 0 1-3-3zM9.5 9V3h5v6",
  download: "M12 4v12M6 10.5l6 6 6-6M5 20.5h14",
  eye: "M2.500 12S6 5.500 12 5.500 21.500 12 21.500 12 18 18.500 12 18.500 2.500 12 2.500 12zM12 9.200a2.800 2.800 0 1 1 0 5.600 2.800 2.800 0 0 1 0-5.600z",
  lock: "M6 11h12v9H6zM8.5 11V8a3.5 3.5 0 0 1 7 0v3",
  chevR: "M9.5 6l6 6-6 6",
  chevron: "M9.5 6l6 6-6 6",
  refresh: "M19.5 12a7.5 7.5 0 1 1-2.3-5.4M19.5 3.5v4h-4",
  search: "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM20 20l-4-4",
  shield: "M12 3l7.5 3v5.5c0 4.5-3 8-7.5 9.5-4.5-1.5-7.5-5-7.5-9.5V6zM8.5 12l2.5 2.5 4.5-5",
  check: "M5 12.5l4.5 4.5L19 7.5",
  close: "M7 7l10 10M17 7L7 17",
  power: "M12 4v8M7 7a7 7 0 1 0 10 0",
  gauge: "M4 17a8.5 8.5 0 1 1 16 0M12 15l4-5",
  bug: "M8 9a4 4 0 0 1 8 0v6a4 4 0 0 1-8 0zM4 8l4 2M20 8l-4 2M3 14h5M16 14h5M5 20l3.5-3M19 20l-3.5-3",
  disk: "M4 5h16v14H4zM8 15h.01M12 15h4",
  windows: "M4 5.5l7-1V11H4zM13 4.2L20 3v8h-7zM4 13h7v6.5l-7-1zM13 13h7v8l-7-1.2z",
  key: "M8 11a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM11 12l8-8M16 7l3 3",
  monitor: "M3 5h18v11H3zM9 20h6M12 16v4",
  eraser: "M5 14l8-9 6 5.5L11.5 19H8zM5 21h14",
  compare: "M4 8h14M14 4l4 4-4 4M20 16H6M10 12l-4 4 4 4",
  sparkle: "M12 3v8M8 11h8l2 9H6zM10 16v4M14 16v4",
  card: "M3 6h18v12H3zM6.5 14h5M15 10h3v4h-3z",
  save: "M5 4h11l3 3v13H5zM8 4v5h7V4M8 20v-6h8v6",
  chart: "M5 20V11M12 20V4M19 20v-6",
  globe: "M12 3.5a8.5 8.5 0 1 0 0 17 8.5 8.5 0 0 0 0-17zM3.5 12h17M12 3.5c5 5 5 12 0 17M12 3.5c-5 5-5 12 0 17",
  arrow: "M5 12h14M13 6l6 6-6 6",
  gear: "M5 7h8M17 7h2M5 17h2M11 17h8M15 4.5v5M9 14.5v5",
  sun: "M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM12 2.5v2M12 19.5v2M2.5 12h2M19.5 12h2M5.3 5.3l1.4 1.4M17.3 17.3l1.4 1.4M5.3 18.7l1.4-1.4M17.3 6.7l1.4-1.4",
  folder: "M3.5 6h6l2 2.5h9V19h-17z",
  min: "M6 12h12",
  max: "M7 7h10v10H7z",
  chevL: "M14.5 6l-6 6 6 6",
  play: "M8 5l11 7-11 7z",
};
export function Icon({ name }: { name: string }) {
  return LINE[name]
    ? <svg className="icon line" viewBox="0 0 24 24" aria-hidden><path d={LINE[name]} /></svg>
    : <svg className="icon" viewBox="0 0 24 24" aria-hidden><path d={FILLED[name]} fill="currentColor" /></svg>;
}
const FILLED: Record<string, string> = {
  star: "M12 2l2.9 6.6 7.1.6-5.4 4.7 1.6 7L12 17.3 5.8 21l1.6-7L2 9.2l7.1-.6z",
  flag: "M5 2h2v20H5zm3 1h11l-2.5 4.5L19 12H8z",
};

/** Handgetekend lijntje onder een woord. */
const Squiggle = () => (
  <svg className="squiggle" viewBox="0 0 120 12" preserveAspectRatio="none" aria-hidden><path d="M2 8 C 20 2, 34 11, 52 6 S 86 3, 118 7" /></svg>
);

/* ---------- Start ---------- */
/** Nette naam voor een eigen of Windows-bestand op de stick. */
export function ownName(f: string): string {
  const w = winNumber(f) ?? (/CLIENT.*x64FRE/i.test(f) ? (/^1\d{4}\./.test(f) ? "10" : "11") : null);
  if (w) { const lang = winLang(f); return `Windows ${w}${lang ? ` (${lang})` : ""}`; }
  return f.replace(/\.(iso|img|wim|vhdx?|efi)$/i, "").replace(/[_]+/g, " ");
}

const UseBar = ({ disk }: { disk: UsbDisk }) => disk.freeBytes == null ? null
  : <span className="use-bar"><i style={{ width: `${Math.min(100, Math.max(1, (1 - disk.freeBytes / (disk.sizeBytes || 1)) * 100))}%` }} /></span>;

/** Op Home, bij de muis op een stick: elke kleur met naam en grootte. */
function PeekKey({ disk, items }: { disk: UsbDisk; items: Item[] }) {
  const gb = useGb(), { parts } = useParts(disk, items);
  return <ul className="sk-chips">{parts.slice(0, 6).map((p) => <li key={p.id}><i style={{ background: p.color }} />{p.name} <b>{gb(p.size)}</b></li>)}</ul>;
}
/** Het stickje onder de Catalogus: klik voor de uitleg. */
function FootStick({ disk, items, catalog, onPick }: { disk: UsbDisk; items: Item[]; catalog: Item[]; onPick: (i: Item) => void }) {
  const w = keyTexts(useT().locale), [open, setOpen] = useState(false);
  useEffect(() => { if (!open) return; const k = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false); addEventListener("keydown", k); return () => removeEventListener("keydown", k); }, [open]);
  return <>
    <button className="sk-open" title={w.see} aria-label={w.see} aria-expanded={open} onClick={() => setOpen(!open)}><StickFill disk={disk} items={items} /></button>
    <button className="sk-see" onClick={() => setOpen(!open)}>{w.see}</button>
    {open && <div className="sk-pop" role="dialog" aria-label={w.see}><button className="round-btn" onClick={() => setOpen(false)}><Icon name="close" /></button><StickKey disk={disk} items={items} catalog={catalog} more onPick={(i) => { setOpen(false); onPick(i); }} /></div>}
  </>;
}

/** Percentage 0–100, nooit erboven of eronder. */
const pc = (f: number) => Math.round(Math.min(1, Math.max(0, f || 0)) * 100);

function Home({ onStart, onCatalog, catalog, onStick, onSet }: { onSet: () => void; onStart: () => void; onCatalog: () => void; catalog: Catalog | null; onStick: (d: UsbDisk, all: UsbDisk[]) => void }) {
  const t = useT(); const gb = useGb(); const rt = useR();
  const [disks, setDisks] = useState<UsbDisk[] | null>(null);
  const refresh = () => { setDisks(null); api.listDisks().then(setDisks).catch(() => setDisks([])); };
  useEffect(refresh, []);
  const [updates, setUpdates] = useState(0);
  const [cmp, setCmp] = useState(false);
  useEffect(() => {
    if (!disks) return;
    Promise.all(disks.filter((d) => d.hasEngine).map((d) => api.outdatedItems(d.id).catch(() => []))).then((r) => setUpdates(r.flat().length));
  }, [disks]);
  const ready = !!disks?.length;
  const flashrSticks = disks?.filter((d) => d.hasEngine).length ?? 0;
  // Muis op een stick: laat groot zien wat erop staat
  const [peek, setPeek] = useState<UsbDisk | null>(null);
  const [has, setHas] = useState<Record<string, string[]>>({});
  useEffect(() => { disks?.filter((d) => d.hasEngine).forEach((d) => api.installedItems(d.id).then((ids) => setHas((o) => ({ ...o, [d.id]: ids }))).catch(() => {})); }, [disks]);
  return (
    <div className="page dash">
      <section className={"hero-card" + (peek ? " peek" : "")}>
        <Blocks kind="hero" />
        <div className="hero-mid">
          <div className="hero-intro">
            <Logo3D />
            <div className="hero-text">
              <span className={"chip" + (ready ? " ok" : "")}>{disks === null ? t.looking : ready ? t.found : t.waiting}</span>
              {ready
                ? <h1>{t.readyA} <span className="mark-word">{t.readyB}<Squiggle /></span></h1>
                : <h1>{t.insertA} <span className="mark-word">{t.insertB}<Squiggle /></span> {t.insertC}</h1>}
              <p className="muted">{t.whatToDo}</p>
            </div>
          </div>
          <div className="hero-show">{peek && <>
            <div className="hero-stage"><StickFill key={peek.id} disk={peek} items={catalog?.items.filter((i) => has[peek.id]?.includes(i.id)) ?? []} /></div>
            <PeekKey key={peek.id + "k"} disk={peek} items={catalog?.items.filter((i) => has[peek.id]?.includes(i.id)) ?? []} />
            <p><b>{peek.name}</b><span className="muted">{peek.freeBytes != null ? fill(t.spFree, { f: gb(peek.freeBytes), t: gb(peek.sizeBytes) }) : gb(peek.sizeBytes)}</span></p>
          </>}</div>
        </div>
        <div className="actions">
          <button className="action main" onClick={onStart} disabled={!ready}>
            <span className="action-icon"><Icon name="plus" /></span>
            <span className="grow"><strong>{t.newTitle}</strong><span>{t.newSub}</span></span>
            <span className="arrow"><Icon name="arrow" /></span>
          </button>
          <button className="action" onClick={onCatalog}>
            <span className="action-icon"><Icon name="store" /></span>
            <span className="grow"><strong>{t.addTitle}</strong><span>{flashrSticks ? t.addSubHas : t.addSubNone}</span></span>
            <span className="arrow"><Icon name="arrow" /></span>
          </button>
        </div>
      </section>
      <div className="side">
        <section className="card panel sticks-card" onMouseLeave={() => setPeek(null)}>
          <div className="panel-head"><strong>{t.yourSticks}</strong>
            <span className="head-btns">
              {(disks?.length ?? 0) >= 2 && <button className="round-btn" title={t.cmpTitle} onClick={() => setCmp(true)}><Icon name="compare" /></button>}
              <button className="round-btn" title={t.rescan} onClick={refresh}><Icon name="refresh" /></button>
            </span></div>
          {disks === null && <p className="muted small">{t.searching}</p>}
          {disks?.length === 0 && <p className="muted small">{t.nothing}</p>}
          <div className="stick-list">{disks?.map((d) => (
            <button key={d.id} className="stick-row" title={t.openProfile} onClick={() => onStick(d, disks)} onMouseEnter={() => setPeek(d)} onFocus={() => setPeek(d)} onBlur={() => setPeek(null)}>
              <span className="si-wrap"><StickIcon disk={d} size={70} /><WarnDot disk={d} /></span>
              <span className="grow"><strong>{d.name}</strong><span className="muted small">{gb(d.sizeBytes)}{d.mount ? ` · ${shortMount(d.mount)}` : ""}</span><UseBar disk={d} /></span>
              {d.hasEngine && <span className="pill">Flashr</span>}
              <span className="chev"><Icon name="chevR" /></span>
            </button>
          ))}</div>
        </section>
        {cmp && disks && catalog && <CompareSticks sticks={disks} catalog={catalog} onClose={() => setCmp(false)} />}
        {updates > 0 && (
          <button className="card panel upd-card" onClick={onCatalog}>
            <span className="upd-dot"><Icon name="refresh" /></span>
            <strong>{fill(t.updAvail, { n: updates })}</strong>
            <span className="arrow"><Icon name="chevR" /></span>
          </button>
        )}
        <button className="card panel upd-card rc-home" onClick={onSet}>
          <span className="upd-dot"><Icon name="qr" /></span>
          <span className="grow"><strong>{rt.open}</strong><span className="muted small">{rt.openSub}</span></span>
          <span className="arrow"><Icon name="chevR" /></span>
        </button>
        <section className="card panel note">
          <Blocks kind="small" />
          <strong>{t.alwaysChecked}</strong>
          <p className="muted small">{t.alwaysCheckedSub}</p>
          {catalog && <p className="muted small">{fill(t.appsInCatalog, { n: catalog.items.length })}</p>}
        </section>
      </div>
    </div>
  );
}

/* ---------- Stappenplan ---------- */
export type BuildStatus = { state: "busy" | "ok" | "error"; pct: number; stick: string } | null;
function Wizard({ catalog, onExit, onMore, onStatus, preset }: { preset?: StickSet | null; catalog: Catalog; onExit: () => void; onMore?: () => void; onStatus?: (s: BuildStatus) => void }) {
  const t = useT(); const gb = useGb();
  const [step, setStep] = useState(0);
  const bodyRef = useRef<HTMLDivElement>(null);
  useEffect(() => { bodyRef.current?.scrollTo(0, 0); }, [step]);
  const [disks, setDisks] = useState<UsbDisk[] | null>(null);
  const [disk, setDisk] = useState<UsbDisk | null>(null);
  const [selected, setSelected] = useState<Set<string>>(() => new Set(preset?.items.filter((id) => catalog.items.some((i) => i.id === id && i.manual == null))));
  const [custom, setCustom] = useState<string[]>([]);
  const [mode, setMode] = useState<"fresh" | "keep" | "update">("fresh");
  const fresh = mode !== "update";
  const wipes = mode === "fresh";
  const [fs, setFs] = useState<"exfat" | "ntfs" | "fat32">("exfat");
  const [reserve, setReserve] = useState(0);
  const [gpt, setGpt] = useState(false);
  const [secureBoot, setSecureBoot] = useState(true);
  // Een schone stick met Secure Boot is altijd GPT met NTFS (of FAT32) en een verborgen deel met startbestanden
  const signed = mode === "fresh" && secureBoot;
  const useFs = signed && fs === "exfat" ? "ntfs" : fs;
  const useGpt = signed || gpt;
  const [bootStyle, setBootStyle] = useState<api.BootStyle>(preset?.look ?? "light");
  const [dnOpen, setDnOpen] = useState(false);
  const [confirmWipe, setConfirmWipe] = useState(false);
  const [progress, setProgress] = useState<Record<string, Progress>>({});
  const [result, setResult] = useState<"busy" | "ok" | string | null>(null);
  // Doneer-popup: één keer per klaar-moment, even na het klaar-scherm
  useEffect(() => { if (result !== "ok") return; const id = setTimeout(() => setDnOpen(true), 1200); return () => clearTimeout(id); }, [result]);
  const [many, setMany] = useState(false);
  // Snelstart: alleen een vraag op deze pagina; nee wordt onthouden
  const [guide, setGuide] = useState<"ask" | "on" | "off">(() => { if (preset) return "off"; try { return (localStorage.getItem("flashr-guide") as "off" | null) ?? "ask"; } catch { return "ask"; } });
  const guideOff = () => { setGuide("off"); try { localStorage.setItem("flashr-guide", "off"); } catch { /* */ } };
  const [multi, setMulti] = useState<UsbDisk[]>([]);
  const [copies, setCopies] = useState<Record<string, { p: number; state: "waiting" | "running" | "done" | "error"; err?: string; msg?: string; mbs?: number; eta?: number }>>({});
  const [speed, setSpeed] = useState<number[]>([]);
  const sample = useRef<{ t: number; b: number } | null>(null);
  const targets = many ? multi : disk ? [disk] : [];
  // Voortgang doorgeven aan het balkje bovenin, zodat je weg kunt klikken en terug kunt komen
  useEffect(() => {
    if (!onStatus) return;
    if (result === null) { onStatus(null); return; }
    const keys = ["engine", "prepare", "theme", "downloads", "custom", "finish"];
    const pct = result === "ok" ? 1 : keys.reduce((a, k) => { const p = progress[k]; return a + (!p ? 0 : p.state === "running" ? p.progress : 1); }, 0) / keys.length;
    onStatus({ state: result === "busy" ? "busy" : result === "ok" ? "ok" : "error", pct, stick: targets[0]?.name ?? "" });
  }, [result, progress]);

  const refresh = () => { setDisks(null); api.listDisks().then(setDisks).catch(() => setDisks([])); };
  useEffect(refresh, []);

  const toggleRaw = (id: string) => setSelected((s) => { const n = new Set(s); n.has(id) ? n.delete(id) : n.add(id); return n; });
  // Windows: 10/11 = taal kiezen (Flashr haalt hem bij Microsoft), 7/8.1 = eigen ISO kiezen
  const [winPicks, setWinPicks] = useState<Record<string, { session: string; sku: string; label: string }>>({});
  // Windows uit een stickset: zelfde taal opzoeken bij Microsoft; lukt dat niet, dan kies je hem zelf in stap 3
  const [noWin, setNoWin] = useState<string[]>([]); const rt = useR();
  useEffect(() => { preset?.win.forEach(async (w) => {
    try {
      const l = await api.winLanguages(w.id), hit = l.langs.find((x) => sameLang(x.language, w.lang));
      if (!hit) throw new Error("no such language");
      setWinPicks((o) => ({ ...o, [w.id]: { session: l.session, sku: hit.id, label: hit.label ?? hit.language } })); setSelected((s) => new Set(s).add(w.id));
    } catch { setNoWin((o) => [...o, `Windows ${w.id.slice(3)} (${w.lang})`]); }
  }); }, []);
  const [winAsk, setWinAsk] = useState<Item | null>(null);
  const toggle = (id: string) => {
    const it = catalog.items.find((i) => i.id === id);
    if (it?.manual == null) return toggleRaw(id);
    if (selected.has(id)) { toggleRaw(id); setWinPicks((w) => { const n = { ...w }; delete n[id]; return n; }); return; }
    if (it.manual && !msWin(it)) api.openLink(it.manual);
    else if (it.manual) setWinAsk(it);
    else api.pickIsos().then((r) => { if (r.length) setCustom((c) => [...new Set([...c, ...r])]); });
  };
  const chosen = catalog.items.filter((i) => selected.has(i.id));
  // Windows op maat: alleen als er een Windows 10 of 11 bij zit
  const { win: winSet, useWin, list: winApps } = useSetup(); const wText = useW();
  const hasWin = Object.keys(winPicks).length > 0 || custom.some((c) => api.winIso(baseName(c)));
  const winBad = hasWin && useWin ? api.winCheck(winSet) : null;
  const deploy = hasWin && useWin && (winApps.some((p) => !p.off) || !api.winSame(api.winTrim(winSet), api.WIN_EMPTY)) ? helperTexts(wText) : undefined;
  // Ruimtebewaker in de wizard: OS'en + tools + eigen bestanden tegen de kleinste gekozen stick
  const ownBytes = custom.reduce((a, c) => { const i = imgCache[c]; return a + (i && i !== "err" ? i.sizeBytes : 0); }, 0);
  const totalBytes = chosen.reduce((a, i) => a + i.sizeBytes, 0) + ownBytes;
  const smallest = targets.length ? targets.reduce((m, d) => (d.sizeBytes < m.sizeBytes ? d : m)) : disk;
  const wizRoom = !smallest ? 0 : mode === "fresh" ? Math.max(0, smallest.sizeBytes * 0.97 - (reserve + (signed ? api.startMb(smallest.sizeBytes) : 0)) * 1024 * 1024) : smallest.freeBytes ?? smallest.sizeBytes;
  const fits = !smallest || totalBytes <= wizRoom;
  // FAT32 kan geen bestanden van 4 GB of groter bevatten
  const stickFs = mode === "update" ? (disk?.filesystem ?? "").toLowerCase() : fs;
  const fatBlock = /fat32|vfat|^fat$/.test(stickFs) && chosen.some((i) => i.sizeBytes >= 4 * 1024 ** 3);

  const canNext = [
    many ? multi.length >= 2 : !!disk,
    true,
    !winBad,
    true,
    !winBad && fits && !fatBlock && (!wipes || confirmWipe) && (chosen.length > 0 || custom.length > 0 || fresh),
    false,
  ][step];

  // Snelheid meten tijdens downloaden/schrijven: MB/s per halve seconde
  const track = (p: Progress) => {
    if (p.step !== "downloads" || p.state !== "running") return;
    const now = performance.now(), b = p.progress * Math.max(totalBytes, 1);
    const last = sample.current;
    if (!last) { sample.current = { t: now, b }; return; }
    if (now - last.t < 500) return;
    // In de demo is alles nep en razendsnel: laat dan een realistische USB-snelheid zien
    const mbs = api.isDemo ? 22 + Math.sin(now / 900) * 6 + Math.random() * 5 : Math.max(0, (b - last.b) / ((now - last.t) / 1000) / 1e6);
    sample.current = { t: now, b };
    setSpeed((v) => [...v.slice(-59), mbs]);
  };
  // Meerdere sticks: voortgang, snelheid en resttijd per stick
  const [pre, setPre] = useState<{ p: number; msg: string; mbs: number; eta: number } | null>(null);
  const meter = useRef<Record<string, { t: number; b: number; mbs: number }>>({});
  const rate = (key: string, bytes: number, total: number) => {
    const now = performance.now(), m = meter.current[key];
    if (!m) { meter.current[key] = { t: now, b: bytes, mbs: 0 }; return { mbs: 0, eta: 0 }; }
    if (now - m.t >= 800) {
      const inst = Math.max(0, (bytes - m.b) / ((now - m.t) / 1000) / 1e6);
      meter.current[key] = { t: now, b: bytes, mbs: m.mbs ? m.mbs * 0.7 + inst * 0.3 : inst };
    }
    const mbs = api.isDemo ? 24 + Math.random() * 4 : meter.current[key].mbs;
    return { mbs, eta: mbs > 0.2 ? Math.max(0, (total - bytes) / 1e6 / mbs) : 0 };
  };
  async function build() {
    if (!disk) return;
    wizStopped = false;
    setStep(5); setResult("busy"); setProgress({}); setSpeed([]); sample.current = null; meter.current = {}; setPre(null);
    const detail = [...chosen.map((i) => `${i.name} ${i.version}`), ...custom.map(baseName)].join(", ");
    const windows = Object.entries(winPicks).map(([id, w]) => ({ product: id, session: w.session, sku: w.sku, label: `${catalog.items.find((i) => i.id === id)?.name ?? "Windows"} · ${w.label}` }));
    const itemIds = [...selected].filter((id) => !winPicks[id]);
    if (!many) {
      try {
        // Windows haalt de app zelf op tijdens de downloadstap, in de volgorde van het stappenplan
        await api.startBuild(
          { diskId: disk.id, itemIds, customIsos: [...custom], windows, mode, gpt: useGpt, secureBoot, filesystem: useFs, reserveMb: reserve, useLibrary: offline(), extraDir: t.extraDir, bootStyle, deploy, job: "wizard" },
          (p) => { setProgress((old) => ({ ...old, [p.step]: p })); track(p); },
        );
        api.addLog({ stick: disk.name, action: mode === "update" ? "add" : "make", detail, bytes: totalBytes });
        setResult("ok");
      } catch (e) { setResult(String(e)); }
      return;
    }
    // Meerdere sticks: eerst alles één keer downloaden en controleren op de pc,
    // daarna schrijven alle sticks tegelijk vanaf de pc (niet van stick naar stick).
    setCopies(Object.fromEntries(targets.map((d) => [d.id, { p: 0, state: "waiting" as const }])));
    let got: api.Prefetched;
    try {
      got = await api.prefetch(itemIds, windows, offline(), (x) => { const r = rate("pre", x.done, x.total); setPre({ p: x.progress, msg: x.message, ...r }); });
    } catch (e) { setResult(String(e)); return; }
    setPre(null);
    // Afgekeurde downloads niet per stick opnieuw proberen, wel melden
    const good = itemIds.filter((id) => !got.failed.some((f) => f.id === id));
    for (const step of ["failed", "offline"]) {
      const ids = got.failed.filter((f) => f.reason === step).map((f) => f.id);
      if (ids.length) setProgress((old) => ({ ...old, [step]: { step, state: "done", progress: 1, message: catalog.items.filter((i) => ids.includes(i.id)).map((i) => i.name).join(", ") } }));
    }
    const winBytes = windows.length * 7e9;
    const stickBytes = totalBytes + winBytes;
    const one = async (d: UsbDisk) => {
      if (wizStopped) throw new Error("Stopped by you.");
      setCopies((c) => ({ ...c, [d.id]: { p: 0, state: "running", msg: t.sWaiting } }));
      delete meter.current[d.id];
      await api.startBuild(
        { diskId: d.id, itemIds: good, customIsos: [...custom, ...got.windows], windows: [], mode, gpt: useGpt, secureBoot, filesystem: useFs, reserveMb: reserve, fromDir: got.dir, extraDir: t.extraDir, bootStyle, deploy, job: "wizard" },
        (p) => {
          if (d.id === targets[0].id) setProgress((old) => ({ ...old, [p.step]: p }));
          // Bytes op de stick: catalogus-downloads, daarna eigen bestanden en Windows
          const b = p.step === "downloads" ? p.progress * totalBytes * (totalBytes / Math.max(stickBytes, 1))
            : p.step === "custom" ? (totalBytes - ownBytes) + p.progress * (ownBytes + winBytes)
            : p.step === "finish" ? stickBytes : 0;
          const r = rate(d.id, Math.min(b, stickBytes), stickBytes);
          setCopies((c) => ({ ...c, [d.id]: { p: stickBytes ? Math.min(1, b / stickBytes) : p.progress, state: "running", msg: p.message, ...r } }));
        });
      setCopies((c) => ({ ...c, [d.id]: { p: 1, state: "done" } }));
      api.addLog({ stick: d.name, action: "make", detail, bytes: stickBytes });
    };
    // Alles tegelijk; lukt een stick niet tegelijk met de rest, dan daarna nog één keer alleen
    const failed: UsbDisk[] = [];
    await Promise.all(targets.map((d) => one(d).catch(() => { failed.push(d); })));
    for (const d of failed) {
      try { await one(d); } catch (e) { setCopies((c) => ({ ...c, [d.id]: { p: 0, state: "error", err: String(e) } })); }
    }
    // Tijdelijke downloads weg als de offline map uit staat (Windows altijd)
    api.prefetchClean().catch(() => {});
    setResult(wizStopped && failed.length === targets.length ? "Stopped by you." : "ok");
  }

  const stateText = (id: string, p?: Progress) => !p ? t.sWaiting : p.state === "running" ? (id === "downloads" || id === "custom" || id === "engine" && isWaiting(p.message) ? netMsg(t, p.message) : t.sRunning) : p.state === "done" ? t.sDone : p.state === "skipped" ? t.sSkipped : p.message;

  return (
    <div className="page wizard">
      <div className="wiz-main">
      <ol className="stepper">
        {t.steps.map((s, i) => (
          <li key={s} className={i === step ? "current" : i < step ? "done" : ""}>
            <span className="dot">{i < step ? <Icon name="check" /> : i + 1}</span>{s}
          </li>
        ))}
      </ol>

      <div className="wizard-body" ref={bodyRef}>
        {noWin.length > 0 && step < 5 && <p className="rc-note">{fill(rt.noMs, { x: noWin.join(", ") })}</p>}
        {step === 0 && guide === "ask" && (
          <div className="guide-ask">
            {mascotOn() ? <Flashy mood="wave" size={56} /> : <span className="guide-ico">👋</span>}
            <div className="grow"><strong>{t.gAskTitle}</strong><span className="muted small">{t.gAskSub}</span></div>
            <button className="btn ghost" onClick={guideOff}>{t.gNo}</button>
            <button className="btn primary" onClick={() => { setGuide("on"); setMode("fresh"); setFs("exfat"); setGpt(false); setSecureBoot(true); setReserve(0); }}>{t.gYes}</button>
          </div>
        )}
        {guide === "on" && step < 5 && (
          <div className="guide-tip" key={step}>
            {mascotOn() ? <Flashy mood={step === 4 ? "think" : "wave"} size={54} /> : <span className="guide-num">{step + 1}</span>}
            <span className="grow guide-say">{mascotOn() && <b>Flashy · {step + 1}/5</b>}{t.gTips[step]}</span>
            <button className="link-btn" onClick={() => setGuide("ask")}>{t.gStop}</button>
          </div>
        )}
        {step === 0 && (
          <>
            <Header title={t.pickTitle} sub={t.pickSub}>
              <button className="btn ghost" onClick={refresh}><Icon name="refresh" /> {t.rescan}</button>
            </Header>
            {(disks?.length ?? 0) > 1 && (
              <label className="multi-toggle">
                <span className="grow"><strong>{t.multiTitle}</strong><span className="muted small">{t.multiSub}</span></span>
                <button className={"switch" + (many ? " on" : "")} onClick={() => { setMany(!many); setMulti([]); setDisk(null); setMode("fresh"); setConfirmWipe(false); }}><span /></button>
              </label>
            )}
            {disks === null && <p className="muted">{t.scanning}</p>}
            {disks?.length === 0 && <div className="empty card with-fy"><Flashy mood="sleep" size={70} />{t.noStick}</div>}
            <div className="list">
              {disks?.map((d) => (
                <button key={d.id} className={"card disk" + ((many ? multi.some((x) => x.id === d.id) : disk?.id === d.id) ? " selected" : "")}
                  onClick={() => {
                    setConfirmWipe(false);
                    if (!many) { setDisk(d); setMode(d.hasEngine ? "update" : "fresh"); return; }
                    const next = multi.some((x) => x.id === d.id) ? multi.filter((x) => x.id !== d.id) : [...multi, d];
                    // De kleinste stick bepaalt wat er past
                    setMulti(next); setDisk([...next].sort((a, b) => a.sizeBytes - b.sizeBytes)[0] ?? null); setMode("fresh");
                  }}>
                  {many && <span className={"tick" + (multi.some((x) => x.id === d.id) ? " on" : "")}>{multi.findIndex((x) => x.id === d.id) + 1 || ""}</span>}
                  <span className="si-wrap"><StickIcon disk={d} size={60} /><WarnDot disk={d} /></span>
                  <div className="grow">
                    <strong>{d.name}</strong>
                    <span className="muted">{gb(d.sizeBytes)}{d.mount ? ` · ${shortMount(d.mount)}` : ""}</span>
                  </div>
                  {d.hasEngine && <span className="pill">{t.flashrStick}</span>}
                  {!many && <span className={"tick" + (disk?.id === d.id ? " on" : "")}><Icon name="check" /></span>}
                </button>
              ))}
            </div>
          </>
        )}

        {step === 1 && (
          <>
            <Header title={t.howTitle} sub={t.howSub}><Help text={t.hMode} /></Header>
            <div className="list">
              <Choice on={mode === "fresh"} set={() => setMode("fresh")} title={t.mFresh} note={t.mFreshN} />
              <Choice on={mode === "keep"} set={() => setMode("keep")} title={t.mKeep} note={t.mKeepN} />
              {!many && disk?.hasEngine && <Choice on={mode === "update"} set={() => setMode("update")} title={t.mUpdate} note={t.mUpdateN} />}
            </div>
            {fresh && (
              <div className="card">
                <div className="opt-group">
                  <span>{t.fsTitle} <Help text={t.hFs} /></span>
                  <div className="choice-row">
                    {!signed && <Choice on={fs === "exfat"} set={() => setFs("exfat")} title="exFAT" note={t.fsExfat} />}
                    <Choice on={useFs === "ntfs"} set={() => setFs("ntfs")} title="NTFS" note={t.fsNtfs} />
                    <Choice on={fs === "fat32"} set={() => setFs("fat32")} title="FAT32" note={t.fsFat} />
                  </div>
                </div>
                {!signed && <div className="opt-group">
                  <span>{t.ptTitle} <Help text={t.hPt} /></span>
                  <div className="choice-row">
                    <Choice on={!gpt} set={() => setGpt(false)} title="MBR" note={t.ptMbr} />
                    <Choice on={gpt} set={() => setGpt(true)} title="GPT" note={t.ptGpt} />
                  </div>
                </div>}
                <div className="opt-group">
                  <span>{t.bsTitle}</span>
                  <LookPicker value={bootStyle} set={setBootStyle} tiles />
                </div>
                <label className="check"><input type="checkbox" checked={secureBoot} onChange={(e) => setSecureBoot(e.target.checked)} /> {t.secureBoot} <Help text={t.hSb} /></label>
                {mode === "fresh" && (
                  <label className="check">{t.reserve} <Help text={t.hRes} />
                    <input className="inline-num" type="number" min={0} step={512} value={reserve} onChange={(e) => setReserve(Math.max(0, Number(e.target.value) || 0))} /> MB
                  </label>
                )}
              </div>
            )}
          </>
        )}

        {step === 2 && (
          <>
            <Header title={t.osTitle} sub={t.osSub} />
            <ItemGrid items={catalog.items.filter((i) => i.category === "os")} selected={selected} toggle={toggle} />
            {winAsk && <WinDialog item={winAsk} target="" stick={disk?.name ?? ""} onClose={() => setWinAsk(null)} onPick={(session, sku, label) => { setWinPicks((w) => ({ ...w, [winAsk.id]: { session, sku, label } })); toggleRaw(winAsk.id); }} />}
            <div className="card custom">
              <div className="grow">
                <strong>{t.ownTitle}</strong>
                <span className="muted">{t.ownSub}</span>
                {custom.map((c) => <ImgInfo key={c} path={c} onRemove={() => setCustom(custom.filter((x) => x !== c))} />)}
              </div>
              <div className="btn-col">
                <button className="btn" onClick={async () => setCustom([...new Set([...custom, ...(await api.pickIsos(t.dlg))])])}><Icon name="plus" /> {t.addFile}</button>
                <button className="btn ghost" onClick={() => api.openLink(t.winUrl)}>{t.getWin}</button>
              </div>
            </div>
            {hasWin && <WizSetup />}
          </>
        )}

        {step === 3 && (
          <>
            <Header title={t.toolsTitle} sub={t.toolsSub} />
            <ItemGrid items={catalog.items.filter((i) => i.category === "tool" && i.manual == null)} selected={selected} toggle={toggle} />
          </>
        )}

        {step === 4 && disk && (
          <>
            <Header title={t.revTitle} sub={t.revSub} />
            <div className="card review">
              <Row k={many ? fill(t.multiCount, { n: multi.length }) : t.rStick} v={many ? multi.map((d) => d.name).join(", ") : `${disk.name} (${gb(disk.sizeBytes)})`} />
              <Row k={t.rInstall} v={mode === "fresh" ? `${t.rFresh} · ${useFs.toUpperCase()} · ${useGpt ? "GPT" : "MBR"}` : mode === "keep" ? t.rKeep : t.rUpdate} />
              <Row k={t.rDownloads} v={chosen.length ? chosen.map((i) => i.name).join(", ") : t.none} />
              <Row k={t.rOwn} v={custom.length ? custom.map(baseName).join(", ") : t.none} />
              {deploy && <Row k={wText.nav} v={[winSummary(t, api.winTrim(winSet)), ...winApps.filter((p) => !p.off).map((p) => p.name)].filter(Boolean).join(" · ")} />}
              {!fits && <p className="warn">{t.tooBig}</p>}
              {fatBlock && <p className="warn">{t.fatBig}</p>}
            </div>
            {wipes && <SafeWipe disks={targets} ok={confirmWipe} setOk={setConfirmWipe} />}
          </>
        )}

        {step === 5 && (
          <>
            {result === "ok" ? (
              <div className="ready">
                {mascotOn() ? <span className="ready-fy"><Flashy mood="cheer" size={110} /><span className="ready-badge small"><Icon name="check" /></span></span> : <span className="ready-badge"><Icon name="check" /></span>}
                <h2>{many ? t.doneTitleN : t.doneTitle}</h2>
                {!many && <span className="target-chip"><Icon name="usb" />{disk?.name}</span>}
                {many && <div className="multi-result">{targets.map((d) => {
                  const st = copies[d.id]?.state;
                  return <div key={d.id} className={"multi-row " + st}><span className="state">{st === "done" ? <Icon name="check" /> : "!"}</span>
                    <strong className="grow">{d.name}</strong><span className="muted small">{st === "done" ? t.msDone : (t.errs as Record<string, string[]>)[friendly(copies[d.id]?.err ?? "")][0]}</span>
                    {st === "done" && <EjectButton disk={d} small />}</div>;
                })}</div>}
                {progress.skipped && <p className="warn">{fill(t.skipNote, { n: progress.skipped.message })}</p>}
                {progress.failed && <p className="warn">{fill(t.failNote, { n: progress.failed.message })}</p>}
                {progress.miscopied && <p className="warn">{fill(t.copyNote, { n: progress.miscopied.message })}</p>}
                {progress.offline && <p className="warn">{fill(t.offNote, { n: progress.offline.message })}</p>}
                <p className="muted">{many ? t.rdyHasN : t.rdyHas}</p>
                <div className="ready-list">
                  <span><Icon name="shield" />{t.bootMenu}</span>
                  {chosen.filter((i) => ![progress.skipped, progress.failed, progress.miscopied, progress.offline].some((p) => (p?.message ?? "").split(", ").includes(i.name))).map((i) => <span key={i.id}><AppIcon item={i} size={20} />{i.name}</span>)}
                  {custom.filter((c) => !(progress.miscopied?.message ?? "").split(", ").includes(baseName(c))).map((c) => <span key={c}>{baseName(c)}</span>)}
                </div>
                {speed.length > 2 && <p className="muted small">{fill(t.speedAvg, { a: (speed.reduce((a, b) => a + b, 0) / speed.length).toFixed(1), m: Math.min(...speed).toFixed(1) })}</p>}
                {!many && disk && <EjectButton disk={disk} />}
                <div className="ready-tips">
                  <div><b>1</b><span>{many ? t.rdyT1N : t.rdyT1}</span></div>
                  <div><b>2</b><span>{many ? t.rdyT2N : t.rdyT2}</span></div>
                  <div><b>3</b><span>{many ? t.rdyT3N : t.rdyT3}</span></div>
                </div>
                {progress.unsigned && <p className="muted small ready-sb">{fill(t.sbOff, { n: progress.unsigned.message })}</p>}
                {progress.sbfull && <p className="muted small ready-sb">{fill(t.sbFull, { n: progress.sbfull.message })}</p>}
                {progress.sbbad && <p className="muted small ready-sb">{fill(t.sbBad, { n: progress.sbbad.message })}</p>}
                {secureBoot && mode === "keep" && <p className="muted small ready-sb">{t.rdySb}</p>}
                <button className="btn ghost small donate-again" onClick={() => setDnOpen(true)}><Icon name="gift" /> {t.donate}</button>
                {dnOpen && <DonatePopup onClose={() => setDnOpen(false)} />}
              </div>
            ) : <Header
              title={result === "ok" ? t.doneTitle : result === "busy" ? t.busyTitle : result?.includes("Stopped by you") ? t.hStopped : t.errTitle}
              sub={result === "ok" ? t.doneSub : result === "busy" ? t.busySub : ""}
            />}
            {result !== "ok" && <div className="card build">
              {BUILD_STEPS.map((id) => {
                const q = progress[id], p = q?.state === "running" && result !== "busy" ? undefined : q; // gestopt: niets draait nog
                return (
                  <div key={id} className={"build-row " + (p?.state ?? "waiting")}>
                    <span className="state">{p?.state === "done" ? <Icon name="check" /> : p?.state === "error" ? "!" : p?.state === "skipped" ? "–" : ""}</span>
                    <div className="grow">
                      <strong>{t[BUILD_LABEL[id]] as string}</strong>
                      <span className="muted">{stateText(id, p)}</span>
                      {p?.state === "running" && <div className="bar"><span style={{ transform: `scaleX(${p.progress})` }} /></div>}
                    </div>
                  </div>
                );
              })}
            </div>}
            {result === "busy" && <div className="choice-row center"><StopBtn big onStop={stopWizard} /></div>}
            {result === "busy" && speed.length > 1 && <SpeedGraph data={speed} />}
            {result === "busy" && many && pre && <div className="card multi-result">
              <div className="multi-row running"><span className="state" />
                <div className="grow"><strong>{t.msPre}</strong><span className="muted small"> · {netMsg(t, pre.msg)}</span><div className="bar"><span style={{ transform: `scaleX(${pre.p})` }} /></div></div>
                <span className="muted small ms-num">{Math.round(pre.p * 100)}%{pre.mbs > 0 ? ` · ${pre.mbs.toFixed(1)} MB/s` : ""}{pre.eta > 0 ? ` · ${eta(t, pre.eta)}` : ""}</span>
              </div>
            </div>}
            {result === "busy" && many && !pre && <div className="card multi-result">
              {targets.map((d) => { const c = copies[d.id]; return (
                <div key={d.id} className={"multi-row " + (c?.state ?? "waiting")}>
                  <span className="state">{c?.state === "done" ? <Icon name="check" /> : c?.state === "error" ? "!" : ""}</span>
                  <div className="grow"><strong>{d.name}</strong>{c?.state === "running" && c.msg && <span className="muted small"> · {c.msg}</span>}{c?.state === "running" && <div className="bar"><span style={{ transform: `scaleX(${c.p})` }} /></div>}</div>
                  <span className="muted small ms-num">{c?.state === "done" ? t.msDone : c?.state === "error" ? t.msFail : c?.state === "running" ? `${Math.round(c.p * 100)}%${c.mbs ? ` · ${c.mbs.toFixed(1)} MB/s` : ""}${c.eta ? ` · ${eta(t, c.eta)}` : ""}` : t.msWait}</span>
                </div>); })}
            </div>}
            {result && result !== "busy" && result !== "ok" && <ErrorNote err={result} onOwnIso={async () => {
              // Windows bij Microsoft lukt niet: eigen ISO kiezen en terug naar het overzicht
              const f = await api.pickIsos(t.dlg);
              if (!f.length) return;
              setCustom((c) => [...new Set([...c, ...f])]);
              setSelected((sel) => { const n = new Set(sel); Object.keys(winPicks).forEach((id) => n.delete(id)); return n; });
              setWinPicks({}); setResult(null); setStep(4);
            }} />}
          </>
        )}
      </div>

      </div>
      <aside className="wiz-side">
        <h3>{many ? fill(t.multiCount, { n: multi.length }) : disk?.name ?? t.rStick}</h3>
        {smallest ? <StickFill own={false} disk={{ ...smallest, freeBytes: Math.max(0, wizRoom - totalBytes) }} items={chosen} /> : <StickView />}
        {smallest && <strong className={"wiz-free" + (fits ? "" : " warn")}>{fits ? fill(t.cmpFree, { g: gb(Math.max(0, wizRoom - totalBytes)) }) : `–${gb(totalBytes - wizRoom)}`}</strong>}
        {(chosen.length > 0 || custom.length > 0) && <span className="muted">{fill(t.wzAdded, { n: chosen.length + custom.length, g: gb(totalBytes) })}</span>}
        {!fits && <p className="warn small">{t.tooBig}</p>}
      <footer className="wizard-foot">
        {step < 5 ? (
          <>
            <button className="btn soft" onClick={() => (step === 0 ? onExit() : setStep(step - 1))}>{step === 0 ? t.cancel : t.back}</button>
            {step < 4
              ? <button className="btn primary" disabled={!canNext} onClick={() => setStep(step + 1)}>{t.next}</button>
              : <button className="btn primary" disabled={!canNext} onClick={build}>{mode === "update" ? t.update : t.make}</button>}
          </>
        ) : (
          result !== "busy" && <>
            {result === "ok" && onMore && <button className="btn" onClick={onMore}><Icon name="store" /> {t.moreApps}</button>}
            <button className="btn primary" onClick={onExit}>{t.toHome}</button>
          </>
        )}
      </footer>
      </aside>
    </div>
  );
}

/* Veilige modus bij wissen: laat zien wat erop staat; staat er iets, dan de naam van de stick laten intypen */
function SafeWipe({ disks, ok, setOk }: { disks: UsbDisk[]; ok: boolean; setOk: (v: boolean) => void }) {
  const t = useT(); const gb = useGb();
  const [found, setFound] = useState<Record<string, api.Entry[]>>({});
  const [typed, setTyped] = useState("");
  const ids = disks.map((d) => d.id).join(",");
  useEffect(() => {
    setTyped(""); setOk(false);
    Promise.all(disks.map(async (d) => [d.id, await api.diskContents(d.id).catch(() => [])] as const)).then((r) => setFound(Object.fromEntries(r)));
  }, [ids]);
  const withData = disks.filter((d) => (found[d.id]?.length ?? 0) > 0);
  const word = t.swWord;
  useEffect(() => { if (withData.length) setOk(typed.trim().toLowerCase() === word.toLowerCase()); }, [typed, word, withData.length]);
  return (
    <div className={"safe-wipe" + (withData.length ? " has-data" : "")}>
      {withData.map((d) => (
        <div key={d.id} className="sw-disk">
          <strong><Icon name="usb" /> {fill(t.swHas, { s: d.name, n: found[d.id].length })}</strong>
          <div className="sw-files">
            {found[d.id].slice(0, 8).map((e) => <span key={e.name}>{e.isDir ? "📁" : "📄"} {e.name}{!e.isDir && e.size > 0 ? ` · ${e.size >= 1e9 ? gb(e.size) : `${Math.max(1, Math.round(e.size / 1e6))} MB`}` : ""}</span>)}
            {found[d.id].length > 8 && <span className="muted">{fill(t.swMore, { n: found[d.id].length - 8 })}</span>}
          </div>
        </div>
      ))}
      {withData.length > 0 ? (
        <label className="sw-type">
          <span>{fill(t.swType, { w: word })}</span>
          <input className="text-in" value={typed} onChange={(e) => setTyped(e.target.value)} placeholder={word} />
        </label>
      ) : (
        <label className="check danger"><input type="checkbox" checked={ok} onChange={(e) => setOk(e.target.checked)} /><span>{t.wipeA} <strong>{disks.map((d) => `${d.name} (${gb(d.sizeBytes)})`).join(", ")}</strong> {t.wipeB}</span></label>
      )}
    </div>
  );
}

/* Live grafiek van de snelheid tijdens het maken, zodat je trage sticks herkent */
function SpeedGraph({ data }: { data: number[] }) {
  const t = useT();
  const max = Math.max(5, ...data) * 1.15, W = 600, H = 90;
  const pts = data.map((v, i) => [(i / Math.max(1, data.length - 1)) * W, H - (v / max) * H] as const);
  const line = pts.map(([x, y], i) => `${i ? "L" : "M"}${x.toFixed(1)} ${y.toFixed(1)}`).join(" ");
  const now = data[data.length - 1] ?? 0;
  const slow = now < 8;
  return (
    <div className="card speed">
      <div className="speed-head"><strong>{t.speed}</strong><span className={"speed-now" + (slow ? " slow" : "")}>{now.toFixed(1)} MB/s</span></div>
      <svg viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none">
        <path d={`${line} L${W} ${H} L0 ${H} Z`} className="speed-fill" />
        <path d={line} className="speed-line" vectorEffect="non-scaling-stroke" />
      </svg>
      {slow && <span className="muted small">{t.speedSlow}</span>}
    </div>
  );
}

/* Stick veilig verwijderen */
function EjectButton({ disk, small }: { disk: UsbDisk; small?: boolean }) {
  const t = useT();
  const [st, setSt] = useState<"idle" | "busy" | "done" | "error">("idle");
  const [err, setErr] = useState("");
  const go = async () => { setSt("busy"); try { await api.ejectDisk(disk.id); setSt("done"); } catch (e) { setErr(String(e)); setSt("error"); } };
  if (st === "done") return <span className={"eject-ok" + (small ? " small" : "")}><Icon name="check" /> {fill(t.ejected, { s: disk.name })}</span>;
  return <>
    <button className={"btn" + (small ? " small" : "")} disabled={st === "busy"} onClick={go} title={err}><Icon name="usb" /> {st === "busy" ? t.ejectBusy : t.eject}</button>
    {st === "error" && !small && <p className="warn small">{err}</p>}
  </>;
}

/* Twee Flashr-sticks naast elkaar: wat staat waar, en welke versie */
function CompareSticks({ sticks, catalog, onClose }: { sticks: UsbDisk[]; catalog: Catalog; onClose: () => void }) {
  const t = useT(); const gb = useGb();
  const [a, setA] = useState(sticks[0]?.id ?? "");
  const [b, setB] = useState(sticks[1]?.id ?? "");
  const [info, setInfo] = useState<Record<string, { items: string[]; old: api.Outdated[] }>>({});
  useEffect(() => {
    for (const id of [a, b]) if (id && !info[id])
      Promise.all([api.installedItems(id), api.outdatedItems(id)]).then(([items, old]) => setInfo((o) => ({ ...o, [id]: { items, old } })));
  }, [a, b]);
  const A = sticks.find((s) => s.id === a), B = sticks.find((s) => s.id === b);
  const ia = info[a], ib = info[b];
  const rows = catalog.items.filter((i) => ia?.items.includes(i.id) || ib?.items.includes(i.id));
  const cell = (x: typeof ia, i: Item) => {
    if (!x) return <span className="muted">…</span>;
    if (!x.items.includes(i.id)) return <span className="cmp-no">—</span>;
    const o = x.old.find((q) => q.id === i.id);
    return o ? <span className="cmp-old">{o.oldVersion ?? t.cmpOld}</span> : <span className="cmp-ok"><Icon name="check" /> {i.version}</span>;
  };
  const same = rows.filter((i) => ia?.items.includes(i.id) && ib?.items.includes(i.id) && !ia.old.some((q) => q.id === i.id) && !ib.old.some((q) => q.id === i.id)).length;
  const Pick = ({ v, set, other }: { v: string; set: (x: string) => void; other: string }) => (
    <Select className="text-in cmp-pick" value={v} onChange={set}>
      {sticks.filter((s) => s.id !== other).map((s) => <option key={s.id} value={s.id}>{s.name}</option>)}
    </Select>
  );
  return (
    <Overlay>
      <div className="sheet-back center" onClick={onClose}>
        <div className="dialog cmp" onClick={(e) => e.stopPropagation()}>
          <div className="dialog-head"><span className="action-icon big"><Icon name="compare" /></span><div className="grow"><h2>{t.cmpTitle}</h2><span className="muted small">{t.cmpSub}</span></div></div>
          <div className="cmp-grid">
            <span />
            <div className="cmp-col">{A && <StickIcon disk={A} size={70} />}<Pick v={a} set={setA} other={b} /><span className="muted small">{A ? `${gb(A.sizeBytes)}${A.freeBytes ? " · " + fill(t.cmpFree, { g: gb(A.freeBytes) }) : ""}` : ""}</span></div>
            <div className="cmp-col">{B && <StickIcon disk={B} size={70} />}<Pick v={b} set={setB} other={a} /><span className="muted small">{B ? `${gb(B.sizeBytes)}${B.freeBytes ? " · " + fill(t.cmpFree, { g: gb(B.freeBytes) }) : ""}` : ""}</span></div>
            {A && B && <SpecRows A={A} B={B} />}
            {rows.map((i) => {
              const diff = !!ia && !!ib && (ia.items.includes(i.id) !== ib.items.includes(i.id) || ia.old.some((q) => q.id === i.id) !== ib.old.some((q) => q.id === i.id));
              return [
                <span key={i.id + "n"} className={"cmp-name" + (diff ? " diff" : "")}><AppIcon item={i} size={26} />{i.name}</span>,
                <span key={i.id + "a"} className={"cmp-cell" + (diff ? " diff" : "")}>{cell(ia, i)}</span>,
                <span key={i.id + "b"} className={"cmp-cell" + (diff ? " diff" : "")}>{cell(ib, i)}</span>,
              ];
            })}
          </div>
          {ia && ib && <p className="muted small">{rows.length ? fill(t.cmpSum, { s: same, d: rows.length - same }) : t.cmpNone}</p>}
          <div className="dialog-actions"><button className="btn primary" onClick={onClose}>{t.close}</button></div>
        </div>
      </div>
    </Overlay>
  );
}

/* Specs en snelheid van twee sticks naast elkaar; snelheid uit de gezondheidscheck of hier gemeten */
const usbLabel = (m?: number | null) => !m ? null : m >= 20000 ? "USB 3.2 · 20 Gbit/s" : m >= 10000 ? "USB 3.2 · 10 Gbit/s" : m >= 5000 ? "USB 3 · 5 Gbit/s" : m >= 480 ? "USB 2.0 · 480 Mbit/s" : "USB 1.1 · 12 Mbit/s";
function savedSpeed(d: UsbDisk): api.SpeedResult | undefined {
  try { const s = JSON.parse(localStorage.getItem("flashr-speed") ?? "{}")[healthKey(d)]; if (s) return s; } catch { /* */ }
  return savedHealth()[healthKey(d)]?.speed;
}
function SpecRows({ A, B }: { A: UsbDisk; B: UsbDisk }) {
  const t = useT(); const gb = useGb();
  const [sp, setSp] = useState<Record<string, api.SpeedResult | undefined>>({});
  const [busy, setBusy] = useState<Record<string, number>>({});
  const [err, setErr] = useState<Record<string, string>>({});
  const speed = (d: UsbDisk) => sp[d.id] ?? savedSpeed(d);
  const measure = async (d: UsbDisk) => {
    setBusy((o) => ({ ...o, [d.id]: 0 })); setErr((o) => ({ ...o, [d.id]: "" }));
    try {
      const r = await api.speedTest(d.id, (p) => setBusy((o) => ({ ...o, [d.id]: p })));
      setSp((o) => ({ ...o, [d.id]: r }));
      try { const all = JSON.parse(localStorage.getItem("flashr-speed") ?? "{}"); all[healthKey(d)] = r; localStorage.setItem("flashr-speed", JSON.stringify(all)); } catch { /* */ }
    } catch (e) { setErr((o) => ({ ...o, [d.id]: String(e) })); }
    setBusy((o) => { const n = { ...o }; delete n[d.id]; return n; });
  };
  const sa = speed(A), sb = speed(B);
  const usb = (d: UsbDisk, s?: api.SpeedResult) => usbLabel(d.usbMbps) ?? (s ? <>{s.readMbps > 40 ? t.cmpUsb3 : t.cmpUsb2} <em className="muted small">({t.cmpByTest})</em></> : "–");
  const mb = (v?: number) => v == null ? "–" : `${v.toFixed(v < 20 ? 1 : 0)} MB/s`;
  const best = (a?: number, b?: number, mine?: number) => a != null && b != null && mine != null && mine === Math.max(a, b) && Math.min(a, b) > 0 && Math.max(a, b) / Math.min(a, b) >= 1.15;
  const faster = (a?: number, b?: number) => a != null && b != null && Math.min(a, b) > 0 ? fill(t.cmpFaster, { x: (Math.max(a, b) / Math.min(a, b)).toFixed(1) }) : "";
  const row = (k: string, label: string, va: React.ReactNode, vb: React.ReactNode, ba = false, bb = false, extra = "") => [
    <span key={k + "n"} className="cmp-name spec">{label}{extra && <em className="cmp-x">{extra}</em>}</span>,
    <span key={k + "a"} className={"cmp-cell spec" + (ba ? " best" : "")}>{va}</span>,
    <span key={k + "b"} className={"cmp-cell spec" + (bb ? " best" : "")}>{vb}</span>,
  ];
  const room = (d: UsbDisk) => d.freeBytes == null || d.freeBytes > 600 * 1024 * 1024;
  const btn = (d: UsbDisk) => busy[d.id] != null
    ? <span className="cmp-meter"><span style={{ width: pc(busy[d.id]) + "%" }} /></span>
    : !room(d) ? <span className="muted small">{t.cmpNoRoom}</span>
    : <span><button className="btn small" onClick={() => measure(d)}>{speed(d) ? t.cmpAgain : t.cmpMeasure}</button>{err[d.id] && <em className="cmp-err">{err[d.id]}</em>}</span>;
  const brand = (d: UsbDisk) => [d.vendor, d.model].filter(Boolean).join(" ") || "–";
  return <>
    <h4 className="cmp-sec">{t.cmpSpecs}</h4>
    {row("br", t.cmpBrand, brand(A), brand(B))}
    {row("sz", t.cmpSize, gb(A.sizeBytes), gb(B.sizeBytes), A.sizeBytes > B.sizeBytes * 1.1, B.sizeBytes > A.sizeBytes * 1.1)}
    {(A.filesystem || B.filesystem) && row("fs", t.cmpFs, A.filesystem ?? "–", B.filesystem ?? "–")}
    {row("usb", t.cmpUsb, usb(A, sa), usb(B, sb), (A.usbMbps ?? 0) > (B.usbMbps ?? 0) && !!B.usbMbps, (B.usbMbps ?? 0) > (A.usbMbps ?? 0) && !!A.usbMbps)}
    {row("w", t.cmpWrite, mb(sa?.writeMbps), mb(sb?.writeMbps), best(sa?.writeMbps, sb?.writeMbps, sa?.writeMbps), best(sa?.writeMbps, sb?.writeMbps, sb?.writeMbps), faster(sa?.writeMbps, sb?.writeMbps))}
    {row("r", t.cmpRead, mb(sa?.readMbps), mb(sb?.readMbps), best(sa?.readMbps, sb?.readMbps, sa?.readMbps), best(sa?.readMbps, sb?.readMbps, sb?.readMbps), faster(sa?.readMbps, sb?.readMbps))}
    {row("m", "", btn(A), btn(B))}
    <p className="muted small cmp-note">{t.cmpNote}</p>
    <h4 className="cmp-sec">{t.onStickNow}</h4>
  </>;
}

/* Foutmeldingen in gewone taal: wat er mis is, en wat je eraan doet. Details alleen als je erom vraagt. */
function friendly(raw: string): keyof typeof ERR_KEYS {
  const r = raw.toLowerCase();
  if (/stopped by you/.test(r)) return "stopped";
  if (/not copied correctly/.test(r)) return "copy";
  if (/space on this pc/.test(r)) return "pcspace";
  if (/already making/.test(r)) return "making";
  if (/fat32/.test(r)) return "fat";
  if (/checksum source not reachable/.test(r)) return "src";
  if (/microsoft did not give|microsoft\.com/.test(r)) return "ms";
  if (/dns|resolve|connect|network|timed out|timeout|offline|unreachable|internet/.test(r)) return "net";
  if (/no space|not enough space|disk full|insufficient|too big/.test(r)) return "space";
  if (/checksum|verification failed|sha-?256|does not match/.test(r)) return "check";
  if (/in use|being used|still in use|locked|busy/.test(r)) return "busy";
  if (/access is denied|permission|denied|administrator|privilege/.test(r)) return /Linux/.test(navigator.userAgent) && !/Windows/.test(navigator.userAgent) ? "permL" : "perm";
  if (/not a usb|will not touch/.test(r)) return "usb";
  if (/no drive letter|not found|unknown disk|no such device/.test(r)) return "gone";
  return "other";
}
const ERR_KEYS = { stopped: 0, copy: 0, pcspace: 0, src: 0, ms: 0, fat: 0, making: 0, net: 0, space: 0, check: 0, busy: 0, perm: 0, permL: 0, usb: 0, gone: 0, other: 0 };
function ErrorNote({ err, onOwnIso }: { err: string; onOwnIso?: () => void }) {
  const t = useT();
  const [more, setMore] = useState(false);
  const k = friendly(err);
  const [title, fix] = (t.errs as Record<string, string[]>)[k];
  return (
    <div className="err-note">
      {mascotOn() ? <Flashy mood="sad" size={44} /> : <span className="err-ico">!</span>}
      <div className="grow">
        <strong>{title}</strong>
        <span>{fix}</span>
        <button className="link-btn" onClick={() => setMore(!more)}>{more ? t.errLess : t.errMore}</button>
        {(more || k === "pcspace" || k === "space") && <code>{err}</code>}
        {k === "ms" && <div className="choice-row">
          <button className="btn small" onClick={() => api.openLink(t.winUrl)}>{t.msPage} ↗</button>
          {onOwnIso && <button className="btn small" onClick={onOwnIso}><Icon name="plus" /> {t.ownIsoBtn}</button>}
        </div>}
      </div>
    </div>
  );
}

/* Wat is nieuw: korte lijst na een update van Flashr (en in de demo één keer) */
const APP_VERSION: string = __APP_VERSION__;
/** Resttijd leesbaar: "nog 40 s" / "nog 12 min". */
function eta(t: Strings, sec: number) { return sec < 90 ? fill(t.etaS, { n: String(Math.max(1, Math.round(sec))) }) : fill(t.etaM, { n: String(Math.round(sec / 60)) }); }
function WhatsNew({ onClose }: { onClose: () => void }) {
  const t = useT();
  return (
    <Overlay>
      <div className="sheet-back center" onClick={onClose}>
        <div className="dialog whatsnew" onClick={(e) => e.stopPropagation()}>
          <div className="wn-head"><span className="wn-badge"><Icon name="gift" /></span><div><h2>{t.wnTitle}</h2><span className="target-chip">Flashr {APP_VERSION}</span></div></div>
          <ul className="wn-list">{(notes[t.locale.slice(0, 2) as keyof typeof notes] ?? notes.en).map((x, i) => <li key={x} style={{ animationDelay: `${0.08 * i + 0.15}s` }}>{x}</li>)}</ul>
          <div className="dialog-actions"><button className="btn primary" onClick={onClose}>{t.wnGo}</button></div>
        </div>
      </div>
    </Overlay>
  );
}

/* Nieuwe Flashr-versie gevonden bij het opstarten: nu bijwerken of later */
function AppUpdateDialog({ u, onClose }: { u: api.AppUpdate; onClose: () => void }) {
  const t = useT();
  const [pct, setPct] = useState<number | null>(null);
  const [msg, setMsg] = useState("");
  // Smart App Control aan: eerst uitleggen, niet bijwerken. null = nog aan het kijken
  const [sac, setSac] = useState<boolean | null>(null);
  const look = () => { setSac(null); api.smartAppControl().then(setSac).catch(() => setSac(false)); };
  useEffect(look, []);
  const go = async () => {
    setPct(0); setMsg("");
    try {
      const r = await api.installUpdate((f) => setPct(pc(f)), (n) => setMsg(netMsg(t, n)));
      setPct(null);
      if (r === "restart") setMsg(t.upRestart);
      else setMsg(t.upRestarting);
    } catch (e) {
      setPct(null);
      const err = String(e);
      if (/stopped by you/i.test(err)) { onClose(); return; }
      if (err.includes("SMART_APP_CONTROL")) { setSac(true); return; }
      if (err.includes("PORTABLE")) { if (u.page) api.openLink(u.page); setMsg(t.upPortable); }
      else setMsg(fill(t.upFail, { e: err }));
    }
  };
  return (
    <Overlay>
      <div className="sheet-back center" onClick={() => pct === null && onClose()}>
        <div className="dialog whatsnew" onClick={(e) => e.stopPropagation()}>
          <div className="wn-head"><span className="wn-badge"><Icon name="gift" /></span><div><h2>{fill(t.upTitle, { v: u.version })}</h2><span className="target-chip">Flashr {APP_VERSION} → {u.version}</span></div></div>
          {sac ? <div className="up-sac" role="alert"><span className="action-icon"><Icon name="shield" /></span><div><strong>{t.sacT}</strong><p>{t.sacA}</p><p>{t.sacB}</p><button onClick={() => api.openLink("https://support.microsoft.com/windows/security/threat-malware-protection/smart-app-control-frequently-asked-questions")}>{t.sacMore} ↗</button></div></div>
            : <p className="muted">{t.upText}</p>}
          {(() => {
            // Wat is er nieuw: 2-3 regels in de eigen taal (EN als terugval), anders de korte notitie
            const n = u.notesI18n ?? {};
            const lines = n[t.locale.slice(0, 2)] ?? n.en ?? [];
            return lines.length ? <ul className="up-notes">{lines.map((l) => <li key={l}>{l}</li>)}</ul> : u.notes ? <p className="up-notes">{u.notes}</p> : null;
          })()}
          {pct !== null && <div className="up-bar"><span style={{ width: pct + "%" }} /><em>{fill(t.upBusy, { p: pct })}</em></div>}
          {msg && <p className="up-msg">{msg}</p>}
          <div className="dialog-actions">
            {pct !== null
              ? <button className="btn" onClick={() => api.cancelDownloads("update")}>{t.cancel}</button>
              : <button className="btn" onClick={onClose}>{t.upLater}</button>}
            {sac ? <button className="btn primary" onClick={look}>{t.sacAgain}</button> : (!msg || pct !== null) && <button className="btn primary" disabled={pct !== null || sac === null} onClick={go}>{t.upNow}</button>}
          </div>
        </div>
      </div>
    </Overlay>
  );
}

/* Stickkaart: printbaar kaartje (of pdf via "Opslaan als pdf") met wat er op de stick staat en een QR naar de hulppagina */
function StickCard({ disk, items, hasPw, onClose }: { disk: UsbDisk; items: Item[]; hasPw: boolean; onClose: () => void }) {
  const t = useT(); const gb = useGb();
  const [name, setName] = useState(disk.name);
  const os = items.filter((i) => i.group !== "Tools"), tools = items.filter((i) => i.group === "Tools");
  return (
    <Overlay>
      <div className="sheet-back center" onClick={onClose}>
        <div className="dialog sc-dlg" onClick={(e) => e.stopPropagation()}>
          <div className="dialog-head"><span className="action-icon big"><Icon name="info" /></span><div className="grow"><h2>{t.scTitle}</h2><span className="muted small">{t.scSub}</span></div></div>
          <input className="text-in" value={name} maxLength={40} onChange={(e) => setName(e.target.value)} placeholder={t.labelPh} />
          <div className="stick-card print-card">
            <div className="sc-left">
              <img className="sc-logo" src={logoLight} alt="Flashr" />
              <h3>{name}</h3>
              <span className="sc-meta">{[disk.vendor, gb(disk.sizeBytes)].filter(Boolean).join(" · ")} · {new Date().toLocaleDateString(t.locale)}</span>
              {os.length > 0 && <><b>{t.scOs}</b><span>{os.map((i) => `${i.name} ${i.version}`).join(" · ")}</span></>}
              {tools.length > 0 && <><b>{t.scTools}</b><span>{tools.map((i) => i.name).join(" · ")}</span></>}
              <span className="sc-hint">{t.scBoot}{hasPw ? " " + t.scPw : ""}</span>
            </div>
            <div className="sc-right"><img src={qrFlashr} alt="QR" /><span>flashr.compassbytes.com</span></div>
          </div>
          <div className="dialog-actions">
            <button className="btn" onClick={onClose}>{t.close}</button>
            <button className="btn primary" onClick={() => window.print()}><Icon name="download" /> {t.scPrint}</button>
          </div>
        </div>
      </div>
    </Overlay>
  );
}

/* Ruimtebewaker: hoeveel ruimte de stick heeft, wat Flashr-apps innemen en wat er nog bij past */
function SpaceBar({ disk, mine, pending = 0, compact }: { disk: UsbDisk; mine: number; pending?: number; compact?: boolean }) {
  const t = useT(); const gb = useGb();
  const total = disk.sizeBytes || 1;
  const free = disk.freeBytes ?? Math.max(0, total - mine);
  const other = Math.max(0, total - free - mine);
  const after = free - pending;
  const pct = (b: number) => `${Math.max(0, Math.min(100, (b / total) * 100))}%`;
  return (
    <div className={"space-bar" + (compact ? " compact" : "") + (after < 0 ? " over" : "")}>
      {!compact && <div className="space-top"><strong>{fill(t.spTitle, { s: disk.name })}</strong><span className="muted small">{fill(t.spFree, { f: gb(Math.max(0, after)), t: gb(total) })}</span></div>}
      <div className="space-track">
        <span className="sp-mine" style={{ width: pct(mine) }} title={t.spMine} />
        <span className="sp-other" style={{ width: pct(other) }} title={t.spOther} />
        <span className="sp-pend" style={{ width: pct(Math.min(pending, Math.max(free, 0))) }} title={t.spPend} />
      </div>
      <div className="space-legend small">
        <span><i className="sp-mine" />{t.spMine} {gb(mine)}</span>
        {other > 0.5e9 && <span><i className="sp-other" />{t.spOther} {gb(other)}</span>}
        {pending > 0 && <span><i className="sp-pend" />{t.spPend} {gb(pending)}</span>}
        <span><i className="sp-free" />{t.spLeft} {after < 0 ? "–" + gb(-after) : gb(after)}</span>
      </div>
    </div>
  );
}

/* ---------- Flashy, de mascotte: het Flashr-stickje met oogjes, armpjes en beentjes (tekening in flashy3d.ts) ---------- */
const mascotOn = () => { try { return localStorage.getItem("flashr-mascot") !== "0"; } catch { return true; } };
export const FY_STILL = import.meta.glob("./assets/flashy/*.webp", { eager: true, import: "default" }) as Record<string, string>;
function Flashy({ mood = "happy", size = 120 }: { mood?: Mood; size?: number }) {
  const cv = useRef<HTMLCanvasElement>(null), fy = useRef<FlashyHandle | null>(null);
  const [still, setStill] = useState(false);
  const on = mascotOn();
  useEffect(() => {
    if (!cv.current) return;
    fy.current = addFlashy(cv.current, Math.round(size * 1.2), mood, () => setStill(true));
    if (!fy.current) setStill(true);
    return () => { fy.current?.dispose(); fy.current = null; };
  }, [size, on]);
  useEffect(() => fy.current?.mood(mood), [mood]);
  if (!on) return null;
  return (
    <span className={"flashy " + mood} style={{ width: size, height: size }} onClick={() => fy.current?.jump()} aria-hidden>
      {still ? <img src={FY_STILL[`./assets/flashy/${mood}.webp`]} alt="" draggable={false} /> : <canvas ref={cv} />}
    </span>
  );
}

function MascotCard() {
  const t = useT();
  const [on, setOn] = useState(mascotOn());
  const flip = () => { const v = !on; setOn(v); try { localStorage.setItem("flashr-mascot", v ? "1" : "0"); } catch { /* */ } };
  return (
    <div className="card prose mascot-card">
      <Flashy mood={on ? "wave" : "sad"} size={64} />
      <div className="grow"><strong>{t.fyTitle}</strong><span className="muted small">{t.fySub}</span></div>
      <button className={"switch" + (on ? " on" : "")} onClick={flip}><span /></button>
    </div>
  );
}

/* ---------- Reparatie-assistent: probleem kiezen, de juiste set op de stick ---------- */
function RepairPage({ catalog, onNew }: { catalog: Catalog; onNew: () => void }) {
  const t = useT(); const gb = useGb();
  // Problemen zonder tekst in deze app-versie (nieuwer in de online catalogus) niet tonen
  const problems = (catalog.problems ?? []).filter((p) => p.id in (t.rp as Record<string, string[]>));
  const [sel, setSel] = useState<api.Problem | null>(null);
  const [sticks, setSticks] = useState<UsbDisk[] | null>(null);
  const [target, setTarget] = useState<string>("");
  const [have, setHave] = useState<string[]>([]);
  const [own, setOwn] = useState<string[]>([]);
  const [busy, setBusy] = useState<number | null>(null);
  const [done, setDone] = useState(false);
  const [err, setErr] = useState("");
  const [gate, gateUi] = usePwGate();
  useEffect(() => { api.listDisks().then((d) => { const f = d.filter((x) => x.hasEngine); setSticks(f); setTarget(f.length === 1 ? f[0].id : ""); }); }, []);
  useEffect(() => { if (target) api.installedItems(target).then(setHave); }, [target, done]);
  const txt = (id: string) => (t.rp as Record<string, string[]>)[id] ?? [id, "", "", "", ""];
  const kit = sel ? catalog.items.filter((i) => sel.items.includes(i.id) && !i.manual) : [];
  const missing = kit.filter((i) => !have.includes(i.id));
  const need = missing.reduce((a, i) => a + i.sizeBytes, 0);
  const stick = sticks?.find((s) => s.id === target);
  const go = async () => {
    if (!stick || (!missing.length && !own.length)) return;
    if (!(await gate(stick.id, stick.name))) return;
    setErr(""); setBusy(0); setDone(false);
    let missed = "", gone = "", bad = "";
    try {
      await api.startBuild({ diskId: stick.id, itemIds: missing.map((i) => i.id), customIsos: own, mode: "update", gpt: false, secureBoot: true, filesystem: "exfat", reserveMb: 0, useLibrary: offline(), job: "repair" },
        (p) => { if (p.step === "downloads" && p.state === "running") setBusy(p.progress); if (p.step === "offline") gone = p.message; if (p.step === "miscopied") bad = p.message; if (["failed", "skipped", "offline", "miscopied"].includes(p.step)) missed += (missed && ", ") + p.message; });
      const names = missed.split(", ");
      api.addLog({ stick: stick.name, action: "add", detail: [...missing.filter((i) => !names.includes(i.name)).map((i) => `${i.name} ${i.version}`), ...own.map(baseName).filter((n) => !names.includes(n))].join(", "), bytes: need });
      setDone(true); setOwn([]);
      if (missed) setErr(bad === missed ? `Not copied correctly: ${bad}` : gone === missed ? `Connection lost: ${gone}` : `Verification failed for ${missed}`);
    } catch (e) { setErr(String(e)); }
    setBusy(null);
  };
  return (
    <div className="page repair">
      <Header title={t.rpTitle} sub={t.rpSub} />
      <div className="rp-grid">
        {problems.map((p) => {
          const [title, sub] = txt(p.id), on = sel?.id === p.id;
          return (
            <button key={p.id} className={"rp-card" + (on ? " on" : "")} aria-pressed={on} onClick={() => { setSel(on ? null : p); setDone(false); setErr(""); setOwn([]); }}>
              <span className={"rp-ico " + p.id}><Icon name={p.icon} /></span>
              <span className="rp-go">{on ? t.flSel : t.flHelp} <Icon name={on ? "check" : "arrow"} /></span>
              <strong>{title}</strong><span className="small">{sub}</span>
            </button>
          );
        })}
        {mascotOn() && <div className="rp-say"><Flashy mood={sel ? (sel.id === "password" ? "think" : "wave") : "happy"} size={70} /><span key={sel?.id ?? "none"}>{!sel ? t.rpSay0 : sel.id === "password" ? t.rpSayPw : t.rpSay1}</span></div>}
      </div>
      {sel && (() => {
        const [title, , ...steps] = txt(sel.id);
        return (
          <div className={"rp-plan" + (kit.length || sel.ownIso ? "" : " single")} key={"plan-" + sel.id}>
            <div className="rp-steps">
              <h3>{title}</h3>
              <ol>{steps.filter(Boolean).map((s, i) => <li key={i}><b>{i + 1}</b><span>{s}</span></li>)}</ol>
              {sel.links?.length ? <div className="choice-row">{sel.links.map((l) => <button key={l.url} className="btn" onClick={() => api.openLink(l.url)}>{(t.rpLinks as Record<string, string>)[l.label] ?? l.label} ↗</button>)}</div> : null}
              {sel.id === "password" && <p className="rp-note"><Icon name="shield" /> {t.rpNoBypass}</p>}
            </div>
            {(kit.length > 0 || sel.ownIso) && (
              <div className="rp-kit">
                <strong>{t.rpKit}</strong>
                {kit.map((i) => <div key={i.id} className="rp-item"><AppIcon item={i} size={34} /><span className="grow">{i.name}<small className="muted">{gb(i.sizeBytes)}</small></span>{have.includes(i.id) ? <span className="cmp-ok"><Icon name="check" /> {t.onStick}</span> : <span className="muted small">{t.rpMissing}</span>}</div>)}
                {sel.ownIso && <div className="rp-item"><span className="rp-own"><Icon name="windows" /></span><span className="grow">{t.rpOwnIso}<small className="muted">{own.length ? own.map(baseName).join(", ") : t.rpOwnIsoSub}</small></span><button className="btn small" onClick={async () => setOwn(await api.pickIsos(t.dlg))}>{t.addFile}</button></div>}
                {sticks && sticks.length === 0 && <div className="hint"><span>{t.noFlashr}</span><button className="btn small-btn" onClick={onNew}>{t.navNew} →</button></div>}
                {sticks && sticks.length > 0 && <>
                  <div className="choice-row">{sticks.map((s) => <button key={s.id} className={"target-btn" + (target === s.id ? " on" : "")} onClick={() => setTarget(s.id)}><Icon name="usb" />{s.name}</button>)}</div>
                  {!stick ? <p className="muted small">{t.pickStick}</p> : busy !== null
                    ? <div className="bar"><span style={{ transform: `scaleX(${busy})` }} /></div>
                    : done ? <p className="clean-ok"><Icon name="check" /> {fill(t.rpDone, { s: stick?.name ?? "" })}</p>
                    : missing.length || own.length
                      ? <button className="btn primary" onClick={go}><Icon name="plus" /> {fill(t.rpGo, { n: missing.length + own.length, g: gb(need) })}</button>
                      : <p className="clean-ok"><Icon name="check" /> {t.rpAll}</p>}
                </>}
                {err && <ErrorNote err={err} />}
              </div>
            )}
          </div>
        );
      })()}
      {gateUi}
    </div>
  );
}

/* ---------- Slimme opruimer ---------- */
function StickCleaner({ disk, done }: { disk: UsbDisk; done: (msg: string) => void }) {
  const t = useT(); const gb = useGb();
  const [junk, setJunk] = useState<api.Junk[] | null>(null);
  const [pick, setPick] = useState<Set<string>>(new Set());
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState("");
  useEffect(() => { api.stickJunk(disk.id).then((j) => { setJunk(j); setPick(new Set(j.map((x) => x.name))); }).catch((e) => setErr(String(e))); }, [disk.id]);
  if (err) return <ErrorNote err={err} />;
  if (!junk) return <p className="muted small">{t.clScan}</p>;
  if (!junk.length) return <p className="clean-ok"><Icon name="check" /> {t.clNone}</p>;
  const total = junk.filter((j) => pick.has(j.name)).reduce((a, j) => a + j.size, 0);
  const go = async () => {
    setBusy(true);
    try { const freed = await api.stickClean(disk.id, [...pick]); api.addLog({ stick: disk.name, action: "remove", detail: fill(t.clFreed, { g: gb(freed) }) }); done(fill(t.clFreed, { g: gb(freed) })); setJunk(junk.filter((j) => !pick.has(j.name))); }
    catch (e) { setErr(String(e)); }
    setBusy(false);
  };
  return (
    <>
      <div className="clean-list">{junk.map((j) => (
        <label key={j.name} className="clean-row">
          <input type="checkbox" checked={pick.has(j.name)} onChange={() => setPick((p) => { const n = new Set(p); n.has(j.name) ? n.delete(j.name) : n.add(j.name); return n; })} />
          <span className="grow"><strong>{j.name}</strong><span className="muted small">{j.kind === "old" ? t.clOld : t.clPart}</span></span>
          <span className="muted small">{gb(j.size)}</span>
        </label>
      ))}</div>
      <button className="btn primary" disabled={busy || !pick.size} onClick={go}><Icon name="sparkle" /> {busy ? t.clBusy : fill(t.clGo, { g: gb(total) })}</button>
    </>
  );
}
function PcCleaner() {
  const t = useT(); const gb = useGb();
  const [u, setU] = useState<api.PcUsage | null>(null);
  const [ask, setAsk] = useState<"cache" | "library" | "partial" | null>(null);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState("");
  const load = () => api.pcUsage().then(setU).catch((e) => setErr(String(e)));
  useEffect(() => { load(); }, []);
  const rows: { k: "cache" | "library" | "partial"; title: string; sub: string }[] = [
    { k: "partial", title: t.pcPart, sub: t.pcPartSub },
    { k: "cache", title: t.pcCache, sub: t.pcCacheSub },
    { k: "library", title: t.pcLib, sub: t.pcLibSub },
  ];
  const total = u ? u.cache + u.library + u.partial : 0;
  const go = async () => {
    if (!ask) return;
    setBusy(true);
    try { await api.pcClean(ask); await load(); setAsk(null); } catch (e) { setErr(String(e)); }
    setBusy(false);
  };
  return (
    <div className="card prose pc-clean">
      <div className="panel-head wide"><div className="grow"><strong>{t.pcTitle}</strong><span className="muted small">{u ? fill(t.pcSub, { g: gb(total) }) : t.clScan}</span></div><span className="clean-ico"><Icon name="sparkle" /></span></div>
      {u && rows.map((r) => (
        <div key={r.k} className="clean-row">
          <span className="grow"><strong>{r.title}</strong><span className="muted small">{r.sub}</span></span>
          <span className="clean-size">{gb(u[r.k])}</span>
          {ask === r.k
            ? <><button className="btn ghost small" onClick={() => setAsk(null)}>{t.cancel}</button><button className="btn danger small" disabled={busy} onClick={go}>{busy ? t.clBusy : t.pcSure}</button></>
            : <button className="btn small" disabled={!u[r.k]} onClick={() => setAsk(r.k)}>{t.pcClean}</button>}
        </div>
      ))}
      {err && <ErrorNote err={err} />}
    </div>
  );
}

/* Persoonlijk dashboard: wat je met Flashr hebt gedaan, berekend uit de geschiedenis op deze pc */
const dayStart = (at: number) => new Date(at).setHours(0, 0, 0, 0);
function Dashboard({ log, day, setDay }: { log: api.LogEntry[]; day: number | null; setDay: (d: number | null) => void }) {
  const t = useT(); const gb = useGb();
  if (!log.length) return null;
  const made = log.filter((e) => e.action === "make" || e.action === "clone").length;
  const bytes = log.reduce((a, e) => a + (e.bytes ?? 0), 0);
  const tools = log.filter((e) => ["check", "clone", "wipe", "password"].includes(e.action)).length;
  const sticks = new Set(log.map((e) => e.stick)).size;
  const apps: Record<string, number> = {};
  log.filter((e) => ["make", "add", "update"].includes(e.action)).forEach((e) => e.detail.split(", ").forEach((n) => { const k = n.replace(/ [\d.]+$/, ""); if (k) apps[k] = (apps[k] ?? 0) + 1; }));
  const top = Object.entries(apps).sort((a, b) => b[1] - a[1]).slice(0, 3);
  const days = [...Array(7)].map((_, i) => {
    const d = new Date(); d.setHours(0, 0, 0, 0); d.setDate(d.getDate() - (6 - i));
    return { d, at: d.getTime(), n: log.filter((e) => dayStart(e.at) === d.getTime()).length };
  });
  const max = Math.max(1, ...days.map((x) => x.n));
  return <>
    <div className="h-kpi">
      <div className="p"><Icon name="usb" /><b>{made}</b><span>{t.dMade}</span></div>
      <div><Icon name="download" /><b>{gb(bytes)}</b><span>{t.dBytes}</span></div>
      <div><Icon name="shield" /><b>{tools}</b><span>{t.dTools}</span></div>
      <div><Icon name="copy" /><b>{sticks}</b><span>{t.dSticks}</span></div>
    </div>
    <div className="h-two">
      <div className="card">
        <div className="panel-head"><strong>{t.dWeek}</strong>{day == null ? <span className="muted small">{t.lgDay}</span> : <button className="link-btn" onClick={() => setDay(null)}>{t.lgDays}</button>}</div>
        <div className="h-bars">{days.map(({ d, at, n }) => (
          <button key={at} className={day != null && day !== at ? "dim" : ""} disabled={!n} onClick={() => setDay(day === at ? null : at)}>
            <b>{n || ""}</b><i className={n ? "" : "zero"} style={{ height: n ? 14 + (n / max) * 76 : 6 }} /><small>{d.toLocaleDateString(t.locale, { weekday: "short" })}</small></button>
        ))}</div>
      </div>
      <div className="card">
        <div className="panel-head"><strong>{t.dTop}</strong></div>
        <div className="pdash-top">{top.map(([n, c], i) => (
          <div key={n}><b>{i + 1}</b><span className="grow">{n}</span><span className="muted small">{c}×</span></div>
        ))}{!top.length && <span className="muted small">–</span>}</div>
      </div>
    </div>
  </>;
}

/* Klein "Wat is dit?"-knopje: alleen uitleg als je erom vraagt */
export function Help({ text }: { text: string }) {
  const t = useT();
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    if (!open) return;
    const off = (e: MouseEvent) => { if (!ref.current?.contains(e.target as Node)) setOpen(false); };
    document.addEventListener("mousedown", off);
    return () => document.removeEventListener("mousedown", off);
  }, [open]);
  return (
    <span className={"help" + (open ? " open" : "")} ref={ref}>
      <span role="button" tabIndex={0} aria-label={t.help} title={t.help} className="help-btn"
        onClick={(e) => { e.preventDefault(); e.stopPropagation(); setOpen(!open); }}>?</span>
      {open && <span className="help-pop" onClick={(e) => { e.preventDefault(); e.stopPropagation(); }}>{text}</span>}
    </span>
  );
}

const Header = ({ title, sub, children }: { title: string; sub?: string; children?: React.ReactNode }) => (
  <div className="header"><div><h2>{title}</h2>{sub && <p className="muted">{sub}</p>}</div>{children}</div>
);
const Choice = ({ on, set, title, note }: { on: boolean; set: () => void; title: string; note: string }) => (
  <label className={"radio" + (on ? " on" : "")}><input type="radio" checked={on} onChange={set} /><span><strong>{title}</strong><small>{note}</small></span></label>
);
const Row = ({ k, v }: { k: string; v: string }) => (<div className="row"><span className="muted">{k}</span><span>{v}</span></div>);

function ItemGrid({ items, selected, toggle }: { items: Item[]; selected?: Set<string>; toggle?: (id: string) => void }) {
  const t = useT(); const gb = useGb();
  // Eén tegel per distro-familie (zoals in de Catalogus); klik klapt de versies open en weer dicht
  const [openFam, setOpenFam] = useState<string | null>(null);
  const tiles = items.filter((i, n) => !i.family || items.findIndex((x) => x.family === i.family) === n);
  return (
    <div className="grid pick-grid">
      {tiles.map((i) => {
        const fam = i.family ? items.filter((x) => x.family === i.family) : [i];
        if (fam.length > 1) {
          const n = fam.filter((x) => selected?.has(x.id)).length;
          const open = openFam === i.family;
          return (
            <div key={"fam-" + i.family} className={"card item fam" + (n ? " selected" : "") + (open ? " open" : "")}>
              <button className="fam-head" onClick={() => setOpenFam(open ? null : i.family!)} aria-expanded={open}>
                <div className="item-top">
                  <AppIcon item={{ ...i, name: i.family! }} size={44} />
                  <span className={"fam-chip" + (n ? " on" : "")}>{n ? fill(t.famSel, { n }) : t.famPick}<Icon name="chevron" /></span>
                </div>
                <strong>{i.family}</strong>
                <span className="muted small">{fill(t.famCount, { n: fam.length })}</span>
              </button>
              {open && <Overlay>
                <div className="sheet-back" onClick={() => setOpenFam(null)}>
                  <div className="sheet" onClick={(e) => e.stopPropagation()}>
                    <button className="round-btn sheet-x" onClick={() => setOpenFam(null)}><Icon name="close" /></button>
                    <div className="sheet-head">
                      <AppIcon item={{ ...i, name: i.family! }} size={76} />
                      <div className="grow"><h2>{i.family}</h2><span className="muted">{group(t, i)} · {i.version}</span></div>
                    </div>
                    <p>{summary(t, i)}</p>
                    <div className="fam-list">
                      <span className="small strong">{t.famChoose}</span>
                      {fam.map((v) => {
                        const on = selected?.has(v.id);
                        return (
                          <div key={v.id} className="fam-row">
                            <AppIcon item={v} size={34} />
                            <div className="grow"><strong>{v.variant ?? v.name}</strong><span className="muted small">{v.version}{v.sizeBytes ? ` · ${gb(v.sizeBytes)}` : ""}</span></div>
                            <button className={"get" + (on ? " done" : "")} disabled={!toggle} onClick={() => toggle?.(v.id)}>{on ? <><Icon name="check" /><em>{t.famPicked}</em></> : <><Icon name="plus" />{t.famAdd}</>}</button>
                          </div>
                        );
                      })}
                    </div>
                    <div className="sheet-foot"><span className="grow" /><button className="btn primary" onClick={() => setOpenFam(null)}>{t.famDone}</button></div>
                  </div>
                </div>
              </Overlay>}
            </div>
          );
        }
        const on = selected?.has(i.id);
        return (
          <button key={i.id} className={"card item" + (on ? " selected" : "")} title={summary(t, i)} onClick={() => toggle?.(i.id)} disabled={!toggle}>
            <div className="item-top">
              <AppIcon item={i} size={44} />
              {toggle && <span className={"tick" + (on ? " on" : "")}>{on && <Icon name="check" />}</span>}
            </div>
            <strong>{i.name}</strong>
            <span className="muted small">{i.version}{i.sizeBytes ? ` · ${gb(i.sizeBytes)}` : ""}</span>
          </button>
        );
      })}
    </div>
  );
}

/* ---------- Catalogus (appstore) ---------- */
const TINTS = ["#0b63e5", "#0e9f8e", "#e8743b", "#1fb6f0", "#d4a20b", "#2a8f4a"];
const tint = (id: string) => TINTS[[...id].reduce((a, c) => a + c.charCodeAt(0), 0) % TINTS.length];
// "Windows 11" → "11", "Windows 8.1" → "8.1", anders de beginletters
const initials = (n: string) => { const v = n.match(/^Windows (\S+)$/); return v ? v[1] : n.split(/\s+/).map((w) => w[0]).join("").slice(0, 2).toUpperCase(); };
const COLLECTIONS = [
  { id: "switch", title: "colRescue", note: "colRescueN", items: ["zorin-core", "mint-cinnamon", "kubuntu"] },
  { id: "home", title: "colHome", note: "colHomeN", items: ["zimaos", "truenas", "proxmox-ve"] },
  { id: "install", title: "colInstall", note: "colInstallN", items: ["ubuntu-desktop", "ubuntu-server"] },
] as const;

export function AppIcon({ item, size = 54 }: { item: Item; size?: number }) {
  const logo = logoOf(item.id);
  if (logo) return <span className="app-icon logo" style={{ width: size, height: size }}><img src={logo} alt="" draggable={false} /></span>;
  return <span className="app-icon" style={{ width: size, height: size, background: item.color ?? tint(item.id), fontSize: size * 0.36 }}>{initials(item.name)}</span>;
}


/* ---------- Wachtwoord vragen voordat er iets op een beveiligde stick verandert ---------- */
export function usePwGate(): [(diskId: string, stickName: string) => Promise<boolean>, React.ReactNode] {
  const t = useT();
  const [ask, setAsk] = useState<{ id: string; name: string; done: (ok: boolean) => void } | null>(null);
  const [pwd, setPwd] = useState("");
  const [bad, setBad] = useState(false);
  const [busy, setBusy] = useState(false);
  const gate = async (id: string, name: string) => {
    if (!(await api.hasPassword(id))) return true;
    return new Promise<boolean>((done) => { setPwd(""); setBad(false); setAsk({ id, name, done }); });
  };
  const close = (ok: boolean) => { ask?.done(ok); setAsk(null); };
  const check = async () => {
    if (!ask) return;
    setBusy(true);
    const ok = await api.checkPassword(ask.id, pwd).catch(() => false);
    setBusy(false);
    if (ok) close(true); else { setBad(true); setPwd(""); }
  };
  const ui = ask && (
    <Overlay>
      <div className="sheet-back center" onClick={() => close(false)}>
        <div className={"dialog pw-gate" + (bad ? " shake" : "")} onClick={(e) => e.stopPropagation()}>
          <div className="dialog-head">
            <span className="action-icon big"><Icon name="lock" /></span>
            <div className="grow"><h2>{t.gateTitle}</h2><span className="target-chip"><Icon name="usb" />{ask.name}</span></div>
          </div>
          <p className="muted">{t.gateSub}</p>
          <input className="text-in" type="password" autoFocus placeholder={t.pwPh} value={pwd}
            onChange={(e) => { setPwd(e.target.value); setBad(false); }} onKeyDown={(e) => e.key === "Enter" && pwd && check()} />
          {bad && <p className="warn">{t.gateWrong}</p>}
          <div className="dialog-actions">
            <button className="btn ghost" onClick={() => close(false)}>{t.cancel}</button>
            <button className="btn primary" disabled={!pwd || busy} onClick={check}>{t.gateGo}</button>
          </div>
        </div>
      </div>
    </Overlay>
  );
  return [gate, ui];
}

/** Catalogus meteen bij de programma's openen. */
let toApps = false;
window.addEventListener("flashr-programs", () => { toApps = true; });
function CatalogPage({ catalog, onNew, onOwn }: { catalog: Catalog; onNew: () => void; onOwn: () => void }) {
  const w = useW(), f = useF();
  const t = useT(); const gb = useGb();
  const [sticks, setSticks] = useState<UsbDisk[] | null>(null);
  const [target, setTarget] = useState<string | null>(null);
  const [gate, gateUi] = usePwGate();
  const [installed, setInstalled] = useState<Set<string>>(new Set());
  const [cat, setCat] = useState("all");
  const [q, setQ] = useState("");
  const job = useCatJob();
  const busy = job?.state === "busy" ? { ids: job.ids.filter((id) => !job.out?.includes(id)), p: job.p } : null;
  const [win, setWin] = useState<Item | null>(null);
  const [libIds, setLibIds] = useState<Set<string>>(new Set());
  const [libDir, setLibDir] = useState("");
  useEffect(() => { api.libraryList().then((l) => setLibIds(new Set(l.map((f) => f.id ?? "")))).catch(() => {}); api.libraryLocation().then(setLibDir).catch(() => {}); }, []);
  const [useLib, setUseLib] = useState(true);
  // Naar de offline map downloaden kan alleen als offline modus aan staat
  const libOn = offline();
  const isLib = libOn && target === LIB;
  const [error, setError] = useState<string | null>(null);
  const [open, setOpen] = useState<Item | null>(null);
  const [rm, setRm] = useState<{ item: Item; phase: "ask" | "busy" | "error"; step: number; err?: string } | null>(null);
  const [toast, setToast] = useState<{ text: string; kind: "ok" | "rm" } | null>(null);
  const [src, setSrc] = useState<"official" | "community" | "programs">(toApps ? "programs" : "official");
  useEffect(() => { toApps = false; const f = () => setSrc("programs"); window.addEventListener("flashr-programs", f); return () => window.removeEventListener("flashr-programs", f); }, []);
  useEffect(() => { if (!toast) return; const id = setTimeout(() => setToast(null), 4500); return () => clearTimeout(id); }, [toast]);
  const stickName = target === LIB ? t.libChip : sticks?.find((x) => x.id === target)?.name ?? "";

  const [outdated, setOutdated] = useState<api.Outdated[]>([]);
  const [askUpd, setAskUpd] = useState<string[] | null>(null);
  const [askAdd, setAskAdd] = useState<string[] | null>(null);
  // Aangevinkt maar nog niet geplaatst; blijft staan als je een andere stick kiest
  const [picked, setPicked] = useState<string[]>([]);
  const [st, setSt] = useState<api.StickStatus | null>(null);
  const [updOpen, setUpdOpen] = useState(false);
  const [stBusy, setStBusy] = useState(false);
  // Doel vanzelf kiezen: geen stick = offline map, één stick = die stick, meer sticks = de gebruiker kiest
  const [winAsk, setWinAsk] = useState<Item | null>(null);
  const chosen = useRef(false);
  const choose = (id: string) => { chosen.current = true; setTarget(id); };
  const hold = useRef(false);
  hold.current = !!(win || winAsk || askAdd || askUpd || rm || updOpen || stBusy || job?.state === "busy");
  useEffect(() => {
    let live = true, timer = 0, first = true;
    const look = async () => {
      const f = hold.current && !first ? null : await api.listDisks().then((d) => d.filter((x) => x.hasEngine)).catch(() => (first ? [] : null));
      if (!live) return;
      // Nooit van doel wisselen terwijl er een venster open staat of iets bezig is
      if (f && (first || !hold.current)) {
        first = false;
        setSticks(f); catSticks = f;
        setTarget((cur) => {
          if (chosen.current && (cur === LIB || f.some((x) => x.id === cur))) return cur;
          chosen.current = false;
          return f.length === 1 ? f[0].id : f.length ? null : offline() ? LIB : null;
        });
      }
      timer = window.setTimeout(look, 6000);
    };
    look();
    return () => { live = false; clearTimeout(timer); };
  }, []);
  const mustPick = !target && (sticks?.length ?? 0) > 1;
  const startLib = () => { setOffline(true); choose(LIB); };
  useEffect(() => {
    setInstalled(new Set()); setOutdated([]); setSt(null);
    if (!target || target === LIB) return;
    let live = true;
    api.installedItems(target).then((ids) => live && setInstalled(new Set(ids))).catch(() => {});
    api.outdatedItems(target).then((o) => live && setOutdated(o)).catch(() => {});
    api.stickStatus(target).then((x) => live && setSt(x)).catch(() => {});
    return () => { live = false; };
  }, [target]);
  const engOld = !!st && st.engine !== st.engineLatest, themeOld = !!st && st.theme !== st.themeLatest;
  const updCount = outdated.length + (engOld ? 1 : 0) + (themeOld ? 1 : 0);
  async function doStickUpdate() {
    if (!target || stBusy) return;
    if (!(await gate(target, stickName))) return;
    setStBusy(true); setError(null);
    try {
      await api.updateStick(target);
      setSt(await api.stickStatus(target));
      api.addLog({ stick: stickName, action: "update", detail: `${t.updEngine} ${st?.engineLatest ?? ""}` });
      setToast({ text: fill(t.updStickDone, { s: stickName }), kind: "ok" });
    } catch (e) { setError(String(e)); }
    setStBusy(false);
  }

  const groups = [...new Set(catalog.items.map((i) => i.group))];
  const cats = [{ id: "all", label: t.catAll }, ...groups.map((g) => ({ id: g, label: t.grp[g] ?? g }))];
  const needle = q.trim().toLowerCase();
  const familyOf = (i: Item) => (i.family ? catalog.items.filter((x) => x.family === i.family) : [i]);
  const items = catalog.items.filter((i) =>
    (cat === "all" || i.category === cat || i.group === cat) &&
    (!needle || (i.name + " " + summary(t, i) + " " + group(t, i) + " " + (i.sub ? t.toolSub[i.sub] ?? "" : "")).toLowerCase().includes(needle)));
  // Eén tegel per distro-familie (bijv. alle Fedora-smaken samen)
  const tiles = items.filter((i, n) => !i.family || items.findIndex((x) => x.family === i.family) === n);

  async function install(ids: string[], isUpdate = false, lib = false) {
    ids = ids.filter((id) => isUpdate || !installed.has(id));
    const q = queuedIds();
    ids = ids.filter((id) => !q.has(id) && !busy?.ids.includes(id));
    if (!target || !ids.length) return;
    if (target === LIB && !libOn) return;
    if (target === LIB) { ids = ids.filter((id) => !libIds.has(id)); if (ids.length) startLibFetch(catalog, ids, t.libChip); return; }
    if (!(await gate(target, stickName))) return;
    setError(null);
    startInstall(catalog, target, stickName, ids, isUpdate, lib);
    if (!isUpdate) openWatch(ids);
  }
  const pending = catalog.items.filter((i) => queuedIds().has(i.id) || busy?.ids.includes(i.id));
  const picks = isLib ? [] : catalog.items.filter((i) => picked.includes(i.id) && !installed.has(i.id) && !pending.includes(i));
  const pickNeed = picks.reduce((a, i) => a + i.sizeBytes, 0);
  const room = isLib ? null : roomOn(sticks?.find((x) => x.id === target), pending);
  const noRoom = (i: Item) => room != null && i.sizeBytes > room - pickNeed && !installed.has(i.id) && !pending.includes(i) && !picks.includes(i);
  const toggle = (id: string) => setPicked((l) => (l.includes(id) ? l.filter((x) => x !== id) : [...l, id]));
  const place = () => {
    const ids = picks.map((i) => i.id);
    if (ids.some((id) => libIds.has(id))) setAskAdd(ids); else install(ids);
  };
  // Klaar terwijl je ergens anders was? Dan nu bijwerken en melden.
  useEffect(() => {
    if (!job || job.state === "busy" || job.seen) return;
    job.seen = true; catPing();
    if (job.target === target) {
      api.installedItems(job.target).then((ids) => setInstalled(new Set(ids)));
      api.outdatedItems(job.target).then(setOutdated);
      api.listDisks().then((d) => setSticks(d.filter((x) => x.hasEngine))).catch(() => {});
    }
    if (job.state === "error") setError(job.err ?? "");
    else if (job.lib) { setToast({ text: fill(t.libDone, { n: job.names }), kind: "ok" }); api.libraryList().then((l) => setLibIds(new Set(l.map((f) => f.id ?? "")))); }
    else setToast({ text: job.isUpdate ? fill(t.updDone, { n: job.names, v: job.version }) : fill(t.addDone, { n: job.names, s: job.stick }), kind: "ok" });
  }, [job, job?.state, target, t]);
  const remove = async (item: Item) => { setOpen(null); if (target && !(await gate(target, stickName))) return; setRm({ item, phase: "ask", step: 0 }); };
  async function doRemove() {
    if (!target || !rm) return;
    const item = rm.item;
    const pause = (ms: number) => new Promise((r) => setTimeout(r, ms));
    try {
      setRm({ item, phase: "busy", step: 0 });
      await Promise.all([api.removeItem(target, item.id), pause(700)]);
      setRm({ item, phase: "busy", step: 1 });
      await pause(600);
      setRm({ item, phase: "busy", step: 2 });
      const [now] = await Promise.all([api.installedItems(target), pause(600)]);
      setInstalled(new Set(now));
      setPicked((l) => l.filter((id) => id !== item.id));
      api.listDisks().then((d) => setSticks(d.filter((x) => x.hasEngine))).catch(() => {});
      if (now.includes(item.id)) throw new Error(item.name);
      setRm(null);
      api.addLog({ stick: stickName, action: "remove", detail: `${item.name} ${item.version}` });
      setToast({ text: fill(t.rmDone, { n: item.name, s: stickName, g: gb(item.sizeBytes) }), kind: "rm" });
    } catch (e) {
      setRm({ item, phase: "error", step: 0, err: String(e) });
    }
  }

  const action = (item: Item, big?: boolean) => {
    const cls = "get" + (big ? " big" : "");
    if (isLib) {
      if (item.manual && !msWin(item)) return <button className={cls} onClick={(e) => { e.stopPropagation(); api.openLink(item.manual!); }}>{t.drvPage}</button>;
      if (busy?.ids.includes(item.id)) return <StopGet p={busy.p} big={big} onStop={() => stopCatalog(item.id)} />;
      if (queuedIds().has(item.id)) return <QueuedGet id={item.id} big={big} />;
      // Windows: taal kiezen (nog een taal erbij mag), 7/8.1: eigen ISO in de map zetten
      if (item.manual) return <button className={cls + (libIds.has(item.id) ? " done" : "")} onClick={(e) => { e.stopPropagation(); setWin(item); }}>{libIds.has(item.id) ? <><Icon name="check" /><em>{t.libHave}</em></> : <><Icon name="download" />{t.libGet}</>}</button>;
      if (libIds.has(item.id)) return <span className={cls + " done"}><Icon name="check" /><em>{t.libHave}</em></span>;
      if (item.manual != null) return <button className={cls} title={t.msOld} onClick={async (e) => { e.stopPropagation(); const [p] = await api.pickIsos(item.name); if (p) startWinLibrary(item, t.libChip, (on) => api.libraryAdd(item.id, p, on)); }}>{t.ownIsoBtn}</button>;
      return <button className={cls} onClick={(e) => { e.stopPropagation(); install([item.id]); }}><Icon name="download" />{t.libGet}</button>;
    }
    // Windows: geen directe download; officiële pagina openen of eigen ISO slepen
    // Geen vaste download (drivers, Kali Live): de officiële pagina van de maker openen
    if (item.manual && !msWin(item)) return <button className={cls} onClick={(e) => { e.stopPropagation(); api.openLink(item.manual!); }}>{t.drvPage}</button>;
    if (item.manual != null) {
      if (busy?.ids.includes(item.id)) return <StopGet p={busy.p} big={big} onStop={() => stopCatalog(item.id)} />;
      // Windows 10/11: Flashr haalt de ISO zelf bij Microsoft; 7/8.1: eigen ISO
      if (queuedIds().has(item.id)) return <QueuedGet id={item.id} big={big} />;
      if (item.manual) return <button className={cls} disabled={!target && !mustPick} onClick={(e) => { e.stopPropagation(); if (target) setWin(item); else setWinAsk(item); }}>{t.get}</button>;
      if (target && libIds.has(item.id)) return <button className={cls} onClick={(e) => { e.stopPropagation(); setWin(item); }}>{t.get}</button>;
      return <button className={cls} onClick={(e) => { e.stopPropagation(); setToast({ text: t.msOld, kind: "ok" }); onOwn(); }}>{t.ownIsoBtn}</button>;
    }
    if (busy?.ids.includes(item.id)) return <StopGet p={busy.p} big={big} onStop={() => stopCatalog(item.id)} />;
    const old = outdated.find((o) => o.id === item.id);
    if (queuedIds().has(item.id)) return <QueuedGet id={item.id} big={big} />;
    if (old) return <button className={cls + " upd"} title={`${old.oldVersion} → ${newVer(t, old)}`} onClick={(e) => { e.stopPropagation(); setAskUpd([item.id]); }}><Icon name="refresh" />{t.updBtn}</button>;
    if (installed.has(item.id)) return <button className={cls + " done"} onClick={(e) => { e.stopPropagation(); remove(item); }} title={t.clickRemove}><Icon name="check" /><em data-remove={t.removeIt}>{t.onStick}</em></button>;
    if (picked.includes(item.id)) return <button className={cls + " picked"} aria-pressed title={fill(f.drop, { n: item.name })} onClick={(e) => { e.stopPropagation(); toggle(item.id); }}><Icon name="check" />{f.pick}</button>;
    return <button className={cls} disabled={!target && !mustPick} onClick={(e) => { e.stopPropagation(); toggle(item.id); }}>{t.get}</button>;
  };

  const renderTile = (i: Item) => {
          const fam = familyOf(i);
          const many = fam.length > 1;
          const on = fam.filter((x) => (isLib ? libIds : installed).has(x.id)).length;
          const sel = picks.filter((x) => fam.includes(x)).length;
          const run = busy && fam.some((x) => busy.ids.includes(x.id));
          return (
            <div key={i.id} className="tile" title={!many && running(i.id) ? t.watchIt : summary(t, i)} onClick={() => (!many && running(i.id) ? openWatch([i.id]) : setOpen(i))}>
              <AppIcon item={many ? { ...i, name: i.family! } : i} size={50} />
              <div className="grow">
                <strong>{many ? i.family : i.name}</strong>
                <span className="muted small">{many ? fill(t.famCount, { n: fam.length }) : (!i.sizeBytes ? t.drvLink : noRoom(i) ? <>{gb(i.sizeBytes)} · <span className="no-fit">{f.noFit}</span></> : `${i.version} · ${gb(i.sizeBytes)}`)}</span>
                {!isLib && libOn && fam.some((x) => libIds.has(x.id)) && <span className="lib-badge"><Icon name="folder" />{t.libInFolder}</span>}
              </div>
              {many
                ? (run
                  ? <button className="get busy" title={t.watchIt} onClick={(e) => { e.stopPropagation(); openWatch(busy.ids); }}><span style={{ transform: `scaleX(${Math.min(1, busy.p)})` }} /><em>{pc(busy.p)}%</em></button>
                  : <button className={"get" + (sel ? " picked" : on ? " done" : "")} onClick={(e) => { e.stopPropagation(); setOpen(i); }}>{sel ? <><Icon name="check" />{sel}</> : on ? fill(isLib ? t.famLib : t.famOn, { n: on }) : t.famPick}</button>)
                : action(i)}
            </div>
          );
        };
  const head = (
    <div className="store-head">
      <h1>{t.storeTitle}</h1>
      <div className="seg">
        <button className={src === "official" ? "on" : ""} onClick={() => setSrc("official")}>{w.catT}</button>
        <button className={src === "programs" ? "on" : ""} onClick={() => setSrc("programs")}>{w.tabT}</button>
        <button className={src === "community" ? "on" : ""} onClick={() => setSrc("community")}>{t.cCommunity}</button>
      </div>
      <div className="head-right">
        {src === "official" && target && !isLib && <button className={"btn upd-btn" + (updCount ? " has" : "")} onClick={() => setUpdOpen(true)}><Icon name="refresh" /> {t.tasksTitle}{busy ? <span className="upd-busy" title={fill(t.ipBusy, { n: job?.names ?? "" })}><span className="upd-spin" />{pc(busy.p)}%{catQueue.length > 0 && ` +${catQueue.length}`}</span> : updCount > 0 && <span className="upd-count">{updCount}</span>}</button>}
        {src === "official" && <button className="btn primary" title={t.addOwnTitle} onClick={onOwn}><Icon name="plus" /> {t.ownShort}</button>}
        {src !== "programs" && <label className="search"><Icon name="search" /><input value={q} onChange={(e) => setQ(e.target.value)} placeholder={t.searchPh} /></label>}
      </div>
    </div>
  );
  const updRow = (key: string, icon: React.ReactNode, name: string, from: string, to: string, onGo: () => void, running: boolean) => (
    <div key={key} className="upd-row">
      {icon}
      <div className="grow"><strong>{name}</strong><span className="muted small">{from} → {to}</span></div>
      {running ? <span className="muted small">{t.updBusy}</span> : <button className="get upd" disabled={stBusy} onClick={onGo}><Icon name="refresh" />{t.updBtn}</button>}
    </div>
  );
  const updDialog = updOpen && createPortal(
    <div className="sheet-back center" onClick={() => setUpdOpen(false)}>
      <div className="dialog upd-dlg" onClick={(e) => e.stopPropagation()}>
        <button className="round-btn sheet-x" onClick={() => setUpdOpen(false)}><Icon name="close" /></button>
        <div className="dialog-head"><span className="action-icon big"><Icon name="refresh" /></span><div className="grow"><h2>{t.tasksTitle}</h2><span className="muted small">{stickName}</span></div></div>
        {busy && job && <><h3>{t.qNow}</h3>
          <div className="upd-row watch" title={t.watchIt} onClick={() => { setUpdOpen(false); openWatch(job.ids); }}><span className="blob-icon"><Icon name="store" /></span><div className="grow"><strong>{job.names}</strong><span className="muted small">{job.stick}</span></div><span className="get busy"><span style={{ transform: `scaleX(${Math.min(1, busy.p)})` }} /><em>{pc(busy.p)}%</em></span></div>
        </>}
        {catQueue.length > 0 && <><h3>{t.qWait}</h3>
          {catQueue.map((q) => <div key={q.key} className="upd-row watch" title={t.watchIt} onClick={() => { setUpdOpen(false); openWatch(q.ids); }}><span className="blob-icon"><Icon name="history" /></span><div className="grow"><strong>{q.names}</strong><span className="muted small">{q.stick}</span></div><button className="btn ghost" onClick={(e) => { e.stopPropagation(); dequeue(q.key); }}>{t.cancel}</button></div>)}
        </>}
        <h3>{t.updTitle}</h3>
        {updCount === 0 && <p className="ok-text">{t.updNone}</p>}
        {(engOld || themeOld) && <><h3>{t.updFlashr}</h3>
          {engOld && updRow("eng", <span className="blob-icon"><Icon name="usb" /></span>, t.updEngine, st?.engine ?? "?", st!.engineLatest, doStickUpdate, stBusy)}
          {themeOld && updRow("thm", <span className="blob-icon"><Icon name="sparkle" /></span>, t.updTheme, st?.theme ? `v${st.theme}` : "?", `v${st!.themeLatest}`, doStickUpdate, stBusy)}
        </>}
        {(["tool", "os"] as const).map((c) => {
          const rows = outdated.filter((o) => catalog.items.find((i) => i.id === o.id)?.category === c);
          if (!rows.length) return null;
          return <div key={c}><h3>{c === "os" ? t.updOs : t.updApps}</h3>
            {rows.map((o) => { const it = catalog.items.find((i) => i.id === o.id)!; return updRow(o.id, <AppIcon item={it} size={34} />, it.name, o.oldVersion, newVer(t, o), () => install([o.id], true), !!busy?.ids.includes(o.id)); })}
          </div>;
        })}
        <div className="dialog-actions">
          <button className="btn ghost" onClick={() => setUpdOpen(false)}>{t.close}</button>
          {updCount > 0 && <button className="btn primary" disabled={stBusy} onClick={async () => { if (engOld || themeOld) await doStickUpdate(); if (outdated.length) await install(outdated.map((o) => o.id), true); }}>{t.updAll}</button>}
        </div>
      </div>
    </div>, document.querySelector(".body") ?? document.body);
  const winUi = win && target && <WinDialog item={win} target={target} stick={stickName} onClose={() => { if (queuedIds().has(win.id) || (catJob?.state === "busy" && catJob.ids.includes(win.id))) openWatch([win.id]); setWin(null); }} />;
  if (src === "programs") return <div className="page store">{head}<ProgramsPage /></div>;
  if (src === "community") return <div className="page store">{head}<div className="card prose com-later"><span className="action-icon big"><Icon name="users" /></span><h2>{t.comLater}</h2><p className="muted">{t.comLaterSub}</p></div></div>;

  return (
    <div className="page store">
      {head}
      {updDialog}{winUi}
      {sticks?.length === 0 && !isLib && <div className="hint"><span>{t.noFlashr}</span>{!libOn && <button className="btn small-btn" title={t.libOffHint} onClick={startLib}><Icon name="folder" /> {t.libUseNow}</button>}<button className="btn small-btn" onClick={onNew}>{t.navNew}</button></div>}
      {isLib && <p className="muted small lib-note">{fill(t.libNote, { d: libDir })}</p>}
      {error && <ErrorNote err={error} />}
      {outdated.length > 0 && (
        <div className="upd-bar">
          <span className="upd-dot"><Icon name="refresh" /></span>
          <div className="grow"><strong>{fill(t.updAvail, { n: outdated.length })}</strong>
            <span className="muted small">{outdated.map((o) => `${catalog.items.find((i) => i.id === o.id)?.name} ${o.oldVersion} → ${newVer(t, o)}`).join(" · ")}</span></div>
          <button className="get" onClick={() => setAskUpd(outdated.map((o) => o.id))}>{t.updBtn}</button>
        </div>
      )}

      {!needle && cat === "all" && <StoreBanner catalog={catalog} installed={installed} action={(i) => action(i, true)} open={setOpen}
        picked={picked} addAll={(ids) => setPicked((l) => [...new Set([...l, ...ids])])} canAdd={(!!target || mustPick) && !isLib} />}
      <div className="seg cat-tabs">
        {cats.map((c) => <button key={c.id} className={cat === c.id ? "on" : ""} onClick={() => setCat(c.id)}>{c.label}</button>)}
      </div>

      {items.length === 0 && <p className="muted">{t.noResults}</p>}
      {cat === "Tools" ? TOOL_SUBS.filter((sb) => tiles.some((i) => i.sub === sb)).map((sb) => (
        <section key={sb} className="tool-sec">
          <h3 className="tool-h"><Icon name={TOOL_ICON[sb]} />{t.toolSub[sb] ?? sb}</h3>
          <div className="tiles">{tiles.filter((i) => i.sub === sb).map(renderTile)}</div>
        </section>
      )) : <div className="tiles">{tiles.map(renderTile)}</div>}
      <p className="muted small foot-note">{fill(t.updated, { d: new Date(catalog.updated).toLocaleDateString(t.locale) })}</p>
      {(() => {
        const st = sticks?.find((x) => x.id === target);
        if (!st && !libOn && !mustPick) return null;
        const need = pending.reduce((a, i) => a + i.sizeBytes, 0);
        return <div className={"store-foot" + (picks.length ? " has-fit" : "")}>
          {picks.length > 0 && <StickFit disk={st} others={sticks?.filter((x) => x.id !== target) ?? []} picks={picks} pending={pending} onDrop={toggle} onClear={() => setPicked([])} onStick={choose} onGo={place} />}
          {st && !isLib && <FootStick key={st.id} disk={{ ...st, freeBytes: st.freeBytes == null ? st.freeBytes : Math.max(0, st.freeBytes - need) }} items={catalog.items.filter((i) => installed.has(i.id) || pending.includes(i))} catalog={catalog.items} onPick={(i) => { setQ(i.name); setCat("all"); }} />}
          <div className="grow"><strong>{isLib ? t.libChip : mustPick ? t.pickStick : st?.name}</strong><span className="muted small">{isLib ? libDir : st?.freeBytes != null ? fill(t.spFree, { f: gb(Math.max(0, st.freeBytes - need)), t: gb(st.sizeBytes) }) : ""}</span></div>
          <span className="muted small">{t.installOn}</span>
          <div className="seg">
            {sticks?.map((x) => <button key={x.id} className={target === x.id ? "on" : ""} title={x.name} onClick={() => choose(x.id)}>{brandOf(x)?.name ?? x.name.split(" ")[0]}</button>)}
            {libOn && <button className={isLib ? "on" : ""} title={libDir} onClick={() => choose(LIB)}>{t.libChip}</button>}
          </div>
          {!libOn && <span className="muted small lib-off" title={t.libOffHint}><Icon name="folder" />{t.libOffShort}</span>}
        </div>;
      })()}

      {open && (<Overlay>
        <div className="sheet-back" onClick={() => setOpen(null)}>
          <div className="sheet" onClick={(e) => e.stopPropagation()}>
            <button className="round-btn sheet-x" onClick={() => setOpen(null)}><Icon name="close" /></button>
            <div className="sheet-head">
              <AppIcon item={familyOf(open).length > 1 ? { ...open, name: open.family! } : open} size={76} />
              <div className="grow"><h2>{familyOf(open).length > 1 ? open.family : open.name}</h2><span className="muted">{group(t, open)} · {open.version}</span></div>
              {familyOf(open).length === 1 && action(open, true)}
            </div>
            <p>{summary(t, open)}</p>
            {familyOf(open).length > 1 && <div className="fam-list">
              <span className="small strong">{t.famChoose}</span>
              {familyOf(open).map((v) => (
                <div key={v.id} className={"fam-row" + (running(v.id) ? " watch" : "")} title={running(v.id) ? t.watchIt : undefined} onClick={running(v.id) ? () => { setOpen(null); openWatch([v.id]); } : undefined}>
                  <AppIcon item={v} size={34} />
                  <div className="grow"><strong>{v.variant ?? v.name}</strong><span className="muted small">{v.version}{v.sizeBytes ? ` · ${gb(v.sizeBytes)}` : ""}{noRoom(v) && <> · <span className="no-fit">{f.noFit}</span></>}</span></div>
                  {action(v)}
                </div>
              ))}
            </div>}
            <div className="facts">
              {open.sizeBytes > 0 && <div><span className="muted small">{t.size}</span><strong>{gb(open.sizeBytes)}</strong></div>}
              <div><span className="muted small">{t.license}</span><strong>{open.license}</strong></div>
              <div><span className="muted small">SHA-256</span><strong className="mono">{open.sha256 ? `${open.sha256.slice(0, 12)}…` : t.shaOfficial}</strong></div>
            </div>
            <div className="sheet-foot">
              <span className="pill ok-pill"><Icon name="shield" />{t.verified}</span>
              <span className="pill subtle">{t.openSource}</span>
              <span className="grow" />
              <button className="btn ghost" onClick={() => api.openLink(open.homepage)}>{t.website} ↗</button>
            </div>
          </div>
        </div>
      </Overlay>)}
      {gateUi}
      {rm && (<Overlay>
        <div className="sheet-back center" onClick={() => rm.phase !== "busy" && setRm(null)}>
          <div className="dialog" onClick={(e) => e.stopPropagation()}>
            <div className="dialog-head">
              <AppIcon item={rm.item} size={60} />
              <div className="grow">
                <h2>{rm.phase === "busy" ? t.rmBusy : fill(t.rmTitle, { n: rm.item.name })}</h2>
                <span className="target-chip"><Icon name="usb" />{stickName}</span>
              </div>
            </div>
            {rm.phase === "ask" && <>
              <p className="muted">{fill(t.rmSub, { s: stickName })}</p>
              <div className="free"><span>{fill(t.rmFree, { g: gb(rm.item.sizeBytes) })}</span></div>
            </>}
            {rm.phase !== "ask" && (
              <div className="rm-steps">
                {t.rmSteps.map((label, i) => {
                  const st = rm.phase === "error" ? (i === 0 ? "error" : "waiting") : i < rm.step ? "done" : i === rm.step ? "running" : "waiting";
                  return (
                    <div key={label} className={"build-row " + st}>
                      <span className="state">{st === "done" ? <Icon name="check" /> : st === "error" ? "!" : ""}</span>
                      <div className="grow"><strong>{label}</strong></div>
                    </div>
                  );
                })}
                {rm.err && <ErrorNote err={rm.err} />}
              </div>
            )}
            <div className="dialog-foot">
              {rm.phase === "ask" && <>
                <button className="btn ghost" onClick={() => setRm(null)}>{t.cancel}</button>
                <button className="btn danger" onClick={doRemove}>{t.rmConfirm}</button>
              </>}
              {rm.phase === "error" && <button className="btn" onClick={() => setRm(null)}>{t.close}</button>}
            </div>
          </div>
        </div>
      </Overlay>)}
      {askUpd && (<Overlay>
        <div className="sheet-back center" onClick={() => setAskUpd(null)}>
          <div className="dialog" onClick={(e) => e.stopPropagation()}>
            <div className="dialog-head">
              <span className="upd-dot big"><Icon name="refresh" /></span>
              <div className="grow"><h2>{t.updAsk}</h2><span className="target-chip"><Icon name="usb" />{stickName}</span></div>
            </div>
            <div className="rm-steps">
              {askUpd.map((id) => { const i = catalog.items.find((x) => x.id === id)!; const o = outdated.find((x) => x.id === id);
                return <div key={id} className="build-row upd-row"><AppIcon item={i} size={34} /><div className="grow"><strong>{i.name}</strong><span className="muted small">{o?.oldVersion} → {o ? newVer(t, o) : i.version} · {gb(i.sizeBytes)}</span></div></div>; })}
            </div>
            <p className="muted small">{t.updNote}</p>
            <div className="dialog-foot">
              <button className="btn ghost" onClick={() => setAskUpd(null)}>{t.cancel}</button>
              <button className="btn primary" onClick={() => { const ids = askUpd; setAskUpd(null); install(ids, true); }}>{t.updBtn}</button>
            </div>
          </div>
        </div>
      </Overlay>)}
      {winAsk && <Overlay>
        <div className="sheet-back center" onClick={() => setWinAsk(null)}>
          <div className="dialog" onClick={(e) => e.stopPropagation()}>
            <div className="dialog-head"><AppIcon item={winAsk} size={44} /><div className="grow"><h2>{t.pickStick}</h2><span className="muted small">{winAsk.name}</span></div></div>
            <div className="choice-row">{sticks?.map((s) => <button key={s.id} className="target-btn" onClick={() => { choose(s.id); setWin(winAsk); setWinAsk(null); }}><Icon name="usb" />{s.name} · {gb(s.sizeBytes)}</button>)}</div>
            <div className="dialog-foot"><button className="btn ghost" onClick={() => setWinAsk(null)}>{t.cancel}</button></div>
          </div>
        </div>
      </Overlay>}
      {askAdd && (() => {
        const list = catalog.items.filter((i) => askAdd.includes(i.id));
        const need = list.reduce((a, i) => a + i.sizeBytes, 0);
        const st = sticks?.find((s) => s.id === target);
        const tooBig = !!st?.freeBytes && need > st.freeBytes;
        return (<Overlay>
          <div className="sheet-back center" onClick={() => setAskAdd(null)}>
            <div className="dialog" onClick={(e) => e.stopPropagation()}>
              <div className="dialog-head">
                <span className="action-icon big"><Icon name="plus" /></span>
                <div className="grow"><h2>{t.addAsk}</h2><span className="muted small">{t.addAskSub}</span></div>
              </div>
              <div className="choice-row">{sticks?.map((s) => <button key={s.id} className={"target-btn" + (target === s.id ? " on" : "")} onClick={() => choose(s.id)}><Icon name="usb" />{s.name}</button>)}</div>
              <div className="rm-steps">
                {list.map((i) => <div key={i.id} className="build-row upd-row"><AppIcon item={i} size={34} /><div className="grow"><strong>{i.name} {i.version}</strong><span className="muted small">{gb(i.sizeBytes)}</span></div></div>)}
              </div>
              {list.some((i) => libIds.has(i.id)) && <label className="check"><input type="checkbox" checked={useLib} onChange={(e) => setUseLib(e.target.checked)} /><span>{fill(t.libUse, { n: list.filter((i) => libIds.has(i.id)).length, m: list.length })}</span></label>}
              {st && <SpaceBar disk={st} mine={catalog.items.filter((i) => installed.has(i.id)).reduce((a, i) => a + i.sizeBytes, 0)} pending={need} compact />}
              {st && <p className={"small " + (tooBig ? "warn" : "muted")}>{tooBig ? t.tooBig : fill(t.addAskFree, { a: gb(need), b: st.freeBytes ? gb(st.freeBytes) : "?" })}</p>}
              <div className="dialog-foot">
                <button className="btn ghost" onClick={() => setAskAdd(null)}>{t.cancel}</button>
                <button className="btn primary" disabled={tooBig || !target} onClick={() => { const ids = askAdd; setAskAdd(null); install(ids, false, useLib && ids.some((id) => libIds.has(id))); }}>{target ? fill(t.addAskGo, { s: stickName }) : t.pickStick}</button>
              </div>
            </div>
          </div>
        </Overlay>);
      })()}
      {toast && (<Overlay>
        <div className={"toast " + toast.kind} onClick={() => setToast(null)}>
          <span className="toast-icon"><Icon name="check" /></span>{toast.text}
        </div>
      </Overlay>)}
    </div>
  );
}

/** Grote schuivende banner met uitgelichte systemen en voorstellen. */
function StoreBanner({ catalog, installed, picked, action, open, addAll, canAdd }: { catalog: Catalog; installed: Set<string>; picked: string[]; action: (i: Item) => React.ReactNode; open: (i: Item) => void; addAll: (ids: string[]) => void; canAdd: boolean }) {
  const t = useT(), f = useF(); const gb = useGb();
  const [[at, was], setPos] = useState([0, -1]);
  const [hold, setHold] = useState(false);
  const box = useRef<HTMLElement>(null);
  const x0 = useRef<number | null>(null);
  const one = catalog.items[0];
  const slides = [
    { k: t.featured, h: one?.name, p: one ? summary(t, one) : "", bg: "#071b3c", c: one?.color ?? "#e95420", ids: one ? [one.id] : [] },
    { k: t.bnMs, h: "Windows 11", p: t.bnMsSub, bg: "#062a55", c: "#0078d4", ids: ["win11"] },
    { k: t.sug, h: t.colRescue, p: t.colRescueN, bg: "#0b63e5", c: "#0a4fb8", ids: [...COLLECTIONS[0].items] },
    { k: t.sug, h: t.bnFix, p: t.bnFixSub, bg: "#053f49", c: "#0a7f8f", ids: ["rescuezilla", "gparted", "foxclone"] },
    { k: t.sug, h: t.colHome, p: t.colHomeN, bg: "#101a33", c: "#3b5bdb", ids: [...COLLECTIONS[1].items] },
    { k: t.sug, h: t.colInstall, p: t.colInstallN, bg: "#3d1608", c: "#b8431a", ids: [...COLLECTIONS[2].items] },
  ].map((s) => ({ ...s, list: s.ids.map((id) => catalog.items.find((i) => i.id === id)).filter((i): i is Item => !!i) })).filter((s) => s.list.length);
  const n = slides.length;
  const to = (i: number) => setPos(([v, w]) => (i === v ? [v, w] : [i, v]));
  const go = (d: number) => setPos(([v]) => [(v + d + n) % n, v]);
  // De laag met het logo beweegt een klein beetje met de muis mee
  const lean = (e: React.PointerEvent) => { const el = box.current; if (!el || e.pointerType !== "mouse") return; const r = el.getBoundingClientRect(); el.style.setProperty("--mx", ((e.clientX - r.left) / r.width - 0.5).toFixed(3)); el.style.setProperty("--my", ((e.clientY - r.top) / r.height - 0.5).toFixed(3)); };
  const rest = () => { box.current?.style.setProperty("--mx", "0"); box.current?.style.setProperty("--my", "0"); };
  useEffect(() => { if (hold || n < 2) return; const id = setTimeout(() => go(1), 6000); return () => clearTimeout(id); }, [at, hold, n]);
  return (
    <section ref={box} className={"ban" + (hold ? " hold" : "") + (was < 0 ? " first" : "")} onMouseEnter={() => setHold(true)} onMouseLeave={() => { setHold(false); rest(); }} onPointerMove={lean}
      onPointerDown={(e) => { x0.current = e.clientX; }} onPointerUp={(e) => { const d = e.clientX - (x0.current ?? e.clientX); x0.current = null; if (Math.abs(d) > 50) go(d < 0 ? 1 : -1); }}>
      <div className="ban-row">
        {slides.map((s, i) => {
          const left = s.list.filter((x) => !installed.has(x.id));
          return (
            <div key={i} className={"ban-s" + (i === at ? " on" : i === was ? " was" : "")} style={{ background: s.bg, ["--bc" as string]: s.c }} aria-hidden={i !== at} inert={i !== at}>
              <div className="ban-fx" aria-hidden><i className="ban-c" /><i className="ban-g" /><i className="ban-l" /><i className="ban-l b" />{[0, 1, 2, 3, 4, 5].map((k) => <i key={k} className="ban-p" />)}</div>
              <div className="ban-t">
                <small>{s.k}</small><h2>{s.h}</h2><p>{s.p}</p>
                <div className="ban-go">
                  {s.list.length === 1 ? action(s.list[0]) : left.length && left.every((x) => picked.includes(x.id)) ? <span className="get big done"><Icon name="check" /><em>{f.pick}</em></span> : left.length
                    ? <button className="get big" disabled={!canAdd} onClick={() => addAll(left.map((x) => x.id))}>{t.addAll}</button>
                    : <span className="get big done"><Icon name="check" /><em>{t.onStick}</em></span>}
                  <span>{s.list.length === 1 ? s.list[0].version : s.list.map((x) => x.name).join(", ")}{s.list.some((x) => x.sizeBytes) ? ` · ${gb(s.list.reduce((a, x) => a + x.sizeBytes, 0))}` : ""}</span>
                </div>
              </div>
              {s.list.length === 1 && <div className="ban-o" aria-hidden>{(s.ids[0] === "win11" ? ["win10", "win81", "win7"] : ["fedora-kde", "mint-cinnamon", "debian-live-gnome"]).map((id) => logoOf(id)).filter(Boolean).map((l) => <span key={l}><img src={l} alt="" draggable={false} /></span>)}</div>}
              <div className={"ban-a n" + s.list.slice(0, 3).length}>{s.list.slice(0, 3).map((x) => <button key={x.id} title={x.name} onClick={() => open(x)}><AppIcon item={x} size={s.list.length > 1 ? 98 : 122} /></button>)}</div>
            </div>
          );
        })}
      </div>
      <button className="ban-n l" onClick={() => go(-1)} aria-label="Previous"><Icon name="chevL" /></button>
      <button className="ban-n" onClick={() => go(1)} aria-label="Next"><Icon name="chevR" /></button>
      <div className="ban-d">{slides.map((s, i) => <button key={i} className={i === at ? "on" : ""} onClick={() => to(i)} aria-label={s.h}><i key={i === at ? "a" + at : "b"} /></button>)}</div>
    </section>
  );
}

/** Automatisch op updates controleren: aan of uit, en zelf nu controleren. */
function UpdateCard() {
  const t = useT();
  const [on, setOn] = useState(true);
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState("");
  useEffect(() => { api.autoUpdate().then(setOn).catch(() => {}); }, []);
  const flip = () => { const n = !on; api.setAutoUpdate(n).then(() => setOn(n)).catch((e) => setNote(String(e))); };
  const now = () => {
    setBusy(true); setNote("");
    api.checkUpdates().then((r) => {
      if (r.update) { setNote(fill(t.spNew, { v: r.update.version })); api.updateLater(r.update); }
      else setNote(r.blocked ? fill(t.spBlocked, { v: r.blocked }) : r.checked ? t.spOk : t.spNoCheck);
    }).catch(() => setNote(t.spNoCheck)).finally(() => setBusy(false));
  };
  return (
    <div className="card prose">
      <div className="panel-head wide"><div className="grow"><strong>{t.auTitle}</strong><span className="muted small">{on ? t.auOn : t.auOff}</span></div>
        <button className={"switch" + (on ? " on" : "")} onClick={flip} aria-pressed={on} aria-label={t.auTitle}><span /></button></div>
      <div className="choice-row"><button className="btn small-btn" onClick={now} disabled={busy}>{t.auNow}</button>{note && <span className="muted small">{note}</span>}</div>
    </div>
  );
}

function About({ catalog, waiting, onUpdate, onNews, lang, setLang }: { waiting: api.AppUpdate | null; onUpdate: () => void; catalog: Catalog; onNews: () => void; lang: Lang; setLang: (l: Lang) => void }) {
  const t = useT();
  return (
    <div className="page about">
      <section className="ab-top">
        <Logo3D size={220} />
        <div>
          <h1>{t.aboutTitle}</h1>
          <p className="muted">{fill(t.aboutSub, { v: APP_VERSION })}</p>
          <p>{t.aboutFree}</p>
          <div className="choice-row">
            <button className="btn primary" onClick={() => api.openLink("https://buymeacoffee.com/compassbytes")}><Icon name="gift" /> {t.donate}</button>
            <button className="btn" onClick={onNews}><Icon name="info" /> {t.wnTitle}</button>
            <button className="btn" onClick={() => api.openLink("https://flashr.compassbytes.com")}><Icon name="globe" /> {t.website}</button>
          </div>
        </div>
        <div className="ab-qr"><img className="qr-black" src={qrDonate} alt="QR" /><img className="qr-white" src={qrDonateWhite} alt="QR" /><span className="muted small">{t.donateQr}</span></div>
      </section>
      <div className="ab-cols">
        <div>
          {waiting && <button className="card panel upd-card" onClick={onUpdate}><span className="upd-dot"><Icon name="refresh" /></span><strong>{fill(t.spNew, { v: waiting.version })}</strong><span className="arrow"><Icon name="chevR" /></span></button>}
          <UpdateCard />
          <LibraryCard catalog={catalog} />
        </div>
        <div>
          <div className="card"><strong>{t.navLang}</strong>
            <div className="ab-langs">{LANGS.map((l) => <button key={l.id} className={l.id === lang ? "on" : ""} onClick={() => setLang(l.id)}>{l.label}</button>)}</div></div>
          <PcCleaner />
          <MascotCard />
        </div>
      </div>
      <p className="muted small">{fill(t.aboutEngine, { v: catalog.engine.version, l: catalog.engine.license })}</p>
    </div>
  );
}

/* ---------- Stick-icoon: kleur van het merk, of de Flashr-stick als het merk onbekend is ---------- */
const BRANDS: [RegExp, string, string][] = [
  // Merk herkennen aan leverancier/modelnaam → kleur van de stick (alleen kleur + naam, geen merklogo's)
  [/sandisk/i, "#E1261C", "SanDisk"], [/kingston/i, "#C8102E", "Kingston"], [/samsung|bar plus|fit plus/i, "#1428A0", "Samsung"],
  [/lexar/i, "#0067B1", "Lexar"], [/\bpny\b/i, "#E5B800", "PNY"], [/transcend/i, "#D7000F", "Transcend"],
  [/verbatim/i, "#005BAC", "Verbatim"], [/intenso/i, "#E30613", "Intenso"], [/corsair/i, "#D9A400", "Corsair"],
  [/kioxia/i, "#E60012", "Kioxia"], [/toshiba/i, "#CC0000", "Toshiba"], [/philips/i, "#0B5ED7", "Philips"],
  [/^hp\b|hewlett|\bhp\s?(usb|v\d|x\d)/i, "#0096D6", "HP"], [/patriot/i, "#B4121B", "Patriot"], [/adata/i, "#C8102E", "ADATA"],
  [/integral/i, "#0097D6", "Integral"], [/\bsony\b/i, "#2B2B2B", "Sony"], [/silicon ?power|\bsp\b/i, "#0A5EA8", "Silicon Power"],
  [/emtec/i, "#E2001A", "Emtec"], [/team ?group|\bteam\b/i, "#F08200", "TeamGroup"], [/crucial/i, "#0071C5", "Crucial"],
  [/western digital|\bwd\b/i, "#0067B3", "WD"], [/seagate/i, "#4FA83D", "Seagate"], [/lacie/i, "#F39200", "LaCie"],
  [/netac/i, "#0071BC", "Netac"], [/\bhama\b/i, "#D2001E", "Hama"], [/apacer/i, "#00489A", "Apacer"],
  [/lenovo/i, "#E2231A", "Lenovo"], [/\bdell\b/i, "#007DB8", "Dell"], [/mushkin/i, "#B01C2E", "Mushkin"],
  [/xiaomi|\bmi\b/i, "#FF6900", "Xiaomi"], [/huawei/i, "#CF0A2C", "Huawei"], [/gigastone/i, "#0066B3", "Gigastone"],
  [/strontium/i, "#F7941D", "Strontium"], [/maxell/i, "#D9001B", "Maxell"], [/imation/i, "#1E6FB8", "Imation"],
  [/kanguru/i, "#E31B23", "Kanguru"], [/apricorn/i, "#E8A317", "Apricorn"], [/\baigo\b/i, "#D7000F", "Aigo"],
  [/sabrent/i, "#1F1F1F", "Sabrent"], [/ugreen/i, "#1BA84A", "UGREEN"], [/orico/i, "#1D9BF0", "ORICO"],
  [/\bpioneer\b/i, "#1C1C1C", "Pioneer"], [/\btdk\b/i, "#005BAC", "TDK"],
];
export const brandOf = (d: UsbDisk) => { const txt = `${d.vendor ?? ""} ${d.name}`; const b = BRANDS.find(([re]) => re.test(txt)); return b ? { color: b[1], name: b[2] } : null; };

/** Liggende stick in de vorm van het Flashr-logo. Bekend merk: kleur en naam van het merk.
 *  Onbekend merk: de Flashr-stick zelf (zwart met de blauwe F). */
function StickIcon({ disk, size = 64 }: { disk: UsbDisk; size?: number }) {
  const b = brandOf(disk);
  // Onbekend merk: het officiële Flashr-beeldmerk, ongewijzigd.
  if (!b) return <img className="stick-icon mark" src={mark} alt="Flashr" style={{ width: size * 0.72, height: size * 0.72, margin: `${-size * 0.11}px ${size * 0.14}px`, transform: "rotate(58deg)" }} />;
  const id = "st" + disk.id.replace(/\W/g, "");
  const body = "M72 26 H476 Q516 26 516 66 V130 Q516 170 476 170 H412 C384 170 386 204 356 204 H196 C166 204 168 170 140 170 H72 Q32 170 32 130 V66 Q32 26 72 26 Z";
  return (
    <svg className="stick-icon" viewBox="8 10 640 198" style={{ width: size, height: size * 198 / 640 }} aria-label={b?.name ?? "Flashr"}>
      <defs>
        <linearGradient id={id + "b"} x1="0" y1="0" x2="0" y2="1"><stop offset="0" stopColor="#4a5468" /><stop offset=".18" stopColor="#1a1e27" /><stop offset=".6" stopColor="#07090d" /><stop offset="1" stopColor="#181c25" /></linearGradient>
        <linearGradient id={id + "s"} x1="0" y1="0" x2="0" y2="1"><stop offset="0" stopColor="#fff" stopOpacity=".3" /><stop offset=".25" stopColor="#fff" stopOpacity="0" /><stop offset=".7" stopColor="#000" stopOpacity=".1" /><stop offset="1" stopColor="#000" stopOpacity=".2" /></linearGradient>
        <linearGradient id={id + "m"} x1="0" y1="0" x2="0" y2="1"><stop offset="0" stopColor="#9aa5b5" /><stop offset=".35" stopColor="#f2f5f9" /><stop offset="1" stopColor="#b7c1cf" /></linearGradient>
        <linearGradient id={id + "f"} x1="0" y1="1" x2="1" y2="0"><stop offset="0" stopColor="#1f5bff" /><stop offset="1" stopColor="#22c7f5" /></linearGradient>
      </defs>
      <rect x="233" y="13" width="104" height="26" rx="8" fill="#232833" />
      <rect x="508" y="50" width="134" height="96" rx="10" fill={`url(#${id}m)`} />
      <rect x="566" y="66" width="32" height="20" rx="3" fill="#0b1020" opacity=".8" /><rect x="566" y="110" width="32" height="20" rx="3" fill="#0b1020" opacity=".8" />
      <path d={body} fill={b ? b.color : `url(#${id}b)`} />
      <path d={body} fill={`url(#${id}s)`} />
      <path d={body} fill="none" stroke={b ? "#fff" : "#5f7fd6"} strokeOpacity={b ? 0.3 : 0.8} strokeWidth="4" />
      {b
        ? <text x="274" y="118" textAnchor="middle" fontFamily="Sora, sans-serif" fontWeight="800" fontSize={b.name.length > 8 ? 58 : 70} letterSpacing="-1" fill="#fff">{b.name}</text>
        : <path transform="translate(150 98) rotate(14) scale(.75) translate(-258 -330)" d="M237.7 264.5 L292.8 264.5 L286.6 285.3 L260.6 285.3 L256.4 301.9 L284.5 301.9 L232.5 395.5 L245.0 323.8 L223.2 323.8 Z" fill={`url(#${id}f)`} />}
    </svg>
  );
}

const SKIN_IMG = import.meta.glob("./assets/skins/*.webp", { eager: true, import: "default" }) as Record<string, string>;
const lookImg = (b: api.BootStyle) => ({ light: lookLight, dark: lookDark } as Record<string, string>)[b] ?? SKIN_IMG[`./assets/skins/${b}.webp`];
const bsName = (t: ReturnType<typeof useT>, b: api.BootStyle): string => ({ light: t.bsLight, dark: t.bsDark, ...t.skin })[b] ?? b;
const bsNote = (t: ReturnType<typeof useT>, b: api.BootStyle) => ({ light: t.bsLightN, dark: t.bsDarkN } as Record<string, string>)[b] ?? bsName(t, b);

/** Uiterlijk van het bootmenu kiezen: de gekozen stijl met voorbeeld, en een venster met alle skins. */
function LookPicker({ value, set, tiles, disabled }: { value: api.BootStyle; set: (b: api.BootStyle) => void; tiles?: boolean; disabled?: boolean }) {
  const t = useT();
  const [open, setOpen] = useState(false);
  useEffect(() => {
    if (!open) return;
    const k = (e: KeyboardEvent) => e.key === "Escape" && setOpen(false);
    window.addEventListener("keydown", k); return () => window.removeEventListener("keydown", k);
  }, [open]);
  const tile = (b: api.BootStyle, go: () => void) => <button key={b} type="button" className={"look" + (value === b ? " on" : "")} aria-pressed={value === b} title={bsNote(t, b)} disabled={disabled} onClick={go}><img src={lookImg(b)} alt="" loading="lazy" />{bsName(t, b)}</button>;
  const own = api.LOOK_GROUPS.flashr as readonly api.BootStyle[];
  return <>
    {tiles
      ? <div className="choice-row">
          {own.map((b) => tile(b, () => set(b)))}
          {own.includes(value)
            ? <button type="button" className="look more" onClick={() => setOpen(true)}><span className="look-mix">{(["christmas", "space", "retro", "ocean"] as const).map((b) => <img key={b} src={lookImg(b)} alt="" />)}</span>{t.skMore}</button>
            : tile(value, () => setOpen(true))}
        </div>
      : <button type="button" className="look-btn" disabled={disabled} onClick={() => setOpen(true)}><img src={lookImg(value)} alt="" /><strong>{bsName(t, value)}</strong><Icon name="arrow" /></button>}
    {open && <Overlay>
      <div className="sheet-back center" onClick={() => setOpen(false)}>
        <div className="dialog look-dlg" role="dialog" aria-label={t.skTitle} onClick={(e) => e.stopPropagation()}>
          <button className="round-btn sheet-x" onClick={() => setOpen(false)} aria-label={t.close}><Icon name="close" /></button>
          <div className="dialog-head"><span className="action-icon big"><Icon name="sparkle" /></span><div className="grow"><h2>{t.skTitle}</h2><span className="muted small">{t.skSub}</span></div></div>
          {(Object.keys(api.LOOK_GROUPS) as api.LookGroup[]).map((g) => <section key={g}><h3>{t.skGroup[g]}</h3><div className="look-grid">{api.LOOK_GROUPS[g].map((b) => tile(b, () => { set(b); setOpen(false); }))}</div></section>)}
        </div>
      </div>
    </Overlay>}
  </>;
}

/** Aansporing om te doneren als een stick klaar is: sluit met ×, Esc, klik ernaast of "Misschien later". */
function DonatePopup({ onClose }: { onClose: () => void }) {
  const t = useT();
  useEffect(() => { const k = (e: KeyboardEvent) => e.key === "Escape" && onClose(); window.addEventListener("keydown", k); return () => window.removeEventListener("keydown", k); }, [onClose]);
  return (
    <Overlay>
      <div className="sheet-back center" onClick={onClose}>
        <div className="dialog donate-pop" onClick={(e) => e.stopPropagation()} role="dialog" aria-label={t.dpTitle}>
          <button className="round-btn sheet-x" onClick={onClose} aria-label="Close"><Icon name="close" /></button>
          {mascotOn() ? <Flashy mood="wave" size={72} /> : <span className="action-icon big"><Icon name="gift" /></span>}
          <h2>{t.dpTitle}</h2>
          <p className="muted">{t.dpSub}</p>
          <div className="dp-qr"><img className="qr-black" src={qrDonate} alt="QR" /><img className="qr-white" src={qrDonateWhite} alt="QR" /><span className="muted small">{t.donateQr}</span></div>
          <div className="dp-actions">
            <button className="btn primary" onClick={() => { api.openLink("https://buymeacoffee.com/compassbytes"); onClose(); }}><Icon name="gift" /> {t.donate}</button>
            <button className="btn ghost" onClick={onClose}>{t.dpLater}</button>
          </div>
        </div>
      </div>
    </Overlay>
  );
}

/* ---------- Stickprofiel: info, gezondheid en schijftools ---------- */
/** In het stickprofiel: alleen motor en bootmenu van Flashr zelf, met één knop. */
function StickUpdateCard({ disk }: { disk: UsbDisk }) {
  const t = useT();
  const [st, setSt] = useState<api.StickStatus | null>(null);
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<string | null>(null);
  const [err, setErr] = useState<string | null>(null);
  useEffect(() => { api.stickStatus(disk.id).then(setSt).catch(() => setSt(null)); }, [disk.id]);
  const [style, setStyle] = useState<api.BootStyle>("light");
  const [ask, setAsk] = useState(false);
  useEffect(() => { if (st) setStyle(st.style ?? "light"); }, [st?.style]);
  if (!st) return null;
  const need = api.stickNeedsUpdate(st);
  const styleChanged = style !== (st.style ?? "light");
  const styleName = (x: api.BootStyle) => bsName(t, x);
  async function go() {
    setBusy(true); setErr(null);
    try {
      await api.updateStick(disk.id, style); setSt(await api.stickStatus(disk.id));
      setMsg(need ? fill(t.updStickDone, { s: disk.name }) : fill(t.bsDone, { s: disk.name, m: styleName(style) }));
      api.addLog({ stick: disk.name, action: "update", detail: need ? `${t.updEngine} ${st!.engineLatest}` : `${t.bsTitle}: ${styleName(style)}` });
    }
    catch (e) { setErr(String(e)); }
    setBusy(false);
  }
  return (
    <div className={"stick-upd" + (need ? " need" : "")}>
      <div className="grow">
        <strong>{need ? t.updStick : t.updNone}</strong>
        <span className="muted small">{t.updEngine} {st.engine ?? "?"}{st.engine !== st.engineLatest ? ` → ${st.engineLatest}` : ""} · {t.updTheme} v{st.theme ?? "?"}{st.theme !== st.themeLatest ? ` → v${st.themeLatest}` : ""}</span>
        {need && <span className="muted small">{t.updStickSub}</span>}
        <div className="bs-row"><span className="muted small">{t.bsTitle}</span>
          <LookPicker value={style} set={setStyle} disabled={busy} />
        </div>
        {msg && <span className="ok-text small">{msg}</span>}
      </div>
      {ask && <Overlay>
        <div className="sheet-back center" onClick={() => setAsk(false)}>
          <div className="dialog" onClick={(e) => e.stopPropagation()}>
            <div className="dialog-head"><span className="action-icon big"><Icon name="refresh" /></span><div className="grow"><h2>{t.bsAskTitle}</h2><span className="muted small">{fill(t.bsAskSub, { s: disk.name, m: styleName(style) })}</span></div></div>
            <div className="dialog-foot">
              <button className="btn ghost" onClick={() => setAsk(false)}>{t.cancel}</button>
              <button className="btn primary" onClick={() => { setAsk(false); go(); }}>{t.bsAskYes}</button>
            </div>
          </div>
        </div>
      </Overlay>}
      {(need || styleChanged) && <button className="btn primary" disabled={busy} onClick={() => styleChanged ? setAsk(true) : go()}><Icon name="refresh" /> {busy ? t.updBusy : need ? t.updStick : t.bsApply}</button>}
      {err && <ErrorNote err={err} />}
    </div>
  );
}

/** Linux-persistentie: per live-systeem een bewaarbestand van 1, 4 of 8 GB (of uit). */
function Persistence({ disk, done }: { disk: UsbDisk; done: (msg: string) => void }) {
  const t = useT();
  const [list, setList] = useState<api.PersistInfo[] | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [err, setErr] = useState<string | null>(null);
  useEffect(() => { api.persistList(disk.id).then(setList).catch(() => setList([])); }, [disk.id]);
  const fat = (disk.filesystem ?? "").toLowerCase().startsWith("fat") || (disk.filesystem ?? "").toLowerCase() === "vfat";
  async function pick(p: api.PersistInfo, gb: number) {
    if (busy || p.gb === gb) return;
    setBusy(p.id); setErr(null);
    try {
      await api.persistSet(disk.id, p.id, gb);
      api.addLog({ stick: disk.name, action: "persistence", detail: `${p.name}: ${gb ? gb + " GB" : "off"}` });
      setList((l) => l?.map((x) => x.id === p.id ? { ...x, gb } : x) ?? l);
      done(gb ? fill(t.psOn, { s: p.name, n: String(gb) }) : fill(t.psOff, { s: p.name }));
    } catch (e) { setErr(String(e)); }
    setBusy(null);
  }
  if (!list) return <p className="muted small">…</p>;
  return <>
    <p className="muted small">{t.psNote}</p>
    {list.length === 0 && <p className="muted small">{t.psNone}</p>}
    {list.map((p) => <div key={p.id} className="ps-row">
      <span className="strong small">{p.name}</span>
      <div className="choice-row">
        {[0, 1, 4, 8].map((g) => <button key={g} className={"target-btn" + (p.gb === g ? " on" : "")} disabled={!!busy || (fat && g >= 4)} onClick={() => pick(p, g)}>
          {busy === p.id && p.gb !== g ? "" : null}{g === 0 ? t.psOffBtn : `${g} GB`}</button>)}
      </div>
      {busy === p.id && <span className="muted small">{t.psBusy}</span>}
    </div>)}
    {err && <ErrorNote err={err} />}
    <p className="muted small">{t.psTip}</p>
  </>;
}

/** Foutcode van Windows op maat in de taal van de app. */
export const winErr = (t: ReturnType<typeof useT>, m: string) => ({ WIN_USER: t.wsErrUser, WIN_PC: t.wsErrPc, WIN_SAME: t.wsErrSame } as Record<string, string>)[m] ?? m;

const WIN_DURING = ["privacy", "skipWifi", "noEncryption"] as const;
const WIN_AFTER = ["noAds", "fewerApps", "showExt", "dark", "taskbarLeft", "classicMenu", "noFastStart"] as const;
const winLabel = (t: ReturnType<typeof useT>) => ({ privacy: t.wsPrivacy, skipWifi: t.wsWifi, noEncryption: t.wsCrypt, noAds: t.wsAds, fewerApps: t.wsApps, showExt: t.wsExt, dark: t.wsDark, taskbarLeft: t.wsLeft, classicMenu: t.wsMenu, noFastStart: t.wsFast });
export const winSummary = (t: ReturnType<typeof useT>, w: api.WinSettings) => [w.user, w.pc, w.region, w.edition && (w.edition === "pro" ? "Pro" : "Home"),
  ...[...WIN_DURING, ...WIN_AFTER].filter((k) => w[k]).map((k) => winLabel(t)[k])].filter(Boolean).join(" · ");

/** Velden van Windows op maat, gebruikt in het stickprofiel en bij een nieuwe stick. */
export function WinFields({ s, set, busy }: { s: api.WinSettings; set: (p: Partial<api.WinSettings>) => void; busy?: boolean }) {
  const t = useT();
  const regions = new Intl.DisplayNames([t.locale], { type: "region" });
  const langs = new Intl.DisplayNames([t.locale], { type: "language" });
  // Alles behalve de namen: die weet alleen de gebruiker
  const quick = () => {
    const region = [navigator.language, t.locale].find((r) => api.WIN_REGIONS.includes(r)) ?? "";
    set({ region: s.region || region, privacy: true, skipWifi: true, noAds: true, fewerApps: true, showExt: true });
  };
  return <>
    <div className="ws-quick"><button className="btn" disabled={busy} onClick={quick}><Icon name="check" /> {t.wsQuick}</button><span className="muted small">{t.wsQuickSub}</span></div>
    <div className="ws-grid">
      <label><span className="small strong">{t.wsUser}</span><input className="text-in" value={s.user} maxLength={20} placeholder={t.wsAsk} disabled={busy} onChange={(e) => set({ user: e.target.value })} /></label>
      <label><span className="small strong">{t.wsPc}</span><input className="text-in" value={s.pc} maxLength={15} placeholder={t.wsAuto} disabled={busy} onChange={(e) => set({ pc: e.target.value })} /></label>
      <label><span className="small strong">{t.wsRegion}</span><select className="text-in" value={s.region} disabled={busy} onChange={(e) => set({ region: e.target.value })}>
        <option value="">{t.wsAsk}</option>
        {api.WIN_REGIONS.map((r) => <option key={r} value={r}>{regions.of(r.slice(3))} ({langs.of(r.slice(0, 2))})</option>)}
      </select></label>
      <label><span className="small strong">{t.wsEdition} <Help text={t.wsEdHelp} /></span><select className="text-in" value={s.edition} disabled={busy} onChange={(e) => set({ edition: e.target.value as api.WinSettings["edition"] })}>
        <option value="">{t.wsAsk}</option><option value="home">Home</option><option value="pro">Pro</option>
      </select></label>
    </div>
    {([[t.wsDuring, WIN_DURING], [t.wsAfter, WIN_AFTER]] as const).map(([title, keys]) => <div key={title} className="ws-group">
      <span className="small strong">{title}</span>
      <div className="ws-checks">{keys.map((k) => <label key={k} className="check"><input type="checkbox" checked={s[k] && !(k === "skipWifi" && !s.user.trim())} disabled={busy || (k === "skipWifi" && !s.user.trim())} onChange={(e) => set({ [k]: e.target.checked })} /><span>{winLabel(t)[k]}</span></label>)}</div>
    </div>)}
    {s.user.trim() && <p className="muted small">{t.wsPw}</p>}
  </>;
}

/** FlashrNet-pagina: Flashr-sticks instellen als netwerkserver en per stick aan/uit zetten. */
function NbSticks() {
  const t = useT(); const n = t.nb; const gb = useGb();
  const [sticks, setSticks] = useState<UsbDisk[] | null>(null);
  const [st, setSt] = useState<Record<string, api.NetStatus>>({});
  const [busy, setBusy] = useState<string | null>(null);
  const [setup, setSetup] = useState<UsbDisk | null>(null);
  const [del, setDel] = useState<UsbDisk | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const load = async () => {
    const d = (await api.listDisks().catch(() => [] as UsbDisk[])).filter((x) => x.hasEngine);
    setSticks(d);
    const r: Record<string, api.NetStatus> = {};
    await Promise.all(d.map(async (x) => { r[x.id] = await api.netserverStatus(x.id).catch(() => ({ ready: false, on: false, version: null, latest: null, sizeBytes: 0 })); }));
    setSt(r);
  };
  useEffect(() => { load(); }, []);
  const toggle = async (d: UsbDisk, on: boolean) => {
    setBusy(d.id); setErr(null);
    try { await api.netserverToggle(d.id, on); api.addLog({ stick: d.name, action: "netserver", detail: on ? "on" : "off" }); setSt((o) => ({ ...o, [d.id]: { ...o[d.id], on } })); }
    catch (e) { setErr(String(e)); }
    setBusy(null);
  };
  return <div className="card">
    <div className="panel-head wide"><div className="grow"><strong>{n.tSticks}</strong><span className="muted small">{n.sticksSub}</span></div>
      <button className="round-btn" title={t.rescan} onClick={load}><Icon name="refresh" /></button></div>
    {sticks === null && <p className="muted small">…</p>}
    {sticks?.length === 0 && <div className="empty with-fy"><Flashy mood="sleep" size={64} /><span className="muted">{n.noSticks}</span></div>}
    {sticks?.map((d) => { const s = st[d.id]; return <div key={d.id} className={"nb-stick" + (s?.on ? " on" : "")}>
      <StickIcon disk={d} size={64} />
      <div className="grow"><strong>{d.name}</strong>
        <span className="muted small">{gb(d.sizeBytes)}{d.mount ? ` · ${shortMount(d.mount)}` : ""}</span>
        {s && <span className={"nb-chip " + (s.ready ? (s.on ? "ok" : "muted") : "muted")}>{s.ready ? <><Icon name="check" /> {n.nbReady}{s.on ? "" : ` · ${n.stOffMenu}`}</> : n.notSet}</span>}
      </div>
      {s && !s.ready && <button className="btn primary small-btn" disabled={!s.latest} onClick={() => setSetup(d)}><Icon name="share" /> {n.setUp}</button>}
      {s?.ready && <>
        <button className="btn ghost small-btn" disabled={busy === d.id} onClick={() => setDel(d)} title={n.rmNet}><Icon name="close" /></button>
        <button className={"switch" + (s.on ? " on" : "")} disabled={busy === d.id} aria-pressed={s.on} title={n.toggleTip} onClick={() => toggle(d, !s.on)}><span /></button>
      </>}
    </div>; })}
    {err && <ErrorNote err={err} />}
    <p className="muted small nb-hint">{t.nsHow}</p>
    {setup && <NbSetup disk={setup} onClose={() => { setSetup(null); load(); }} />}
    {del && <RmDialog name={t.nsTitle} stick={del.name} run={() => api.netserverSet(del.id, false, () => {})} check={async () => !(await api.netserverStatus(del.id)).ready} onClose={() => setDel(null)} onDone={() => { api.addLog({ stick: del.name, action: "netserver", detail: "removed" }); setDel(null); load(); }} />}
  </div>;
}

/** Venster tijdens het installeren uit de catalogus: de stick loopt vol en eindigt met een vinkje. Sluiten mag, het gaat dan bovenin verder. */
function InstallWatch({ items, disk, onClose }: { items: Item[]; disk?: UsbDisk; onClose: () => void }) {
  const t = useT();
  const job = useCatJob();
  const has = (ids: string[]) => items.some((i) => ids.includes(i.id));
  const wait = catQueue.find((q) => has(q.ids));
  const mine = !wait && job && has(job.ids) ? job : null;
  const gone = !mine && !wait;
  // Gestopt of mislukt: de catalogus zelf laat zien wat er is
  useEffect(() => { if (gone || (!wait && mine?.state === "error")) onClose(); }, [gone, wait, mine?.state]);
  const done = !wait && mine?.state === "ok";
  const p = wait ? 0 : mine?.p ?? 0;
  const names = items.map((i) => i.name).join(", ");
  const stick = mine?.stick ?? wait?.stick ?? disk?.name ?? "";
  return <Overlay>
    <div className="sheet-back center" onClick={onClose}>
      <div className="dialog nb-setup" onClick={(e) => e.stopPropagation()}>
        <div className={"nb-anim put " + (done ? "done" : "")}>
          <div className="put-apps">{items.slice(0, 4).map((i, k) => <span key={i.id} style={{ animationDelay: `${k * 0.35}s` }}><AppIcon item={i} size={46} /></span>)}</div>
          <StickScene disk={disk} f={p} />
          {done && <span className="ready-badge small"><Icon name="check" /></span>}
        </div>
        <h2>{done ? fill(stick === t.libChip ? t.libDone : t.addDone, { n: names, s: stick }) : fill(t.ipBusy, { n: names })}</h2>
        {!done && <>
          <div className="up-bar"><span style={{ width: `${pc(p)}%` }} /><em>{pc(p)}%</em></div>
          <p className="muted small put-msg">{wait ? t.queued : mine?.msg ? netMsg(t, mine.msg) : stick}</p>
        </>}
        <div className="dialog-foot">
          {!done && (wait ? <button className="btn ghost" onClick={() => dequeue(wait.key)}>{t.dlCancel}</button> : <StopBtn big onStop={() => stopCatalog()} />)}
          <button className="btn primary" onClick={onClose}>{done ? t.nb.done : t.keepOn}</button>
        </div>
      </div>
    </div>
  </Overlay>;
}

/** Het installeervenster, op elke pagina te openen: via Taken, de catalogus of het systeem zelf. */
function CatWatch({ catalog }: { catalog: Catalog }) {
  const job = useCatJob();
  if (!catWatch) return null;
  const on = catWatch, stick = catQueue.find((q) => q.ids.some((i) => on.includes(i)))?.stick ?? job?.stick;
  return <InstallWatch key={on.join()} items={catalog.items.filter((i) => on.includes(i.id))} disk={catSticks.find((s) => s.name === stick)} onClose={() => openWatch(null)} />;
}

/** De liggende stick in een venster: loopt vol en toont het merk, of de F als het merk onbekend is. */
function StickScene({ disk, f }: { disk?: UsbDisk; f: number }) {
  const brand = disk ? brandOf(disk) : null;
  return <div className="nb-a-stick"><StickView color={brand?.color}><span className="nb-a-fill" style={{ width: `${f * 100}%` }} /><span className="nb-a-name">{brand?.name ?? <svg viewBox="215 258 86 144" aria-hidden><path transform="rotate(14 258 330)" d="M237.7 264.5 L292.8 264.5 L286.6 285.3 L260.6 285.3 L256.4 301.9 L284.5 301.9 L232.5 395.5 L245.0 323.8 L223.2 323.8 Z" /></svg>}</span></StickView></div>;
}

/** Het instelvenster: animatie van stick naar pc's, voortgang en stappen. */
function NbSetup({ disk, onClose }: { disk: UsbDisk; onClose: () => void }) {
  const t = useT(); const n = t.nb;
  const [phase, setPhase] = useState<"busy" | "done" | "error">("busy");
  const [step, setStep] = useState(0); const [f, setF] = useState(0); const [err, setErr] = useState<string | null>(null);
  useEffect(() => { (async () => {
    try {
      await api.netserverSet(disk.id, true, (s, x) => { if (s === "download") { setStep(0); setF(x * 0.5); } else { setStep(x >= 1 ? 2 : 1); setF(0.5 + x * 0.45); } });
      setStep(3); setF(0.98); await new Promise((r) => setTimeout(r, 500));
      setF(1); setStep(4); setPhase("done");
      api.addLog({ stick: disk.name, action: "netserver", detail: "on" });
    } catch (e) { setErr(String(e)); setPhase("error"); }
  })(); }, []);
  const pcs = [[62, 54], [398, 54], [62, 166], [398, 166]];
  return <Overlay>
    <div className="sheet-back center" onClick={() => phase !== "busy" && onClose()}>
      <div className="dialog nb-setup" onClick={(e) => e.stopPropagation()}>
        <div className={"nb-anim " + phase}>
          <svg viewBox="0 0 460 220" aria-hidden>
            {pcs.map(([x, y], i) => { const lit = phase === "done" || f > (i + 1) / 5; return <g key={i} className={lit ? "lit" : ""}>
              <path id={"nbp" + i} d={`M230 110 Q${x < 230 ? 150 : 310} ${y} ${x} ${y}`} className="nb-a-line" />
              {phase !== "error" && <circle r="4.5" className="nb-a-dot"><animateMotion dur={`${1.4 + i * 0.2}s`} repeatCount="indefinite" begin={`${i * 0.3}s`}><mpath href={"#nbp" + i} /></animateMotion></circle>}
              <g transform={`translate(${x} ${y})`}><g className="nb-a-pc">
                <path d="M-8 20h16v9h-16zM-17 28h34v4h-34z" /><rect x="-36" y="-28" width="72" height="50" rx="11" /><rect className="scr" x="-30" y="-22" width="60" height="38" rx="6" />
                <path className="bolt" transform="translate(-68 -87) scale(.26)" d="M237.7 264.5 L292.8 264.5 L286.6 285.3 L260.6 285.3 L256.4 301.9 L284.5 301.9 L232.5 395.5 L245.0 323.8 L223.2 323.8 Z" /></g></g>
            </g>; })}
          </svg>
          <StickScene disk={disk} f={f} />
        </div>
        <h2>{phase === "done" ? fill(n.setupDone, { s: disk.name }) : fill(n.setupTitle, { s: disk.name })}</h2>
        {phase !== "done" && <div className="up-bar"><span style={{ width: `${Math.round(f * 100)}%` }} /><em>{Math.round(f * 100)}%</em></div>}
        <div className="rm-steps">
          {n.setupSteps.map((label, i) => {
            const s2 = phase === "error" && i === step ? "error" : i < step || phase === "done" ? "done" : i === step ? "running" : "waiting";
            return <div key={label} className={"build-row " + s2}><span className="state">{s2 === "done" ? <Icon name="check" /> : s2 === "error" ? "!" : ""}</span><div className="grow"><strong>{label}</strong></div></div>;
          })}
          {err && <ErrorNote err={err} />}
        </div>
        {phase === "done" && <p className="muted small">{t.nsHow}</p>}
        <div className="dialog-foot">{phase !== "busy" && <button className="btn primary" onClick={onClose}>{phase === "done" ? n.done : t.close}</button>}</div>
      </div>
    </div>
  </Overlay>;
}

/** Klein label in het stickprofiel: deze stick is ingesteld voor netboot. */
function NetReadyChip({ disk }: { disk: UsbDisk }) {
  const t = useT();
  const [s, setS] = useState<api.NetStatus | null>(null);
  useEffect(() => { if (disk.hasEngine) api.netserverStatus(disk.id).then(setS).catch(() => {}); }, [disk.id]);
  if (!s?.ready) return null;
  return <span className="pill ok-pill" title={t.nb.toggleTip}><Icon name="share" />{t.nb.nbReady}{s.on ? "" : ` · ${t.nb.stOffMenu}`}</span>;
}

/** "Weet je het zeker?" en daarna de stappen van het verwijderen (zelfde venster als in de catalogus). */
function RmDialog(p: { name: string; item?: Item; size?: number; stick: string; run: () => Promise<void>; check: () => Promise<boolean>; onClose: () => void; onDone: () => void }) {
  const t = useT(); const gb = useGb();
  const [phase, setPhase] = useState<"ask" | "busy" | "error">("ask");
  const [step, setStep] = useState(0); const [err, setErr] = useState<string | null>(null);
  const go = async () => {
    const pause = (ms: number) => new Promise((r) => setTimeout(r, ms));
    try {
      setPhase("busy"); setStep(0);
      await Promise.all([p.run(), pause(700)]); setStep(1);
      await pause(600); setStep(2);
      const [ok] = await Promise.all([p.check(), pause(600)]);
      if (!ok) throw new Error(p.name);
      p.onDone();
    } catch (e) { setErr(String(e)); setPhase("error"); }
  };
  return <Overlay>
    <div className="sheet-back center" onClick={() => phase !== "busy" && p.onClose()}>
      <div className="dialog" onClick={(e) => e.stopPropagation()}>
        <div className="dialog-head">
          {p.item ? <AppIcon item={p.item} size={60} /> : <span className="action-icon big"><Icon name="disk" /></span>}
          <div className="grow"><h2>{phase === "busy" ? t.rmBusy : fill(t.rmTitle, { n: p.name })}</h2><span className="target-chip"><Icon name="usb" />{p.stick}</span></div>
        </div>
        {phase === "ask" && <><p className="muted">{fill(t.rmSub, { s: p.stick })}</p>{p.size ? <div className="free"><span>{fill(t.rmFree, { g: gb(p.size) })}</span></div> : null}</>}
        {phase !== "ask" && <div className="rm-steps">
          {t.rmSteps.map((label, i) => {
            const st = phase === "error" ? (i === 0 ? "error" : "waiting") : i < step ? "done" : i === step ? "running" : "waiting";
            return <div key={label} className={"build-row " + st}><span className="state">{st === "done" ? <Icon name="check" /> : st === "error" ? "!" : ""}</span><div className="grow"><strong>{label}</strong></div></div>;
          })}
          {err && <ErrorNote err={err} />}
        </div>}
        <div className="dialog-foot">
          {phase === "ask" && <><button className="btn ghost" onClick={p.onClose}>{t.cancel}</button><button className="btn danger" onClick={go}>{t.rmConfirm}</button></>}
          {phase === "error" && <button className="btn" onClick={p.onClose}>{t.close}</button>}
        </div>
      </div>
    </div>
  </Overlay>;
}

function StickProfile({ disk: given, all, catalog, onClose, onChanged, startTab = "info" }: { disk: UsbDisk; all: UsbDisk[]; catalog: Catalog; onClose: () => void; onChanged: () => void; startTab?: "info" | "health" | "tools" }) {
  const t = useT(); const gb = useGb();
  const [tab, setTab] = useState<"info" | "items" | "health" | "tools">(startTab);
  // Gewist: geen Flashr-stick meer, ook niet na het wisselen van tabblad. Het rapport blijft tot het venster dichtgaat.
  const [wiped, setWiped] = useState<WipeReport | null>(null); const [locked, setLocked] = useState(false);
  const disk = wiped ? { ...given, hasEngine: false } : given;
  const [items, setItems] = useState<string[]>([]);
  const [outdated, setOutdated] = useState<api.Outdated[]>([]);
  const [pw, setPw] = useState<boolean | null>(null);
  const [own, setOwn] = useState<string[]>([]);
  // Verwijderen: eerst een "Weet je het zeker?"-venster, daarna de stappen zoals in de catalogus
  const [del, setDel] = useState<{ name: string; item?: Item; size?: number; run: () => Promise<void>; check: () => Promise<boolean> } | null>(null);
  useEffect(() => { api.ownFiles(disk.id).then(setOwn).catch(() => setOwn([])); }, [disk.id]);
  const after = (name: string) => {
    api.addLog({ stick: disk.name, action: "remove", detail: name });
    setToast(`${name}: ${t.removed}`);
    api.installedItems(disk.id).then(setItems); api.ownFiles(disk.id).then(setOwn).catch(() => {}); onChanged();
  };
  const x = (name: string, run: () => Promise<void>, check: () => Promise<boolean>, item?: Item, size?: number) =>
    <button className="round-btn sp-x" title={t.removeIt} onClick={() => setDel({ name, item, size, run, check })}><Icon name="close" /></button>;
  // Windows-ISO's horen bij Windows, niet bij de eigen bestanden
  const isWin = (f: string) => ownName(f).startsWith("Windows ") || /^win.*\.iso$/i.test(f);
  const mine = own.filter((f) => !isWin(f));
  const ownRow = (f: string) => {
    const it = isWin(f) ? catalog.items.find((i) => i.id === `win${winNumber(f)}`) : undefined;
    return <div key={f} className="sp-row">{it ? <AppIcon item={it} size={34} /> : <span className="sp-ic"><Icon name={isWin(f) ? "windows" : "disk"} /></span>}<div className="grow"><strong>{ownName(f)}</strong><span className="muted small">{f}</span></div>
      {x(ownName(f), () => api.removeOwn(disk.id, f), async () => !(await api.ownFiles(disk.id)).includes(f))}</div>;
  };
  const [toast, setToast] = useState<string | null>(null);
  useEffect(() => {
    if (!disk.hasEngine) return;
    api.installedItems(disk.id).then(setItems);
    api.outdatedItems(disk.id).then(setOutdated);
    api.hasPassword(disk.id).then(setPw);
  }, [disk.id]);
  useEffect(() => { if (!toast) return; const id = setTimeout(() => setToast(null), 4500); return () => clearTimeout(id); }, [toast]);
  const b = brandOf(disk);
  const [card, setCard] = useState(false);
  const [share, setShare] = useState(false); const rt = useR();
  const unknown = t.unknown;
  return (
    <Overlay>
      <div className="sheet-back side-back" onClick={onClose}>
        <aside className="profile" onClick={(e) => e.stopPropagation()}>
          <button className="round-btn sheet-x" onClick={onClose}><Icon name="close" /></button>
          <div className="profile-head">
            {tab !== "info" && <div className="pf-stick"><StickFill disk={disk} items={catalog.items.filter((i) => items.includes(i.id))} /></div>}
            <div className="grow">
              <h2>{disk.name}</h2>
              <div className="chip-row">
                <span className="target-chip">{gb(disk.sizeBytes)}</span>
                {disk.mount && <span className="target-chip" title={disk.mount}>{shortMount(disk.mount)}</span>}
                {disk.hasEngine && <span className="pill">{t.flashrStick}</span>}
                {!wiped && <><NetReadyChip disk={disk} />
                <BackupReadyChip disk={disk} /></>}
              </div>
              {tab !== "info" && disk.freeBytes != null && <><UseBar disk={disk} /><span className="muted small">{fill(t.spFree, { f: gb(disk.freeBytes), t: gb(disk.sizeBytes) })}</span></>}
            </div>
          </div>
          <div className="seg">
            {(disk.hasEngine ? ["info", "items", "health", "tools"] as const : ["info", "health", "tools"] as const).map((k) => (
              <button key={k} className={tab === k ? "on" : ""} disabled={locked} onClick={() => setTab(k)}>{k === "info" ? t.stickInfo : k === "items" ? t.pfItems : k === "health" ? t.healthTitle : t.toolsTab}</button>
            ))}
          </div>
          <div className="profile-body">
            {tab !== "health" && <HealthWarn disk={disk} onCheck={() => setTab("health")} />}
            {tab === "health" && <HealthWarn disk={disk} />}
            {tab === "info" && <>
              <StickKey disk={disk} items={catalog.items.filter((i) => items.includes(i.id))} catalog={catalog.items} more={disk.hasEngine} />
              <div className="facts two">
                <div><span className="muted small">{t.brand}</span><strong>{b?.name ?? disk.vendor ?? unknown}</strong></div>
                <div><span className="muted small">{t.model}</span><strong>{disk.model ?? unknown}</strong></div>
                <div><span className="muted small">{t.capacity}</span><strong>{gb(disk.sizeBytes)}</strong></div>
                <div><span className="muted small">{t.free}</span><strong>{disk.freeBytes != null ? gb(disk.freeBytes) : unknown}</strong></div>
                <div><span className="muted small">{t.serial}</span><strong className="mono">{disk.serial || unknown}</strong></div>
                <div><span className="muted small">{t.cmpUsb}</span><strong>{usbLabel(disk.usbMbps) ?? unknown}</strong></div>
                <div><span className="muted small">{t.status}</span><strong>{disk.health || unknown}</strong></div>
              </div>
              {disk.hasEngine && <div className="sp-sum">
                <button onClick={() => setTab("items")}><b>{catalog.items.filter((i) => items.includes(i.id) && !i.manual).length + own.length}</b><span>{t.pfItems}</span></button>
                <button onClick={() => setTab("items")}><b>{outdated.length}</b><span>{t.pfUpd}</span></button>
                <button onClick={() => setTab("tools")}><b>{pw ? t.pfOn : t.pfOff}</b><span>{t.pfPw}</span></button>
              </div>}
              {disk.hasEngine && <StickUpdateCard disk={disk} />}
              {disk.hasEngine && <div className="choice-row pf-btns"><button className="btn" onClick={() => setCard(true)}><Icon name="card" /> {t.scBtn}</button><button className="btn" onClick={() => setShare(true)}><Icon name="qr" /> {rt.btn}</button><EjectButton disk={disk} /></div>}
              {share && <ShareSet disk={disk} ids={items} own={own} catalog={catalog} onClose={() => setShare(false)} />}
              {card && <StickCard disk={disk} items={catalog.items.filter((i) => items.includes(i.id))} hasPw={!!pw} onClose={() => setCard(false)} />}
              {!b && <p className="muted small">{t.iconNote}</p>}
            </>}
            {tab === "items" && <>
              {outdated.length > 0 && <div className="sp-group"><h3>{t.pfUpd}</h3>
                {outdated.map((o) => { const it = catalog.items.find((i) => i.id === o.id); return <div key={o.id} className="sp-row old">{it ? <AppIcon item={it} size={34} /> : <Icon name="refresh" />}<div className="grow"><strong>{it?.name}</strong><span className="muted small">{o.oldVersion} → {newVer(t, o)}</span></div></div>; })}</div>}
              {([["Windows", t.pfWin], ["Linux", "Linux"], ["Server & NAS", "Server & NAS"], ["Tools", t.pfTools]] as const).map(([g, label]) => {
                const list = catalog.items.filter((i) => items.includes(i.id) && !i.manual && (g === "Linux" ? !["Windows", "Server & NAS", "Tools"].includes(i.group) : i.group === g));
                const win = g === "Windows" ? own.filter(isWin) : [];
                if (!list.length && !win.length) return null;
                return <div key={g} className="sp-group"><h3>{label} <em>{list.length + win.length}</em></h3>
                  {list.map((i) => <div key={i.id} className="sp-row"><AppIcon item={i} size={34} /><div className="grow"><strong>{i.name}</strong><span className="muted small">{i.version}{i.sizeBytes ? ` · ${gb(i.sizeBytes)}` : ""}</span></div>
                    {x(`${i.name} ${i.version}`, () => api.removeItem(disk.id, i.id), async () => !(await api.installedItems(disk.id)).includes(i.id), i, i.sizeBytes)}</div>)}
                  {win.map(ownRow)}
                </div>;
              })}
              {mine.length > 0 && <div className="sp-group"><h3>{t.pfOwn} <em>{mine.length}</em></h3>{mine.map(ownRow)}</div>}
              {items.length === 0 && own.length === 0 && <div className="empty with-fy"><Flashy mood="think" size={64} /><span className="muted">{t.pfEmpty}</span></div>}
            </>}
            {tab === "health" && <HealthCheck disk={disk} />}
            {tab === "tools" && <DiskTools disk={disk} all={all} hasPw={pw} setPw={setPw} wiped={wiped} setWiped={(r) => { setWiped(r); setItems([]); setOwn([]); setOutdated([]); setPw(null); }} setLocked={setLocked} done={(msg) => { setToast(msg); onChanged(); }} />}
          </div>
          {toast && <div className="toast inline"><span className="toast-icon"><Icon name="check" /></span>{toast}</div>}
          {del && <RmDialog name={del.name} item={del.item} size={del.size} stick={disk.name} run={del.run} check={del.check} onClose={() => setDel(null)} onDone={() => { const n = del.name; setDel(null); after(n); }} />}
        </aside>
      </div>
    </Overlay>
  );
}

type Step = { label: string; state: "waiting" | "running" | "done" | "error" | "skipped"; note?: string };
const Steps = ({ steps }: { steps: Step[] }) => (
  <div className="rm-steps">
    {steps.map((s) => (
      <div key={s.label} className={"build-row " + s.state}>
        <span className="state">{s.state === "done" ? <Icon name="check" /> : s.state === "error" ? "!" : s.state === "skipped" ? "–" : ""}</span>
        <div className="grow"><strong>{s.label}</strong>{s.note && <span className="muted small">{s.note}</span>}</div>
      </div>
    ))}
  </div>
);

/* ---------- Gezondheidscheck: loopt door op de achtergrond, resultaat per stick bewaard ---------- */
type HStep = { key: "hStatus" | "hSpeed" | "hFiles" | "hCap"; state: Step["state"]; note?: string; noteKey?: string; p?: number; eta?: number };
export type HealthRes = { cap?: api.CapResult; smart?: api.Smart; speed?: api.SpeedResult; files?: api.FileCheck[]; at: number; cancelled?: boolean; incomplete?: boolean; stick: string };
type HealthJob = { key: string; disk: UsbDisk; steps: HStep[]; running: boolean; pct: number; res?: HealthRes; stop?: boolean };
const healthJobs: Record<string, HealthJob> = {};
const STRINGS_PH = { w: "", r: "" };
const healthSubs = new Set<() => void>();
const healthPing = () => healthSubs.forEach((f) => f());
const healthKey = (d: UsbDisk) => d.serial || `${d.name}-${d.sizeBytes}`;
function savedHealth(): Record<string, HealthRes> { try { return JSON.parse(localStorage.getItem("flashr-health") ?? "{}"); } catch { return {}; } }
function useHealthJobs() {
  const [, bump] = useState(0);
  useEffect(() => { const f = () => bump((x) => x + 1); healthSubs.add(f); return () => { healthSubs.delete(f); }; }, []);
  return healthJobs;
}
async function startHealth(disk: UsbDisk, full = false) {
  const key = healthKey(disk);
  if (healthJobs[key]?.running) return;
  const roomForSpeed = disk.freeBytes == null || disk.freeBytes > 600 * 1024 * 1024;
  const steps: HStep[] = [{ key: "hStatus", state: "running" }, { key: "hSpeed", state: roomForSpeed ? "waiting" : "skipped", noteKey: roomForSpeed ? undefined : "hNoRoom" }, { key: "hFiles", state: disk.hasEngine ? "waiting" : "skipped" }];
  if (full) steps.push({ key: "hCap", state: "waiting" });
  const job: HealthJob = { key, disk, steps, running: true, pct: 0 };
  healthJobs[key] = job; healthPing();
  const w = full ? (disk.hasEngine ? [0.01, 0.04, 0.1, 0.85] : [0.01, 0.04, 0, 0.95]) : disk.hasEngine ? [0.05, 0.35, 0.6] : [0.1, 0.9, 0];
  const set = (i: number, patch: Partial<HStep>) => {
    steps[i] = { ...steps[i], ...patch };
    job.pct = steps.reduce((a, s, j) => a + w[j] * (s.state === "done" || s.state === "error" || s.state === "skipped" ? 1 : s.state === "running" ? (s.p ?? 0) : 0), 0);
    healthPing();
  };
  const timed = (i: number) => { const t0 = Date.now(); return (p: number, note?: string) => { const el = (Date.now() - t0) / 1000; set(i, { p, note: note ?? steps[i].note, eta: p > 0.03 ? Math.max(0, el * (1 - p) / p) : undefined }); }; };
  const res: HealthRes = { at: Date.now(), stick: disk.name };
  try { res.smart = await api.smartInfo(disk.id); set(0, { state: "done", ...(res.smart.supported ? { note: "SMART" } : { noteKey: "noSmart" }) }); }
  catch (e) { set(0, { state: "error", note: String(e) }); }
  const stopRest = (from: number) => { for (let i = from; i < steps.length; i++) if (steps[i].state === "waiting" || steps[i].state === "running") set(i, { state: "skipped", noteKey: "hStopped", eta: undefined }); res.cancelled = true; };
  if (job.stop) stopRest(1);
  if (!job.stop && roomForSpeed) {
    set(1, { state: "running", p: 0 });
    try { res.speed = await api.speedTest(disk.id, timed(1)); set(1, { state: res.speed.dataOk ? "done" : "error", eta: undefined }); }
    catch (e) { if (job.stop) stopRest(1); else set(1, { state: "error", note: String(e), eta: undefined }); }
  }
  if (!job.stop && disk.hasEngine) {
    set(2, { state: "running", p: 0 });
    const tick = timed(2);
    try { res.files = await api.verifyFiles(disk.id, (n, p) => tick(p, n)); set(2, { state: res.files.some(api.isDamaged) ? "error" : "done", note: undefined, eta: undefined }); }
    catch (e) { if (job.stop) stopRest(2); else set(2, { state: "error", note: String(e), eta: undefined }); }
  }
  if (!job.stop && full) {
    set(3, { state: "running", p: 0 });
    const tick = timed(3);
    try {
      res.cap = await api.capacityTest(disk.id, (ph, p) => tick(ph === "write" ? p / 2 : 0.5 + p / 2, ph === "write" ? STRINGS_PH.w : STRINGS_PH.r));
      if (res.cap.cancelled) stopRest(3);
      else set(3, { state: res.cap.badBytes > 0 ? "error" : "done", note: undefined, eta: undefined });
    } catch (e) { if (job.stop) stopRest(3); else set(3, { state: "error", note: String(e), eta: undefined }); }
  }
  if (job.stop) stopRest(1);
  res.incomplete = res.cancelled || steps.some((st) => (st.state === "error" && st.note) || (st.state === "skipped" && st.noteKey));
  job.running = false; job.res = res; job.pct = 1;
  const all = savedHealth(); all[key] = res;
  try { localStorage.setItem("flashr-health", JSON.stringify(all)); } catch { /* geen opslag */ }
  api.addLog({ stick: disk.name, action: "check", detail: res.cancelled ? "–" : res.speed ? `${res.speed.writeMbps.toFixed(0)} / ${res.speed.readMbps.toFixed(0)} MB/s` : "", health: res });
  healthPing();
}
function stopHealth(key: string) { const j = healthJobs[key]; if (j?.running) { j.stop = true; api.cancelCheck(); healthPing(); } }

const fmtEta = (t: Strings, s?: number) => s == null ? "" : s < 60 ? fill(t.hEtaS, { n: Math.ceil(s) }) : fill(t.hEtaM, { n: Math.ceil(s / 60) });

function HealthSteps({ steps }: { steps: HStep[] }) {
  const t = useT();
  return (
    <div className="build-steps">
      {steps.map((s) => (
        <div key={s.key} className={"build-row " + s.state}>
          <span className="state">{s.state === "done" ? <Icon name="check" /> : s.state === "error" ? "!" : s.state === "skipped" ? "–" : ""}</span>
          <div className="grow"><strong>{t[s.key]}</strong>
            {(s.noteKey || s.note) && <span className="muted small">{s.noteKey ? (t as unknown as Record<string, string>)[s.noteKey] : s.note}</span>}
            {s.state === "running" && s.p != null && <div className="hbar"><span style={{ width: `${pc(s.p)}%` }} /></div>}
          </div>
          {s.state === "running" && <span className="muted small hpct">{s.p != null ? `${pc(s.p)}%` : ""}{s.eta != null ? ` · ${fmtEta(t, s.eta)}` : ""}</span>}
        </div>
      ))}
    </div>
  );
}

/** Waarschuwingen uit de laatste gezondheidscheck en de schijfstatus. */
function healthIssues(t: Strings, d: UsbDisk): string[] {
  const r = savedHealth()[healthKey(d)]; const out: string[] = [];
  if (r?.cap && r.cap.badBytes > 0) out.push(fill(t.warnFake, { ok: (r.cap.okBytes / 1e9).toFixed(1), all: (d.sizeBytes / 1e9).toFixed(0) }));
  if (r?.speed && !r.speed.dataOk) out.push(t.warnData);
  if (r?.files?.some(api.isDamaged)) out.push(t.warnFiles);
  if ((r?.smart?.readErrors ?? 0) + (r?.smart?.writeErrors ?? 0) > 0 || (r?.smart?.wear ?? 0) >= 90) out.push(t.warnSmart);
  if (d.health && !/^(healthy|ok|)$/i.test(d.health)) out.push(fill(t.warnStatus, { s: d.health }));
  return out;
}
function HealthWarn({ disk, onCheck }: { disk: UsbDisk; onCheck?: () => void }) {
  const t = useT(); useHealthJobs();
  const list = healthIssues(t, disk);
  if (!list.length) return null;
  return (
    <div className="err-note h-warn">
      {mascotOn() ? <Flashy mood="sad" size={44} /> : <span className="err-ico">!</span>}
      <div className="grow"><strong>{t.warnTitle}</strong>{list.map((x) => <span key={x}>{x}</span>)}<span className="muted small">{t.warnAdvice}</span>
        {onCheck && <button className="link-btn" onClick={onCheck}>{t.warnOpen}</button>}</div>
    </div>
  );
}
function WarnDot({ disk }: { disk: UsbDisk }) {
  const t = useT(); useHealthJobs();
  return healthIssues(t, disk).length ? <span className="h-dot" title={t.warnTitle}>!</span> : null;
}

function HealthResult({ res }: { res: HealthRes }) {
  const t = useT();
  const bad = (res.cap?.badBytes ?? 0) > 0 || (res.speed && !res.speed.dataOk) || res.files?.some(api.isDamaged) || (res.smart?.readErrors ?? 0) + (res.smart?.writeErrors ?? 0) > 0;
  const slow = res.speed && res.speed.writeMbps < 15;
  return <>
    <div className={"verdict " + (bad ? "bad" : res.incomplete || res.cancelled ? "slow" : slow ? "slow" : "good")}>{bad ? t.hBad : res.cancelled ? t.hPartial : res.incomplete ? t.hIncomplete : slow ? t.hSlow : t.hGood}</div>
    <p className="muted small">{fill(t.hWhen, { d: new Date(res.at).toLocaleString(t.locale, { dateStyle: "medium", timeStyle: "short" }) })}</p>
    <div className="facts">
      {res.speed && <div><span className="muted small">{t.hWrite}</span><strong>{res.speed.writeMbps.toFixed(1)} MB/s</strong></div>}
      {res.speed && <div><span className="muted small">{t.hRead}</span><strong>{res.speed.readMbps.toFixed(1)} MB/s</strong></div>}
      {res.smart?.supported && res.smart.temperature != null && <div><span className="muted small">°C</span><strong>{res.smart.temperature}</strong></div>}
      {res.smart?.supported && res.smart.wear != null && <div><span className="muted small">{t.wear}</span><strong>{res.smart.wear}%</strong></div>}
      {res.smart?.supported && res.smart.powerOnHours != null && <div><span className="muted small">{t.hours}</span><strong>{res.smart.powerOnHours}</strong></div>}
    </div>
    {res.cap && !res.cap.cancelled && <p className={res.cap.badBytes > 0 ? "warn" : "ok-text"}>{res.cap.badBytes > 0 ? fill(t.capBad, { ok: (res.cap.okBytes / 1e9).toFixed(1), all: (res.cap.testedBytes / 1e9).toFixed(1) }) : fill(t.capOk, { all: (res.cap.testedBytes / 1e9).toFixed(1) })}</p>}
    {res.smart && !res.smart.supported && <p className="muted small">{t.noSmart}</p>}
    {res.files && (res.files.some(api.isDamaged) ? <p className="warn">{fill(t.filesBad, { n: res.files.filter(api.isDamaged).length })}</p>
      : (res.files.some((f) => f.ok) || !res.files.length) && <p className="ok-text">{fill(t.filesOk, { n: res.files.filter((f) => f.ok).length })}</p>)}
    {res.files?.some((f) => f.unsure) && <p className="muted small">{fill(t.filesUnsure, { n: res.files.filter((f) => f.unsure).map((f) => f.name).join(", ") })}</p>}
    {res.files?.some((f) => f.first) && <p className="muted small">{fill(t.filesFirst, { n: res.files.filter((f) => f.first).map((f) => f.name).join(", ") })}</p>}
    {res.files?.some(api.isDamaged) && <ul className="small">{res.files.filter(api.isDamaged).map((f) => <li key={f.name}>{f.name}</li>)}</ul>}
  </>;
}

function HealthCheck({ disk }: { disk: UsbDisk }) {
  const t = useT();
  STRINGS_PH.w = t.capWrite; STRINGS_PH.r = t.capRead;
  const jobs = useHealthJobs();
  const key = healthKey(disk);
  const job = jobs[key];
  const saved = job?.res ?? savedHealth()[key];
  return (
    <div className="health">
      {!job?.running && !saved && <div className="empty-run"><Icon name="shield" /><p className="muted">{t.healthIntro}</p><p className="muted small">{t.hTime}</p><div className="h-btns"><button className="btn primary" onClick={() => startHealth(disk)}>{t.healthRun}</button><button className="btn" onClick={() => startHealth(disk, true)}>{t.hFull}</button></div><p className="muted small">{t.hFullNote}</p></div>}
      {job?.running && <>
        <HealthSteps steps={job.steps} />
        <p className="muted small">{t.hBg}</p>
        <button className="btn ghost" disabled={job.stop} onClick={() => stopHealth(key)}><Icon name="close" /> {t.hCancel}</button>
      </>}
      {!job?.running && saved && <>
        {job && <HealthSteps steps={job.steps} />}
        <HealthResult res={saved} />
        <p className="muted small">{t.hNote}</p>
        <div className="h-btns"><button className="btn" onClick={() => startHealth(disk)}><Icon name="refresh" /> {t.again}</button><button className="btn" onClick={() => startHealth(disk, true)}>{t.hFull}</button></div>
        <p className="muted small">{t.hFullNote}</p>
      </>}
    </div>
  );
}

/** Nieuwe uitgave met hetzelfde versienummer ("rolling"): dan zegt het nummer niets. */
const newVer = (t: Strings, o: api.Outdated) => (o.oldVersion === o.newVersion ? t.newBuild : o.newVersion);

/* ---------- Installeren vanuit de catalogus: loopt door als je wegklikt ---------- */
type CatJob = { target: string; stick: string; ids: string[]; names: string; version: string; p: number; msg?: string; state: "busy" | "ok" | "error"; isUpdate: boolean; err?: string; seen?: boolean; doneAt?: number; lib?: boolean; /** hieruit geannuleerd */ out?: string[] };
const LIB = "__library__";
/** Windows 10/11 haalt Flashr zelf bij Microsoft op; andere items zonder vaste link openen de pagina van de maker. */
const msWin = (i: Item) => i.id === "win10" || i.id === "win11";
let catJob: CatJob | null = null;
/** Van welke systemen het installeervenster open staat, en de sticks die de catalogus het laatst zag. */
let catWatch: string[] | null = null;
let catSticks: UsbDisk[] = [];
/** Opent het venster voor alles wat samen met deze systemen loopt of wacht. */
function openWatch(ids: string[] | null) {
  catWatch = ids && (catQueue.find((q) => q.ids.some((i) => ids.includes(i)))?.ids ?? (catJob?.ids.some((i) => ids.includes(i)) ? catJob.ids : ids));
  catPing();
}
const running = (id: string) => (catJob?.state === "busy" && catJob.ids.includes(id) && !catJob.out?.includes(id)) || queuedIds().has(id);
const catSubs = new Set<() => void>();
const catPing = () => { if (catJob) catJob = { ...catJob }; catSubs.forEach((f) => f()); };
function useCatJob() {
  const [, bump] = useState(0);
  useEffect(() => { const f = () => bump((x) => x + 1); catSubs.add(f); return () => { catSubs.delete(f); }; }, []);
  return catJob;
}
/** Wachtrij: kies gerust meer terwijl er al iets installeert; het volgende start vanzelf. */
type Named = { id: string; name: string };
type QJob = { key: number; names: string; ids: string[]; stick: string; list: Named[]; run: (ids: string[]) => Promise<void> };
let catQueue: QJob[] = [];
let qKey = 0;
const namesOf = (list: Named[]) => list.map((i) => i.name).join(", ");
function enqueue(list: Named[], stick: string, run: (ids: string[]) => Promise<void>) {
  catQueue = [...catQueue, { key: ++qKey, names: namesOf(list), ids: list.map((i) => i.id), stick, list, run }];
  catPing();
  if (catJob?.state !== "busy") runNext();
}
async function runNext() {
  const next = catQueue[0];
  if (!next) return;
  catQueue = catQueue.slice(1);
  catStopped = false; catNow = next.list;
  await next.run(next.ids);
  runNext();
}
/** Uit de wachtrij halen: alles wat samen gekozen is, of met `id` alleen dat systeem. */
function dequeue(key: number, id?: string) {
  catQueue = catQueue.flatMap((q) => {
    if (q.key !== key) return [q];
    const list = id ? q.list.filter((i) => i.id !== id) : [];
    return list.length ? [{ ...q, list, ids: list.map((i) => i.id), names: namesOf(list) }] : [];
  });
  catPing();
}
/** Annuleren in de catalogus: alleen dit systeem, of de lopende taak (zonder `id`, of als er niets anders overblijft). De wachtrij gaat door. */
let catStopped = false;
let catNow: Named[] = [];
function stopCatalog(id?: string) {
  const j = catJob;
  if (j?.state !== "busy") return;
  const out = [...(j.out ?? []), ...(id ? [id] : j.ids)];
  if (j.ids.every((x) => out.includes(x))) { catStopped = true; api.cancelDownloads("catalog").catch(() => {}); return; }
  j.out = out; j.names = namesOf(catNow.filter((i) => !out.includes(i.id))); catPing();
  api.cancelDownloads("catalog", id).catch(() => {});
}
/** Annuleren bij het maken van sticks: alle sticks van deze keer. */
let wizStopped = false;
function stopWizard() { wizStopped = true; api.cancelDownloads("wizard").catch(() => {}); }
const isWaiting = (msg: string) => msg.includes("waiting for the internet");
const netMsg = (t: Strings, msg: string) => (isWaiting(msg) ? t.netWait : msg);
const queuedIds = () => new Set(catQueue.flatMap((q) => q.ids));
function startInstall(catalog: Catalog, target: string, stick: string, ids: string[], isUpdate: boolean, useLib = false) {
  enqueue(catalog.items.filter((i) => ids.includes(i.id)), stick, (now) => runInstall(catalog, target, stick, now, isUpdate, useLib));
}
/** Vooruit downloaden naar de offline map: zelfde wachtrij en balkje als installeren. */
function startLibFetch(catalog: Catalog, ids: string[], folder: string) {
  enqueue(catalog.items.filter((i) => ids.includes(i.id)), folder, async (now) => {
    const list = catalog.items.filter((i) => now.includes(i.id));
    catJob = { target: LIB, stick: folder, ids: now, names: namesOf(list), version: list[0]?.version ?? "", p: 0, state: "busy", isUpdate: false, lib: true };
    catPing();
    try {
      await api.libraryFetch(now, (p, msg) => { if (catJob) { catJob.p = p; catJob.msg = msg; catPing(); } });
      catJob = { ...catJob!, names: namesOf(list.filter((i) => !catJob?.out?.includes(i.id))), p: 1, state: "ok", doneAt: Date.now() };
    } catch (e) { catJob = { ...catJob!, state: "error", err: String(e), doneAt: Date.now() }; }
    catPing();
  });
}
async function runInstall(catalog: Catalog, target: string, stick: string, ids: string[], isUpdate: boolean, useLib = false) {
  const list = catalog.items.filter((i) => ids.includes(i.id));
  catJob = { target, stick, ids, names: list.map((i) => i.name).join(", "), version: list[0]?.version ?? "", p: 0, state: "busy", isUpdate };
  catPing();
  let skipped = "", failed = "", gone = "", leftOut = "", bad = "";
  try {
    await api.startBuild(
      { diskId: target, itemIds: ids, customIsos: [], mode: "update", gpt: false, secureBoot: true, filesystem: "exfat", reserveMb: 0, useLibrary: useLib || offline(), job: "catalog" },
      (p) => { if (p.step === "skipped") skipped = p.message; if (p.step === "failed") failed = p.message; if (p.step === "miscopied") bad = p.message; if (p.step === "offline") gone = p.message; if (p.step === "leftout") leftOut = p.message; if (catJob && p.step === "downloads" && p.state === "running") { catJob.p = Math.min(1, Math.max(catJob.p, p.progress)); catJob.msg = p.message; catPing(); } },
    );
    // Overgeslagen of afgekeurd: niet op de stick gezet, dus daar ook de oude versie laten staan
    const missed = new Set([skipped, failed, gone, leftOut, bad].flatMap((x) => x.split(", ")));
    const placed = list.filter((i) => !missed.has(i.name));
    if (isUpdate) for (const i of placed) await api.removeOld(target, i.id);
    if (placed.length) api.addLog({ stick, action: isUpdate ? "update" : "add", detail: placed.map((i) => `${i.name} ${i.version}`).join(", ") });
    if (failed) throw new Error(`Verification failed for ${failed}: the download does not match the official checksum or is no longer available.`);
    if (bad) throw new Error(`Not copied correctly: ${bad}`);
    if (gone) throw new Error(`Connection lost: ${gone}`);
    if (skipped) throw new Error(`Checksum source not reachable: ${skipped}`);
    catJob = { ...catJob!, names: namesOf(placed), p: 1, state: "ok", doneAt: Date.now() };
  } catch (e) { catJob = { ...catJob!, state: "error", err: String(e), doneAt: Date.now() }; }
  catPing();
}
/** Windows naar de offline map: van Microsoft of een eigen ISO. */
function startWinLibrary(item: Item, folder: string, fetch: (on: (p: number) => void) => Promise<unknown>) {
  enqueue([item], folder, async () => {
    catJob = { target: LIB, stick: folder, ids: [item.id], names: item.name, version: item.version, p: 0, state: "busy", isUpdate: false, lib: true };
    catPing();
    try {
      await fetch((p) => { if (catJob) { catJob.p = p; catPing(); } });
      catJob = { ...catJob!, p: 1, state: "ok", doneAt: Date.now() };
    } catch (e) { catJob = { ...catJob!, state: "error", err: String(e), doneAt: Date.now() }; }
    catPing();
  });
}
/** Windows: eerst de ISO bij Microsoft ophalen (0-80%), dan als eigen bestand op de stick zetten. */
function startWinInstall(item: Item, target: string, stick: string, get: (on: (p: number) => void) => Promise<string>) {
  enqueue([item], stick, () => runWinInstall(item, target, stick, get));
}
async function runWinInstall(item: Item, target: string, stick: string, get: (on: (p: number) => void) => Promise<string>) {
  catJob = { target, stick, ids: [item.id], names: item.name, version: item.version, p: 0, state: "busy", isUpdate: false };
  catPing();
  try {
    const path = await get((p) => { if (catJob) { catJob.p = p * 0.8; catPing(); } });
    if (catStopped) throw new Error("Stopped by you.");
    let bad = "";
    await api.startBuild(
      { diskId: target, itemIds: [], customIsos: [path], mode: "update", gpt: false, secureBoot: true, filesystem: "exfat", reserveMb: 0, job: "catalog" },
      (p) => { if (p.step === "miscopied") bad = p.message; if (catJob && p.step === "custom" && p.state === "running") { catJob.p = 0.8 + p.progress * 0.2; catJob.msg = p.message; catPing(); } },
    );
    if (bad) throw new Error(`Not copied correctly: ${bad}`);
    api.addLog({ stick, action: "add", detail: `${item.name} (${baseName(path)})` });
    catJob = { ...catJob!, p: 1, state: "ok", doneAt: Date.now() };
  } catch (e) { catJob = { ...catJob!, state: "error", err: String(e).startsWith("ALREADY:") ? `${String(e).slice(8)} is already on ${stick}.` : String(e), doneAt: Date.now() }; }
  catPing();
}

function WinDialog({ item, target, stick, onClose, onPick }: { item: Item; target: string; stick: string; onClose: () => void; onPick?: (session: string, sku: string, label: string) => void }) {
  const t = useT();
  const [data, setData] = useState<api.WinLangs | null>(null);
  const [tries, setTries] = useState(0);
  const [err, setErr] = useState<string | null>(null);
  const [sku, setSku] = useState("");
  const [own, setOwn] = useState<string[]>([]);
  const lib = target === LIB;
  // Wat er al in de offline map staat, kan zonder internet op een stick
  const [saved, setSaved] = useState<api.LibraryFile[]>([]);
  useEffect(() => { api.libraryList().then((l) => { const f = l.filter((x) => x.id === item.id); setSaved(f); if (lib) setOwn(f.map((x) => x.file)); }).catch(() => {}); }, [item.id, lib]);
  useEffect(() => { if (target && !lib) api.ownFiles(target).then(setOwn).catch(() => setOwn([])); }, [target]);
  // Zelfde versie + taal staat er al op?
  const onStick = (language: string) => {
    const flat = (x: string) => x.replace(/[^a-z]/gi, "").toLowerCase();
    return own.some((f) => isWinIso(f) && winNumber(f) === item.id.slice(3) && flat(winLang(f) ?? "") === flat(language));
  };
  const queued = queuedIds().has(item.id) || (catJob?.state === "busy" && catJob.ids.includes(item.id));
  useEffect(() => {
    if (!item.manual) return;
    api.winLanguages(item.id).then((d) => {
      setData(d);
      const want = ({ nl: "Dutch", de: "German", fr: "French", es: "Spanish", it: "Italian" } as Record<string, string>)[document.documentElement.lang] ?? "English International";
      setSku((d.langs.find((l) => l.language === want || l.label === want) ?? d.langs.find((l) => l.language.startsWith("English")) ?? d.langs[0]).id);
    }).catch((e) => setErr(String(e)));
  }, [item.id, tries]);
  return createPortal(
    <div className="sheet-back center" onClick={onClose}>
      <div className="dialog win-dlg" onClick={(e) => e.stopPropagation()}>
        <div className="dialog-head"><AppIcon item={item} size={44} /><div className="grow"><h2>{item.name}</h2><span className="muted small">{lib ? t.winLibSub : item.manual ? fill(t.winSub, { s: stick || "USB" }) : t.winSaved}</span></div></div>
        {!lib && !onPick && saved.length > 0 && <div className="fam-list">
          {item.manual && <span className="small strong">{t.winSaved}</span>}
          {saved.map((f) => <div key={f.file} className="fam-row"><AppIcon item={item} size={34} /><div className="grow"><strong className="win-file">{f.file}</strong></div>
            {own.includes(f.file) ? <span className="get done"><Icon name="check" /><em>{t.onStick}</em></span>
              : <button className="get" disabled={queued} onClick={() => { startWinInstall(item, target, stick, async () => f.path); onClose(); }}>{t.get}</button>}</div>)}
        </div>}
        {item.manual && !data && !err && <p className="muted">{t.winLoading}</p>}
        {err && <><ErrorNote err={err} /><div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}><button className="btn" onClick={() => { setErr(null); setTries((n) => n + 1); }}><Icon name="refresh" /> {t.tryAgain}</button><button className="btn" onClick={() => item.manual && api.openLink(item.manual)}>{t.msPage}</button></div></>}
        {data && <>
          <label className="small strong">{t.winLang}</label>
          <Select className="text-in" value={sku} onChange={(v) => setSku(v)}>
            {data.langs.map((l) => <option key={l.id} value={l.id}>{(l.label || l.language) + (onStick(l.language) ? ` (${lib ? t.libHave.toLowerCase() : t.winHave})` : "")}</option>)}
          </Select>
          {!lib && data.langs.some((l) => l.id === sku && onStick(l.language)) && <p className="small warn">{fill(t.winAlready, { s: stick })}</p>}
          {queued && <p className="small warn">{t.winQueued}</p>}
          <p className="muted small">{t.winNote}</p>
        </>}
        <div className="dialog-foot">
          <button className="btn ghost" onClick={onClose}>{t.cancel}</button>
          {data && <button className="btn primary" disabled={!sku || queued || data.langs.some((l) => l.id === sku && onStick(l.language))} onClick={() => { if (onPick) onPick(data.session, sku, data.langs.find((l) => l.id === sku)?.label ?? ""); else if (lib) startWinLibrary(item, stick, (on) => api.winDownload("", item.id, data.session, sku, on, true)); else startWinInstall(item, target, stick, (on) => api.winDownload(target, item.id, data.session, sku, on)); onClose(); }}>{onPick ? t.winPick : lib ? t.libGet : t.winGo}</button>}
        </div>
      </div>
    </div>, document.querySelector(".body") ?? document.body);
}

function CatPill({ j, onOpen }: { j: CatJob; onOpen: () => void }) {
  const t = useT();
  return (
    <button className={"hpill" + (j.state === "error" ? " bad" : j.state === "ok" ? " ok" : "")} onClick={onOpen} title={`${j.names} → ${j.stick}`}>
      <Icon name={j.state === "error" ? "info" : j.state === "ok" ? "check" : "store"} />
      <span>{j.state === "error" ? t.ipFail : j.state === "ok" ? t.ipDone : `${fill(j.lib ? t.dlBusy : t.ipBusy, { n: j.names })} · ${pc(j.p)}%`}</span>
      {j.state === "busy" && <span className="hpill-bar"><span style={{ width: `${pc(j.p)}%` }} /></span>}
    </button>
  );
}
/** Eén plek bovenin voor alle lopende taken; klik op het pijltje of "N taken" om alles tegelijk te zien. */
function TaskStrip({ build, page, go, openHealth }: { build: BuildStatus; page: string; go: (p: string) => void; openHealth: (d: UsbDisk) => void }) {
  const t = useT();
  const health = Object.values(useHealthJobs()).filter((j) => j.running);
  const cj = useCatJob();
  const [open, setOpen] = useState(false);
  const [, tick] = useState(0);
  const ref = useRef<HTMLDivElement>(null);
  // "Klaar" blijft 10 seconden staan en verdwijnt dan vanzelf
  useEffect(() => { if (!cj?.doneAt) return; const id = setTimeout(() => tick((x) => x + 1), 10_500); return () => clearTimeout(id); }, [cj?.doneAt]);
  useEffect(() => {
    if (!open) return;
    const f = (e: MouseEvent) => { if (ref.current && !ref.current.contains(e.target as Node)) setOpen(false); };
    document.addEventListener("mousedown", f); return () => document.removeEventListener("mousedown", f);
  }, [open]);
  const [building, installing] = [build?.state === "busy", cj?.state === "busy"];
  const line = (key: string, pill: React.ReactNode, onStop: (() => void) | false) => onStop ? <div key={key} className="task-line">{pill}<StopBtn onStop={onStop} /></div> : pill;
  const stopCat = () => stopCatalog();
  const pills: React.ReactNode[] = []; const pcts: number[] = [];
  if (build) { pills.push(<BuildPill key="b" s={build} onOpen={() => { setOpen(false); go("wizard"); }} />); if (build.state === "busy") pcts.push(build.pct); }
  if (cj && (cj.state === "busy" || (!cj.seen && Date.now() - (cj.doneAt ?? 0) < 10_000))) { pills.push(<CatPill key="c" j={cj} onOpen={() => { setOpen(false); if (cj.state === "busy") openWatch(cj.ids); else go("catalog"); }} />); if (cj.state === "busy") pcts.push(cj.p); }
  for (const j of health) { pills.push(<HealthPill key={"h" + j.key} j={j} onOpen={(d) => { setOpen(false); openHealth(d); }} />); pcts.push(j.pct); }
  const queue = catQueue;
  const total = pills.length + queue.length;
  if (!total) return null;
  // Annuleren altijd rechtsboven zolang er gedownload of gekopieerd wordt
  // Lopen er twee, dan opent de knop de lijst: daar heeft elke taak een eigen Annuleren
  const stop = building && installing ? <button className="hpill stop-btn" onClick={() => setOpen(true)}><Icon name="close" /><span>{t.dlCancel}</span></button>
    : building || installing ? <StopBtn onStop={building ? stopWizard : stopCat} /> : null;
  // Eén taak en niets in de wachtrij: gewoon het balkje (op de wizard-pagina zie je de bouw al op de pagina zelf)
  if (pills.length === 1 && !queue.length) {
    if (build && page === "wizard") return stop;
    return <>{pills}{stop}</>;
  }
  const avg = pcts.length ? pcts.reduce((x, y) => x + y, 0) / pcts.length : 0;
  return (
    <><div className="task-multi" ref={ref}>
      <button className={"hpill" + (open ? " on" : "")} onClick={() => setOpen(!open)} aria-expanded={open}>
        <Icon name="refresh" /><span>{fill(t.tasksBusy, { n: String(total) })}{pcts.length ? ` · ${pc(avg)}%` : ""}</span>
        {pcts.length > 0 && <span className="hpill-bar"><span style={{ width: `${pc(avg)}%` }} /></span>}
        <span className={"task-caret" + (open ? " up" : "")}>▾</span>
      </button>
      {open && <div className="task-pop">
        <strong className="task-pop-h">{t.qNow}</strong>
        {pills.map((p, i) => line(String(i), p, building && installing && (i === 0 ? stopWizard : i === 1 && stopCat)))}
        {queue.length > 0 && <>
          <strong className="task-pop-h">{t.qWait}</strong>
          {queue.map((q) => <div key={q.key} className="task-line"><button className="hpill wait" onClick={() => { setOpen(false); openWatch(q.ids); }} title={`${q.names} → ${q.stick}`}><Icon name="store" /><span>{q.names} → {q.stick}</span></button>
            <button className="hpill stop-btn" title={t.cancel} aria-label={`${t.cancel}: ${q.names}`} onClick={() => dequeue(q.key)}><Icon name="close" /></button></div>)}
        </>}
      </div>}
    </div>{stop}</>
  );
}

/** Bezig in de catalogus: de knop loopt vol en stopt dit systeem. Eerste klik vraagt "Zeker?". */
function StopGet({ p, big, onStop }: { p: number; big?: boolean; onStop: () => void }) {
  const t = useT();
  const [armed, setArmed] = useState(false);
  const [sent, setSent] = useState(false);
  useEffect(() => { if (!armed) return; const id = setTimeout(() => setArmed(false), 4000); return () => clearTimeout(id); }, [armed]);
  return (
    <button className={"get busy stop" + (big ? " big" : "") + (armed ? " armed" : "")} disabled={sent} title={`${pc(p)}% · ${t.dlCancelHint}`}
      onClick={(e) => { e.stopPropagation(); if (!armed) { setArmed(true); return; } setSent(true); onStop(); }}>
      <span style={{ transform: `scaleX(${Math.min(1, p)})` }} /><Icon name="close" /><em>{sent ? t.dlStopping : armed ? t.dlCancelSure.split("?")[0] + "?" : t.dlCancel}</em>
    </button>
  );
}

/** In de wachtrij: een klik haalt hem er weer uit. */
function QueuedGet({ id, big }: { id: string; big?: boolean }) {
  const t = useT();
  return <button className={"get queued stop" + (big ? " big" : "")} title={t.cancel} onClick={(e) => { e.stopPropagation(); catQueue.filter((q) => q.ids.includes(id)).forEach((q) => dequeue(q.key, id)); }}><Icon name="close" /><em>{t.queued}</em></button>;
}

/** Annuleren: eerste klik vraagt "Zeker?", tweede klik stopt (halve bestanden worden opgeruimd, de stick blijft bruikbaar). */
function StopBtn({ big, onStop }: { big?: boolean; onStop: () => void }) {
  const t = useT();
  const [armed, setArmed] = useState(false);
  const [sent, setSent] = useState(false);
  useEffect(() => { if (!armed) return; const id = setTimeout(() => setArmed(false), 4000); return () => clearTimeout(id); }, [armed]);
  return (
    <button className={(big ? "btn ghost" : "hpill") + " stop-btn" + (armed ? " armed" : "")} disabled={sent} title={t.dlCancelHint}
      onClick={(e) => { e.stopPropagation(); if (!armed) { setArmed(true); return; } setSent(true); onStop(); }}>
      <Icon name="close" /><span>{sent ? t.dlStopping : armed ? t.dlCancelSure : t.dlCancel}</span>
    </button>
  );
}

/** Balkje bovenin voor het maken van een stick: loopt door als je wegklikt. */
function BuildPill({ s, onOpen }: { s: NonNullable<BuildStatus>; onOpen: () => void }) {
  const t = useT();
  return (
    <button className={"hpill" + (s.state === "error" ? " bad" : s.state === "ok" ? " ok" : "")} onClick={onOpen} title={s.stick}>
      <Icon name={s.state === "error" ? "info" : s.state === "ok" ? "check" : "usb"} />
      <span>{s.state === "error" ? t.bpFail : s.state === "ok" ? t.bpDone : `${t.bpBusy} · ${pc(s.pct)}%`}</span>
      {s.state === "busy" && <span className="hpill-bar"><span style={{ width: `${pc(s.pct)}%` }} /></span>}
    </button>
  );
}

/** Klein balkje buiten de pagina zolang er een check loopt (één per stick). */
function HealthPill({ j, onOpen }: { j: HealthJob; onOpen: (d: UsbDisk) => void }) {
  const t = useT();
  return (
    <button className="hpill" onClick={() => onOpen(j.disk)} title={j.disk.name}>
      <Icon name="shield" /><span>{t.healthTitle} · {j.disk.name} · {pc(j.pct)}%</span>
      <span className="hpill-bar"><span style={{ width: `${pc(j.pct)}%` }} /></span>
    </button>
  );
}

type WipeReport = { text: string; name: string; path?: string };
function DiskTools({ disk, all, hasPw, setPw, wiped, setWiped, setLocked, done }: { wiped: WipeReport | null; setWiped: (r: WipeReport) => void; setLocked: (v: boolean) => void; disk: UsbDisk; all: UsbDisk[]; hasPw: boolean | null; setPw: (v: boolean) => void; done: (msg: string) => void }) {
  const t = useT(); const gb = useGb();
  const [open, setOpen] = useState<"clone" | "wipe" | "pw" | "vm" | "clean" | "persist" | "net" | null>(null);
  const others = all.filter((d) => d.id !== disk.id);
  const [dst, setDst] = useState<string>(others[0]?.id ?? "");
  const [ok, setOk] = useState(false);
  const [busy, setBusy] = useState(false);
  const [prog, setProg] = useState<Record<string, Progress>>({});
  const [err, setErr] = useState<string | null>(null);
  const [fs, setFs] = useState<"exfat" | "ntfs" | "fat32">("exfat");
  const [label, setLabel] = useState("USB");
  const [pwd, setPwd] = useState("");
  const [vmMsg, setVmMsg] = useState<string | null>(null);
  const toggle = (k: typeof open) => { setOpen(open === k ? null : k); setOk(false); setErr(null); setProg({}); };
  const dstDisk = others.find((d) => d.id === dst);

  async function clone() {
    if (!dstDisk) return;
    setBusy(true); setErr(null); setProg({});
    let bad = "";
    try {
      await api.startBuild({ diskId: dstDisk.id, itemIds: [], customIsos: [], mode: "fresh", gpt: false, secureBoot: true, filesystem: "exfat", reserveMb: 0, cloneFrom: disk.id, job: "clone" },
        (p) => { if (p.step === "miscopied") bad = p.message; setProg((o) => ({ ...o, [p.step]: p })); });
      if (bad) throw new Error(`Not copied correctly: ${bad}`);
      api.addLog({ stick: dstDisk.name, action: "clone", detail: disk.name });
      done(fill(t.cloneDone, { a: disk.name, b: dstDisk.name })); setOpen(null);
    } catch (e) { setErr(String(e)); }
    setBusy(false);
  }
  const [passes, setPasses] = useState(0);
  const [wp, setWp] = useState<{ pass: number; p: number } | null>(null);
  const [report, setReport] = useState<WipeReport | null>(null);
  async function wipe() {
    setBusy(true); setLocked(true); setErr(null); setReport(null);
    const start = new Date();
    const method = [t.wmQuick, t.wm1, t.wm3][passes === 3 ? 2 : passes];
    const lines = (res: string) => [
      `Flashr ${APP_VERSION} · ${t.wrTitle}`, "",
      `${t.brand}: ${disk.vendor ?? "–"}`, `${t.model}: ${disk.model ?? disk.name}`, `${t.serial}: ${disk.serial || "–"}`, `${t.capacity}: ${(disk.sizeBytes / 1e9).toFixed(1)} GB`,
      `${t.wrMethod}: ${method}`, `${t.wrStart}: ${start.toLocaleString(t.locale)}`, `${t.wrEnd}: ${new Date().toLocaleString(t.locale)}`,
      `${t.wrResult}: ${res}`, `${t.wrFormat}: ${fs.toUpperCase()} · ${label}`, "", t.wrNote,
    ].join("\n");
    try {
      await api.wipeDisk(disk.id, fs, label, false, passes, (pass, p) => setWp({ pass, p }));
      api.addLog({ stick: disk.name, action: "wipe", detail: `${method} · ${fs.toUpperCase()} · ${label}` });
      setWiped({ text: lines(t.wrOk), name: `wipe-${(disk.serial || disk.name).replace(/\W+/g, "")}-${start.toISOString().slice(0, 16).replace(/\D/g, "")}` });
      done(fill(t.wipeDone, { s: disk.name }));
    }
    catch (e) { setErr(String(e)); setReport({ text: lines(`${t.wrFail} (${String(e).split("\n")[0]})`), name: `wipe-failed-${start.toISOString().slice(0, 16).replace(/\D/g, "")}` }); }
    setBusy(false); setLocked(false); setWp(null);
  }
  async function savePw(remove: boolean) {
    setBusy(true); setErr(null);
    try { await api.setPassword(disk.id, remove ? null : pwd); setPw(!remove); setPwd(""); api.addLog({ stick: disk.name, action: "password", detail: remove ? "off" : "on" }); done(remove ? t.pwOff : t.pwOn); setOpen(null); }
    catch (e) { setErr(String(e)); }
    setBusy(false);
  }
  const [needQemu, setNeedQemu] = useState(false);
  const [getting, setGetting] = useState(false);
  async function vm() {
    setVmMsg(null);
    try { await api.testBoot(disk.id); setVmMsg(t.vmStarted); }
    catch (e) { if (String(e) === "QEMU_MISSING") setNeedQemu(true); else setVmMsg(String(e) === "DEMO" ? t.vmDemo : String(e)); }
  }
  async function getQemu() {
    setGetting(true); setVmMsg(null);
    try { await api.installQemu(); setNeedQemu(false); setGetting(false); await vm(); }
    catch (e) { setVmMsg(String(e)); setGetting(false); }
  }
  const Tool = ({ k, icon, title, sub, danger, help }: { k: NonNullable<typeof open>; icon: string; title: string; sub: string; danger?: boolean; help?: string }) => (
    <button className={"tool" + (open === k ? " on" : "") + (danger ? " danger" : "")} onClick={() => toggle(k)} disabled={busy}>
      <span className="action-icon"><Icon name={icon} /></span>
      <span className="grow"><strong>{title}{help && <> <Help text={help} /></>}</strong><span className="muted small">{sub}</span></span>
      <span className="arrow"><Icon name="chevR" /></span>
    </button>
  );
  // Na een geslaagde wipe is dit geen Flashr-stick meer: alleen het rapport tonen, geen andere acties
  if (wiped) return (
    <div className="tool-list">
      <div className="wipe-report">
        <strong>{t.wrTitle}</strong>
        <pre>{wiped.text}</pre>
        <div className="h-btns">
          {!wiped.path && <button className="btn" onClick={async () => { const p = await api.saveReport(wiped.name, wiped.text); setWiped({ ...wiped, path: p }); }}><Icon name="download" /> {t.wrSave}</button>}
          {wiped.path && <button className="btn" onClick={() => api.openPath(wiped.path!)}><Icon name="folder" /> {baseName(wiped.path)}</button>}
        </div>
      </div>
    </div>
  );
  return (
    <div className="tools">
      {disk.hasEngine && <>
        <Tool k="vm" icon="play" title={t.vmTitle} sub={t.vmSub} help={t.hVm} />
        {open === "vm" && <div className="tool-body"><p className="muted small">{t.vmNote}</p>{needQemu ? <><p className="small">{t.vmMissing}</p><button className="btn primary" disabled={getting} onClick={getQemu}>{getting ? t.vmGetting : t.vmGet}</button></> : <button className="btn primary" onClick={vm}><Icon name="play" /> {t.vmGo}</button>}{vmMsg && <p className="small">{vmMsg}</p>}</div>}
        <Tool k="clone" icon="copy" title={t.cloneTitle} sub={t.cloneSub} help={t.hClone} />
        {open === "clone" && <div className="tool-body">
          {others.length === 0 ? <p className="muted">{t.cloneNone}</p> : <>
            <span className="small strong">{t.cloneTo}</span>
            <div className="choice-row">{others.map((o) => <button key={o.id} className={"target-btn" + (dst === o.id ? " on" : "")} onClick={() => setDst(o.id)} disabled={busy}><Icon name="usb" />{o.name} · {gb(o.sizeBytes)}</button>)}</div>
            {!busy && Object.keys(prog).length === 0 && <label className="check danger"><input type="checkbox" checked={ok} onChange={(e) => setOk(e.target.checked)} /><span>{fill(t.cloneWarn, { s: `${dstDisk?.name} (${gb(dstDisk?.sizeBytes ?? 0)})` })}</span></label>}
            {Object.keys(prog).length > 0 && <Steps steps={BUILD_STEPS.map((id) => ({ label: t[BUILD_LABEL[id]] as string, state: (prog[id]?.state ?? "waiting") as Step["state"], note: prog[id]?.state === "running" ? prog[id].message : undefined }))} />}
            {!busy && <button className="btn danger" disabled={!ok} onClick={clone}>{t.cloneGo}</button>}
          </>}
        </div>}
        <Tool k="clean" icon="sparkle" title={t.clTitle} sub={t.clSub} help={t.hClean} />
        {open === "clean" && <div className="tool-body"><StickCleaner disk={disk} done={done} /></div>}
        <Tool k="pw" icon="lock" title={t.pwTitle} sub={hasPw ? t.pwIsOn : t.pwSub} help={t.hPw} />
        {open === "pw" && <div className="tool-body">
          <p className="muted small">{t.pwNote}</p>
          <div className="pw-row">
            <input className="text-in" type="password" placeholder={t.pwPh} value={pwd} onChange={(e) => setPwd(e.target.value)} />
            <button className="btn primary" disabled={busy || pwd.length < 4} onClick={() => savePw(false)}>{t.pwSet}</button>
            {hasPw && <button className="btn ghost" disabled={busy} onClick={() => savePw(true)}>{t.pwRemove}</button>}
          </div>
        </div>}
        <Tool k="persist" icon="disk" title={t.psTitle} sub={t.psSub} help={t.hPs} />
        {open === "persist" && <div className="tool-body"><Persistence disk={disk} done={done} /></div>}
      </>}
      <Tool k="wipe" icon="eraser" title={t.wipeTitle} sub={t.wipeSub} danger />
      {open === "wipe" && <div className="tool-body">
        <div className="choice-row">
          {(["exfat", "ntfs", "fat32"] as const).map((f) => <button key={f} className={"target-btn" + (fs === f ? " on" : "")} onClick={() => setFs(f)}>{f === "exfat" ? "exFAT" : f.toUpperCase()}</button>)}
          <input className="text-in small-in" value={label} maxLength={11} onChange={(e) => setLabel(e.target.value)} placeholder={t.labelPh} />
        </div>
        <div className="wm-list">
          {[0, 1, 3].map((n) => <button key={n} disabled={busy} className={"wm" + (passes === n ? " on" : "")} onClick={() => setPasses(n)}>
            <strong>{n === 0 ? t.wmQuick : n === 1 ? t.wm1 : t.wm3}</strong><span className="muted small">{n === 0 ? t.wmQuickSub : n === 1 ? t.wm1Sub : t.wm3Sub}</span></button>)}
        </div>
        {passes > 0 && <p className="muted small">{t.wmNote}</p>}
        <SafeWipe disks={[disk]} ok={ok} setOk={setOk} />
        {wp && <div className="up-bar"><span style={{ width: pc(wp.p) + "%" }} /><em>{fill(t.wmPass, { a: wp.pass, b: passes })} · {pc(wp.p)}%</em></div>}
        <button className="btn danger" disabled={!ok || busy} onClick={wipe}>{busy ? t.wiping : t.wipeGo}</button>
        {report && <div className="wipe-report">
          <strong>{t.wrTitle}</strong>
          <pre>{report.text}</pre>
          <div className="h-btns">
            {!report.path && <button className="btn" onClick={async () => { const p = await api.saveReport(report.name, report.text); setReport({ ...report, path: p }); }}><Icon name="download" /> {t.wrSave}</button>}
            {report.path && <button className="btn" onClick={() => api.openPath(report.path!)}><Icon name="folder" /> {baseName(report.path)}</button>}
          </div>
        </div>}
      </div>}
      {err && <ErrorNote err={err} />}
    </div>
  );
}

/** Linux-koppelpunt (/run/media/naam/Flashr) inkorten tot de stick-naam; Windows-letters blijven. */
function shortMount(m: string) { return m.includes("/") ? m.split("/").filter(Boolean).pop() ?? m : m; }

/* ---------- Bestanden slepen ---------- */
const BOOTABLE = /\.(iso|img|wim|vhdx?|efi)$/i;
/* Eigen ISO/IMG: toont herkend systeem, versie en of hij kan opstarten (BIOS/UEFI) */
const imgCache: Record<string, api.ImageInfo | "err"> = {};
function ImgInfo({ path, onRemove, noHash }: { path: string; onRemove?: () => void; noHash?: boolean }) {
  const t = useT();
  const [hash, setHash] = useState(false);
  const [info, setInfo] = useState(imgCache[path]);
  useEffect(() => { if (!imgCache[path]) api.inspectImage(path).then((i) => { imgCache[path] = i; setInfo(i); }).catch(() => { imgCache[path] = "err"; setInfo("err"); }); }, [path]);
  const i = info && info !== "err" ? info : null;
  return (
    <span className={"img-info" + (i && !i.bootable ? " bad" : "")}>
      <Icon name={i?.kind === "img" ? "usb" : "disk"} />
      <span className="grow">
        <strong>{i?.name ? `${i.name}${i.version ? " " + i.version : ""}` : baseName(path)}</strong>
        <span className="muted small">{i?.name ? baseName(path) : i?.label ?? (info ? t.isoUnknown : t.isoReading)}</span>
      </span>
      {i && (i.bootable
        ? <span className="img-tags">{i.bios && <em>BIOS</em>}{i.uefi && <em>UEFI</em>}</span>
        : <span className="img-tags warn" title={t.isoNoBootTip}><em>{t.isoNoBoot}</em></span>)}
      {!noHash && <button className="round-btn tiny" onClick={() => setHash(true)} title={t.hashTitle}><Icon name="shield" /></button>}
      {onRemove && <button className="round-btn tiny" onClick={onRemove} title={t.cancel}><Icon name="close" /></button>}
      {hash && <HashDialog path={path} onClose={() => setHash(false)} />}
    </span>
  );
}

/* Checksum-controle: vergelijk een bestand met de officiële SHA-256 / SHA-512 / MD5 */
function parseExpected(text: string, file: string): string | null {
  const lines = text.split(/\r?\n/);
  const hex = (l: string) => l.match(/\b([a-fA-F0-9]{128}|[a-fA-F0-9]{64}|[a-fA-F0-9]{32})\b/)?.[1] ?? null;
  const own = lines.find((l) => l.includes(file) && hex(l));
  return (own ? hex(own) : hex(text))?.toLowerCase() ?? null;
}
function HashDialog({ path: start, onClose }: { path?: string; onClose: () => void }) {
  const t = useT();
  const [path, setPath] = useState(start ?? "");
  const file = baseName(path);
  const known = api.lastCatalog?.items.find((i) => i.file && i.file === file && i.sha256);
  const [text, setText] = useState(known?.sha256 ?? "");
  const [p, setP] = useState<number | null>(null);
  const [got, setGot] = useState<string | null>(null);
  const [err, setErr] = useState("");
  const exp = parseExpected(text, file);
  const algo = exp?.length === 128 ? "sha512" : exp?.length === 32 ? "md5" : "sha256";
  const run = async () => {
    setGot(null); setErr(""); setP(0);
    try { setGot(await api.hashFile(path, algo, setP)); } catch (e) { setErr(String(e)); }
    setP(null);
  };
  const ok = got != null && exp != null && got.toLowerCase() === exp;
  return (
    <Overlay>
      <div className="sheet-back center" onClick={() => p === null && onClose()}>
        <div className="dialog hash-dlg" onClick={(e) => e.stopPropagation()}>
          <div className="dialog-head"><span className="action-icon big"><Icon name="shield" /></span><div className="grow"><h2>{t.hashTitle}</h2><span className="muted small">{t.hashSub}</span></div></div>
          {path ? <ImgInfo path={path} noHash /> : null}
          <button className="btn" disabled={p !== null} onClick={async () => { const r = await api.pickIsos(t.ownPick); if (r[0]) { setPath(r[0]); setGot(null); const k = api.lastCatalog?.items.find((i) => i.file === baseName(r[0]) && i.sha256); if (k) setText(k.sha256); } }}><Icon name="folder" /> {path ? t.hashOther : t.ownPick}</button>
          <label className="muted small">{known && text === known.sha256 ? fill(t.hashFromCat, { n: `${known.name} ${known.version}` }) : t.hashPaste}</label>
          <textarea className="text-in hash-in" rows={3} value={text} placeholder="e3b0c442…" onChange={(e) => { setText(e.target.value); setGot(null); }} />
          {exp && <span className="muted small">{algo.toUpperCase()}</span>}
          {p !== null && <div className="up-bar"><span style={{ width: pc(p) + "%" }} /><em>{t.hashBusy} {pc(p)}%</em></div>}
          {got && exp && <div className={"verdict " + (ok ? "good" : "bad")}>{ok ? t.hashOk : t.hashBad}</div>}
          {got && <code className="hash-got">{got}</code>}
          {err && err !== "cancelled" && <p className="warn">{err}</p>}
          <div className="dialog-actions">
            {p !== null ? <button className="btn" onClick={() => api.cancelCheck()}>{t.cancel}</button> : <button className="btn" onClick={onClose}>{t.close}</button>}
            <button className="btn primary" disabled={!path || !exp || p !== null} onClick={run}>{t.hashGo}</button>
          </div>
        </div>
      </div>
    </Overlay>
  );
}

function DropFlow({ paths, sticks, onClose }: { paths: string[]; sticks: UsbDisk[]; onClose: () => void }) {
  const t = useT();
  const flashr = sticks.filter((s) => s.hasEngine);
  const [picked, setPicked] = useState(paths);
  const [hashOpen, setHashOpen] = useState(false);
  const files = picked.filter((p) => BOOTABLE.test(p));
  const pick = async () => { const r = await api.pickIsos(); if (r.length) setPicked((o) => [...new Set([...o, ...r])]); };
  const [target, setTarget] = useState(flashr.length === 1 ? flashr[0].id : "");
  const [prog, setProg] = useState<Record<string, Progress>>({});
  const [phase, setPhase] = useState<"ask" | "busy" | "done" | "error">("ask");
  const [err, setErr] = useState("");
  const stick = flashr.find((s) => s.id === target);
  const [gate, gateUi] = usePwGate();
  async function go() {
    if (!stick) return;
    if (!(await gate(stick.id, stick.name))) return;
    setPhase("busy");
    let bad = "";
    try {
      await api.startBuild({ diskId: stick.id, itemIds: [], customIsos: files, mode: "update", gpt: false, secureBoot: true, filesystem: "exfat", reserveMb: 0, job: "files" }, (p) => { if (p.step === "miscopied") bad = p.message; setProg((o) => ({ ...o, [p.step]: p })); });
      const fine = files.map(baseName).filter((n) => !bad.split(", ").includes(n));
      if (bad) { if (fine.length) api.addLog({ stick: stick.name, action: "files", detail: fine.join(", ") }); throw new Error(`Not copied correctly: ${bad}`); }
      api.addLog({ stick: stick.name, action: "files", detail: files.map(baseName).join(", ") });
      setPhase("done");
    } catch (e) { setErr(String(e)); setPhase("error"); }
  }
  return (
    <Overlay>
      <div className="sheet-back center" onClick={() => phase !== "busy" && onClose()}>
        <div className="dialog" onClick={(e) => e.stopPropagation()}>
          {gateUi}
          {phase === "done" ? <div className="ready compact">
            <span className="ready-badge small"><Icon name="check" /></span>
            <h2>{fill(t.addFilesDone, { n: files.length, s: stick?.name ?? "" })}</h2>
            <div className="choice-row center">{stick && <EjectButton disk={stick} />}<button className="btn primary" onClick={onClose}>{t.close}</button></div>
          </div> : <>
            <h2>{files.length ? fill(t.addFilesTitle, { n: files.length }) : picked.length ? t.dropOnly : t.addOwnTitle}</h2>
            {!files.length && !picked.length && <p className="muted">{t.addOwnSub}</p>}
            <div className="img-list">{files.map((f) => <ImgInfo key={f} path={f} onRemove={phase === "ask" ? () => setPicked(picked.filter((x) => x !== f)) : undefined} />)}</div>
            {phase === "ask" && <div className="h-btns"><button className="btn" onClick={pick}><Icon name="plus" /> {files.length ? t.ownMore : t.ownPick}</button>{!files.length && <button className="btn" onClick={() => setHashOpen(true)}><Icon name="shield" /> {t.hashTitle}</button>}</div>}
            {hashOpen && <HashDialog onClose={() => setHashOpen(false)} />}
            {flashr.length === 0 && <p className="muted">{t.noTarget}</p>}
            {files.length > 0 && flashr.length > 0 && phase === "ask" && <div className="choice-row">{flashr.map((s) => <button key={s.id} className={"target-btn" + (target === s.id ? " on" : "")} onClick={() => setTarget(s.id)}><Icon name="usb" />{s.name}</button>)}</div>}
            {phase !== "ask" && <Steps steps={(["custom", "finish"] as const).map((id) => ({ label: t[BUILD_LABEL[id]] as string, state: (prog[id]?.state ?? "waiting") as Step["state"], note: prog[id]?.state === "running" ? prog[id].message : undefined }))} />}
            {phase === "error" && <ErrorNote err={err} />}
            <div className="dialog-foot">
              {phase !== "busy" && <button className="btn ghost" onClick={onClose}>{phase === "error" ? t.close : t.cancel}</button>}
              {phase === "ask" && files.length > 0 && flashr.length > 0 && <button className="btn primary" disabled={!stick} onClick={go}>{stick ? t.addFilesGo : t.pickStick}</button>}
            </div>
          </>}
        </div>
      </div>
    </Overlay>
  );
}

/* ---------- Logboek ---------- */
function LogPage() {
  const t = useT(); const gb = useGb();
  const [log, setLog] = useState(api.readLog());
  useEffect(() => { const f = () => setLog(api.readLog()); window.addEventListener("flashr-log", f); return () => window.removeEventListener("flashr-log", f); }, []);
  const [sure, setSure] = useState(false);
  const [openRes, setOpenRes] = useState<HealthRes | null>(null);
  useEffect(() => { if (!sure) return; const id = setTimeout(() => setSure(false), 4000); return () => clearTimeout(id); }, [sure]);
  const icon: Record<string, string> = { make: "usb", add: "plus", remove: "eraser", update: "refresh", clone: "copy", wipe: "eraser", files: "plus", check: "shield", password: "lock", persistence: "save", netserver: "share", winsetup: "windows" };
  // Filteren op dag, soort, stick en tekst
  const [day, setDay] = useState<number | null>(null);
  const [kind, setKind] = useState("all");
  const [stick, setStick] = useState("");
  const [q, setQ] = useState("");
  const [openAt, setOpenAt] = useState<number | null>(null);
  const [note, setNote] = useState("");
  useEffect(() => { if (!note) return; const id = setTimeout(() => setNote(""), 5000); return () => clearTimeout(id); }, [note]);
  const KINDS: Record<string, string[]> = { sticks: ["make", "clone", "wipe"], apps: ["add", "remove", "update", "files"], tools: ["check", "password", "persistence", "netserver", "winsetup"] };
  const act = (e: api.LogEntry) => (t.logAct as Record<string, string>)[e.action] ?? e.action;
  const when = (e: api.LogEntry) => new Date(e.at).toLocaleString(t.locale, { dateStyle: "medium", timeStyle: "short" });
  const needle = q.trim().toLowerCase();
  const rows = log.filter((e) => (day == null || dayStart(e.at) === day) && (!stick || e.stick === stick) && (!needle || `${act(e)} ${e.stick} ${e.detail}`.toLowerCase().includes(needle)));
  const shown = rows.filter((e) => kind === "all" || KINDS[kind].includes(e.action));
  const count = (k: string) => k === "all" ? rows.length : rows.filter((e) => KINDS[k].includes(e.action)).length;
  const line = (e: api.LogEntry) => [when(e), act(e), e.stick, e.detail, e.bytes ? gb(e.bytes) : ""].filter(Boolean).join("; ");
  const save = () => api.saveReport("flashr-history", shown.map(line).join("\n")).then((p) => setNote(p)).catch((x) => setNote(String(x)));
  return (
    <div className="page hist">
      <Dashboard log={log} day={day} setDay={setDay} />
      <Header title={t.logTitle} sub={t.logSub}>
        {log.length > 0 && <div className="head-right">
          {note && <span className="muted small h-note">{note}</span>}
          <button className="btn" disabled={!shown.length} onClick={save}><Icon name="download" /> {t.lgExport}</button>
          <button className={"btn" + (sure ? " danger" : "")} onClick={() => { if (sure) { api.clearLog(); setSure(false); } else setSure(true); }}>
            <Icon name="eraser" /> {sure ? t.logClearSure : t.logClear}</button>
        </div>}
      </Header>
      {log.length > 0 && <div className="h-filter">
        <div className="seg">{[["all", t.catAll], ["sticks", t.lgTypes], ["apps", t.lgApps], ["tools", t.lgTools]].map(([k, l]) => <button key={k} className={kind === k ? "on" : ""} onClick={() => setKind(k)}>{l} <small>{count(k)}</small></button>)}</div>
        <span className="grow" />
        <Select value={stick} onChange={(v) => setStick(v)} label={t.lgAll}><option value="">{t.lgAll}</option>{[...new Set(log.map((e) => e.stick))].map((x) => <option key={x}>{x}</option>)}</Select>
        <label className="search"><Icon name="search" /><input value={q} onChange={(e) => setQ(e.target.value)} placeholder={t.lgSearch} /></label>
      </div>}
      {log.length === 0 && <div className="card empty with-fy"><Flashy mood="think" size={70} />{t.logEmpty}</div>}
      {log.length > 0 && !shown.length && <p className="muted">{t.noResults}</p>}
      <div className="log">
        {shown.map((e) => {
          const open = openAt === e.at;
          return <div key={e.at + e.action} className={"log-item" + (open ? " open" : "")}>
            <button className={"log-row " + e.action} aria-expanded={open} onClick={() => setOpenAt(open ? null : e.at)}>
              <span className="blob-icon"><Icon name={icon[e.action] ?? "info"} /></span>
              <span className="grow"><strong>{act(e)} · {e.stick}</strong>{e.detail && <span className="muted small">{e.detail}</span>}</span>
              <span className="muted small">{when(e)}</span>
              <span className="chev"><Icon name="chevR" /></span>
            </button>
            {open && <div className="log-more">
              {e.bytes ? <span className="target-chip">{gb(e.bytes)}</span> : null}
              {e.health ? <button className="btn small" onClick={() => setOpenRes(e.health as HealthRes)}><Icon name="shield" /> {t.healthTitle}</button> : null}
              <button className="btn small" onClick={() => { navigator.clipboard?.writeText(line(e)).catch(() => {}); setNote(t.lgCopied); }}><Icon name="copy" /> {t.lgCopy}</button>
              <button className="btn small" onClick={() => api.removeLog(e.at)}><Icon name="close" /> {t.lgDel}</button>
            </div>}
          </div>;
        })}
      </div>
      {openRes && createPortal(<div className="sheet-back center health-back" onClick={() => setOpenRes(null)}>
        <div className="dialog health-dlg" onClick={(ev) => ev.stopPropagation()}>
          <button className="round-btn sheet-x" onClick={() => setOpenRes(null)}><Icon name="close" /></button>
          <h2>{t.healthTitle} · {openRes.stick}</h2>
          <HealthResult res={openRes} />
        </div>
      </div>, document.querySelector(".body") ?? document.body)}
    </div>
  );
}

/* ---------- Offline bibliotheek (op de Over-pagina) ---------- */
function LibraryCard({ catalog }: { catalog: Catalog }) {
  const t = useT(); const gb = useGb();
  const [on, setOn] = useState(offline());
  const [files, setFiles] = useState<api.LibraryFile[]>([]);
  const [where, setWhere] = useState("");
  const [libErr, setLibErr] = useState<string | null>(null);
  useEffect(() => { api.libraryList().then(setFiles); api.libraryLocation().then(setWhere); }, []);
  const move = async (reset: boolean) => {
    setLibErr(null);
    try { const d = await api.pickLibraryLocation(reset); if (d) { setWhere(d); setFiles(await api.libraryList()); } } catch (e) { setLibErr(String(e)); }
  };
  const flip = () => { const v = !on; setOn(v); setOffline(v); };
  // Overzicht: per soort gegroepeerd, inklapbaar (bij veel bestanden standaard dicht), met zoeken
  const [q, setQ] = useState("");
  const [closed, setClosed] = useState<Set<string>>(new Set());
  const [seeded, setSeeded] = useState(false);
  const kind = (f: api.LibraryFile, item?: Item) => !item ? (/^win.*\.iso$/i.test(f.file) ? "win" : "own") : item.group === "Windows" ? "win" : item.category === "tool" ? (item.sub === "drivers" ? "drivers" : "tools") : "os";
  const ORDER = ["os", "win", "tools", "drivers", "own"];
  const needle = q.trim().toLowerCase();
  const rows = files.map((f) => ({ f, item: catalog.items.find((i) => i.id === f.id) }))
    .filter(({ f, item }) => !needle || (item ? `${item.name} ${item.version}` : f.file).toLowerCase().includes(needle))
    .sort((a, b) => (a.item?.name ?? a.f.file).localeCompare(b.item?.name ?? b.f.file));
  const groups = ORDER.map((g) => [g, rows.filter((r) => kind(r.f, r.item) === g)] as const).filter(([, l]) => l.length > 0);
  useEffect(() => { if (!seeded && files.length) { setSeeded(true); if (files.length > 8) setClosed(new Set(ORDER)); } }, [files, seeded]);
  return (
    <div className="card prose">
      <div className="panel-head wide"><div className="grow"><strong>{t.libTitle} <Help text={t.hOff} /></strong><span className="muted small">{t.libSub}</span></div>
        <button className={"switch" + (on ? " on" : "")} onClick={flip} aria-pressed={on}><span /></button></div>
      <div className="lib-where">
        <span className="muted small">{t.libWhere}</span>
        <code>{where}</code>
        <div className="choice-row"><button className="btn small-btn" onClick={() => move(false)}>{t.libChange}</button><button className="btn ghost small-btn" onClick={() => move(true)}>{t.libReset}</button></div>
        <span className="muted small">{t.libCloud}</span>
        {libErr && <p className="warn">{libErr}</p>}
      </div>
      {files.length === 0 && <p className="muted small">{t.libEmpty}</p>}
      {files.length > 0 && <>
        <div className="lib-top">
          <strong>{fill(t.libTotal, { g: gb(files.reduce((a, f) => a + f.sizeBytes, 0)) })}</strong>
          <span className="muted small">{fill(t.libFiles, { n: files.length })}</span>
          {files.length > 5 && <input className="lib-search" placeholder={t.libSearch} value={q} onChange={(e) => setQ(e.target.value)} />}
        </div>
        {groups.map(([g, list]) => {
          const shut = !q && closed.has(g);
          return (
            <div key={g} className="lib-group">
              <button className="lib-ghead" onClick={() => setClosed((c) => { const n = new Set(c); n.has(g) ? n.delete(g) : n.add(g); return n; })} aria-expanded={!shut}>
                <span className={"lib-chev" + (shut ? "" : " open")}><Icon name="chevron" /></span><span className="grow">{t.libGroups[g] ?? g}</span>
                <span className="muted small">{list.length} · {gb(list.reduce((a, x) => a + x.f.sizeBytes, 0))}</span>
              </button>
              {!shut && list.map(({ f, item }) => (
                <div key={f.file} className="mini-row full">
                  {item ? <AppIcon item={item} size={30} /> : <span className="blob-icon"><Icon name="usb" /></span>}
                  <div className="grow"><span>{item && item.group !== "Windows" ? `${item.name} ${item.version}` : f.file}</span><span className="muted small">{gb(f.sizeBytes)}</span></div>
                  <button className="round-btn" title={t.removeIt} onClick={async () => { await api.libraryRemove(f.file); setFiles(await api.libraryList()); }}><Icon name="close" /></button>
                </div>
              ))}
            </div>
          );
        })}
        {q && groups.length === 0 && <p className="muted small">{t.libNoHit}</p>}
      </>}
    </div>
  );
}


/* ---------- FlashrNet: deze pc als netwerkserver (zoals een serverpaneel) ---------- */
type NbPrefs = { nic: string; port: number; whole: boolean; hidden: string[]; def: string | null; timeout: number; macs: string; fw: boolean; disk: string | null; notify: api.NbNotify; win: api.NbWin[];
  favs: string[]; pin: string; banner: string; paused: boolean; autos: Record<string, string>; styles?: Record<string, string>; look?: string; stopAfter: number; winSet?: boolean };
const NB_DEF: NbPrefs = { nic: "", port: 8080, whole: true, hidden: [], def: null, timeout: 10, macs: "", fw: true, disk: null, notify: { boot: true, dl: true, stuck: true }, win: [],
  favs: [], pin: "", banner: "", paused: false, autos: {}, stopAfter: 0 };
const nbMenuOf = (p: NbPrefs): api.NbMenu => ({ favs: p.favs, pin: p.pin, banner: p.banner, paused: p.paused, autos: p.autos, styles: p.styles ?? {}, look: p.look ?? "light" });
const NB_WIN_LANG: Record<string, string> = { nl: "Dutch", de: "German", fr: "French", es: "Spanish", it: "Italian", en: "English International" };
const nbPrefs = (): NbPrefs => {
  let v: NbPrefs; try { v = { ...NB_DEF, ...JSON.parse(localStorage.getItem("flashr-nb") ?? "{}") }; } catch { v = { ...NB_DEF }; }
  // Windows 10/11 in de taal van de app staan standaard in het menu (ook bij oude instellingen zonder Windows)
  if (!v.winSet && v.win.length === 0) { const l = NB_WIN_LANG[(localStorage.getItem("flashr-lang") ?? "en").slice(0, 2)] ?? "English International"; v.win = [{ product: "win11", lang: l }, { product: "win10", lang: l }]; }
  if ((v.look as string) === "navy") v.look = "dark"; // navy bestond tot 0.2.5
  v.winSet = true;
  return v;
};
function NetbootPage({ catalog }: { catalog: Catalog }) {
  const t = useT(); const n = t.nb; const gb = useGb();
  const [pr, setPr] = useState<NbPrefs>(nbPrefs);
  const set = (p: Partial<NbPrefs>) => setPr((o) => { const v = { ...o, ...p }; try { localStorage.setItem("flashr-nb", JSON.stringify(v)); } catch { /* */ } return v; });
  const [nics, setNics] = useState<api.NbIface[]>([]);
  const [offers, setOffers] = useState<api.NbOffer[]>([]);
  const [sticks, setSticks] = useState<UsbDisk[]>([]);
  const [st, setSt] = useState<api.NbState | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const [q, setQ] = useState("");
  const [pre, setPre] = useState<number | null>(null);
  const [platform, setPlatform] = useState("windows");
  const logRef = useRef<HTMLDivElement>(null);
  const on = !!st && (st.running || st.starting);
  const [ptab, setPtab] = useState("over");
  const [names, setNames] = useState<Record<string, string>>(() => { try { return JSON.parse(localStorage.getItem("flashr-nb-names") ?? "{}"); } catch { return {}; } });
  const setName = (ip: string, v: string) => setNames((o) => { const x = { ...o, [ip]: v }; if (!v) delete x[ip]; try { localStorage.setItem("flashr-nb-names", JSON.stringify(x)); } catch { /* */ } return x; });
  // Snelheid: verschil in verstuurde bytes per seconde (laatste 60 s)
  const [rate, setRate] = useState<number[]>([]);
  const lastTot = useRef<number | null>(null);
  useEffect(() => {
    if (!st?.running) { lastTot.current = null; return; }
    const tot = st.clients.reduce((a, c) => a + c.bytes, 0);
    if (lastTot.current !== null) { const d = Math.max(0, tot - lastTot.current); setRate((r) => [...r.slice(-59), d]); }
    lastTot.current = tot;
  }, [st]);
  // Kabel erin of eruit: de lijst met netwerkkaarten blijft bij zolang de server uit staat
  useEffect(() => { if (on) return; let live = true; const f = () => api.nbInterfaces().then((l) => { if (live) setNics((o) => JSON.stringify(o) === JSON.stringify(l) ? o : l); }).catch(() => {}); f(); const id = setInterval(f, 4000); return () => { live = false; clearInterval(id); }; }, [on]);
  useEffect(() => { api.listDisks().then((d) => setSticks(d.filter((x) => x.hasEngine))).catch(() => {}); api.platform().then(setPlatform).catch(() => {}); }, []);
  const loadOffers = () => api.nbItems(pr.disk, pr.whole, pr.win).then(setOffers);
  useEffect(() => { loadOffers(); }, [pr.disk, pr.whole, JSON.stringify(pr.win)]);
  useEffect(() => { let live = true; const f = () => api.nbState().then((s) => live && setSt(s)); f(); const id = setInterval(f, 1000); return () => { live = false; clearInterval(id); }; }, []);
  useEffect(() => { const el = logRef.current; if (el) el.scrollTop = el.scrollHeight; }, [st?.log.length]);
  const nic = nics.find((x) => x.name === pr.nic) ?? nics[0];
  // Beheeropties direct doorgeven aan de draaiende server
  const menuKey = JSON.stringify(nbMenuOf(pr));
  useEffect(() => { if (st?.running) api.nbMenu(nbMenuOf(pr)); }, [menuKey, st?.running]);
  const [logQ, setLogQ] = useState(""); const [logF, setLogF] = useState("all");
  const shown = offers.filter((o) => !pr.hidden.includes(o.key));
  const start = async () => {
    setErr(null);
    if (!nic) { setErr(n.noNic); return; }
    try {
      await api.nbStart({ ip: nic.ip, iface: nic.name, direct: !!nic.direct, port: pr.port, keys: shown.map((o) => o.key), defaultKey: pr.def, timeout: pr.timeout, macs: pr.macs.split(/[\s,;]+/).filter(Boolean), firewall: pr.fw, diskId: pr.disk, whole: pr.whole, offline: offline(), notify: pr.notify, win: pr.win, menu: nbMenuOf(pr), stopAfter: pr.stopAfter });
    } catch (e) { setErr(String(e)); }
  };
  const nicIp = (x: api.NbIface) => x.direct ? n.dNic : x.ip;
  const addr = st?.running ? `${st.ip}` : nic ? (nic.direct ? n.dIp : nic.ip) : "—";
  const dhcp = st?.running ? ({ link: [n.dLink, "blue"], wait: [n.dWait, "blue"], on: [n.dOn, "ok"] } as Record<string, [string, string]>)[st.dhcp ?? ""] : undefined;
  const copy = () => { navigator.clipboard?.writeText(addr).catch(() => {}); setCopied(true); setTimeout(() => setCopied(false), 1500); };
  const items = on && st ? st.items : null;
  const ready = items ? items.filter((i) => ["linux", "try", "windows", "sanboot"].includes(i.status)).length : shown.filter((o) => o.present).length;
  const downs = items ? items.filter((i) => i.status === "down").length : 0;
  const status = (i: api.NbItem | null, o?: api.NbOffer) => {
    const s = i?.status ?? (o?.present ? "ready" : "missing");
    const map: Record<string, [string, string]> = { linux: [n.stOk, "ok"], windows: [n.stOk, "ok"], ready: [n.stOk, "ok"], try: [n.stTry, "warn"], sanboot: [n.stSan, "warn"], missing: [n.stMissing, "muted"],
      down: [fill(n.stDown, { p: Math.round((i?.pct ?? 0) * 100) }), "blue"], checking: [n.stCheck, "blue"], failed: [n.stFail, "bad"] };
    const [label, cls] = map[s] ?? [s, "muted"];
    return <span className={"nb-chip " + cls}>{label}{i?.temp ? ` · ${n.stTemp}` : ""}</span>;
  };
  const needle = q.trim().toLowerCase();
  const missing = offers.filter((o) => !o.present && !pr.hidden.includes(o.key) && o.source === "catalog");
  const preload = async () => {
    setPre(0);
    try { await api.libraryFetch(missing.map((o) => o.key), (p) => setPre(p), "netboot"); } catch (e) { setErr(String(e)); }
    setPre(null); loadOffers();
  };
  const fmtB = (b: number) => b >= 1_073_741_824 ? gb(b) : `${Math.round(b / 1_048_576)} MB`;
  const srcName: Record<string, string> = { offline: n.srcOffline, stick: n.srcStick, catalog: n.srcCat, microsoft: "Microsoft" };
  const total = st?.clients.reduce((a, c) => a + c.bytes, 0) ?? 0;
  const tabsN: [string, string, string][] = [["over", n.tOver, "gauge"], ["menu", n.menu, "store"], ["pcs", n.tPcs, "users"], ["ctl", n.tCtl, "shield"], ["sticks", n.tSticks, "usb"], ["stats", n.stats, "history"], ["set", n.settings, "wrench"]];
  const upFor = st?.running && st.since ? Math.max(0, Math.floor(Date.now() / 1000 - st.since)) : 0;
  const hms = (x: number) => `${Math.floor(x / 3600)}:${String(Math.floor(x / 60) % 60).padStart(2, "0")}:${String(x % 60).padStart(2, "0")}`;
  return (
    <div className="page nb-page">
      <Header title={n.title} sub={n.sub} />
      <div className="card nb-hero2">
        <div className="nb-hl">
          <div className="nb-state">
            <span className={"nb-dot" + (st?.running ? " on" : on ? " wait" : "")} />
            <strong>{st?.running ? n.running : on ? n.starting : n.stopped}</strong>
            {st?.running && <span className="muted small">· {n.up} {hms(upFor)}</span>}
            {dhcp && <span className={"nb-chip " + dhcp[1]}>{dhcp[0]}</span>}
            {st?.running && pr.paused && <span className="nb-chip warn">{n.paused}</span>}
            {st?.running && st.stopAt > 0 && <span className="nb-chip blue">{fill(n.autoAt, { t: new Date(st.stopAt * 1000).toLocaleTimeString(t.locale, { timeStyle: "short" }) })}</span>}
          </div>
          <div className="nb-ip">
            <span className="nb-ipnum">{addr}</span>
            {(st?.running || !nic?.direct) && <button className="round-btn" title={n.copy} onClick={copy}><Icon name={copied ? "check" : "copy"} /></button>}
          </div>
          <span className="muted small">{st?.running ? `${n.port} ${st.port} · ${nic?.name ?? ""}` : nic?.direct ? n.dHow : n.how}</span>
          <button className={"btn " + (on ? "danger" : "primary") + " nb-go"} onClick={on ? () => api.nbStop() : start} disabled={!!st?.starting}>
            <Icon name={on ? "close" : "share"} /> {on ? n.stop : n.start}</button>
        </div>
        <NetMap st={st} names={names} />
      </div>
      {(err || st?.error) && <p className="warn">{err ?? st?.error}</p>}
      {st?.running && st.fwBlocked && st.requests === 0 && <p className="warn">{fill(n.dFw, { p: ({ Private: n.fwPrivate, Domain: n.fwDomain } as Record<string, string>)[st.fwBlocked] ?? n.fwPublic })}</p>}
      {st?.running && st.dhcp === "foreign" && <p className="warn">{n.dForeign}</p>}
      <div className="seg nb-ptabs">{tabsN.map(([k, l, ic]) => <button key={k} className={ptab === k ? "on" : ""} onClick={() => setPtab(k)}><Icon name={ic} /> {l}</button>)}</div>
      {ptab === "over" && <>
        <div className="nb-stats nb-stats5">
          <div><b>{st?.running ? st.clients.filter((c) => c.ago < 120).length : 0}</b><span>{n.pcs}</span></div>
          <div><b>{ready}/{items ? items.length : shown.length}</b><span>{n.offered} · {n.ready}</span></div>
          <div><b>{downs}</b><span>{n.dl}</span></div>
          <div><b>{fmtB(total)}</b><span>{n.served}</span></div>
          <div><b>{st?.requests ?? 0}</b><span>{n.pxeReq}</span></div>
        </div>
        <div className="card nb-speed">
          <div className="panel-head wide"><strong className="grow">{n.speed}</strong><span className="nb-rate">{fmtB(rate[rate.length - 1] ?? 0)}/s</span></div>
          <Spark data={rate} />
        </div>
        {api.isDemo && st?.running && <DemoPcScreen st={st} pr={pr} catalog={catalog} />}
        <div className="nb-grid">
        <div className="card">
          <div className="panel-head wide"><div className="grow"><strong>{n.notesT}</strong><span className="muted small">{n.notesSub}</span></div></div>
          {(["boot", "dl", "stuck"] as const).map((k) => (
            <div key={k} className="nb-row">
              <span className="grow">{{ boot: n.nBoot, dl: n.nDl, stuck: n.nStuck }[k]}</span>
              <button className={"switch" + (pr.notify[k] ? " on" : "")} aria-pressed={pr.notify[k]} onClick={() => { const v = { ...pr.notify, [k]: !pr.notify[k] }; set({ notify: v }); api.nbSetNotify(v); }}><span /></button>
            </div>
          ))}
          <div className="nb-notes">
            {(!st || st.notes.length === 0) ? <span className="muted small">{n.noNotes}</span> : [...st.notes].reverse().slice(0, 6).map((x, i) => (
              <div key={i} className={"nb-note " + x.kind}><Icon name={x.kind === "stuck" ? "close" : x.kind === "dl" ? "download" : "check"} />
                <span className="grow">{fill(x.kind === "boot" ? n.noteBoot : x.kind === "dl" ? n.noteDl : n.noteStuck, { ip: x.ip, name: x.name })}</span>
                <span className="muted small">{new Date(x.at * 1000).toLocaleTimeString(t.locale, { timeStyle: "short" })}</span></div>
            ))}
          </div>
        </div>
        <div className="card">
          <div className="panel-head wide"><strong className="grow">{n.log}</strong>
            <button className="btn ghost small-btn" onClick={() => navigator.clipboard?.writeText((st?.log ?? []).join("\n")).catch(() => {})}><Icon name="copy" /> {n.copyLog}</button></div>
          <div className="nb-logbar">
            <input className="lib-search" placeholder={n.logSearch} value={logQ} onChange={(e) => setLogQ(e.target.value)} />
            <div className="seg mini">{([["all", n.logAll], ["pc", n.logPc], ["err", n.logErr]] as const).map(([k, l]) => <button key={k} className={logF === k ? "on" : ""} onClick={() => setLogF(k)}>{l}</button>)}</div>
          </div>
          <div className="nb-log" ref={logRef}>
            {(() => {
              const lq = logQ.trim().toLowerCase();
              const rows = (st?.log ?? []).filter((l) => (!lq || l.toLowerCase().includes(lq)) && (logF === "all" || (logF === "pc" ? /^(PC |\d+\.\d+\.\d+\.\d+)/.test(l) : /fail|stuck|error|could not|blocked|wrong|not /i.test(l))));
              return rows.length === 0 ? <span className="muted">{n.logEmpty}</span> : rows.slice(-120).map((l, i) => <div key={i} className={/fail|stuck|error|could not/i.test(l) ? "bad" : ""}>{l}</div>);
            })()}
          </div>
        </div>
        </div>
        <p className="muted small nb-how">{n.how} {n.needs} {platform === "linux" ? n.linuxPw : ""}</p>
      </>}
      {ptab === "menu" && <>
      <div className="card">
        <div className="panel-head wide">
          <div className="grow"><strong>{n.menu}</strong><span className="muted small">{n.menuSub}</span></div>
          {offers.length > 6 && <input className="lib-search" placeholder={n.search} value={q} onChange={(e) => setQ(e.target.value)} />}
        </div>
        <div className="nb-row">
          <div className="grow"><strong>{n.whole}</strong><span className="muted small">{n.wholeSub}</span></div>
          <button className={"switch" + (pr.whole ? " on" : "")} disabled={on} onClick={() => set({ whole: !pr.whole })} aria-pressed={pr.whole}><span /></button>
        </div>
        <p className="muted small nb-hint">{offline() ? n.tmpOn : n.tmpOff}</p>
        {offline() && missing.length > 0 && !on && <div className="choice-row">
          <button className="btn small-btn" disabled={pre !== null} onClick={preload}><Icon name="download" /> {pre !== null ? fill(n.preBusy, { p: Math.round(pre * 100) }) : `${n.pre} (${missing.length})`}</button></div>}
        <NbCatalog catalog={catalog} offers={offers} live={items} pr={pr} set={set} locked={on} q={needle} winOk={platform === "windows" || platform === "linux"} status={status} fmtB={fmtB} srcName={srcName} />
      </div>
      </>}
      {ptab === "pcs" && <div className="card">
        <div className="panel-head wide"><div className="grow"><strong>{n.clients}</strong><span className="muted small">{n.pcsSub}</span></div></div>
        {(!st?.running || st.clients.length === 0) && <div className="empty with-fy"><Flashy mood="think" size={64} /><span className="muted">{n.noClients}</span></div>}
        {st?.running && st.clients.map((c) => {
          const blocked = st.blocked.includes(c.ip);
          return <div key={c.ip} className={"nb-pc" + (blocked ? " blocked" : "")}>
            <span className="nb-pcicon"><Icon name="monitor" /><span className={"nb-dot sm" + (blocked ? "" : c.ago < 60 ? " on" : "")} /></span>
            <div className="grow">
              <input className="nb-nick" placeholder={n.nickPh} value={names[c.ip] ?? ""} onChange={(e) => setName(c.ip, e.target.value)} />
              <span className="muted small">{c.ip} · {blocked ? n.isBlocked : c.name ? `${c.name}${c.file ? ` · ${c.file}` : ""}` : n.cMenu}</span>
            </div>
            <Select className="nb-fixed" title={n.fixedTip} value={pr.autos[c.ip] ?? ""} onChange={(v) => { const a = { ...pr.autos }; if (v) a[c.ip] = v; else delete a[c.ip]; set({ autos: a }); }}>
              <option value="">{n.fixed}: {n.fixedNone}</option>
              {st.items.map((x) => <option key={x.key} value={x.key}>{x.name}</option>)}</Select>
            <Select className="nb-fixed" title={n.mStyleTip} value={pr.styles?.[c.ip] ?? ""} onChange={(v) => { const a = { ...(pr.styles ?? {}) }; if (v) a[c.ip] = v; else delete a[c.ip]; set({ styles: a }); }}>
              <option value="">{n.mStyle}: {n.mAuto}</option><option value="gfx">{n.mStyle}: {n.mGfx}</option><option value="text">{n.mStyle}: {n.mText}</option></Select>
            <span className="small">{fmtB(c.bytes)}</span>
            <span className="muted small">{c.ago < 60 ? n.cActive : fill(n.cIdle, { m: Math.floor(c.ago / 60) })}</span>
            <button className={"btn small-btn " + (blocked ? "" : "ghost")} onClick={() => api.nbBlock(c.ip, !blocked)}><Icon name={blocked ? "check" : "lock"} /> {blocked ? n.unblock : n.block}</button>
          </div>;
        })}
      </div>}
      {ptab === "ctl" && <NbControl st={st} pr={pr} set={set} nic={nic} port={pr.port} fmtB={fmtB} names={names} setNames={(x) => { setNames(x); try { localStorage.setItem("flashr-nb-names", JSON.stringify(x)); } catch { /* */ } }} />}
      {ptab === "sticks" && <NbSticks />}
      {ptab === "stats" && <NbStats names={names} />}
      {ptab === "set" && <>
      <div className="card">
        <div className="panel-head wide"><strong className="grow">{n.settings}</strong>{on && <span className="muted small">{n.locked}</span>}</div>
        <div className="nb-form">
          <label>{n.nic}<Select value={nic?.name ?? ""} disabled={on} onChange={(v) => set({ nic: v })}>
            {nics.map((x) => <option key={x.name} value={x.name}>{x.name} · {nicIp(x)}</option>)}</Select></label>
          <label>{n.port}<input type="number" min={1} max={65535} value={pr.port} disabled={on} onChange={(e) => set({ port: Math.max(1, Math.min(65535, Number(e.target.value) || 8080)) })} /></label>
          <label>{n.stick}<Select value={pr.disk ?? ""} disabled={on} onChange={(v) => set({ disk: v || null })}>
            <option value="">{n.none}</option>{sticks.map((d) => <option key={d.id} value={d.id}>{d.name}</option>)}</Select></label>
          <label>{n.dflt}<Select value={pr.def ? String(pr.timeout) : "x"} disabled={on || !pr.def} onChange={(v) => set({ timeout: Number(v) || 0 })}>
            {!pr.def && <option value="x">{n.defNone}</option>}
            {[0, 5, 10, 30, 60].map((s) => <option key={s} value={s}>{s === 0 ? "—" : fill(n.defAfter, { s })}</option>)}</Select></label>
          <label className="wide">{n.macs}<textarea rows={2} placeholder={n.macsPh} value={pr.macs} disabled={on} onChange={(e) => set({ macs: e.target.value })} /></label>
          <div className="nb-row wide">
            <div className="grow"><strong>{n.fw}</strong><span className="muted small">{n.fwSub}</span></div>
            <button className={"switch" + (pr.fw ? " on" : "")} disabled={on} onClick={() => set({ fw: !pr.fw })} aria-pressed={pr.fw}><span /></button>
          </div>
        </div>
      </div>
      </>}
    </div>
  );
}

/** Alleen in de demo: het scherm van de andere pc. Precies het echte tegelmenu (zelfde thema als de stick). */
function DemoPcScreen({ st, pr, catalog }: { st: api.NbState; pr: NbPrefs; catalog: Catalog }) {
  const ME = "192.168.1.63";
  const [view, setView] = useState<string[]>([]);
  const [sel, setSel] = useState(0);
  const [picked, setPicked] = useState<number | null>(null);
  const [ask, setAsk] = useState<number | null>(null);
  const [code, setCode] = useState(""); const [bad, setBad] = useState(false);
  const [count, setCount] = useState<number | null>(null);
  const FT: [string, string, string][] = [["Windows", "Windows", "folder-windows"], ["Linux", "Linux", "folder-linux"], ["Server", "Server & NAS", "folder-server"], ["Tools", "Tools & rescue", "folder-tools"], ["Own", "My own ISOs", "folder-own"]];
  const cat = (i: api.NbItem) => catalog.items.find((x) => x.id === i.key);
  const iconOf = (i: api.NbItem) => i.key.startsWith("win:") ? i.key.split(":")[1] : bootIcon(i.key) ? i.key : i.folder === "Windows" ? "win11" : "flashr-own";
  const idx = (k: string) => st.items.findIndex((x) => x.key === k);
  const auto = pr.autos[ME] ? idx(pr.autos[ME]) : -1;
  const favs = pr.favs.map(idx).filter((i) => i >= 0 && i !== auto);
  const label = (i: api.NbItem) => i.status === "missing" ? `${i.name}  (downloads first, ${i.size < 107_374_182 ? `${Math.max(1, Math.round(i.size / 1_048_576))} MB` : `${(i.size / 1_073_741_824).toFixed(1)} GB`})` : i.status === "down" ? `${i.name}  (downloading ${Math.round(i.pct * 100)}%)` : i.name;
  type E = BootEntry & { go: () => void };
  const item = (k: number): E => ({ label: label(st.items[k]) + (k === auto && count !== null ? "" : ""), icon: iconOf(st.items[k]), go: () => go(k) });
  let entries: E[] = [];
  const cur = view[view.length - 1];
  if (!cur) {
    if (pr.banner.trim()) entries.push({ label: pr.banner.trim(), icon: "flashr-own", dim: true, go: () => {} });
    if (auto >= 0) entries.push(item(auto));
    favs.forEach((k) => entries.push(item(k)));
    for (const [f, t, ic] of FT) { const n = st.items.filter((i) => i.folder === f).length; if (n) entries.push({ label: `${t}  (${n})`, icon: ic, go: () => open(f) }); }
    entries.push({ label: "Start this PC from its own disk", icon: "vtoyret", go: () => {} }, { label: "Restart this PC", icon: "vtoyret", go: () => {} });
  } else if (cur.startsWith("fam:")) {
    const fam = cur.slice(4);
    st.items.forEach((i, k) => { if (cat(i)?.family === fam && i.folder === view[0]) entries.push(item(k)); });
  } else {
    const done = new Set<string>();
    st.items.forEach((i, k) => {
      if (i.folder !== cur) return;
      const fam = cat(i)?.family; const n = fam ? st.items.filter((x) => x.folder === cur && cat(x)?.family === fam).length : 1;
      if (fam && n > 1) { if (done.has(fam)) return; done.add(fam); entries.push({ label: `${fam}  (${n})`, icon: iconOf(i), go: () => open("fam:" + fam) }); }
      else entries.push(item(k));
    });
  }
  const startSel = pr.banner.trim() && !cur ? 1 : 0;
  function open(v: string) { setView((x) => [...x, v]); setSel(0); }
  const back = () => { if (ask !== null) { setAsk(null); return; } if (picked !== null) { setPicked(null); setView([]); setSel(startSel); return; } setView((x) => x.slice(0, -1)); setSel(0); };
  useEffect(() => { if (auto < 0 || picked !== null || pr.paused) { setCount(null); return; } setSel(startSel); setCount(5); }, [auto, picked, pr.paused]);
  useEffect(() => { if (count === null) return; if (count <= 0) { go(auto, true); setCount(null); return; } const id = setTimeout(() => setCount((c) => (c === null ? null : c - 1)), 1000); return () => clearTimeout(id); }, [count]);
  function go(k: number, skipPin = false) { setCount(null); if (pr.pin && !skipPin) { setAsk(k); setCode(""); setBad(false); return; } setAsk(null); setPicked(k); api.nbDemoPick(k); }
  const it = picked !== null ? st.items[picked] : null;
  let overlay: React.ReactNode = null;
  if (pr.paused && picked === null) overlay = <><div>FlashrNet is paused by the admin.</div><div className="muted">This PC starts from its own disk in 10 seconds.</div></>;
  else if (ask !== null) overlay = <><div><b>Enter the access code</b></div><div className="muted">To start {st.items[ask]?.name}</div>
    <form onSubmit={(e) => { e.preventDefault(); if (code === pr.pin) go(ask, true); else { setBad(true); setCode(""); } }} style={{ display: "flex", gap: 14 }}>
      <input autoFocus type="password" value={code} onChange={(e) => setCode(e.target.value)} placeholder="Code" onKeyDown={(e) => e.stopPropagation()} /><button className="go">Enter</button></form>
    {bad && <div className="bad">Wrong access code.</div>}<button className="back" onClick={back}>‹ Back</button></>;
  else if (it) {
    const c2 = st.clients.find((c) => c.ip === ME); const pc = c2 ? Math.min(100, Math.round(c2.bytes / Math.max(1, it.size) * 100)) : 0;
    overlay = <>
      {it.status === "down" && <><div>The Flashr server is downloading {it.name}: {Math.round(it.pct * 100)}%</div><div className="bar"><i style={{ width: `${it.pct * 100}%` }} /></div><div className="muted">(Ctrl+C = back to the menu)</div></>}
      {it.status === "checking" && <div>The Flashr server is checking {it.name}...</div>}
      {!["down", "checking", "missing"].includes(it.status) && <>
        <div>Starting {it.name}...</div><div className="muted">kernel ... ok · initrd ... ok</div>
        {c2 && c2.bytes > 0 && <><div>Loading over the network: {pc}%</div><div className="bar"><i style={{ width: `${pc}%` }} /></div></>}
        {c2 && c2.bytes >= it.size && <div className="ok">{it.name} is running on this PC.</div>}
      </>}
      <button className="back" onClick={back}>‹ Back to the menu</button></>;
  }
  return (
    <div className="card demo-pc">
      <div className="panel-head wide"><div className="grow"><strong>Demo · screen of the other PC ({ME})</strong><span className="muted small">The real Flashr boot menu, as that PC gets it over the network. Click, or click in it and use the arrow keys, Enter and Esc.</span></div>
        {(view.length > 0 || picked !== null || ask !== null) && <button className="btn ghost small-btn" onClick={back}>‹ Esc</button>}</div>
      <BootScreen kind="net" chip="FlashrNet" entries={entries} sel={Math.min(sel, Math.max(0, entries.length - 1))} onSel={setSel} onEnter={(i) => entries[i]?.go()} onBack={view.length || picked !== null || ask !== null ? back : undefined}
        tip="Arrow keys: choose    Enter: start    Esc: back" countdown={!cur ? count : null} overlay={overlay} />
    </div>
  );
}

/** Beheer: pauze, bericht, toegangscode, automatisch stoppen, servercheck, uitleg en instellingen bewaren. */
function NbControl(p: { st: api.NbState | null; pr: NbPrefs; set: (x: Partial<NbPrefs>) => void; nic?: api.NbIface; port: number; fmtB: (b: number) => string; names: Record<string, string>; setNames: (x: Record<string, string>) => void }) {
  const t = useT(); const n = t.nb; const { st, pr, set } = p;
  const [h, setH] = useState<api.NbHealth | null>(null);
  const [copied, setCopied] = useState(false);
  const [msg, setMsg] = useState<string | null>(null);
  const check = () => api.nbHealth(p.port).then(setH).catch(() => setH(null));
  useEffect(() => { check(); }, [p.port, st?.running]);
  const ready = st?.items.filter((i) => ["linux", "try", "windows", "sanboot"].includes(i.status)).length ?? 0;
  const failed = st?.items.filter((i) => i.status === "failed").length ?? 0;
  const ip = st?.running ? st.ip : p.nic?.direct ? "10.42.0.1" : p.nic?.ip ?? "";
  const checks: [boolean, string][] = [
    [!!st?.running, st?.running ? n.hRun : n.hRunNo],
    [!!p.nic, p.nic ? p.nic.direct ? `${p.nic.name}: ${t.nb.dNic}` : fill(n.hNic, { nic: p.nic.name, ip: p.nic.ip }) : t.nb.noNic],
    [!!h?.portFree, fill(h?.portFree ? n.hPort : n.hPortNo, { p: p.port })],
    [(h?.free ?? 0) > 10 * 1_073_741_824, fill((h?.free ?? 0) > 10 * 1_073_741_824 ? n.hSpace : n.hSpaceLow, { s: h?.free != null ? p.fmtB(h.free) : "?" })],
    [pr.fw, pr.fw ? n.hFw : n.hFwNo],
    [ready > 0, ready > 0 ? fill(n.hItems, { n: ready }) : n.hItemsNo],
    [(st?.requests ?? 0) > 0, (st?.requests ?? 0) > 0 ? n.hReq : n.hReqNo],
  ];
  if (failed) checks.push([false, fill(n.hFail, { n: failed })]);
  const okN = checks.filter((c) => c[0]).length;
  const how = fill(n.howText, { ip }) + (pr.pin ? fill(n.howCode, { pin: pr.pin }) : "");
  const exportCfg = async () => {
    const data = JSON.stringify({ flashrNetboot: 1, prefs: pr, names: p.names }, null, 2);
    try { const path = await api.saveReport("flashr-netboot-settings", data); setMsg(fill(t.nb.exported, { p: path })); } catch (e) { setMsg(String(e)); }
  };
  const importCfg = (f: File | undefined) => { if (!f) return; f.text().then((x) => {
    try { const j = JSON.parse(x); if (!j.flashrNetboot || !j.prefs) throw 0; set({ ...NB_DEF, ...j.prefs }); if (j.names) p.setNames(j.names); setMsg(n.impDone); } catch { setMsg(n.impBad); }
  }); };
  const stopOpts = [0, 30, 60, 120, 240, 480];
  return <>
    <div className="nb-grid">
      <div className="card">
        <div className="panel-head wide"><div className="grow"><strong>{n.tCtl}</strong><span className="muted small">{n.ctlSub}</span></div></div>
        <div className="nb-row"><div className="grow"><strong>{n.pause}</strong><span className="muted small">{n.pauseSub}</span></div>
          <button className={"switch" + (pr.paused ? " on" : "")} aria-pressed={pr.paused} onClick={() => set({ paused: !pr.paused })}><span /></button></div>
        <label className="nb-field">{n.banner}<input maxLength={80} placeholder={n.bannerPh} value={pr.banner} onChange={(e) => set({ banner: e.target.value })} /></label>
        <div className="nb-field">{t.bsTitle}<LookPicker value={(pr.look ?? "light") as api.BootStyle} set={(b) => set({ look: b })} /></div>
        <label className="nb-field">{n.pinT}<span className="muted small">{n.pinSub}</span><input maxLength={12} placeholder={n.pinPh} value={pr.pin} onChange={(e) => set({ pin: e.target.value.replace(/[^a-zA-Z0-9]/g, "") })} /></label>
        <label className="nb-field">{n.autoT}<span className="muted small">{n.autoSub}</span>
          <Select value={pr.stopAfter} onChange={(v) => { const m = Number(v); set({ stopAfter: m }); if (st?.running) api.nbStopAfter(m); }}>
            {stopOpts.map((m) => <option key={m} value={m}>{m === 0 ? n.autoOff : m < 60 ? fill(n.mins, { m }) : fill(n.hours, { h: m / 60 })}</option>)}</Select>
          {st?.running && st.stopAt > 0 && <span className="muted small">{fill(n.autoAt, { t: new Date(st.stopAt * 1000).toLocaleTimeString(t.locale, { timeStyle: "short" }) })}</span>}</label>
      </div>
      <div className="card">
        <div className="panel-head wide"><div className="grow"><strong>{n.health}</strong><span className="muted small">{n.healthSub}</span></div>
          <span className={"nb-score" + (okN === checks.length ? " ok" : okN >= checks.length - 2 ? " mid" : " low")}>{fill(n.score, { n: okN, m: checks.length })}</span></div>
        <div className="nb-health">{checks.map(([ok, l], i) => <div key={i} className={ok ? "ok" : "warn"}><Icon name={ok ? "check" : "close"} /><span>{l}</span></div>)}</div>
        <div className="choice-row"><button className="btn ghost small-btn" onClick={check}><Icon name="refresh" /> {n.recheck}</button></div>
      </div>
    </div>
    <div className="nb-grid">
      <div className="card">
        <div className="panel-head wide"><div className="grow"><strong>{n.share}</strong><span className="muted small">{n.shareSub}</span></div>
          <button className="btn small-btn" onClick={() => { navigator.clipboard?.writeText(how).catch(() => {}); setCopied(true); setTimeout(() => setCopied(false), 1500); }}><Icon name={copied ? "check" : "copy"} /> {copied ? n.copied : n.copyHow}</button></div>
        <pre className="nb-howto">{how}</pre>
      </div>
      <div className="card">
        <div className="panel-head wide"><div className="grow"><strong>{n.backup}</strong><span className="muted small">{n.backupSub}</span></div></div>
        <div className="choice-row">
          <button className="btn small-btn" onClick={exportCfg}><Icon name="download" /> {n.exp}</button>
          <label className="btn small-btn ghost"><Icon name="plus" /> {n.imp}<input type="file" accept=".txt,.json" hidden onChange={(e) => importCfg(e.target.files?.[0])} /></label>
        </div>
        {msg && <p className="muted small">{msg}</p>}
      </div>
    </div>
  </>;
}

function NbStats({ names }: { names: Record<string, string> }) {
  const t = useT(); const n = t.nb;
  const [list, setList] = useState<api.NbSession[]>([]);
  const [sure, setSure] = useState(false);
  const [saved, setSaved] = useState<string | null>(null);
  useEffect(() => { const f = () => api.nbStats().then(setList); f(); const id = setInterval(f, 5000); return () => clearInterval(id); }, []);
  useEffect(() => { if (!sure) return; const id = setTimeout(() => setSure(false), 4000); return () => clearTimeout(id); }, [sure]);
  const dur = (s: number) => s >= 60 ? `${Math.floor(s / 60)}m ${String(s % 60).padStart(2, "0")}s` : `${s}s`;
  const res: Record<string, [string, string]> = { started: [n.rStarted, "ok"], stuck: [n.rStuck, "bad"], stopped: [n.rStopped, "muted"] };
  return (
    <div className="card">
      <div className="panel-head wide"><div className="grow"><strong>{n.stats}</strong><span className="muted small">{n.statsSub}</span></div></div>
      {list.length === 0 ? <p className="muted small">{n.noStats}</p> : <div className="nb-stats-tbl">
        <div className="nb-tr head"><span>{n.sWhen}</span><span>{n.sPc}</span><span>{n.sSys}</span><span>{n.sTime}</span><span>{n.sRes}</span></div>
        {list.slice(0, 50).map((x, i) => (
          <div key={i} className="nb-tr">
            <span>{new Date(x.start * 1000).toLocaleString(t.locale, { dateStyle: "short", timeStyle: "short" })}</span>
            <span title={x.ip}>{names[x.ip] || x.ip}</span><span title={x.name}>{x.name}</span><span>{x.result === "started" ? dur(x.secs) : "—"}</span>
            <span><span className={"nb-chip " + (res[x.result]?.[1] ?? "muted")}>{res[x.result]?.[0] ?? x.result}</span></span>
          </div>
        ))}
      </div>}
      <div className="choice-row">
        <button className="btn small-btn" disabled={!list.length} onClick={async () => setSaved(await api.nbStatsExport())}><Icon name="download" /> {n.export}</button>
        {list.length > 0 && <button className={"btn small-btn" + (sure ? " danger" : " ghost")} onClick={async () => { if (sure) { await api.nbStatsClear(); setList([]); setSure(false); } else setSure(true); }}>{sure ? n.clearSure : n.clear}</button>}
      </div>
      {saved && <p className="muted small">{fill(n.exported, { p: saved })}</p>}
    </div>
  );
}

/* FlashrNet-menu in dezelfde opzet als de catalogus: tabbladen, één tegel per distro, versies en talen in de tegel. */
function NbCatalog(p: { catalog: Catalog; offers: api.NbOffer[]; live: api.NbItem[] | null; pr: NbPrefs; set: (x: Partial<NbPrefs>) => void; locked: boolean; q: string; winOk: boolean;
  status: (i: api.NbItem | null, o?: api.NbOffer) => React.ReactNode; fmtB: (b: number) => string; srcName: Record<string, string> }) {
  const t = useT(); const n = t.nb;
  const [tab, setTab] = useState("all");
  const [open, setOpen] = useState<string | null>(null);
  const [langs, setLangs] = useState<Record<string, string[]>>({});
  const TABS: [string, string][] = [["all", n.all], ["Linux", t.grp.Desktop ?? "Desktop"], ["Server", "Server & NAS"], ["Windows", "Windows"], ["Tools", t.grp.Tools ?? "Tools"], ["Own", t.libGroups.own]];
  const itemOf = (o: api.NbOffer) => p.catalog.items.find((i) => i.id === o.key);
  const winItem = (prod: string) => p.catalog.items.find((i) => i.id === prod);
  // Tegels: per familie (catalogus), Windows per versie, eigen bestanden los
  type Tile = { key: string; title: string; icon: Item; folder: string; offers: api.NbOffer[]; win?: "win10" | "win11" };
  const tiles: Tile[] = [];
  if (p.winOk) for (const prod of ["win11", "win10"] as const) {
    const it = winItem(prod);
    if (it) tiles.push({ key: prod, title: it.name, icon: it, folder: "Windows", win: prod, offers: p.offers.filter((o) => o.key.startsWith(`win:${prod}:`)) });
  }
  for (const o of p.offers) {
    if (o.key.startsWith("win:")) continue;
    const it = itemOf(o);
    const fk = it?.family ? "fam:" + it.family : o.key;
    const tl = tiles.find((x) => x.key === fk);
    if (tl) { tl.offers.push(o); continue; }
    const folder = !it && o.folder !== "Windows" ? "Own" : o.folder;
    tiles.push({ key: fk, title: it?.family ?? o.name, icon: it ? { ...it, name: it.family ?? it.name } : ({ id: o.key, name: o.name, color: o.folder === "Windows" ? "#0078D4" : undefined } as Item), folder, offers: [o] });
  }
  const shown = tiles.filter((x) => (tab === "all" || x.folder === tab) && (!p.q || x.title.toLowerCase().includes(p.q) || x.offers.some((o) => o.name.toLowerCase().includes(p.q))));
  const visible = (o: api.NbOffer) => !p.pr.hidden.includes(o.key);
  const setVis = (keys: string[], v: boolean) => p.set({ hidden: v ? p.pr.hidden.filter((k) => !keys.includes(k)) : [...new Set([...p.pr.hidden, ...keys])] });
  const liveOf = (o: api.NbOffer) => p.live ? p.live.find((i) => i.name === o.name) ?? null : null;
  const loadLangs = (prod: string) => { if (!langs[prod]) api.winLanguages(prod).then((r) => setLangs((x) => ({ ...x, [prod]: r.langs.map((l) => l.language) }))).catch(() => setLangs((x) => ({ ...x, [prod]: [] }))); };
  const cur = shown.find((x) => x.key === open);
  return <>
    <div className="seg nb-tabs">{TABS.map(([k, l]) => { const c = tiles.filter((x) => k === "all" || x.folder === k).length; return c || k === "all" ? <button key={k} className={tab === k ? "on" : ""} onClick={() => setTab(k)}>{l} <em>{c}</em></button> : null; })}</div>
    {!p.winOk && (tab === "all" || tab === "Windows") && <p className="muted small">{n.winOnly}</p>}
    <div className="nb-tiles">
      {shown.map((x) => {
        const vis = x.offers.filter(visible).length; const ready = x.offers.filter((o) => o.present).length;
        return <button key={x.key} className={"nb-tile" + (open === x.key ? " open" : "") + (vis ? "" : " off")} onClick={() => { setOpen(open === x.key ? null : x.key); if (x.win) loadLangs(x.win); }}>
          <AppIcon item={x.icon} size={40} />
          <span className="grow"><strong>{x.title}</strong><span className="muted small">{x.win ? x.offers.length === 1 ? n.lang1 : fill(n.langs, { n: x.offers.length }) : x.offers.length > 1 ? fill(t.famCount, { n: x.offers.length }) : p.srcName[x.offers[0]?.source] ?? ""}{ready ? ` · ${ready} ${n.ready}` : ""}</span></span>
          <span className={"nb-dot sm" + (vis ? " on" : "")} title={vis ? n.inMenu : n.notInMenu} />
        </button>;
      })}
      {!p.winOk && (tab === "all" || tab === "Windows") && !p.q && (["win11", "win10"] as const).map((prod) => { const it = winItem(prod); return it ? <div key={prod} className="nb-tile off" title={n.winOnly} aria-disabled="true">
        <AppIcon item={it} size={40} />
        <span className="grow"><strong>{it.name}</strong><span className="muted small">{n.winOnly}</span></span>
      </div> : null; })}
    </div>
    {cur && <Overlay><div className="sheet-back center" onClick={() => setOpen(null)}><div className="dialog nb-dlg" onClick={(e) => e.stopPropagation()}>
      <div className="dialog-head"><AppIcon item={cur.icon} size={48} /><div className="grow"><h2>{cur.title}</h2><span className="muted small">{cur.win ? cur.offers.length === 1 ? n.lang1 : fill(n.langs, { n: cur.offers.length }) : cur.offers.length > 1 ? fill(t.famCount, { n: cur.offers.length }) : p.srcName[cur.offers[0]?.source] ?? ""}</span></div>
        <button className="round-btn" onClick={() => setOpen(null)}><Icon name="close" /></button></div>
      <div className="nb-dlg-body">
      {cur.offers.map((o) => {
        const vis = visible(o);
        return <div key={o.key} className={"mini-row full nb-item" + (vis ? "" : " off")}>
          <input type="checkbox" checked={vis} disabled={p.locked} onChange={() => setVis([o.key], !vis)} />
          <div className="grow"><span>{o.name}</span><span className="muted small">{p.srcName[o.source] ?? o.source} · {p.fmtB(o.size)}</span></div>
          {p.status(liveOf(o), o)}
          <button className={"nb-def" + (p.pr.def === o.key ? " on" : "")} title={n.defTip} disabled={p.locked || !vis} onClick={() => p.set({ def: p.pr.def === o.key ? null : o.key })}>{p.pr.def === o.key ? <><Icon name="star" /> {n.isDef}</> : n.setDef}</button>
          <button className={"nb-def" + (p.pr.favs.includes(o.key) ? " on" : "")} title={n.onTopTip} disabled={!vis} onClick={() => p.set({ favs: p.pr.favs.includes(o.key) ? p.pr.favs.filter((k) => k !== o.key) : [...p.pr.favs, o.key] })}><Icon name="plus" /> {n.onTop}</button>
          {cur.win && <button className="round-btn" title={t.removeIt} disabled={p.locked} onClick={() => p.set({ win: p.pr.win.filter((w) => `win:${w.product}:${w.lang}` !== o.key) })}><Icon name="close" /></button>}
        </div>;
      })}
      {cur.win && <div className="nb-row">
        <span className="grow muted small">{n.winNote}</span>
        <Select add disabled={p.locked || !langs[cur.win]} value="" onChange={(l) => { if (l && cur.win) p.set({ win: [...p.pr.win, { product: cur.win, lang: l }] }); }}>
          <option value="">{langs[cur.win] ? n.addLang : t.winLoading}</option>
          {(langs[cur.win] ?? []).filter((l) => !p.pr.win.some((w) => w.product === cur.win && w.lang === l)).map((l) => <option key={l} value={l}>{l}</option>)}
        </Select>
      </div>}
      </div>
      <div className="dialog-actions">
        {cur.offers.length > 0 && <button className="btn" disabled={p.locked} onClick={() => setVis(cur.offers.map((o) => o.key), !cur.offers.every(visible))}>{cur.offers.every(visible) ? n.hideAll : n.showAll}</button>}
        <button className="btn primary" onClick={() => setOpen(null)}>{n.done}</button></div>
    </div></div></Overlay>}
  </>;
}

/** Snelheidsgrafiek (laatste minuut). */
function Spark({ data }: { data: number[] }) {
  const w = 600, h = 70; const max = Math.max(1, ...data);
  const pts = data.map((v, i) => `${(i / 59) * w},${h - 4 - (v / max) * (h - 10)}`).join(" ");
  return <svg className="nb-spark" viewBox={`0 0 ${w} ${h}`} preserveAspectRatio="none">
    {[0.33, 0.66].map((f) => <line key={f} x1="0" x2={w} y1={h * f} y2={h * f} />)}
    {data.length > 1 && <polyline points={pts} />}
  </svg>;
}

/** Levende netwerkkaart: de server in het midden, pc's eromheen, puntjes lopen over de lijn als er data gaat. */
function NetMap({ st, names }: { st: api.NbState | null; names: Record<string, string> }) {
  const t = useT();
  const W = 340, H = 170, cx = W / 2, cy = H / 2;
  const list = st?.running ? st.clients.slice(0, 8) : [];
  const pos = (i: number, k: number) => { const a = (-Math.PI / 2) + (i / Math.max(1, k)) * Math.PI * 2 + (k === 1 ? Math.PI / 2 : 0); return [cx + Math.cos(a) * 125, cy + Math.sin(a) * 58]; };
  return <svg className={"nb-map" + (st?.running ? " live" : "")} viewBox={`0 0 ${W} ${H}`}>
    {st?.running && list.length === 0 && <><circle className="nb-ping" cx={cx} cy={cy} r="30" /><circle className="nb-ping d2" cx={cx} cy={cy} r="30" /></>}
    {list.map((c, i) => {
      const [x, y] = pos(i, list.length); const busy = c.ago < 5 && c.file !== ""; const blocked = st!.blocked.includes(c.ip);
      return <g key={c.ip}>
        <line className="nb-wire" x1={cx} y1={cy} x2={x} y2={y} />
        {busy && !blocked && <line className="nb-flow" x1={cx} y1={cy} x2={x} y2={y} />}
        <g transform={`translate(${x - 17},${y - 14})`} className={"nb-node" + (blocked ? " blocked" : c.ago < 60 ? " on" : "")}>
          <rect width="34" height="24" rx="5" /><rect x="12" y="25" width="10" height="3" rx="1.5" className="foot" />
          <text x="17" y="16">{blocked ? "×" : busy ? "↓" : "✓"}</text>
        </g>
        <text className="nb-label" x={x} y={y + (y > cy ? 28 : -20)}>{names[c.ip] || c.ip}</text>
      </g>;
    })}
    <g transform={`translate(${cx - 32},${cy - 24})`} className="nb-server">
      <rect width="64" height="48" rx="14" /><image href={mark} x="17" y="9" width="30" height="30" />
    </g>
    {!st?.running && <text className="nb-label" x={cx} y={cy + 40}>{t.nb.stopped}</text>}
  </svg>;
}
