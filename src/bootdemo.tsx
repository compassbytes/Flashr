/* Klikbare demo van het echte Flashr-bootmenu op de stick (boomweergave met mappen, thema "flashr"). */
import { useState } from "react";
import ReactDOM from "react-dom/client";
import { BootScreen, type BootEntry } from "./BootScreen";
import "./App.css";

type Node = BootEntry & { tip: string; kids?: Node[]; run?: string };
const f = (label: string, icon: string, tip: string): Node => ({ label, icon, tip, run: label });
const sum = (s: string) => `${s} - official download, checked by Flashr`;
const TREE: Node[] = [
  { label: "Windows", icon: "folder-windows", tip: "Windows installers", kids: [
    f("Windows 11 25H2", "win11", sum("Windows 11 installer, straight from Microsoft")), f("Windows 10 22H2", "win10", sum("Windows 10 installer, straight from Microsoft")) ] },
  { label: "Linux", icon: "folder-linux", tip: "Linux desktops - try live or install", kids: [
    f("Ubuntu Desktop 26.04.1 LTS", "ubuntu-desktop", sum("Popular, easy Linux desktop")), f("Linux Mint Cinnamon 22.3", "mint-cinnamon", sum("Friendly desktop that feels familiar to Windows users")),
    f("Fedora Workstation 45", "fedora-workstation", sum("Modern GNOME desktop with the newest software")) ] },
  { label: "Server & NAS", icon: "folder-server", tip: "Server, NAS and homelab systems", kids: [
    f("Proxmox VE 9.3-1", "proxmox-ve", sum("Virtual machines and containers")), f("TrueNAS Community Edition 27.0.0", "truenas", sum("Storage server (NAS)")), f("ZimaOS 1.8.0", "zimaos", sum("Simple home server")) ] },
  { label: "Tools & rescue", icon: "folder-tools", tip: "Repair, backup, disk and wipe tools", kids: [
    f("GParted Live 1.8.1-6", "gparted", sum("Partition editor")), f("Clonezilla Live 3.3.5-7", "clonezilla", sum("Clone and back up disks")),
    f("Rescuezilla 2.6.2", "rescuezilla", sum("Easy backup and restore")), f("SystemRescue 13.03", "systemrescue", sum("Repair kit for Linux and Windows systems")),
    f("Hiren's BootCD PE 2.0.0", "hirens", sum("Windows PE with repair tools")) ] },
  { label: "My own ISOs", icon: "folder-own", tip: "Files you added yourself", kids: [ f("Company image 2026", "flashr-own", "Added by you") ] },
  { label: "Netboot", icon: "netserver", tip: "Start other PCs over the network from this stick", run: "Netboot" },
];
const RET = "Return to previous menu [Esc]";

function App() {
  const [path, setPath] = useState<number[]>([]);
  const [sel, setSel] = useState(0);
  const [run, setRun] = useState<string | null>(null);
  const node = path.reduce<Node[]>((l, i) => l[i].kids ?? [], TREE);
  const inDir = path.length > 0;
  const entries: Node[] = inDir ? [{ label: RET, icon: "vtoyret", tip: "" }, ...node] : node;
  const back = () => { if (run) { setRun(null); return; } if (inDir) { const last = path[path.length - 1]; setPath(path.slice(0, -1)); setSel(last); } };
  const enter = (i: number) => {
    const e = entries[i]; if (!e) return;
    if (inDir && i === 0) { back(); return; }
    const k = inDir ? i - 1 : i;
    if (e.kids) { setPath([...path, k]); setSel(1); return; }
    setRun(e.run ?? e.label);
  };
  const overlay = run ? <><div>Booting {run} ...</div><div className="muted">This is a demo: here the PC would start {run}.</div><button className="back" onClick={() => setRun(null)}>‹ Back to the menu</button></> : null;
  return <div className="bd-page">
    <div className="bd-head"><b>Flashr boot menu</b><span>The real boot menu of a Flashr stick (light style), with folders. Click, or click in it and use the arrow keys, Enter and Esc.</span></div>
    <BootScreen kind="stick" chip={`Flashr ${__APP_VERSION__}`} entries={entries} sel={Math.min(sel, entries.length - 1)} onSel={setSel} onEnter={enter} onBack={inDir || run ? back : undefined}
      tip="F1:Help  F2:Browse  F3:ListView  F4:Localboot  F5:Tools  F6:ExMenu" line={entries[sel]?.tip} overlay={overlay} autoFocus />
  </div>;
}
ReactDOM.createRoot(document.getElementById("root")!).render(<App />);
