#!/usr/bin/env python3
"""Maakt het Flashr-thema voor het menu met Secure Boot.
De ondertekende GRUB weigert eigen lettertypes, maar plaatjes mogen wel. Daarom staat elke regel als plaatje (icoon + naam)
klaar en staan de vaste teksten in de achtergrond.
Gebruik: sbthema.py thema-map uitvoer-map icoon=naam ... (plaatjes heten r0, r1, ... in volgorde)"""
import subprocess, sys
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

src, out, rows = Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3:]
(out / "icons").mkdir(parents=True, exist_ok=True)
INK, MUTED, GREEN, TINT = "#0A1020", "#566176", "#116A45", (214, 230, 252)
WIDE = 620

def font(style, size):
    p = subprocess.run(["fc-match", "-f", "%{family}|%{file}", f"Inter:style={style}"], capture_output=True, text=True).stdout.split("|")
    if "Inter" not in p[0]: sys.exit("Lettertype Inter ontbreekt (pakket fonts-inter)")
    return ImageFont.truetype(p[1], size)

for i, r in enumerate(rows):
    icon, name = r.split("=", 1)
    f = font("SemiBold", 24)
    if f.getlength(name) > WIDE - 74:
        while f.getlength(name + "…") > WIDE - 74: name = name[:-1]
        name += "…"
    im = Image.new("RGBA", (WIDE, 52), (255, 255, 255, 0))
    im.paste(Image.open(src / "icons" / f"{icon}.png").convert("RGBA"), (0, 0))
    ImageDraw.Draw(im).text((74, 26), name, font=f, fill=INK, anchor="lm")
    im.save(out / "icons" / f"r{i}.png")

bg = Image.open(src / "background.png").convert("RGB"); W, H = bg.size; d = ImageDraw.Draw(bg)
d.text((W * .83, H * .08 + 15), "Secure Boot", font=font("Regular", 18), fill=GREEN, anchor="lm")
d.text((W * .28 + 10, H * .87 + 26), "Enter: start    Secure Boot is on: only prepared systems are listed", font=font("Regular", 24), fill=MUTED, anchor="lm")
bg.save(out / "background.png")

for p in src.glob("*.png"):
    if p.name.startswith("select_"):  # lichte balk, want de tekst in het plaatje blijft donker
        im = Image.open(p).convert("RGBA"); a = im.getchannel("A")
        im = Image.new("RGBA", im.size, (*TINT, 255)); im.putalpha(a); im.save(out / p.name)
    elif p.name.startswith("scrollbar_"): (out / p.name).write_bytes(p.read_bytes())
t = []
for line in (src / "theme.txt").read_text().split("# Keys")[0].splitlines():
    k = line.strip().split(" ")[0]
    if k.startswith("terminal-"): continue
    if k in ("item_font", "selected_item_font"): line = f'    {k} = "Unifont Regular 16"'
    if k == "icon_width": line = f"    icon_width = {WIDE}"
    if k == "item_icon_space": line = "    item_icon_space = 0"
    if k in ("item_color", "selected_item_color"): line = f'    {k} = "#FFFFFF00"'  # de naam zelf is onzichtbaar, die staat in het plaatje
    t.append(line)
(out / "theme.txt").write_text("\n".join(t) + "\n")
