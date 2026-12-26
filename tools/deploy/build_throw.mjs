// Draws the frames of Flashy throwing a program onto the new PC, from the 3D Flashy in src/flashy3d.ts.
// Writes src/assets/flashy/throw.webp (6 x 4 frames), src/throwPath.ts and tools/deploy/throw.h (where his hand is in each frame).
// Run from the repository with Playwright and its Chromium: node tools/deploy/build_throw.mjs
import { stripTypeScriptTypes, createRequire } from "node:module";
import { readFileSync, writeFileSync } from "node:fs";
const { chromium } = createRequire(import.meta.url)("playwright");
const root = new URL("../../", import.meta.url), N = 24, COLS = 6, SIZE = 224;
let code = stripTypeScriptTypes(readFileSync(new URL("src/flashy3d.ts", root), "utf8")).replace(/^export /gm, "");
// Here a software renderer is fine: the pictures are made once
const skip = /if \(info && \/swiftshader[^\n]*return null;/; if (!skip.test(code)) throw new Error("flashy3d.ts changed"); code = code.replace(skip, "");

function frames({ N, COLS, SIZE }) {
  // Time in the throw (0 to 1): grab, swing back over the head, let go, follow through, and back
  const H = POSE.happy, K = [
    [0, { hl: [-.86, -.34, .30], hr: [.98, -.72, .46], face: [1, .45, .15, 0], look: [.55, -.55], lid: 0, brow: [-.05, -.05, 0], lean: -.10, y: -.10 }],
    [.12, { hl: [-.84, -.36, .32], hr: [.96, -.76, .46], face: [1, .35, .14, 0], look: [.55, -.6], lid: .05, brow: [.02, .02, -.01], lean: -.11, y: -.13 }],
    [.40, { hl: [-1.16, .16, .30], hr: [.66, .86, -.10], face: [.7, .15, .12, 0], look: [.6, .35], lid: .10, brow: [.22, .22, -.02], lean: .15, y: .03 }],
    [.47, { hl: [-1.16, .18, .30], hr: [.62, .88, -.16], face: [.7, .15, .12, 0], look: [.7, .3], lid: .12, brow: [.25, .25, -.02], lean: .17, y: .03 }],
    [.58, { hl: [-1.12, -.34, .02], hr: [1.40, .36, .34], face: [1, 1, .19, 0], look: [.9, .2], lid: 0, brow: [-.16, -.16, .06], lean: -.17, y: .02 }],
    [.70, { hl: [-1.02, -.52, .02], hr: [1.26, -.40, .48], face: [1, .95, .185, 0], look: [.9, .05], lid: 0, brow: [-.16, -.16, .06], lean: -.17, y: -.05 }],
    [1, null]]; K[6][1] = K[0][1];
  const at = (u) => { let i = 0; while (u >= K[i + 1][0]) i++; let k = (u - K[i][0]) / (K[i + 1][0] - K[i][0]); k = i === 3 ? k : k * k * (3 - 2 * k); const a = flat(K[i][1]), b = flat(K[i + 1][1]); return a.map((x, j) => x + (b[j] - x) * k); };
  engine = start(); if (!engine) throw new Error("no WebGL");
  const sheet = document.createElement("canvas"); sheet.width = COLS * SIZE; sheet.height = N / COLS * SIZE; const to = sheet.getContext("2d"), hand = [];
  for (let n = 0; n < N; n++) {
    const v = at(n / N), cv = document.createElement("canvas"), f = { cv, cx: cv.getContext("2d"), size: SIZE, mood: "throw", yaw: -.22, t: 0, seed: 1, cur: v, ex: 0, ey: 0, sp: 0, hop: 0, land: 0 };
    show(f); to.drawImage(cv, n % COLS * SIZE, Math.floor(n / COLS) * SIZE);
    // Body to world to screen, the way the shader looks at him
    const c = Math.cos(v[16]), s = Math.sin(v[16]), d = [v[3] - .57, v[4] - .02], L = Math.hypot(...d) || 1, hx = v[3] + d[0] / L * .16, hy = v[4] + d[1] / L * .16 + 1.05;
    const p = [c * hx - s * hy, s * hx + c * hy - 1.05 + v[17], v[5]], Y = f.yaw, X = .07, cy = Math.cos(Y), sy = Math.sin(Y), cx = Math.cos(X), sx = Math.sin(X);
    const q = [cy * p[0] + sy * p[2], sx * sy * p[0] + cx * p[1] - sx * cy * p[2], -cx * sy * p[0] + sx * p[1] + cx * cy * p[2]], z = 1 - .28 * q[2] / 9;
    hand.push([(q[0] / z / 2.28 + 1) / 2, (1 - (q[1] - .16) / z / 2.28) / 2].map((x) => +x.toFixed(3)));
  }
  return { png: sheet.toDataURL("image/webp", .9), hand };
}
const b = await chromium.launch(); const p = await b.newPage(); p.on("pageerror", (e) => console.log(e.message));
await p.setContent("<!doctype html><html data-theme=light>");
const { png, hand } = await p.evaluate(`(()=>{${code};return (${frames})(${JSON.stringify({ N, COLS, SIZE })})})()`); await b.close();
writeFileSync(new URL("src/assets/flashy/throw.webp", root), Buffer.from(png.split(",")[1], "base64"));
const note = "Made by tools/deploy/build_throw.mjs: his hand in each frame of throw.webp, as a part of the picture";
writeFileSync(new URL("src/throwPath.ts", root), `// ${note}\nexport const HAND: [number, number][] = ${JSON.stringify(hand)};\n`);
writeFileSync(new URL("tools/deploy/throw.h", root), `// ${note}\nstatic const float HAND[${N}][2] = { ${hand.map(([x, y]) => `{ ${x}f, ${y}f }`).join(", ")} };\n`);
