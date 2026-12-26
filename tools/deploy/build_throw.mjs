// Draws the frames of Flashy throwing a program onto the new PC, from the 3D Flashy in src/flashy3d.ts.
// Writes src/assets/flashy/throw.webp (6 x 6 frames), src/throwPath.ts and tools/deploy/throw.h (where his hand is in each frame).
// Run from the repository with Playwright and its Chromium: node tools/deploy/build_throw.mjs
import { stripTypeScriptTypes, createRequire } from "node:module";
import { readFileSync, writeFileSync } from "node:fs";
const { chromium } = createRequire(import.meta.url)("playwright");
const root = new URL("../../", import.meta.url), N = 36, COLS = 6, SIZE = 208;
let code = stripTypeScriptTypes(readFileSync(new URL("src/flashy3d.ts", root), "utf8")).replace(/^export /gm, "");
// Here a software renderer is fine: the pictures are made once
const skip = /if \(info && \/swiftshader[^\n]*return null;/; if (!skip.test(code)) throw new Error("flashy3d.ts changed"); code = code.replace(skip, "");

function frames({ N, COLS, SIZE }) {
  // An overhand throw, seen from the side. He turns to the PC and his near arm makes one circle around the shoulder, never through his body:
  // [time, angle (0 down, 90 to the PC, -90 behind him), reach, out to the side, where the elbow points, other hand, turn, mouth, look, lid, brow, lean, y]
  const K = [
    [0, 22, .86, .20, [-.6, 0, -.8], [.92, -.62, .22], .72, [1, .5, .15, 0], [.1, -.7], 0, [-.05, -.05, 0], -.03, -.10],
    [.10, 14, .88, .20, [-.6, 0, -.8], [.92, -.62, .22], .70, [1, .4, .14, 0], [.1, -.7], .05, [0, 0, -.01], -.02, -.12],
    [.26, -62, .86, .24, [-.9, -.2, -.2], [.92, -.25, .50], .62, [.8, .2, .12, 0], [.3, -.1], .05, [.12, .12, -.01], .05, -.03],
    [.42, -138, .66, .30, [-1, -.25, .1], [.80, .10, .68], .58, [.7, .15, .12, 0], [.4, .1], .08, [.22, .22, -.02], .11, .02],
    [.48, -150, .62, .30, [-1, -.25, .1], [.80, .12, .68], .60, [.7, .15, .12, 0], [.4, .1], .10, [.25, .25, -.02], .12, .02],
    [.585, -242, .935, -.06, [-.9, -.4, 0], [.95, -.40, .10], 1.14, [1, 1, .19, 0], [.3, .1], 0, [-.16, -.16, .06], -.12, .02],
    [.70, -290, .92, -.10, [-.8, -.5, -.3], [1.0, -.52, -.15], 1.12, [1, .95, .185, 0], [.3, 0], 0, [-.16, -.16, .06], -.13, -.05],
    [1, -338, .86, .20, [-.6, 0, -.8], [.92, -.62, .22], .72, [1, .5, .15, 0], [.1, -.7], 0, [-.05, -.05, 0], -.03, -.10]];
  const line = (k) => k.slice(1).flat(), M = K.map(line);
  const at = (u) => { let i = 0; while (u >= K[i + 1][0]) i++; const h = K[i + 1][0] - K[i][0], k = (u - K[i][0]) / h, n = K.length - 1;
    // Smooth through every key, and round from the last to the first
    const slope = (j, x) => { const b = j === 0 ? [M[n - 1], K[n - 1][0] - 1, 360] : [M[j - 1], K[j - 1][0], 0], c = j === n ? [M[1], K[1][0] + 1, -360] : [M[j + 1], K[j + 1][0], 0], v = (e) => e[0][x] + (x ? 0 : e[2]), l = (M[j][x] - v(b)) / (K[j][0] - b[1]), r = (v(c) - M[j][x]) / (c[1] - K[j][0]); return l * r <= 0 ? 0 : 2 * l * r / (l + r); };
    return M[i].map((x, j) => { const y = M[i + 1][j], k2 = k * k, k3 = k2 * k; return (2 * k3 - 3 * k2 + 1) * x + (k3 - 2 * k2 + k) * h * slope(i, j) + (3 * k2 - 2 * k3) * y + (k3 - k2) * h * slope(i + 1, j); }); };
  const usual = elbow;
  dark = true; // light along the edges, so the near arm stands out from his body
  engine = start(); if (!engine) throw new Error("no WebGL");
  const sheet = document.createElement("canvas"); sheet.width = COLS * SIZE; sheet.height = N / COLS * SIZE; const to = sheet.getContext("2d"), hand = [];
  for (let n = 0; n < N; n++) {
    const m = at(n / N), a = m[0] * Math.PI / 180, r = Math.sqrt(m[1] ** 2 - m[2] ** 2), S = [-.47, .02, .02], hl = [S[0] - m[2], S[1] - Math.cos(a) * r, S[2] + Math.sin(a) * r], hint = m.slice(3, 6);
    const v = [...hl, ...m.slice(6, 9), ...m.slice(10, 14), ...m.slice(14, 16), m[16], ...m.slice(17, 20), m[20], m[21]];
    // The near arm bends the way a real one does
    let el; elbow = (s, h, side) => { if (side > 0) return usual(s, h, side); const d = h.map((x, i) => x - s[i]), L = Math.hypot(...d), u = d.map((x) => x / L), k = Math.sqrt(Math.max(0, .47 * .47 - L * L / 4)), o = hint[0] * u[0] + hint[1] * u[1] + hint[2] * u[2], b = hint.map((x, i) => x - u[i] * o), l = Math.hypot(...b); return el = s.map((x, i) => x + d[i] / 2 + b[i] / l * k); };
    const cv = document.createElement("canvas"), f = { cv, cx: cv.getContext("2d"), size: SIZE, mood: "throw", yaw: m[9], t: 0, seed: 1, cur: v, ex: 0, ey: 0, sp: 0, hop: 0, land: 0 };
    show(f); to.drawImage(cv, n % COLS * SIZE, Math.floor(n / COLS) * SIZE);
    // Body to world to screen, the way the shader looks at him
    const c = Math.cos(v[16]), s = Math.sin(v[16]), d = hl.map((x, i) => x - el[i]), L = Math.hypot(...d), [hx, hy, hz] = hl.map((x, i) => x + d[i] / L * .24);
    const p = [c * hx - s * (hy + 1.05), s * hx + c * (hy + 1.05) - 1.05 + v[17], hz], Y = f.yaw, X = .07, cy = Math.cos(Y), sy = Math.sin(Y), cx = Math.cos(X), sx = Math.sin(X);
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
