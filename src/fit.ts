// Houdt het venster groot genoeg voor de app. Windows geeft bij een ander beheerdersaccount soms de verkeerde
// schaal door: het venster is dan op 100% gemaakt en de inhoud op bijvoorbeeld 150%. En op een klein scherm past het venster niet.
import { isDemo } from "./api";

/** Zoom waarbij minstens `min` past in `have` (beide in pixels zonder zoom). Nooit groter dan 1. */
export const zoomFor = (haveW: number, haveH: number, minW: number, minH: number) =>
  Math.max(.5, Math.min(1, Math.floor(Math.min(haveW / minW, haveH / minH) * 100) / 100));

export async function fitWindow(w: number, h: number, minW: number, minH: number) {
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
      const z = zoomFor(innerWidth * zoom, innerHeight * zoom, minW, minH);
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
