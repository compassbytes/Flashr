// Officiële logo's. Systemen: id -> bestand in assets/logos. Programma's: één plaat, op volgorde van de lijst in ready.ts.
// Zonder logo blijven het de beginletters.
import { READY } from "./ready";
import sheet from "./assets/programs.webp";
const files = import.meta.glob("./assets/logos/*.{svg,webp}", { eager: true, query: "?url", import: "default" }) as Record<string, string>;
const LOGOS: Record<string, string> = {
  "clonezilla": "clonezilla",
  "ubcd": "ubcd",
  "systemrescue": "systemrescue",
  "hirens": "hirens",
  "drivers": "drivers",
  "shredos": "shredos",
  "supergrub2": "supergrub2",
  "bootrepair": "bootrepair",
  "ubuntu-desktop": "ubuntu",
  "kubuntu": "kubuntu",
  "xubuntu": "xubuntu",
  "lubuntu": "lubuntu",
  "edubuntu": "edubuntu",
  "ubuntu-mate": "ubuntumate",
  "fedora-workstation": "fedora",
  "fedora-kde": "fedora",
  "fedora-everything": "fedora",
  "fedora-silverblue": "fedora",
  "fedora-kinoite": "fedora",
  "fedora-xfce": "fedora",
  "fedora-cinnamon": "fedora",
  "fedora-lxqt": "fedora",
  "fedora-budgie": "fedora",
  "fedora-cosmic": "fedora",
  "fedora-mate": "fedora",
  "fedora-sway": "fedora",
  "fedora-i3": "fedora",
  "mint-cinnamon": "linuxmint",
  "mint-xfce": "linuxmint",
  "mint-mate": "linuxmint",
  "zorin-core": "zorin-os",
  "debian": "debian",
  "manjaro-kde": "manjaro",
  "manjaro-gnome": "manjaro",
  "manjaro-xfce": "manjaro",
  "arch": "arch-linux",
  "opensuse-tw": "opensuse-tumbleweed",
  "nixos": "nixos",
  "kali-installer": "kali-linux",
  "ubuntu-server": "ubuntu",
  "alpine-standard": "alpine-linux",
  "alpine-extended": "alpine-linux",
  "fedora-server": "fedora",
  "proxmox-ve": "proxmox",
  "truenas": "truenas-scale",
  "zimaos": "zimaos",
  "rocky": "rocky-linux",
  "almalinux": "almalinux",
  "win11": "windows11",
  "win10": "microsoft-windows",
  "win81": "windows8",
  "netbootxyz": "netboot-xyz",
  "mx-xfce": "mxlinux",
  "mx-kde": "mxlinux",
  "mx-fluxbox": "mxlinux",
  "debian-live-gnome": "debian",
  "debian-live-kde": "debian",
  "debian-live-xfce": "debian",
  "debian-live-cinnamon": "debian",
  "lmde": "linuxmint",
  "endeavouros": "endeavouros",
  "opensuse-leap": "opensuse-leap",
  "solus-budgie": "solus",
  "solus-gnome": "solus",
  "solus-plasma": "solus",
  "solus-xfce": "solus",
  "omarchy": "omarchy",
  "void-xfce": "voidlinux",
  "void-base": "voidlinux",
  "cachyos": "cachyos",
  "nobara-desktop": "nobaralinux",
  "nobara-steam-htpc": "nobaralinux",
  "nobara-steam-handheld": "nobaralinux",
  "garuda-dr460nized": "garudalinux",
  "garuda-xfce": "garudalinux",
  "parrot": "parrotsecurity",
  "openmediavault": "openmediavault",
  "opnsense": "opnsense",
  "oracle": "oracle",
  "freebsd": "freebsd",
  "popos-generic": "popos",
  "popos-nvidia": "popos",
  "tails": "tails",
  "kde-neon": "kdeneon",
  "qubes": "qubesos",
  "haiku": "haiku",
  "ubuntu-budgie": "ubuntu-budgie",
  "ubuntustudio": "ubuntustudio",
  "ubuntucinnamon": "ubuntucinnamon",
  "ubuntukylin": "ubuntukylin",
  "linuxlite": "linuxlite",
  "bazzite": "bazzite",
  "win7": "win7",
  "gparted": "gparted",
  "rescuezilla": "rescuezilla",
  "rescatux": "rescatux",
  "foxclone": "foxclone",
  "grml": "grml",
  "hdat2": "hdat2",
  "antix": "antix",
  "bluefin": "bluefin",
  "xcp-ng": "xcp-ng",
  "memtest86plus": "memtest86plus",
  "aurora": "aurora",
  "aurora-nvidia": "aurora",
};
export const logoOf = (id: string): string | undefined => files[`./assets/logos/${LOGOS[id]}.svg`] ?? files[`./assets/logos/${LOGOS[id]}.webp`];

const COLS = 28;
const NONE = new Set(["NAVER.Whale", "Internxt.Drive", "AtomixProductions.VirtualDJ", "FastStone.Viewer", "FarManager.FarManager", "valinet.ExplorerPatcher", "HiBitSoftware.HiBitUninstaller", "MasterPackager.MasterPackager", "LibreHardwareMonitor.LibreHardwareMonitor", "Poly.PlantronicsHub", "Telerik.Fiddler.Classic", "AngusJohnson.ResourceHacker", "BurntSushi.ripgrep.MSVC"]);
const place = new Map(READY.map((r, i) => [r.id, i]));
const rows = Math.ceil(READY.length / COLS);
/** Stukje van de plaat als achtergrond, of niets als er geen logo is. */
export function programLogo(id: string): { backgroundImage: string; backgroundSize: string; backgroundPosition: string } | undefined {
  const i = place.get(id);
  if (i === undefined || NONE.has(id)) return undefined;
  return { backgroundImage: `url("${sheet}")`, backgroundSize: `${COLS * 100}% ${rows * 100}%`, backgroundPosition: `${(i % COLS) / (COLS - 1) * 100}% ${Math.floor(i / COLS) / (rows - 1) * 100}%` };
}

/** Zelfde mapnaam als slug() in winget.rs. */
const slug = (id: string) => id.toLowerCase().replace(/[^a-z0-9]/g, "-").slice(0, 60);
/** Logo's van de gekozen programma's als png, voor het venster op de nieuwe pc. */
export async function programLogos(ids: string[]): Promise<Record<string, string>> {
  const out: Record<string, string> = {};
  try {
    const img = new Image(); img.src = sheet; await img.decode(); const n = img.naturalWidth / COLS;
    const c = document.createElement("canvas"); c.width = c.height = n; const g = c.getContext("2d")!;
    for (const id of ids) { const i = place.get(id); if (i === undefined || NONE.has(id)) continue; g.clearRect(0, 0, n, n); g.drawImage(img, (i % COLS) * n, Math.floor(i / COLS) * n, n, n, 0, 0, n, n); out["logo:" + slug(id)] = c.toDataURL("image/png").split(",")[1]; }
  } catch { /* zonder logo komt de eerste letter */ }
  return out;
}
