#!/usr/bin/env python3
"""Builds the Flashr-Deployer logo: the Flashr logo with "-DEPLOYER" in the same letters (Sora Bold, slanted).
Needs fonttools. Run from the root of the repo."""
import re
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.boundsPen import BoundsPen

BASE, CAP, END, GAP = 415.775, 171.55, 1283.9, 36  # line and height of the letters, right side of FLASHR, space between letters
b = "src/assets/brand/"
font = instantiateVariableFont(TTFont(b + "Sora.ttf"), {"wght": 700})
glyphs, names = font.getGlyphSet(), font.getBestCmap()
bounds = lambda c: (lambda p: (glyphs[names[ord(c)]].draw(p), p.bounds)[1])(BoundsPen(glyphs))
k = CAP / bounds("H")[3]
s = open(b + "logo-light.svg").read()
x = END + GAP - 6
out = f'<path fill="url(#agd)" d="M{x:.1f} 343.4H{x + 62:.1f}V311.4H{x:.1f}Z"/>\n'
x += 62 + GAP - 4
for i, c in enumerate("DEPLOYER"):
    l, _, r, _ = bounds(c)
    # Letters with an open side stand a little closer
    if i and "DEPLOYER"[i - 1:i + 1] in ("PL", "LO", "OY", "YE"): x -= {"PL": 2, "LO": 14, "OY": 20, "YE": 14}["DEPLOYER"[i - 1:i + 1]]
    pen = SVGPathPen(glyphs, lambda v: f"{v:.1f}".rstrip("0").rstrip("."))
    glyphs[names[ord(c)]].draw(TransformPen(pen, (k, 0, 0, -k, x - l * k, BASE)))
    out += f'<path fill="{"url(#agr2)" if i == 7 else "#0B1020"}" d="{pen.getCommands()}"/>\n'
    last, x = x, x + (r - l) * k + GAP
g = re.search(r'<linearGradient id="agr".*?</linearGradient>', s).group(0)
def moved(name, to):
    dx = to - 1135.15
    return re.sub(r'(x[12])="([\d.-]+)"', lambda m: f'{m[1]}="{float(m[2]) + dx:.1f}"', g.replace('id="agr"', f'id="{name}"'))
s = s.replace(g, g + moved("agr2", last) + moved("agd", END + GAP - 50))
s = s.replace("</g>\n</svg>", out + "</g>\n</svg>") if "</g>\n</svg>" in s else s[:s.rindex("</g>")] + out + s[s.rindex("</g>"):]
w = x - GAP + 100 - 75.3
s = re.sub(r'viewBox="[^"]*" width="\d+" height="\d+"', f'viewBox="75.3 91.7 {w:.1f} 409.3" width="{w:.0f}" height="409"', s).replace("<title>Flashr<", "<title>Flashr-Deployer<")
open(b + "logo-deployer.svg", "w").write(s)
