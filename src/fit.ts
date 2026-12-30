// Houdt het venster groot genoeg voor de app. Windows geeft bij een ander beheerdersaccount soms de verkeerde
// schaal door: het venster is dan op 100% gemaakt en de inhoud op bijvoorbeeld 150%. En op een klein scherm past het venster niet.
// Op een groot scherm groeit de app mee, zodat tekst en knoppen niet klein in een leeg venster staan. De indeling per maat staat in sizes.css.
import { isDemo } from "./api";

/** Vanaf deze maat groeit de app mee met het venster. */
const BIG_W = 1400, BIG_H = 860;

/** Zoom bij een venster van `have` (in pixels zonder zoom): kleiner als `min` niet past, groter op een groot scherm. */
export const zoomFor = (haveW: number, haveH: number, minW: number, minH: number, grow = false) => {
  const small = Math.min(haveW / minW, haveH / minH), big = Math.min(haveW / BIG_W, haveH / BIG_H);
  // Groeit iets minder hard dan het scherm: er past dan ook meer op
  const z = small < 1 ? small : grow && big > 1 ? big ** .8 : 1;
  return Math.max(.5, Math.min(2, Math.floor(z * 100) / 100));
};

export async function fitWindow(w: number, h: number, minW: number, minH: number, grow = false) {
  if (isDemo) return;
  const { invoke } = await import("@tauri-apps/api/core");
  const pause = (ms: number) => new Promise((r) => setTimeout(r, ms));
  let zoom = 1, busy = false, again = false;

  // Alleen Windows: daar is de schaal van het beeld zelf betrouwbaar, die van het venster niet altijd. Voor Linux: show_main in lib.rs
  if (navigator.userAgent.includes("Windows") && screen.availWidth > 0) {
    const d = devicePixelRatio, fw = Math.min(w, screen.availWidth), fh = Math.min(h, screen.availHeight);
    if (Math.abs(innerWidth - fw) > 8 || Math.abs(innerHeight - fh) > 8) {
      const px = (n: number) => Math.round(n * d);
      await invoke("size_window", { w: px(fw), h: px(fh), minW: px(Math.min(minW, fw)), minH: px(Math.min(minH, fh)) }).catch(() => {});
      await pause(150);
    }
  }

  const fit = async () => {
    if (busy) { again = true; return; }
    busy = true;
    do {
      again = false;
      const z = zoomFor(innerWidth * zoom, innerHeight * zoom, minW, minH, grow);
      if (Math.abs(z - zoom) >= .01 && innerWidth > 0) {
        const before = innerWidth;
        if (await invoke("zoom_window", { zoom: z }).then(() => true, () => false)) {
          // innerWidth telt de zoom mee, maar pas even later
          for (let i = 0; i < 20 && innerWidth === before; i++) await pause(25);
          zoom = z;
        }
      }
    } while (again);
    busy = false;
  };
  let timer = 0;
  addEventListener("resize", () => { clearTimeout(timer); timer = window.setTimeout(fit, 80); });
  await fit();
}
