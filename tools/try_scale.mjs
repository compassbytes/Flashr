// Is the whole app visible when the screen has another scale than the window thinks? Usage: node tools/try_scale.mjs 1.5
import { chromium } from "playwright-core";
let b;
for (let i = 0; i < 60 && !b; i++) { b = await chromium.connectOverCDP("http://127.0.0.1:9222").catch(() => null); if (!b) await new Promise((r) => setTimeout(r, 1000)); }
if (!b) { console.log("FAIL no screen"); process.exit(1); }
const find = () => b.contexts().flatMap((c) => c.pages()).find((p) => !p.url().includes("splash") && p.url().includes("tauri"));
let p; for (let i = 0; i < 30 && !p; i++) { p = find(); if (!p) await new Promise((r) => setTimeout(r, 1000)); }
await p.waitForTimeout(14000);
const s = await p.evaluate(() => {
  const r = (q) => { const x = document.querySelector(q)?.getBoundingClientRect(); return x && [x.left, x.top, x.right, x.bottom].map(Math.round); };
  return { inner: [innerWidth, innerHeight], ratio: devicePixelRatio, screen: [screen.availWidth, screen.availHeight], menu: r(".nav-btn:last-of-type"), last: [...document.querySelectorAll(".nav-btn")].pop()?.getBoundingClientRect().bottom, close: r(".winbtns") };
});
console.log("scale", process.argv[2], JSON.stringify(s));
// The smallest window is 900 x 560 (src/main.tsx), with a little room for rounding
const ok = s.inner[0] >= 892 && s.inner[1] >= 552 && s.last <= s.inner[1] && s.close[2] <= s.inner[0] + 1;
console.log(ok ? "ok   the whole app is visible" : "FAIL the app does not fit");
await p.screenshot({ path: `scale-${process.argv[2]}.png` }).catch(() => {});
if (process.env.SHOW) console.log("PICTURE " + (await p.screenshot({ type: "jpeg", quality: 35 })).toString("base64"));
process.exit(ok ? 0 : 1);
