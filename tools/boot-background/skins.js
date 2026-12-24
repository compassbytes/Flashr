/* The boot menu skins. Each one: colours and shapes (also read by tools/build_theme.py) and a drawing.
   base = which icons to use; see = how clearly the drawing shows through the right side of the menu card. */
const SKINS = {
  "christmas": { "base": "dark", "ink": "#FFF8EC", "mute": "#C4D6C9", "card": "#0E2B24", "line": "#2C5548", "soft": "#1A4237", "chip": "#5A1C24", "chipText": "#FFD9A0", "dot": "#FFC94D", "track": "#1A4237", "thumb": "#C98B3A", "accent": "#FFC94D", "sel": "#B9252F", "shape": "round", "font": "Christmas", "see": 0.25 },
  "newyear": { "base": "dark", "ink": "#FFF6E0", "mute": "#C9BFA6", "card": "#11131C", "line": "#4A3F27", "soft": "#232430", "chip": "#3A2F16", "chipText": "#FFD98A", "dot": "#FFD166", "track": "#232430", "thumb": "#A07C35", "accent": "#FFD98A", "sel": "#946811", "shape": "cut", "font": "Playfair", "see": 0.15 },
  "aurora": { "base": "dark", "ink": "#ECFFF9", "mute": "#A5C9C4", "card": "#0A2230", "line": "#1E4C58", "soft": "#12364A", "chip": "#0F4440", "chipText": "#8CF5CF", "dot": "#4BE3AE", "track": "#12364A", "thumb": "#2F8F86", "accent": "#8CF5CF", "sel": "#0B7A66", "shape": "flow", "font": "Sora", "see": -0.05 },
  "valentine": { "base": "light", "ink": "#4A1428", "mute": "#8C5468", "card": "#FFFFFF", "line": "#FAD0DC", "soft": "#FFE9EF", "chip": "#FFDCE6", "chipText": "#A81E4E", "dot": "#E23A6E", "track": "#FFE1EA", "thumb": "#F0A0B8", "accent": "#C9265A", "sel": "#D12E62", "shape": "round", "font": "Pacifico", "see": 0.2 },
  "blossom": { "base": "light", "ink": "#2B2A33", "mute": "#6B6472", "card": "#FFFDFB", "line": "#F0DDE0", "soft": "#F7ECEC", "chip": "#E4F0E8", "chipText": "#2C6650", "dot": "#4FA583", "track": "#F4E6E6", "thumb": "#DDB4BC", "accent": "#A8476A", "sel": "#2F7361", "shape": "flow", "font": "Sora", "see": 0.15 },
  "summer": { "base": "light", "ink": "#12384A", "mute": "#4E7180", "card": "#FFFEF8", "line": "#F2E6C8", "soft": "#E4F6F8", "chip": "#FFF0C2", "chipText": "#8A5A00", "dot": "#F5A300", "track": "#E4F1F0", "thumb": "#7CC6CC", "accent": "#C2451B", "sel": "#CC4A1F", "shape": "round", "font": "Fredoka", "see": 0.12 },
  "holland": { "base": "light", "ink": "#1D2B3E", "mute": "#5A6A7E", "card": "#FFFFFF", "line": "#DCE6EE", "soft": "#EAF3FA", "chip": "#FFE7D3", "chipText": "#A63A00", "dot": "#FF7A1A", "track": "#E6EFF6", "thumb": "#F3AE7C", "accent": "#C2410C", "sel": "#C9450C", "shape": "flow", "font": "Fredoka", "see": 0.12 },
  "autumn": { "base": "light", "ink": "#3B2314", "mute": "#7C5F4A", "card": "#FFF9EF", "line": "#EFD9BC", "soft": "#FBEBD3", "chip": "#F6E0BE", "chipText": "#8A3F0C", "dot": "#D9771E", "track": "#F5E5CC", "thumb": "#D9A262", "accent": "#A5400F", "sel": "#A8441A", "shape": "flow", "font": "Playfair", "see": 0.15 },
  "halloween": { "base": "dark", "ink": "#FFF1DE", "mute": "#C9B49C", "card": "#17130F", "line": "#4B2F18", "soft": "#2B2119", "chip": "#44240B", "chipText": "#FFB066", "dot": "#FF8A1F", "track": "#2B2119", "thumb": "#A8581A", "accent": "#FFA14D", "sel": "#B54A08", "shape": "cut", "font": "Creepster", "see": 0.12 },
  "space": { "base": "dark", "ink": "#EAF2FF", "mute": "#A3B3CF", "card": "#0B1020", "line": "#27345A", "soft": "#18213C", "chip": "#13294F", "chipText": "#9CC8FF", "dot": "#58A8FF", "track": "#18213C", "thumb": "#46609A", "accent": "#9CC8FF", "sel": "#2C5FC9", "shape": "round", "font": "Orbitron", "see": 0.05 },
  "ocean": { "base": "dark", "ink": "#EBFBFF", "mute": "#A6D0DA", "card": "#06303F", "line": "#1B5D70", "soft": "#0D4456", "chip": "#0A4F5C", "chipText": "#8FF0EA", "dot": "#4FE0D8", "track": "#0D4456", "thumb": "#2F8FA3", "accent": "#8FF0EA", "sel": "#0B7C97", "shape": "flow", "font": "Fredoka", "see": 0.12 },
  "mountains": { "base": "light", "ink": "#22303C", "mute": "#5C6C7A", "card": "#FFFBF6", "line": "#EADCCB", "soft": "#F3ECE4", "chip": "#FBE3D0", "chipText": "#8E431C", "dot": "#E58A4E", "track": "#EFE6DC", "thumb": "#B5A99B", "accent": "#A64E22", "sel": "#34566B", "shape": "cut", "font": "Sora", "see": 0.12 },
  "city": { "base": "dark", "ink": "#F2F7FF", "mute": "#A9B7C9", "card": "#0C1119", "line": "#23455A", "soft": "#18222F", "chip": "#3A1026", "chipText": "#FF9CC4", "dot": "#FF3D8B", "track": "#18222F", "thumb": "#2C8EA6", "accent": "#5FE4FF", "sel": "#C4215F", "shape": "cut", "font": "Chakra", "see": 0.1 },
  "retro": { "base": "light", "ink": "#2A1D14", "mute": "#6B5647", "card": "#FFF6DC", "line": "#2A1D14", "soft": "#FBE5AE", "chip": "#CFEFB6", "chipText": "#2C6A12", "dot": "#4FAE27", "track": "#F0DFB4", "thumb": "#B5793B", "accent": "#B5321F", "sel": "#C43524", "shape": "pixel", "font": "Pixel", "see": 0.2 },
  "synthwave": { "base": "dark", "ink": "#FFEAF5", "mute": "#C5B0CC", "card": "#120E26", "line": "#5A2458", "soft": "#241A3E", "chip": "#401238", "chipText": "#FFB38A", "dot": "#FF8A5C", "track": "#241A3E", "thumb": "#B53A7C", "accent": "#FFB38A", "sel": "#CE2A74", "shape": "cut", "font": "Orbitron", "see": 0.05 },
  "matrix": { "base": "dark", "ink": "#B9FFCF", "mute": "#68C288", "card": "#030A05", "line": "#14502A", "soft": "#0A2213", "chip": "#0B3319", "chipText": "#7DFFA8", "dot": "#2BE86B", "track": "#0A2213", "thumb": "#1E8A45", "accent": "#7DFFA8", "sel": "#0C7034", "shape": "pixel", "font": "Mono", "see": 0.15 },
  "circuit": { "base": "dark", "ink": "#F2FFF4", "mute": "#A9CDB4", "card": "#0A2A1C", "line": "#2C6B48", "soft": "#12402B", "chip": "#3B3310", "chipText": "#FFDF8A", "dot": "#F2C14E", "track": "#12402B", "thumb": "#A98A35", "accent": "#FFDF8A", "sel": "#86640F", "shape": "cut", "font": "Chakra", "see": 0.12 },
  "blueprint": { "base": "dark", "by": "#7CC4FF", "ink": "#FFFFFF", "mute": "#B8D2EE", "card": "#1B4B80", "line": "#7FB0E0", "soft": "#28609C", "chip": "#2A6AA8", "chipText": "#FFFFFF", "dot": "#FFFFFF", "track": "#28609C", "thumb": "#9CC4EC", "accent": "#FFE08A", "sel": "#0C2F57", "shape": "pixel", "font": "Draft", "see": 0.1 },
  "carbon": { "base": "dark", "ink": "#F4F5F7", "mute": "#A6AAB2", "card": "#16181B", "line": "#3A3E45", "soft": "#26292E", "chip": "#3B1218", "chipText": "#FF9AA5", "dot": "#FF3B4E", "track": "#26292E", "thumb": "#6A6F78", "accent": "#FF8A96", "sel": "#BC1029", "shape": "cut", "font": "Chakra", "see": 0.2 },
  "party": { "base": "light", "ink": "#22223B", "mute": "#64647C", "card": "#FFFFFF", "line": "#EFE6D8", "soft": "#FFF1DA", "chip": "#D9F5EE", "chipText": "#0B6B57", "dot": "#12B28E", "track": "#F4EEE2", "thumb": "#F5B84A", "accent": "#C93A1D", "sel": "#D4411F", "shape": "round", "font": "Fredoka", "see": 0.12 }
};

const W = 1920, H = 1080, TAU = Math.PI * 2;
let seed = 1;
const rnd = (a = 1, b) => { seed = (seed * 16807) % 2147483647; const r = (seed - 1) / 2147483646; return b === undefined ? r * a : a + r * (b - a); };
const pick = (list) => list[Math.floor(rnd(list.length))];
const many = (n, f) => { for (let i = 0; i < n; i++) f(i); };
const ramp = (g, stops) => { stops.forEach((s, i) => Array.isArray(s) ? g.addColorStop(s[0], s[1]) : g.addColorStop(i / (stops.length - 1), s)); return g; };
const down = (c, y0, y1, ...stops) => ramp(c.createLinearGradient(0, y0, 0, y1), stops);
const glow = (c, x, y, r, ...stops) => { c.fillStyle = ramp(c.createRadialGradient(x, y, 0, x, y, r), stops); c.fillRect(x - r, y - r, r * 2, r * 2); };
const sky = (c, ...stops) => { c.fillStyle = down(c, 0, H, ...stops); c.fillRect(0, 0, W, H); };
const dot = (c, x, y, r, f) => { c.fillStyle = f; c.beginPath(); c.arc(x, y, r, 0, TAU); c.fill(); };
const poly = (c, f, ...p) => { c.fillStyle = f; c.beginPath(); for (let i = 0; i < p.length; i += 2) c.lineTo(p[i], p[i + 1]); c.closePath(); c.fill(); };
const at = (c, x, y, a, s, f) => { c.save(); c.translate(x, y); c.rotate(a); c.scale(s, s); f(); c.restore(); };
const box = (c, x, y, w, h, r, f) => { c.fillStyle = f; c.beginPath(); c.roundRect(x, y, w, h, r); c.fill(); };
const line = (c, col, w, ...p) => { c.strokeStyle = col; c.lineWidth = w; c.beginPath(); for (let i = 0; i < p.length; i += 2) c.lineTo(p[i], p[i + 1]); c.stroke(); };
const stars = (c, n, h = H) => many(n, () => { c.globalAlpha = rnd(.25, 1); dot(c, rnd(W), rnd(h), rnd(.6, 2.3), "#fff"); c.globalAlpha = 1; });
/* Rolling hills: the sum of a few waves */
function hills(c, y, amp, fill, k = 1) {
  const a = rnd(TAU), b = rnd(TAU), d = rnd(TAU);
  c.fillStyle = fill; c.beginPath(); c.moveTo(0, H);
  for (let x = 0; x <= W; x += 6) c.lineTo(x, y - amp * (.6 * Math.sin(x / 310 * k + a) + .3 * Math.sin(x / 130 * k + b) + .1 * Math.sin(x / 47 * k + d)));
  c.lineTo(W, H); c.fill();
}
/* A sharp mountain ridge; snow gives it white tops */
function ridge(c, y, amp, fill, step, snow) {
  const p = []; let up = true;
  for (let x = -step; x <= W + step; x += rnd(step * .5, step)) { p.push([x, up ? y - rnd(amp * .45, amp) : y - rnd(0, amp * .3)]); up = !up; }
  c.fillStyle = fill; c.beginPath(); c.moveTo(-step, H); p.forEach((q) => c.lineTo(...q)); c.lineTo(W + step, H); c.fill();
  if (snow) for (let i = 1; i < p.length - 1; i++) {
    const [x, t] = p[i], [lx, ly] = p[i - 1], [rx, ry] = p[i + 1]; if (t > ly || t > ry) continue;
    const k = .36, l = [x + (lx - x) * k, t + (ly - t) * k], r = [x + (rx - x) * k, t + (ry - t) * k];
    poly(c, snow, x, t, ...r, x + (r[0] - x) * .45, r[1] - 14, x + 4, (l[1] + r[1]) / 2 + 12, x + (l[0] - x) * .5, l[1] - 12, ...l);
  }
}
function pine(c, x, y, h, col, snow) {
  box(c, x - h * .035, y - h * .12, h * .07, h * .14, 2, "#3a2618");
  for (let i = 0; i < 4; i++) {
    const t = y - h * (.1 + i * .2), w = h * (.31 - i * .062), th = h * .36;
    poly(c, col, x - w, t, x, t - th, x + w, t, x + w * .5, t - h * .025, x, t, x - w * .5, t - h * .025);
    if (snow) poly(c, snow, x - w * .42, t - th * .58, x, t - th, x + w * .42, t - th * .58, x + w * .18, t - th * .66, x, t - th * .56, x - w * .2, t - th * .66);
  }
}
function heart(c, x, y, s, f, a = 0) {
  at(c, x, y, a, s / 100, () => { c.fillStyle = f; c.beginPath(); c.moveTo(0, 38); c.bezierCurveTo(-70, -8, -48, -58, -20, -48); c.quadraticCurveTo(-5, -43, 0, -26); c.quadraticCurveTo(5, -43, 20, -48); c.bezierCurveTo(48, -58, 70, -8, 0, 38); c.fill(); });
}
const cloud = (c, x, y, s, f = "#fff") => [[0, 0, 40], [44, -20, 50], [96, -6, 42], [134, 6, 28], [-34, 10, 26]].forEach(([a, b, r]) => dot(c, x + a * s, y + b * s, r * s, f));
function skyline(c, base, min, max, col, lit, chance) {
  for (let x = -20; x < W;) {
    const w = rnd(60, 150), h = rnd(min, max); c.fillStyle = col; c.fillRect(x, base - h, w, h + 400);
    if (rnd() < .3) c.fillRect(x + w / 2 - 3, base - h - rnd(30, 80), 5, 90);
    if (lit) for (let wx = x + 12; wx < x + w - 14; wx += 20) for (let wy = base - h + 16; wy < H; wy += 26) if (rnd() < chance) { c.fillStyle = pick(lit); c.globalAlpha = rnd(.35, .95); c.fillRect(wx, wy, 9, 13); c.globalAlpha = 1; }
    x += w + rnd(0, 12);
  }
}

const DRAW = {
  christmas(c) {
    sky(c, "#071a33", "#123a5c", "#3c6f8c"); stars(c, 260, 700); glow(c, 1230, 330, 260, "rgba(255,250,225,.5)", "rgba(255,250,225,0)"); dot(c, 1230, 330, 58, "#fff7dc");
    hills(c, 800, 60, "#a9c8dc"); many(26, () => pine(c, rnd(W), rnd(800, 850), rnd(110, 190), "#1d4a4c", "#dcecf4"));
    hills(c, 900, 40, "#dfeef6"); many(9, (i) => pine(c, i * 240 + rnd(-60, 60), rnd(930, 980), rnd(210, 300), "#12403a", "#fff")); hills(c, 1005, 22, "#fff");
    glow(c, 1600, 620, 420, "rgba(255,214,120,.38)", "rgba(255,214,120,0)"); pine(c, 1600, 900, 640, "#0f5a3c"); const cols = ["#ff4d4d", "#ffd24d", "#5fd0ff", "#ff8ad0", "#ffffff"];
    for (let i = 0; i < 8; i++) { const y = 838 - i * 66, w = 176 - i * 19; many(9 - i, (n) => { const t = n / Math.max(1, 8 - i), x = 1600 - w + 2 * w * t, yy = y - Math.sin(t * Math.PI) * -18, k = pick(cols); glow(c, x, yy, 30, k + "88", k + "00"); dot(c, x, yy, 9, k); }); }
    at(c, 1600, 268, 0, 1, () => { glow(c, 0, 0, 120, "rgba(255,224,120,.8)", "rgba(255,224,120,0)"); c.fillStyle = "#ffd94d"; c.beginPath(); many(10, (i) => { const r = i % 2 ? 18 : 42, a = i * Math.PI / 5 - Math.PI / 2; c.lineTo(Math.cos(a) * r, Math.sin(a) * r); }); c.fill(); });
    [["#d8333f", "#ffd24d", 1430, 100], ["#2f8f5b", "#fff", 1700, 120], ["#f2c14e", "#c62f3b", 1790, 74]].forEach(([a, b, x, s]) => { box(c, x, 900 - s * .8, s, s * .8, 6, a); c.fillStyle = b; c.fillRect(x + s * .43, 900 - s * .8, s * .14, s * .8); c.fillRect(x, 900 - s * .5, s, s * .12); });
    many(230, () => { c.globalAlpha = rnd(.4, 1); dot(c, rnd(W), rnd(H), rnd(1.5, 5), "#fff"); c.globalAlpha = 1; });
  },
  newyear(c) {
    sky(c, "#05060d", "#121832", "#3a2a3a"); stars(c, 200, 700);
    [[1560, 420, 250, "#ffd166"], [1240, 360, 130, "#ff8f6b"], [1770, 690, 120, "#8fd8ff"], [260, 40, 160, "#ffd166"], [1090, 560, 90, "#fff1c4"], [30, 640, 130, "#ff8f6b"], [1880, 180, 120, "#ffe9a8"]].forEach(([x, y, r, k]) => {
      glow(c, x, y, r * 1.3, k + "55", k + "00");
      many(46, (i) => { const a = i / 46 * TAU, l = r * rnd(.72, 1); const e = [x + Math.cos(a) * l, y + Math.sin(a) * l + l * .08]; const g = c.createLinearGradient(x, y, ...e); g.addColorStop(.15, k + "00"); g.addColorStop(1, k); c.strokeStyle = g; c.lineWidth = 3; c.beginPath(); c.moveTo(x, y); c.quadraticCurveTo(x + Math.cos(a) * l * .7, y + Math.sin(a) * l * .62, ...e); c.stroke(); dot(c, ...e, rnd(2, 5), "#fff"); });
    });
    skyline(c, 930, 60, 240, "#0b0d18", ["#ffd98a", "#ffe9b8"], .35); many(90, () => at(c, rnd(W), rnd(H), rnd(TAU), 1, () => { c.fillStyle = pick(["#ffd166", "#fff1c4", "#d99a2b"]); c.globalAlpha = rnd(.4, .9); c.fillRect(0, 0, rnd(6, 14), 5); c.globalAlpha = 1; }));
  },
  aurora(c) {
    sky(c, "#020a1a", "#072338", "#0e4a55"); stars(c, 380, 800); c.globalCompositeOperation = "lighter";
    [["80,255,190", 330, 90, 380], ["60,200,255", 250, 70, 300], ["150,255,150", 430, 60, 330]].forEach(([k, y, a, h], n) => { for (let x = 0; x < W; x += 3) { const t = y + a * Math.sin(x / 230 + n * 2) + a * .5 * Math.sin(x / 90 + n), l = h * (.7 + .3 * Math.sin(x / 41 + n)); c.fillStyle = down(c, t - l, t + 50, `rgba(${k},0)`, [.75, `rgba(${k},${.13 + .08 * Math.sin(x / 23 + n * 3)})`], [1, `rgba(${k},0)`]); c.fillRect(x, t - l, 3, l + 50); } });
    c.globalCompositeOperation = "source-over"; ridge(c, 830, 260, "#2a6a80", 190, "#d3f2f5"); ridge(c, 930, 170, "#12404f", 130); many(60, () => pine(c, rnd(W), rnd(980, 1070), rnd(70, 170), "#04141d"));
  },
  valentine(c) {
    c.fillStyle = ramp(c.createLinearGradient(0, 0, W, H), ["#ffd3df", "#ffb3c8", "#ff8fae"]); c.fillRect(0, 0, W, H);
    many(70, () => { c.globalAlpha = rnd(.18, .55); heart(c, rnd(W), rnd(H), rnd(40, 150), pick(["#fff", "#ff5c8a", "#e8336b", "#ffc2d3"]), rnd(-.5, .5)); c.globalAlpha = 1; });
    glow(c, 1580, 560, 420, "rgba(255,255,255,.7)", "rgba(255,255,255,0)"); heart(c, 1650, 540, 420, "#f2759b", .2); heart(c, 1520, 610, 520, "#e02f66", -.12); c.globalAlpha = .35; heart(c, 1470, 560, 150, "#fff", -.5); c.globalAlpha = 1;
  },
  blossom(c) {
    sky(c, "#cfe6ee", "#fbe6e6", "#fff4ea"); dot(c, 1350, 430, 95, "#ff9d8a");
    poly(c, "#8fa9bd", 1050, 900, 1480, 470, 1560, 470, 1960, 900); poly(c, "#fff", 1370, 580, 1480, 470, 1560, 470, 1662, 580, 1610, 556, 1560, 596, 1515, 560, 1465, 604, 1420, 562); hills(c, 890, 30, "#a8c6b8"); hills(c, 970, 26, "#7fae9a");
    c.lineCap = "round"; const tips = [];
    const grow = (x, y, a, l, w) => { const ex = x + Math.cos(a) * l, ey = y + Math.sin(a) * l; line(c, "#5b3f38", w, x, y, ex, ey); tips.push([ex, ey], [(x + ex) / 2, (y + ey) / 2]); if (w > 3) { grow(ex, ey, a + rnd(-.5, .1), l * .82, w * .7); grow(ex, ey, a + rnd(.15, .75), l * .68, w * .58); } };
    grow(1960, 250, 2.75, 170, 24); grow(-40, 1010, -.35, 130, 18);
    tips.forEach(([x, y]) => many(4, () => at(c, x + rnd(-34, 34), y + rnd(-30, 30), rnd(TAU), rnd(.6, 1.25), () => { const f = pick(["#ffc4d3", "#ffb0c5", "#ffe0e8", "#f890ae"]); many(5, (i) => { const a = i * TAU / 5; dot(c, Math.cos(a) * 9, Math.sin(a) * 9, 8, f); }); dot(c, 0, 0, 4, "#d9476f"); })));
    many(80, () => at(c, rnd(W), rnd(H), rnd(TAU), rnd(.7, 1.4), () => { c.fillStyle = pick(["#ffb7c9", "#ffd2dd", "#f79ab4"]); c.beginPath(); c.ellipse(0, 0, 9, 5, 0, 0, TAU); c.fill(); }));
  },
  summer(c) {
    sky(c, "#38bdd8", [.45, "#a9e6ea"], [1, "#fff2c4"]); glow(c, 1290, 400, 380, "rgba(255,246,190,.95)", "rgba(255,246,190,0)"); dot(c, 1290, 400, 84, "#ffd84d"); cloud(c, 1640, 330, 1); cloud(c, 60, 40, .9); cloud(c, 1000, 290, .7);
    c.fillStyle = down(c, 620, 900, "#0f93b5", "#4fd0d2"); c.fillRect(0, 620, W, 300); many(60, () => { c.globalAlpha = rnd(.2, .7); box(c, rnd(W), rnd(640, 860), rnd(30, 120), 4, 2, "#fff"); c.globalAlpha = 1; });
    poly(c, "#fff", 1180, 690, 1180, 590, 1250, 690); poly(c, "#ff6b4a", 1172, 690, 1172, 610, 1120, 690); poly(c, "#7a3e22", 1105, 698, 1265, 698, 1240, 722, 1130, 722);
    hills(c, 872, 20, "#fff"); hills(c, 890, 22, "#f7dd9a");
    c.lineCap = "round"; c.strokeStyle = "#8a5a35"; for (let i = 0; i < 22; i++) { const t = i / 21; dot(c, 1720 - 120 * t * t, 930 - 520 * t, 19 - 8 * t, i % 2 ? "#8f5f3a" : "#a8744a"); }
    many(9, (i) => { const a = -2.95 + i * .36; c.fillStyle = i % 2 ? "#1f8f5b" : "#2fae6b"; c.beginPath(); c.moveTo(1600, 410); const ex = 1600 + Math.cos(a) * 250, ey = 410 + Math.sin(a) * 130 + 95; c.quadraticCurveTo(1600 + Math.cos(a) * 150, 410 + Math.sin(a) * 200 - 25, ex, ey); c.quadraticCurveTo(1600 + Math.cos(a) * 120, 410 + Math.sin(a) * 120 + 30, 1600, 410); c.fill(); }); dot(c, 1588, 428, 14, "#6b4226"); dot(c, 1614, 432, 14, "#5a3620");
    at(c, 1420, 900, -.18, 1, () => { c.fillStyle = "#fff"; c.fillRect(-4, -190, 8, 210); many(6, (i) => { c.fillStyle = i % 2 ? "#fff" : "#ff5a45"; c.beginPath(); c.moveTo(0, -200); c.arc(0, -110, 130, Math.PI + i * Math.PI / 6, Math.PI + (i + 1) * Math.PI / 6); c.fill(); }); });
    many(26, () => dot(c, rnd(W), rnd(940, 1070), rnd(2, 5), "#e2bf72"));
  },
  holland(c) {
    sky(c, "#6fb7e6", "#cfe9f8", "#fff"); cloud(c, 1180, 340, 1.3); cloud(c, 1660, 290, .9); cloud(c, 120, 30, 1); cloud(c, 700, 20, .8); hills(c, 760, 12, "#8fbf8a"); c.fillStyle = "#6fae6a"; c.fillRect(0, 775, W, 400);
    at(c, 1560, 800, 0, 1, () => { poly(c, "#6d3b22", -78, 0, -48, -250, 48, -250, 78, 0); poly(c, "#83492b", -10, 0, -8, -250, 48, -250, 78, 0); c.fillStyle = "#fff"; c.fillRect(-92, -92, 184, 12); box(c, -16, -58, 32, 58, 4, "#1e5b3a"); box(c, -14, -170, 26, 32, 3, "#fff"); poly(c, "#2b2320", -56, -248, -34, -305, 34, -305, 56, -248);
      many(4, (i) => at(c, 0, -275, i * Math.PI / 2 + .5, 1, () => { c.fillStyle = "#4a2d1c"; c.fillRect(-4, -240, 8, 240); c.fillStyle = "rgba(255,255,255,.92)"; c.fillRect(6, -236, 42, 196); c.strokeStyle = "#7a5a44"; c.lineWidth = 2; many(9, (n) => { c.strokeRect(6, -236 + n * 21.700, 42, 21.700); }); c.strokeRect(6, -236, 21, 196); })); dot(c, 0, -275, 12, "#2b2320"); });
    const rows = ["#f0443a", "#ffb81c", "#ff7a1a", "#ff8fb4", "#f0443a", "#ffd84d"]; rows.forEach((k, i) => { const y = 806 + i * 42 + i * i * 2, s = .55 + i * .16; for (let x = -10 + (i % 2) * 14; x < W + 20; x += 34 * s) { c.fillStyle = "#2f7d3d"; c.fillRect(x - 1.5 * s, y, 3 * s, 40 * s); at(c, x, y, rnd(-.1, .1), s, () => { c.fillStyle = k; c.beginPath(); c.moveTo(-12, -22); c.lineTo(-5, -12); c.lineTo(0, -26); c.lineTo(5, -12); c.lineTo(12, -22); c.quadraticCurveTo(16, 6, 0, 8); c.quadraticCurveTo(-16, 6, -12, -22); c.fill(); }); } });
  },
  autumn(c) {
    sky(c, "#f6c987", "#fbe0b0", "#fff0d2"); dot(c, 1300, 400, 80, "#fff3d6"); hills(c, 700, 50, "#e0a35c"); hills(c, 790, 45, "#c97b3c");
    const tree = (x, y, s, k) => { line(c, "#5a3520", 20 * s, x, y, x, y - 190 * s); line(c, "#5a3520", 10 * s, x, y - 120 * s, x + 60 * s, y - 210 * s); line(c, "#5a3520", 10 * s, x, y - 100 * s, x - 56 * s, y - 190 * s); many(70, () => { const a = rnd(TAU), r = Math.sqrt(rnd()) * 125 * s; dot(c, x + Math.cos(a) * r, y - 270 * s + Math.sin(a) * r * .85, rnd(14, 32) * s, pick(k)); }); };
    many(8, (i) => tree(i * 270 + rnd(-50, 50), 830, rnd(.5, .7), ["#c85a24", "#d9822b", "#b0441c"])); hills(c, 880, 26, "#a85a28"); tree(1590, 930, 1.55, ["#e8621f", "#f08c2a", "#d1481a", "#f6b03c"]); hills(c, 985, 18, "#7c3f1c");
    many(130, () => at(c, rnd(W), rnd(H), rnd(TAU), rnd(.6, 1.7), () => { c.fillStyle = pick(["#d9541e", "#f0982e", "#b33a16", "#f4bc4a"]); c.beginPath(); c.moveTo(0, -14); c.quadraticCurveTo(12, -4, 0, 14); c.quadraticCurveTo(-12, -4, 0, -14); c.fill(); line(c, "rgba(90,40,10,.6)", 1.2, 0, -10, 0, 20); }));
  },
  halloween(c) {
    sky(c, "#0b0a10", "#2a1712", "#6e3210"); stars(c, 120, 600); glow(c, 1500, 460, 470, "rgba(255,150,50,.6)", "rgba(255,150,50,0)"); dot(c, 1500, 460, 190, "#ffab4a"); [[1440, 400, 34], [1560, 500, 44], [1530, 370, 20], [1420, 530, 24]].forEach(([x, y, r]) => dot(c, x, y, r, "rgba(214,120,34,.45)"));
    hills(c, 850, 60, "#1d110c"); const k = "#0c0806";
    at(c, 1610, 860, 0, 1.15, () => { c.fillStyle = k; c.fillRect(-110, -190, 220, 200); poly(c, k, -130, -185, 0, -290, 130, -185); c.fillRect(50, -330, 64, 200); poly(c, k, 38, -325, 82, -430, 126, -325); c.fillRect(-90, -285, 24, 70); [[-70, -140], [-10, -140], [70, -140], [-70, -70], [72, -290]].forEach(([x, y]) => { box(c, x - 14, y - 20, 28, 40, [14, 14, 0, 0], "#ffb23e"); c.fillStyle = k; c.fillRect(x - 1.5, y - 20, 3, 40); c.fillRect(x - 14, y - 2, 28, 3); }); box(c, -14, -60, 34, 66, [17, 17, 0, 0], "#3b1d0c"); });
    c.lineCap = "round"; const grow = (x, y, a, l, w) => { const ex = x + Math.cos(a) * l, ey = y + Math.sin(a) * l; line(c, k, w, x, y, ex, ey); if (w > 2) { grow(ex, ey, a - rnd(.2, .6), l * .74, w * .62); grow(ex, ey, a + rnd(.2, .7), l * .7, w * .58); } }; grow(1240, 940, -1.5, 150, 26); grow(20, 980, -1.4, 160, 24);
    many(16, () => at(c, rnd(200, W), rnd(20, 640), rnd(-.3, .3), rnd(.5, 1.5), () => { c.fillStyle = k; c.beginPath(); c.moveTo(0, 8); c.quadraticCurveTo(-14, -2, -22, 8); c.quadraticCurveTo(-30, -2, -48, 4); c.quadraticCurveTo(-34, -22, -10, -10); c.lineTo(-6, -18); c.lineTo(0, -11); c.lineTo(6, -18); c.lineTo(10, -10); c.quadraticCurveTo(34, -22, 48, 4); c.quadraticCurveTo(30, -2, 22, 8); c.quadraticCurveTo(14, -2, 0, 8); c.fill(); }));
    hills(c, 960, 24, "#0c0806"); [[1380, 850, 1.2], [1790, 870, .9], [30, 1010, 1], [1500, 1020, .9], [900, 1040, .8]].forEach(([x, y, s]) => at(c, x, y, 0, s, () => { glow(c, 0, 0, 120, "rgba(255,140,30,.5)", "rgba(255,140,30,0)"); [[-30, 34], [30, 34], [0, 38]].forEach(([a, r]) => { c.fillStyle = a ? "#d9620f" : "#f2811f"; c.beginPath(); c.ellipse(a, 0, r, 42, 0, 0, TAU); c.fill(); }); box(c, -5, -56, 10, 18, 3, "#4d6b2a"); poly(c, "#ffe066", -30, -4, -18, -22, -8, -4); poly(c, "#ffe066", 30, -4, 18, -22, 8, -4); poly(c, "#ffe066", -34, 10, -14, 14, -8, 8, 0, 15, 8, 8, 14, 14, 34, 10, 14, 28, -14, 28); }));
  },
  space(c) {
    sky(c, "#03040c", "#0a1230", "#081a2e"); [[1500, 300, 620, "40,110,220"], [1100, 850, 480, "20,150,170"], [250, 200, 420, "60,90,200"]].forEach(([x, y, r, k]) => glow(c, x, y, r, `rgba(${k},.42)`, `rgba(${k},0)`)); stars(c, 700); many(14, () => { const x = rnd(W), y = rnd(H); glow(c, x, y, 26, "rgba(190,220,255,.7)", "rgba(190,220,255,0)"); dot(c, x, y, 2.5, "#fff"); });
    at(c, 1540, 540, -.35, 1, () => { const ring = (a, b) => { for (let i = 0; i < 7; i++) { c.strokeStyle = ["#e8c99a", "#c99f6a", "#f2dcb6", "#a87f52", "#e0bb84", "#caa572", "#8f6c48"][i]; c.globalAlpha = .85; c.lineWidth = 9; c.beginPath(); c.ellipse(0, 0, 290 + i * 11, 70 + i * 4, 0, a, b); c.stroke(); } c.globalAlpha = 1; }; ring(Math.PI, TAU); c.save(); c.beginPath(); c.arc(0, 0, 190, 0, TAU); c.clip(); c.fillStyle = down(c, -190, 190, "#f4c98a", [.3, "#d98f52"], [.42, "#f0bf80"], [.6, "#c4743e"], [.75, "#e6a868"], [1, "#8a4a28"]); c.fillRect(-190, -190, 380, 380); c.fillStyle = ramp(c.createRadialGradient(-80, -80, 60, 0, 0, 230), ["rgba(255,255,255,.15)", "rgba(0,0,0,.05)", "rgba(2,4,12,.8)"]); c.fillRect(-190, -190, 380, 380); c.restore(); ring(0, Math.PI); });
    dot(c, 1240, 380, 44, "#b9c4d6"); dot(c, 1252, 370, 44, "rgba(3,4,12,.35)"); [[1225, 375, 9], [1245, 400, 7], [1252, 362, 6]].forEach((a) => dot(c, ...a, "#8b97ac"));
    at(c, 1240, 760, .7, 1.1, () => { poly(c, "#ff7a3d", -16, 60, 0, 120, 16, 60); poly(c, "#ffd34d", -8, 60, 0, 92, 8, 60); poly(c, "#2c5fc9", -28, 30, -50, 74, -22, 62); poly(c, "#2c5fc9", 28, 30, 50, 74, 22, 62); c.fillStyle = "#eef3fb"; c.beginPath(); c.moveTo(0, -80); c.quadraticCurveTo(44, -20, 24, 62); c.lineTo(-24, 62); c.quadraticCurveTo(-44, -20, 0, -80); c.fill(); dot(c, 0, -14, 15, "#2c5fc9"); dot(c, 0, -14, 9, "#9cd4ff"); });
  },
  ocean(c) {
    sky(c, "#1fa7c4", "#0a6a8c", "#03283c"); c.globalCompositeOperation = "lighter"; many(12, () => { const x = rnd(W), w = rnd(40, 140); c.fillStyle = down(c, 0, 900, "rgba(190,255,255,.2)", "rgba(190,255,255,0)"); c.beginPath(); c.moveTo(x, 0); c.lineTo(x + w, 0); c.lineTo(x + w - 230, 900); c.lineTo(x - 330, 900); c.fill(); }); c.globalCompositeOperation = "source-over";
    hills(c, 930, 40, "#0a4a5e"); hills(c, 1010, 24, "#c9a86a"); many(34, () => { const x = rnd(W), h = rnd(90, 260), k = pick(["#0f7d5a", "#13966b", "#0b6349"]); c.strokeStyle = k; c.lineWidth = rnd(8, 16); c.lineCap = "round"; c.beginPath(); c.moveTo(x, 1070); for (let y = 0; y < h; y += 8) c.lineTo(x + Math.sin(y / 30 + x) * 14, 1070 - y); c.stroke(); });
    many(12, () => { const x = rnd(W), k = pick(["#ff7a6b", "#ff9f5a", "#f25c8a"]); many(7, (i) => line(c, k, 11, x, 1060, x + (i - 3) * 16, 1060 - rnd(50, 110))); });
    at(c, 1550, 520, -.08, 1.35, () => { c.fillStyle = "#2b6f9c"; c.beginPath(); c.moveTo(-210, 10); c.bezierCurveTo(-200, -110, 40, -120, 150, -10); c.quadraticCurveTo(190, 0, 215, -60); c.quadraticCurveTo(240, -40, 232, -8); c.quadraticCurveTo(262, -4, 272, 18); c.quadraticCurveTo(220, 30, 180, 26); c.bezierCurveTo(90, 90, -190, 110, -210, 10); c.fill(); c.fillStyle = "#d8eef4"; c.beginPath(); c.moveTo(-208, 18); c.bezierCurveTo(-120, 46, 0, 50, 90, 50); c.bezierCurveTo(20, 92, -180, 100, -208, 18); c.fill(); poly(c, "#235d85", -40, 40, 10, 100, 40, 44); dot(c, -140, -2, 8, "#07202e"); dot(c, -143, -5, 3, "#fff"); });
    many(22, () => { const k = pick(["#ffb84d", "#ff7a5c", "#ffe27a", "#8df0e4"]); at(c, rnd(W), rnd(80, 900), 0, rnd(.5, 1.2), () => { if (rnd() < .5) c.scale(-1, 1); c.fillStyle = k; c.beginPath(); c.ellipse(0, 0, 26, 14, 0, 0, TAU); c.fill(); poly(c, k, 20, 0, 42, -14, 42, 14); dot(c, -14, -3, 3.500, "#06212c"); }); });
    many(90, () => { const x = rnd(W), y = rnd(H), r = rnd(3, 15); c.strokeStyle = "rgba(220,255,255,.6)"; c.lineWidth = 2; c.beginPath(); c.arc(x, y, r, 0, TAU); c.stroke(); dot(c, x - r * .35, y - r * .35, r * .22, "rgba(255,255,255,.8)"); });
  },
  mountains(c) {
    sky(c, "#4d7a94", [.4, "#f1b088"], [.7, "#ffdcae"], [1, "#ffe9cb"]); glow(c, 1480, 520, 460, "rgba(255,240,200,.95)", "rgba(255,220,160,0)"); dot(c, 1480, 520, 78, "#fff6dc"); cloud(c, 1150, 330, .8, "rgba(255,235,215,.75)"); cloud(c, 1740, 300, 1, "rgba(255,235,215,.6)");
    ridge(c, 700, 230, "#c98f7c", 250, "#fbe3d2"); ridge(c, 790, 190, "#93707a", 210); ridge(c, 880, 160, "#5b5a6e", 170); ridge(c, 960, 120, "#354554", 140); many(70, () => pine(c, rnd(W), rnd(1010, 1080), rnd(60, 150), "#1c2b37"));
    many(9, (i) => { const x = 1200 + i * 26, y = 430 + Math.abs(i - 4) * 12; c.strokeStyle = "#3a4653"; c.lineWidth = 3; c.beginPath(); c.moveTo(x - 9, y - 5); c.quadraticCurveTo(x - 4, y - 8, x, y); c.quadraticCurveTo(x + 4, y - 8, x + 9, y - 5); c.stroke(); });
  },
  city(c) {
    sky(c, "#060912", "#0e1c30", "#26304a"); glow(c, 1500, 900, 700, "rgba(255,60,140,.32)", "rgba(255,60,140,0)"); glow(c, 1100, 800, 500, "rgba(60,220,255,.26)", "rgba(60,220,255,0)");
    skyline(c, 800, 200, 470, "#121c2e", ["#5fe4ff", "#ffd98a"], .12); skyline(c, 900, 150, 420, "#0b1220", ["#ffd98a", "#5fe4ff", "#ff9cc4"], .3); skyline(c, 1010, 60, 250, "#060a12", ["#ffd98a", "#ffe9c4"], .3);
    const neon = (k, f) => { c.save(); c.shadowColor = k; c.shadowBlur = 34; c.strokeStyle = k; c.lineWidth = 7; c.lineJoin = c.lineCap = "round"; many(2, f); c.strokeStyle = "#fff"; c.shadowBlur = 0; c.lineWidth = 2; f(); c.restore(); };
    neon("#ff3d8b", () => { c.beginPath(); c.roundRect(1590, 420, 170, 250, 18); c.stroke(); }); neon("#5fe4ff", () => { c.stroke(new Path2D("M1690 455 L1632 556 L1672 556 L1656 636 L1720 526 L1678 526 Z")); }); neon("#5fe4ff", () => { c.beginPath(); c.arc(1330, 560, 62, 0, TAU); c.moveTo(1330, 498); c.lineTo(1330, 560); c.lineTo(1372, 582); c.stroke(); }); neon("#ffb84d", () => { c.beginPath(); c.moveTo(1230, 730); c.lineTo(1420, 730); c.lineTo(1385, 700); c.moveTo(1420, 730); c.lineTo(1385, 760); c.stroke(); });
    c.fillStyle = down(c, 1000, H, "#0a1120", "#1a2540"); c.fillRect(0, 1030, W, 50); many(420, () => { const x = rnd(-40, W), y = rnd(H), l = rnd(14, 44); line(c, `rgba(170,215,255,${rnd(.08, .38)})`, 1.6, x, y, x - l * .25, y + l); });
  },
  retro(c) {
    const P = 12, px = (x, y, w, h, f) => { c.fillStyle = f; c.fillRect(Math.round(x) * P, Math.round(y) * P, w * P, h * P); }; c.fillStyle = "#6cc4f5"; c.fillRect(0, 0, W, H);
    const cl = (x, y) => { px(x + 3, y, 7, 2, "#fff"); px(x + 1, y + 2, 12, 2, "#fff"); px(x, y + 4, 15, 2, "#fff"); px(x, y + 5, 15, 1, "#cfeafb"); }; [[98, 22], [132, 27], [4, 2], [60, 1], [120, 3], [146, 40]].forEach((a) => cl(...a));
    many(5, (i) => { const x = i * 40 - 6, h = 14 + (i * 7) % 11; for (let k = 0; k < h; k++) px(x + k, 78 - k, 2 * (h - k), 1, "#3f9e4a"); px(x + h - 2, 78 - h + 5, 2, 3, "#2c7a36"); px(x + h + 3, 78 - h + 9, 2, 3, "#2c7a36"); });
    px(0, 79, 160, 2, "#7ed957"); px(0, 81, 160, 1, "#4fae27"); for (let y = 82; y < 90; y += 4) for (let x = -2 + (y % 8 ? 0 : 4); x < 160; x += 8) { px(x, y, 8, 4, "#8a4f24"); px(x, y, 7, 3, "#c8783c"); px(x, y, 7, 1, "#e39a5b"); }
    const blk = (x, y, q) => { px(x, y, 7, 7, "#8a4a12"); px(x, y, 6, 6, q ? "#f8b92e" : "#c8783c"); px(x, y, 6, 1, q ? "#ffe07a" : "#e39a5b"); if (q) { px(x + 3, y + 1, 1, 1, "#fff"); px(x + 2, y + 2, 1, 1, "#fff"); px(x + 1, y + 3, 4, 1, "#fff"); px(x + 3, y + 4, 1, 1, "#fff"); px(x + 2, y + 5, 1, 1, "#fff"); } }; [[112, 44, 0], [119, 44, 1], [126, 44, 0], [133, 44, 1], [140, 44, 0], [126, 30, 1]].forEach((a) => blk(...a));
    [[113, 37], [134, 37], [141, 37], [106, 60], [100, 60]].forEach(([x, y]) => { px(x + 1, y, 3, 5, "#f8b92e"); px(x, y + 1, 5, 3, "#f8b92e"); px(x + 2, y + 1, 1, 3, "#fff3b0"); });
    px(140, 66, 3, 13, "#7a4522"); px(134, 58, 15, 8, "#2c8a3c"); px(136, 54, 11, 4, "#2c8a3c"); px(138, 51, 7, 3, "#2c8a3c"); px(136, 58, 3, 3, "#7ed957"); px(139, 54, 3, 2, "#7ed957"); px(143, 61, 3, 2, "#e8402e"); px(137, 63, 2, 2, "#e8402e");
    ["..kkkkk..", ".kbbbbbk.", ".kbwbwbk.", ".kbbbbbk.", ".kbbybbk.", ".kbyyybk.", ".kbbybbk.", ".kbbbbbk.", "..kkkkk..", "..k...k..", ".kk...kk."].forEach((r, y) => [...r].forEach((q, x) => q !== "." && px(118 + x, 68 + y, 1, 1, { k: "#1b1b2a", b: "#2f6bd8", w: "#fff", y: "#ffd84d" }[q]))); px(121, 65, 3, 3, "#c9d2dd");
  },
  synthwave(c) {
    sky(c, "#0c0a24", [.35, "#2a1145"], [.6, "#8a1f5c"], [.68, "#ff6a5a"], [.69, "#12081f"]); stars(c, 220, 560); glow(c, 1500, 560, 520, "rgba(255,90,130,.55)", "rgba(255,90,130,0)");
    c.save(); c.beginPath(); c.arc(1500, 560, 240, 0, TAU); c.clip(); c.fillStyle = down(c, 320, 800, "#ffe066", "#ff8a4c", "#ff2f7e"); c.fillRect(1240, 300, 520, 520); many(8, (i) => { c.fillStyle = "#6d1a52"; c.fillRect(1240, 560 + i * 26, 520, 4 + i * 2); }); c.restore();
    ridge(c, 745, 130, "#1a0d33", 120); c.fillStyle = down(c, 740, H, "#2b0f45", "#0b0718"); c.fillRect(0, 740, W, 340); c.save(); c.shadowColor = "#ff3d9a"; c.shadowBlur = 12; for (let i = 0; i < 15; i++) { const y = 740 + 340 * (i / 14) ** 2; line(c, "#ff4fa0", 2, 0, y, W, y); } for (let i = -24; i <= 24; i++) line(c, "#ff4fa0", 2, 1180 + i * 46, 740, 1180 + i * 330, H); c.restore();
    [[1110, 740], [1850, 740]].forEach(([x, y]) => { many(12, (i) => dot(c, x + Math.sin(i / 5) * 14, y - i * 20, 7, "#0a0616")); many(9, (i) => { const a = -2.9 + i * .34; c.strokeStyle = "#0a0616"; c.lineWidth = 12; c.lineCap = "round"; c.beginPath(); c.moveTo(x + 11, y - 225); c.quadraticCurveTo(x + Math.cos(a) * 60, y - 225 + Math.sin(a) * 80, x + Math.cos(a) * 120, y - 180 + Math.sin(a) * 60); c.stroke(); }); });
  },
  matrix(c) {
    c.fillStyle = "#010402"; c.fillRect(0, 0, W, H); glow(c, 1500, 560, 640, "rgba(20,160,70,.28)", "rgba(20,160,70,0)"); const S = "01アイウエオカキクケコサシスセソタチツテト0123456789ABCDEF<>/*+=$#";
    for (let x = 4; x < W; x += 24) many(2, () => { const n = rnd(8, 34) | 0, y = rnd(-300, H); for (let i = 0; i < n; i++) { c.font = "20px Mono,monospace"; c.fillStyle = i === n - 1 ? "#eafff0" : `rgba(43,232,107,${.08 + .82 * (i / n) ** 1.6})`; c.fillText(pick(S), x, y + i * 24); } });
    c.save(); c.shadowColor = "#2be86b"; c.shadowBlur = 40; c.fillStyle = "#2be86b"; c.globalAlpha = .85; c.fill(new Path2D("M1600 300 L1330 610 L1490 610 L1420 850 L1720 510 L1550 510 Z")); c.restore(); c.save(); c.clip(new Path2D("M1600 300 L1330 610 L1490 610 L1420 850 L1720 510 L1550 510 Z")); for (let y = 300; y < 860; y += 6) { c.fillStyle = "rgba(1,8,3,.45)"; c.fillRect(1300, y, 440, 2.500); } c.restore();
  },
  circuit(c) {
    c.fillStyle = ramp(c.createLinearGradient(0, 0, W, H), ["#0c4a2f", "#083522"]); c.fillRect(0, 0, W, H); c.lineJoin = "round"; const D = [[1, 0], [1, 1], [0, 1], [-1, 1], [-1, 0], [-1, -1], [0, -1], [1, -1]];
    many(170, () => { let x = Math.round(rnd(W) / 24) * 24, y = Math.round(rnd(H) / 24) * 24, d = rnd(8) | 0; const p = [x, y], k = pick(["#1b7a4e", "#1f8a58", "#17694a", "#c9a03e"]); many(4, () => { const l = (rnd(2, 8) | 0) * 24; x += D[d][0] * l; y += D[d][1] * l; p.push(x, y); d = (d + pick([1, 7]) + 8) % 8; }); line(c, k, 5, ...p); [[p[0], p[1]], [x, y]].forEach(([a, b]) => { dot(c, a, b, 10, "#d9b252"); dot(c, a, b, 4.500, "#062a1a"); }); });
    many(13, (i) => { const o = 1380 + i * 28; [[o, 330, 12, 60], [o, 790, 12, 60]].forEach((r) => box(c, ...r, 2, "#d9c58a")); }); many(13, (i) => { const o = 398 + i * 29; [[1290, o, 60, 12], [1750, o, 60, 12]].forEach((r) => box(c, ...r, 2, "#d9c58a")); });
    box(c, 1340, 380, 420, 420, 16, "#15181c"); box(c, 1352, 392, 396, 396, 10, "#23282e"); dot(c, 1385, 425, 11, "#15181c"); c.fillStyle = "#e8c25a"; c.fill(new Path2D("M1588 450 L1450 615 L1535 615 L1505 740 L1652 560 L1562 560 Z"));
    many(14, () => at(c, rnd(W), rnd(H), pick([0, Math.PI / 2]), 1, () => { box(c, 0, 0, 46, 20, 3, "#caa55a"); box(c, 10, 0, 26, 20, 0, pick(["#1b1e22", "#7a4a22", "#2b2f36"])); }));
  },
  blueprint(c) {
    c.fillStyle = ramp(c.createRadialGradient(1200, 500, 100, 1000, 540, 1300), ["#2f72b5", "#174273"]); c.fillRect(0, 0, W, H); for (let x = 0; x < W; x += 24) line(c, x % 120 ? "rgba(255,255,255,.08)" : "rgba(255,255,255,.2)", 1, x, 0, x, H); for (let y = 0; y < H; y += 24) line(c, y % 120 ? "rgba(255,255,255,.08)" : "rgba(255,255,255,.2)", 1, 0, y, W, y);
    const k = "rgba(255,255,255,.92)"; c.font = "26px Draft"; c.lineWidth = 3.500; c.strokeStyle = k; c.fillStyle = k; const rr = (...a) => { c.beginPath(); c.roundRect(...a); c.stroke(); };
    rr(1420, 430, 190, 350, 44); rr(1436, 446, 158, 318, 32); rr(1452, 300, 126, 130, 6); rr(1476, 334, 26, 34, 3); rr(1528, 334, 26, 34, 3); c.stroke(new Path2D("M1534 500 L1470 612 L1510 612 L1494 712 L1562 588 L1520 588 Z")); c.setLineDash([16, 8, 4, 8]); line(c, k, 1.800, 1515, 262, 1515, 830); line(c, k, 1.800, 1380, 605, 1650, 605); c.setLineDash([]);
    const dim = (x1, y1, x2, y2, s, tx, ty) => { line(c, k, 2, x1, y1, x2, y2); const v = x1 === x2; [[x1, y1, 1], [x2, y2, -1]].forEach(([x, y, d]) => v ? poly(c, k, x, y, x - 6, y + 16 * d, x + 6, y + 16 * d) : poly(c, k, x, y, x + 16 * d, y - 6, x + 16 * d, y + 6)); c.fillStyle = k; c.fillText(s, tx, ty); };
    dim(1690, 300, 1690, 780, "58 mm", 1706, 548); dim(1420, 850, 1610, 850, "21 mm", 1478, 840); line(c, k, 1.500, 1580, 300, 1710, 300); line(c, k, 1.500, 1600, 780, 1710, 780); line(c, k, 1.500, 1420, 750, 1420, 866); line(c, k, 1.500, 1610, 750, 1610, 866);
    c.lineWidth = 2.500; c.strokeStyle = k; c.beginPath(); c.arc(1250, 640, 92, 0, TAU); c.stroke(); c.beginPath(); c.arc(1250, 640, 60, 0, TAU); c.stroke(); many(12, (i) => { const a = i * TAU / 12; line(c, k, 2, 1250 + Math.cos(a) * 92, 640 + Math.sin(a) * 92, 1250 + Math.cos(a) * 108, 640 + Math.sin(a) * 108); }); line(c, k, 1.500, 1330, 580, 1414, 520); c.fillText("detail A", 1200, 790);
  },
  carbon(c) {
    c.fillStyle = "#141517"; c.fillRect(0, 0, W, H); const s = 14; for (let y = 0; y < H / s; y++) for (let x = 0; x < W / s; x++) { const v = (x + y) % 4 < 2; c.fillStyle = v ? down(c, y * s, y * s + s, "#383b40", "#1d1f22") : ramp(c.createLinearGradient(x * s, 0, x * s + s, 0), ["#0f1012", "#26282c"]); c.fillRect(x * s, y * s, s - 1, s - 1); }
    glow(c, 1500, 300, 800, "rgba(255,255,255,.16)", "rgba(255,255,255,0)"); poly(c, "#c8102e", 1560, 0, 1700, 0, 1240, H, 1100, H); poly(c, "#f4f5f7", 1722, 0, 1744, 0, 1284, H, 1262, H); poly(c, "#7d0a1c", 1100, H, 1240, H, 1252, 1050, 1113, 1050);
    at(c, 1610, 620, 0, 1, () => { c.lineCap = "butt"; for (let i = 0; i <= 40; i++) { const a = 2.36 + i * 4.71 / 40, r = i % 5 ? 172 : 156; line(c, i > 31 ? "#ff3b4e" : "#f4f5f7", i % 5 ? 3 : 7, Math.cos(a) * r, Math.sin(a) * r, Math.cos(a) * 190, Math.sin(a) * 190); } c.strokeStyle = "#8d929b"; c.lineWidth = 8; c.beginPath(); c.arc(0, 0, 212, 0, TAU); c.stroke(); poly(c, "#ff3b4e", Math.cos(5.900) * 150, Math.sin(5.900) * 150, 9, 12, -8, -10); dot(c, 0, 0, 24, "#2b2e33"); dot(c, 0, 0, 12, "#9aa0aa"); c.fillStyle = "#f4f5f7"; c.font = "700 44px Chakra"; c.textAlign = "center"; c.fillText("BOOT", 0, 118); c.textAlign = "left"; });
  },
  party(c) {
    c.fillStyle = "#ffedd2"; c.fillRect(0, 0, W, H); const K = ["#ff6b4a", "#12b28e", "#ffc13d", "#2f6bd8", "#ff9ec2"];
    [[1640, 420, 190, "#ffc13d"], [1330, 740, 150, "#12b28e"], [60, 1000, 200, "#ff9ec2"], [1880, 1000, 210, "#2f6bd8"], [470, 20, 120, "#ff6b4a"]].forEach(([x, y, r, k]) => dot(c, x, y, r, k)); c.save(); c.beginPath(); c.arc(1640, 420, 190, 0, TAU); c.clip(); for (let y = 240; y < 620; y += 22) for (let x = 1440; x < 1840; x += 22) dot(c, x, y, 4, "#fff"); c.restore(); poly(c, "#ff6b4a", 1530, 860, 1700, 560, 1840, 850); c.save(); c.beginPath(); c.moveTo(1530, 860); c.lineTo(1700, 560); c.lineTo(1840, 850); c.clip(); for (let i = 0; i < 40; i++) line(c, "rgba(255,255,255,.55)", 5, 1300 + i * 26, 900, 1500 + i * 26, 540); c.restore();
    const wave = (x, y, a, k) => at(c, x, y, a, 1, () => { c.strokeStyle = k; c.lineWidth = 13; c.lineJoin = c.lineCap = "round"; c.beginPath(); many(7, (i) => c.lineTo(i * 32, i % 2 ? 26 : 0)); c.stroke(); }); wave(1220, 400, .2, "#2f6bd8"); wave(1420, 330, -.3, "#ff9ec2"); wave(1160, 880, -.1, "#ff6b4a"); wave(1500, 1030, .1, "#12b28e"); wave(10, 560, 1.4, "#2f6bd8"); wave(900, 40, .1, "#ffc13d");
    many(120, () => at(c, rnd(W), rnd(H), rnd(TAU), rnd(.7, 1.6), () => { const k = pick(K), t = rnd(4) | 0; if (t === 0) dot(c, 0, 0, 8, k); else if (t === 1) poly(c, k, -10, 9, 0, -10, 10, 9); else if (t === 2) { line(c, k, 6, -10, 0, 10, 0); line(c, k, 6, 0, -10, 0, 10); } else { c.strokeStyle = k; c.lineWidth = 5; c.beginPath(); c.arc(0, 0, 11, 0, Math.PI); c.stroke(); } }));
  }
};

/* Drawn on top of the cards */
const TOP = {
  christmas(c) {
    const cap = (x, w, y) => { c.fillStyle = "#fff"; c.beginPath(); c.moveTo(x + 14, y + 6); for (let i = 0; i <= w - 28; i += 4) c.lineTo(x + 14 + i, y - 9 - 5 * Math.sin(i / 46) - 3 * Math.sin(i / 17)); for (let i = w - 28; i >= 0; i -= 4) c.lineTo(x + 14 + i, y + 9 + 9 * Math.max(0, Math.sin(i / 21 + x)) + 5 * Math.sin(i / 53)); c.closePath(); c.shadowColor = "rgba(0,20,40,.3)"; c.shadowBlur = 8; c.shadowOffsetY = 3; c.fill(); c.shadowColor = "transparent"; };
    [[72, 408, 64], [72, 408, 608], [72, 408, 856], [508, 1340, 64], [508, 1340, 916]].forEach((a) => cap(...a));
    const cols = ["#ff4d4d", "#ffd24d", "#4fd08a", "#5fc0ff"]; let n = 0; for (let s = 0; s < 6; s++) { const x0 = 540 + s * 212, w = 212; c.strokeStyle = "#0a1f1a"; c.lineWidth = 3; c.beginPath(); c.moveTo(x0, 238); c.quadraticCurveTo(x0 + w / 2, 268, x0 + w, 238); c.stroke(); for (let i = 1; i < 5; i++) { const t = i / 5, x = x0 + w * t, y = 238 + 60 * t * (1 - t), k = cols[n++ % 4]; glow(c, x, y + 11, 26, k + "aa", k + "00"); c.fillStyle = k; c.beginPath(); c.ellipse(x, y + 11, 6.500, 10, 0, 0, TAU); c.fill(); } }
    at(c, 322, 236, .42, .92, () => { c.fillStyle = "#d3202e"; c.beginPath(); c.moveTo(-62, 8); c.quadraticCurveTo(-40, -92, 44, -86); c.quadraticCurveTo(96, -76, 92, -22); c.quadraticCurveTo(66, -48, 40, -40); c.quadraticCurveTo(58, -18, 62, 8); c.fill(); box(c, -76, -4, 152, 34, 17, "#fff"); dot(c, 92, -14, 19, "#fff"); });
  },
  halloween(c) {
    c.strokeStyle = "rgba(255,241,222,.4)"; c.lineWidth = 1.800; const web = (x, y, sx) => { many(6, (i) => { const a = i * Math.PI / 10; line(c, "rgba(255,241,222,.4)", 1.800, x, y, x + sx * Math.cos(a) * 150, y + Math.sin(a) * 150); }); for (let r = 32; r < 150; r += 28) { c.beginPath(); many(6, (i) => { const a = i * Math.PI / 10, b = a - Math.PI / 20, q = [x + sx * Math.cos(a) * r, y + Math.sin(a) * r]; if (i) c.quadraticCurveTo(x + sx * Math.cos(b) * r * .84, y + Math.sin(b) * r * .84, ...q); else c.moveTo(...q); }); c.stroke(); } }; web(1844, 160, -1); web(76, 68, 1);
    line(c, "rgba(255,241,222,.6)", 2, 1700, 236, 1700, 330); dot(c, 1700, 344, 15, "#0c0806"); dot(c, 1700, 326, 9, "#0c0806"); many(8, (i) => { const s = i < 4 ? -1 : 1, k = i % 4; line(c, "#0c0806", 3, 1700, 340, 1700 + s * 26, 322 + k * 11, 1700 + s * 34, 336 + k * 13); });
  },
  newyear(c) { many(60, () => at(c, rnd(508, 1848), rnd(66, 130), rnd(TAU), 1, () => { c.globalAlpha = rnd(.3, .8); c.fillStyle = pick(["#ffd166", "#fff1c4", "#d99a2b"]); c.fillRect(0, 0, rnd(6, 13), 4); c.globalAlpha = 1; })); }
};

/* The outlines of the cards. "flow" is the shape the other styles have too. */
function cards(shape) {
  const R = [[72, 64, 408, 516], [72, 608, 408, 220], [72, 856, 408, 160], [508, 64, 1340, 824], [508, 916, 1340, 100]];
  return R.map(([x, y, w, h]) => {
    const X = x + w, Y = y + h;
    if (shape === "cut") return `M${x + 34} ${y}H${X}V${Y - 34}L${X - 34} ${Y}H${x}V${y + 34}Z`;
    if (shape === "pixel") return `M${x + 12} ${y}H${X - 12}V${y + 6}H${X - 6}V${y + 12}H${X}V${Y - 12}H${X - 6}V${Y - 6}H${X - 12}V${Y}H${x + 12}V${Y - 6}H${x + 6}V${Y - 12}H${x}V${y + 12}H${x + 6}V${y + 6}H${x + 12}Z`;
    const r = Math.min(44, h / 2); return `M${x + r} ${y}H${X - r}A${r} ${r} 0 0 1 ${X} ${y + r}V${Y - r}A${r} ${r} 0 0 1 ${X - r} ${Y}H${x + r}A${r} ${r} 0 0 1 ${x} ${Y - r}V${y + r}A${r} ${r} 0 0 1 ${x + r} ${y}Z`;
  });
}

async function skin(id) {
  const s = SKINS[id], b = document.body, svg = document.getElementById("shapes"), css = b.style;
  await Promise.all(["Christmas", "Playfair", "Pacifico", "Fredoka", "Creepster", "Orbitron", "Chakra", "Pixel", "Mono", "Draft"].filter((f) => f === s.font || (f === "Mono" && id === "matrix")).map((f) => document.fonts.load(`40px ${f}`)));
  b.classList.add("skin", s.shape, "f-" + s.font); if (s.base === "dark") b.classList.add("dark");
  for (const k of ["ink", "mute", "card", "line", "soft", "chip", "dot", "accent"]) css.setProperty("--" + k, s[k]);
  css.setProperty("--by", s.by ?? "#1f8bff");  // "bytes" is always blue
  css.backgroundImage = "none"; css.setProperty("--name", `"${s.font}"`);
  const layer = (f, z) => { const e = document.createElement("canvas"); e.width = W; e.height = H; e.style.cssText = `position:absolute;left:0;top:0;z-index:${z}`; b.prepend(e); if (f) { seed = 7 + id.length * 131 + id.charCodeAt(0); f(e.getContext("2d")); } };
  layer(TOP[id], 5); layer(DRAW[id], -1);
  /* Behind the menu text the card is solid, further to the right the drawing shows through */
  const see = b.classList.contains("text") ? .65 : s.see;  // iPXE writes small letters over the whole width
  const g = `<defs><linearGradient id="fade" gradientUnits="userSpaceOnUse" x1="508" x2="1848" y1="0" y2="0"><stop offset=".38" stop-color="${s.card}" stop-opacity=".95"/><stop offset=".72" stop-color="${s.card}" stop-opacity="${see + .25}"/><stop offset="1" stop-color="${s.card}" stop-opacity="${see + .1}"/></linearGradient></defs>`;
  const all = s.shape === "flow" ? [...svg.querySelectorAll("path")].map((p) => p.getAttribute("d")) : cards(s.shape), menu = 3;
  /* The title row keeps a solid background */
  svg.innerHTML = g + all.map((d, i) => `<path d="${d}" style="fill:${i === menu ? "url(#fade)" : s.card};${i === menu ? "" : "fill-opacity:.95"}"/>`).join("");
  css.setProperty("--sel", s.sel);
  /* "demo": a few rows, for the examples in the app */
  if (b.classList.contains("demo")) {
    const rows = [["Windows", "#0b63e5"], ["Linux", "#e95420"], ["Server & NAS", "#0a7f8f"], ["Tools & rescue", "#c98212"], ["My files", "#5d6878"], ["FlashrNet", "#2f8f5b"]];
    b.insertAdjacentHTML("beforeend", rows.map(([n, k], i) => `<div class="row${i === 1 ? " on" : ""}" style="top:${284 + i * 84}px"><i style="background:${k}"></i>${n}</div>`).join(""));
  }
}
