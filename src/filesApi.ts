/** Verkenner en back-up. In de demo een verzonnen pc, in de app de echte bestanden (files.rs). */
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { isDemo, pickSave } from "./api";

export type Kind = "dir" | "image" | "media" | "doc" | "boot" | "other";
export type Entry = { name: string; path: string; dir: boolean; size: number; date: number; kind: Kind; count?: number | null };
export type Place = { id: string; name: string; path: string };
export type Places = { pc: string; places: Place[]; drives: Place[] };
export type Info = { files: number; bytes: number; image: number; media: number; doc: number; boot: number; date: number };
export type Ready = { layout: string; made: number; from: Record<string, string>; path: string; /** wachtwoord op de map: ontgrendeld of op slot */ lock?: "open" | "shut" | null; /** versleutelen werd onderbroken */ half?: boolean };
export type Pick = { from: string; to: string[]; name?: string };
export type Copied = { copied: number; same: number; bytes: number; failed: string[]; folder: string };
export type Step = { step: "copy" | "check"; progress: number; name: string };

/** Ligt `p` in de map `dir`? (Windows en Linux) */
export const under = (p: string, dir: string) => p.length > dir.length && p.startsWith(dir) && (/[\\/]$/.test(dir) || /[\\/]/.test(p[dir.length]));

export const places = (): Promise<Places> => isDemo ? demo().then((d) => d.places()) : invoke("fs_places");
export const list = (path: string): Promise<Entry[]> => isDemo ? demo().then((d) => d.list(path)) : invoke("fs_list", { path });
export const info = (path: string): Promise<Info> => isDemo ? demo().then((d) => d.info(path)) : invoke("fs_info", { path });
export const text = (path: string): Promise<string> => isDemo ? demo().then((d) => d.text(path)) : invoke("fs_text", { path });
export const open = (path: string): Promise<void> => isDemo ? Promise.resolve() : invoke("fs_open", { path });

/** Verkleinde foto's; de laatste 200 blijven klaarstaan. */
const pics = new Map<string, Promise<string>>();
export function image(path: string, max: number, date = 0): Promise<string> {
  if (isDemo) return demo().then((d) => d.image(path));
  const key = `${max}|${date}|${path}`;
  let p = pics.get(key);
  if (!p) {
    p = invoke<ArrayBuffer>("fs_image", { path, max }).then((b) => URL.createObjectURL(new Blob([b], { type: "image/jpeg" })));
    p.catch(() => {});
    pics.set(key, p);
    if (pics.size > 200) { const [k, old] = pics.entries().next().value!; pics.delete(k); old.then(URL.revokeObjectURL, () => {}); }
  }
  return p;
}

export const state = (diskId: string): Promise<Ready | null> => isDemo ? demo().then((d) => d.state(diskId)) : invoke("backup_state", { diskId });
export const setup = (diskId: string, layout: string, dirs: string[][]): Promise<void> => isDemo ? demo().then((d) => d.setup(diskId, layout, dirs)) : invoke("backup_setup", { diskId, layout, dirs });
export const mkdir = (diskId: string, at: string[], name: string): Promise<void> => isDemo ? demo().then((d) => d.mkdir(diskId, at, name)) : invoke("backup_mkdir", { diskId, at, name });
export const rename = (diskId: string, at: string[], name: string): Promise<void> => isDemo ? demo().then((d) => d.rename(diskId, at, name)) : invoke("backup_rename", { diskId, at, name });
export const move = (diskId: string, items: string[][], to: string[]): Promise<void> => isDemo ? demo().then((d) => d.move(diskId, items, to)) : invoke("backup_move", { diskId, items, to });
export const remove = (diskId: string, items: string[][]): Promise<void> => isDemo ? demo().then((d) => d.remove(diskId, items)) : invoke("backup_delete", { diskId, items });

/** Na op slot of van slot opnieuw ophalen: niets van een vergrendelde stick in beeld houden. */
const forget = <T,>(x: T): T => { pics.forEach((p) => p.then(URL.revokeObjectURL, () => {})); pics.clear(); return x; };
/** Maakt de sleutels en geeft de herstelsleutel terug. Er is dan nog niets versleuteld. */
/** Zelfde tekst als WRONG in lock.rs. */
export const WRONG = "That password is not right.";
export const lockKey = (diskId: string, password: string): Promise<string> => isDemo ? demo().then((d) => d.lockKey(diskId, password)) : invoke("backup_lock_key", { diskId, password });
/** Alles versleutelen (on) of juist weer gewoon maken. */
export const lockRun = (diskId: string, on: boolean, step: (s: Step) => void, password?: string): Promise<void> => isDemo ? demo().then((d) => d.lockRun(diskId, on, step, password)) : steps(step, () => invoke("backup_lock_run", { diskId, on, password }));
export const unlock = (diskId: string, secret: string, isKey: boolean): Promise<boolean> => isDemo ? demo().then((d) => d.unlock(diskId, secret, isKey)) : invoke<boolean>("backup_unlock", { diskId, secret, isKey }).then(forget);
export const shut = (diskId: string): Promise<void> => isDemo ? demo().then((d) => d.shut(diskId)) : invoke<void>("backup_shut", { diskId }).then(forget);
export const lockPassword = (diskId: string, secret: string, isKey: boolean, password: string): Promise<void> => isDemo ? demo().then((d) => d.lockPassword(diskId, secret, isKey, password)) : invoke("backup_lock_password", { diskId, secret, isKey, password });
/** Herstelsleutel als tekstbestand op het bureaublad. */
export const saveKey = async (diskId: string): Promise<boolean> => { const path = await pickSave("Flashr recovery key.txt", "txt"); if (path && !isDemo) await invoke("backup_lock_save", { diskId, path }); return !!path; };
export const copyText = (s: string): Promise<void> => navigator.clipboard.writeText(s);

async function steps<T>(on: (s: Step) => void, run: () => Promise<T>): Promise<T> {
  const un = await listen<Step>("backup-progress", (e) => on(e.payload));
  try { return await run(); } finally { un(); }
}
export const backup = (diskId: string, items: Pick[], on: (s: Step) => void): Promise<Copied> => isDemo ? demo().then((d) => d.backup(diskId, items, on)) : steps(on, () => invoke("backup_run", { diskId, items }));
export const restore = (diskId: string, items: string[][], name: string, to: string, on: (s: Step) => void): Promise<Copied> => isDemo ? demo().then((d) => d.restore(items, name, to, on)) : steps(on, () => invoke("backup_restore", { diskId, items, name, to }));

const demo = () => import("./filesDemo");
