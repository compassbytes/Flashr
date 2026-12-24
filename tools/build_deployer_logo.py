#!/usr/bin/env python3
"""Builds the Flashr-Deployer logo: the Flashr logo with DEPLOYER on a blue label.
The label is as high as the letters and leans the same way. Needs fonttools. Run from the root of the repo."""
import re
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.boundsPen import BoundsPen

BASE, CAP, END = 415.775, 171.55, 1283.9  # line and height of the letters, right side of FLASHR
SPACE, PAD, SIZE, GAP = 40, 52, 0.52, 21  # before the label, inside it, letters compared to FLASHR, between letters
CLOSER = {"PL": 1, "LO": 8, "OY": 11, "YE": 8}  # letters with an open side stand a little closer
b = "src/assets/brand/"
font = instantiateVariableFont(TTFont(b + "Sora.ttf"), {"wght": 700})
glyphs, names = font.getGlyphSet(), font.getBestCmap()
bounds = lambda c: (lambda p: (glyphs[names[ord(c)]].draw(p), p.bounds)[1])(BoundsPen(glyphs))
k = CAP * SIZE / bounds("H")[3]
line = BASE - CAP * (1 - SIZE) / 2
left = END + SPACE
x, text = left + PAD, ""
for i, c in enumerate("DEPLOYER"):
    l, _, r, _ = bounds(c)
    x -= CLOSER.get("DEPLOYER"[max(i - 1, 0):i + 1], 0)
    pen = SVGPathPen(glyphs, lambda v: f"{v:.1f}".rstrip("0").rstrip("."))
    glyphs[names[ord(c)]].draw(TransformPen(pen, (k, 0, 0, -k, x - l * k, line)))
    text += pen.getCommands()
    x += (r - l) * k + GAP
right = x - GAP + PAD
label = f'<rect x="{left:.1f}" y="{BASE - CAP:.1f}" width="{right - left:.1f}" height="{CAP}" rx="16" fill="url(#adp)"/><path fill="#fff" d="{text}"/>\n'
blue = f'<linearGradient id="adp" gradientUnits="userSpaceOnUse" x1="{left:.0f}" y1="0" x2="{right:.0f}" y2="0"><stop offset="0" stop-color="#1F5BFF"/><stop offset="1" stop-color="#22A8F5"/></linearGradient>'
for tone in ("light", "dark"):
    s = open(f"{b}logo-{tone}.svg").read()
    s = s.replace("</defs>", blue + "</defs>", 1)
    s = s[:s.rindex("</g>")] + label + s[s.rindex("</g>"):]
    w = right + 100 - 75.3
    s = re.sub(r'viewBox="[^"]*" width="\d+" height="\d+"', f'viewBox="75.3 91.7 {w:.1f} 409.3" width="{w:.0f}" height="409"', s, count=1).replace("<title>Flashr<", "<title>Flashr-Deployer<")
    open(f"{b}logo-deployer{'' if tone == 'light' else '-dark'}.svg", "w").write(s)
