/** Flashy throws the programs onto the new PC. The Windows helper (tools/deploy/flashr-deployer.cpp) draws the same throw. */
import { HAND } from "./throwPath";

const TURN = 1.3, GO = 14 / 24, FLY = .5; // seconds per throw, and the part of it where he lets go and how long the program flies
const spot = (u: number) => { const f = u * HAND.length, i = Math.floor(f), a = HAND[i], b = HAND[(i + 1) % HAND.length]; return [a[0] + (b[0] - a[0]) * (f - i), a[1] + (b[1] - a[1]) * (f - i)]; };

/** Sets everything for this moment. In the scene: .fd-throw (Flashy), two times .fd-app, and .fd-pc with the cell to aim at. */
export function throwing(scene: HTMLElement, t: number, cell: number) {
  const fy = scene.querySelector<HTMLElement>(".fd-throw"), pc = scene.querySelector<HTMLElement>(".fd-pc"), apps = scene.querySelectorAll<HTMLElement>(".fd-app"); if (!fy || !pc) return;
  const all = t / TURN, S = fy.offsetWidth, n = Math.floor(all % 1 * HAND.length);
  fy.style.backgroundPosition = `${n % 6 / 5 * 100}% ${Math.floor(n / 6) / 3 * 100}%`;
  const aim = (pc.querySelectorAll<HTMLElement>(".fd-screen u")[cell] ?? pc.querySelector<HTMLElement>(".fd-screen"))!;
  const X = pc.offsetLeft + aim.offsetLeft + aim.offsetWidth / 2, Y = pc.offsetTop + aim.offsetTop + aim.offsetHeight / 2;
  apps.forEach((el, k) => {
    let c = Math.floor(all); if ((c & 1) !== k) c--; const u = all - c, w = (u - GO) / FLY;
    if (c < 0 || u < .04 || w >= 1) { el.style.opacity = "0"; return; }
    const [hx, hy] = spot(Math.min(u, GO)); let x = fy.offsetLeft + hx * S, y = fy.offsetTop + hy * S, z = Math.min(1, (u - .04) / .1), r = -14 + 28 * Math.min(1, u / GO);
    if (w > 0) { x += (X - x) * w; y += (Y - y) * w - Math.sin(w * Math.PI) * S * .22; z = 1 - .3 * w; r += w * 346; }
    el.style.opacity = "1"; el.style.zIndex = w > 0 ? "3" : "0"; el.style.transform = `translate(${x}px, ${y}px) translate(-50%, -50%) rotate(${r}deg) scale(${z})`;
  });
  const hit = all - GO - FLY; pc.style.transform = hit > 0 ? `translateY(${2.5 * Math.exp(-(hit % 1) * TURN * 9)}px)` : "";
}
