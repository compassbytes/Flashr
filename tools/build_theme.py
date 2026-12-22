"""Bouwt de afbeeldingen van het Flashr GRUB/Ventoy-thema.

Gebruik: python3 build_theme.py <uitvoermap>
Kleuren zijn tijdelijk tot de definitieve huisstijl er is.
"""
import sys
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter, ImageFont

OUT = Path(sys.argv[1])
LOGO = sys.argv[2]
SORA = sys.argv[3]
W, H = 1920, 1080

NAVY = (11, 16, 32)       # Inkt #0B1020
PANEL = (17, 24, 46)
PANEL_EDGE = (36, 50, 92)
BLUE = (11, 99, 229)       # Compassbytes-blauw #0B63E5
LOGO_BLUE = (31, 91, 255)  # blauw uit het logo #1F5BFF
CYAN = (34, 199, 245)      # Cyaan #22C7F5
TEXT = (240, 244, 252)
MUTED = (138, 152, 190)

FONT_DIR = "/usr/share/fonts/opentype/inter/"
bold = lambda s: ImageFont.truetype(FONT_DIR + "Inter-Bold.otf", s)
reg = lambda s: ImageFont.truetype(FONT_DIR + "Inter-Regular.otf", s)
sora = lambda s: ImageFont.truetype(SORA, s)
semi = lambda s: ImageFont.truetype(FONT_DIR + "Inter-SemiBold.otf", s)


def glow(img, center, radius, color, strength):
    layer = Image.new("RGBA", img.size, (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    x, y = center
    d.ellipse([x - radius, y - radius, x + radius, y + radius], fill=color + (strength,))
    layer = layer.filter(ImageFilter.GaussianBlur(radius / 2))
    img.alpha_composite(layer)


def bolt(d, x, y, s, color):
    # Eenvoudige bliksemschicht, s = hoogte in pixels
    pts = [(0.55, 0), (0.05, 0.58), (0.42, 0.58), (0.30, 1.0), (0.95, 0.38), (0.55, 0.38), (0.70, 0)]
    d.polygon([(x + px * s * 0.7, y + py * s) for px, py in pts], fill=color)


import os
# Stijl: FLASHR_STYLE=light|dark|navy (dark = grafiet). Donkere stijlen: logo met witte letters als 2e argument.
STYLE = os.environ.get("FLASHR_STYLE") or ("dark" if os.environ.get("FLASHR_DARK") == "1" else "light")
DARK = STYLE != "light"
SEL = (11, 99, 229)        # selectiebalk
DOTS = (11, 99, 229)
SCROLL = ((238, 241, 246), (201, 214, 234))
DESK = (234, 239, 247)     # bureaublad achter het "venster"
WIN = (255, 255, 255)
SOFT = (244, 246, 249)
INK = (11, 16, 32)
NAVYC = (2, 27, 69)        # Compassbytes-navy #021B45
GREY = (107, 119, 140)
FLASH = (30, 155, 255)     # flitsblauw voor "bytes"
EDGE = (232, 237, 244)     # rand van kaarten
KEYEDGE = (225, 231, 240)
LINE = (236, 240, 245)
DISC = (236, 243, 255)     # rondje achter het merkteken
SHADOW = (20, 40, 90)
TILE = (244, 247, 252); TILE_EDGE = (226, 233, 243)
TINTS = [(214, 230, 252), (208, 236, 250), (220, 228, 252)]; TINT_EDGE = (196, 216, 244)
CHIP = (230, 246, 237); CHIP_EDGE = (196, 232, 210); CHIP_DOT = (200, 236, 214)
if DARK:
    DESK = (9, 14, 28)
    WIN = (17, 24, 42)
    SOFT = (27, 36, 60)
    INK = (236, 241, 250)
    NAVYC = (236, 241, 250)
    GREY = (146, 158, 186)
    EDGE = (36, 48, 78)
    KEYEDGE = (48, 62, 96)
    LINE = (36, 48, 78)
    DISC = (30, 44, 76)
    SHADOW = (0, 0, 0)
    TILE = (19, 27, 47); TILE_EDGE = (31, 42, 68)
    TINTS = [(22, 46, 92), (18, 52, 78), (28, 40, 88)]; TINT_EDGE = (38, 70, 130)
    CHIP = (16, 52, 36); CHIP_EDGE = (30, 92, 60); CHIP_DOT = (26, 84, 54)
    DOTS = (31, 182, 240)
    SCROLL = ((30, 40, 66), (64, 84, 128))
if STYLE == "navy":   # Compassbytes-navy #021B45
    DESK = (1, 12, 34); WIN = (2, 27, 69); SOFT = (10, 42, 96)
    GREY = (150, 172, 210); EDGE = (22, 56, 112); KEYEDGE = (34, 72, 136); LINE = (22, 56, 112)
    DISC = (14, 50, 110)
    TILE = (3, 22, 56); TILE_EDGE = (12, 40, 90)
    TINTS = [(10, 58, 140), (8, 70, 120), (20, 50, 130)]; TINT_EDGE = (40, 96, 180)
    SCROLL = ((12, 40, 90), (50, 90, 160))
if STYLE == "dark":  # Donker = grafiet: neutraal donkergrijs, geen blauw in vlakken
    DESK = (14, 15, 17); WIN = (30, 31, 34); SOFT = (44, 46, 50)
    GREY = (160, 163, 170); EDGE = (52, 54, 59); KEYEDGE = (64, 66, 72); LINE = (52, 54, 59)
    DISC = (50, 52, 57)
    TILE = (24, 25, 28); TILE_EDGE = (38, 40, 44)
    TINTS = [(48, 50, 55), (56, 58, 63), (42, 44, 48)]; TINT_EDGE = (74, 77, 83)
    SEL = (88, 92, 100); DOTS = (150, 155, 165)
    SCROLL = ((44, 46, 50), (90, 94, 102))
MARK = OUT.parent / "_mark.png"


def f_poly(d, cx, cy, sc, fill):
    """De F uit het logo (zelfde pad als op het opstartscherm), schuin als een /."""
    import math
    pts = [(237.7, 264.5), (292.8, 264.5), (286.6, 285.3), (260.6, 285.3), (256.4, 301.9), (284.5, 301.9),
           (232.5, 395.5), (245.0, 323.8), (223.2, 323.8)]
    a = math.radians(14)
    out = []
    for x, y in pts:
        x, y = x - 258, y - 330
        out.append((cx + (x * math.cos(a) - y * math.sin(a)) * sc, cy + (x * math.sin(a) + y * math.cos(a)) * sc))
    d.polygon(out, fill=fill)


def vgrad(size, top, bottom):
    g = Image.new("RGBA", (1, 256))
    for i in range(256):
        t = i / 255
        g.putpixel((0, i), tuple(int(top[j] + (bottom[j] - top[j]) * t) for j in range(3)) + (255,))
    return g.resize(size)


def tiles(size, S, win_mask):
    """Strak, licht raster van afgeronde tegels met een paar zachtblauwe tegels en dunne
    blauwe lijntjes precies in het midden van de voegen. Alleen buiten het venster."""
    import random, numpy as np
    rnd = random.Random(5)
    lay = Image.new("RGBA", size, (0, 0, 0, 0))
    d = ImageDraw.Draw(lay)
    cell, gap, r = 96, 12, 22
    ox, oy = -18, -30            # raster loopt mooi af aan de randen
    cols, rows = W // cell + 2, H // cell + 2
    def box(c, rr):
        x0, y0 = ox + c * cell + gap / 2, oy + rr * cell + gap / 2
        return [x0, y0, x0 + cell - gap, y0 + cell - gap]
    # zachte schaduw voor een beetje diepte
    shm = Image.new("L", size, 0); sd = ImageDraw.Draw(shm)
    for rr in range(rows):
        for c in range(cols):
            b = box(c, rr)
            sd.rounded_rectangle([v * S for v in (b[0], b[1] + 3, b[2], b[3] + 3)], radius=r * S, fill=26)
    sh = Image.new("RGBA", size, (0, 0, 0, 0) if DARK else (40, 70, 130, 0)); sh.putalpha(shm.filter(ImageFilter.GaussianBlur(4 * S)))
    lay.alpha_composite(sh)
    d = ImageDraw.Draw(lay)
    tints = TINTS
    for rr in range(rows):
        for c in range(cols):
            b = [v * S for v in box(c, rr)]
            if rnd.random() < 0.09:
                t = tints[rnd.randrange(3)]
                d.rounded_rectangle(b, radius=r * S, fill=t + (255,), outline=TINT_EDGE + (255,), width=2 * S)
            else:
                d.rounded_rectangle(b, radius=r * S, fill=TILE + (255,), outline=TILE_EDGE + (255,), width=2 * S)
    # lijntjes in het midden van de voegen: hoek om een tegel heen, uiteinden vervagen
    lines = Image.new("RGBA", size, (0, 0, 0, 0)); ld = ImageDraw.Draw(lines)
    fade = Image.new("L", size, 0); fd = ImageDraw.Draw(fade)
    g = gap / 2
    R = r + g                    # straal van de lijn rond de tegelhoek
    for rr in range(rows):
        for c in range(cols):
            if rnd.random() > 0.075: continue
            x0, y0, x1, y1 = box(c, rr)
            col = (130, 135, 145, 255) if STYLE == "dark" else ((31, 182, 240, 255) if rnd.random() < .5 else (11, 99, 229, 255))
            k = rnd.randrange(4)            # welke hoek: 0=rb 1=lb 2=rt 3=lt
            cx = x1 - r if k in (0, 2) else x0 + r
            cy = y1 - r if k in (0, 1) else y0 + r
            sx = 1 if k in (0, 2) else -1
            sy = 1 if k in (0, 1) else -1
            start = {0: 0, 1: 90, 2: 270, 3: 180}[k]
            L = cell * 0.9
            ld.arc([(cx - R) * S, (cy - R) * S, (cx + R) * S, (cy + R) * S], start, start + 90, fill=col, width=int(2.5 * S))
            ex, ey = cx + sx * R, cy + sy * R
            ld.line([ex * S, cy * S, ex * S, (cy - sy * L) * S], fill=col, width=int(2.5 * S))
            ld.line([cx * S, ey * S, (cx - sx * L) * S, ey * S], fill=col, width=int(2.5 * S))
            fd.ellipse([(ex - L) * S, (ey - L) * S, (ex + L) * S, (ey + L) * S], fill=255)
    fa = np.array(fade.filter(ImageFilter.GaussianBlur(30 * S))).astype(np.float32) / 255
    la = np.array(lines.getchannel("A")).astype(np.float32) * np.clip(fa * 1.5, 0, 1) * 0.85
    lines.putalpha(Image.fromarray(la.astype(np.uint8)))
    lay.alpha_composite(lines.filter(ImageFilter.GaussianBlur(4 * S)))
    lay.alpha_composite(lines)
    # niets binnen het venster
    a = np.array(lay.getchannel("A")).astype(np.float32) * (1 - np.array(win_mask).astype(np.float32) / 255)
    lay.putalpha(Image.fromarray(a.clip(0, 255).astype(np.uint8)))
    return lay


def background():
    """Licht venster zoals de app; links een staande zwarte USB-stick zoals op het opstartscherm,
    met printplaatsporen die het menu in lopen."""
    import numpy as np
    import math
    S = 4
    img = Image.new("RGBA", (W * S, H * S), DESK + (255,))
    d = ImageDraw.Draw(img)
    k = lambda *v: [x * S for x in v]
    # vensterorm: tabblad + lichaam + holle bocht
    m = Image.new("L", img.size, 0)
    md = ImageDraw.Draw(m)
    # een doorlopende S-bocht: hoek tabblad (r 45) gaat naadloos over in de holle bocht (r 45)
    r = 45
    path = [(90, 200)]
    arc = lambda cx, cy, a0, a1, n=48: [(cx + r * math.cos(math.radians(a0 + (a1 - a0) * i / n)),
                                        cy + r * math.sin(math.radians(a0 + (a1 - a0) * i / n))) for i in range(n + 1)]
    path += arc(90 + r, 60 + r, 180, 270)
    path += arc(560 - r, 60 + r, 270, 360)
    path += arc(560 + r, 150 - r, 180, 90)
    path += [(560 + r, 200)]
    md.polygon([(x * S, y * S) for x, y in path], fill=255)
    md.rounded_rectangle(k(90, 150, 1830, 1020), radius=56 * S, fill=255)
    md.rectangle(k(90, 150, 200, 260), fill=255)
    sh = Image.new("RGBA", img.size, (0, 0, 0, 0) if DARK else (10, 25, 60, 0))
    sh.putalpha(m.point(lambda v: v * (140 if DARK else 60) // 255).filter(ImageFilter.GaussianBlur(26 * S)))
    img.alpha_composite(sh, (0, 14 * S))
    img.paste(Image.new("RGBA", img.size, WIN + (255,)), (0, 0), m)
    # afgeronde tegels (zoals de site / ZimaOS) i.p.v. stippen: zacht, een paar witte tegels met blauwe rand-accent
    img.alpha_composite(tiles(img.size, S, m))
    # logo in het tabblad
    logo = Image.open(LOGO).convert("RGBA")
    logo = logo.crop(logo.getbbox())
    lh = 64 * S
    logo = logo.resize((int(logo.width * lh / logo.height), lh), Image.LANCZOS)
    # midden in het tabblad (x 90..560, y 60..150)
    img.alpha_composite(logo, (325 * S - logo.width // 2, 105 * S - logo.height // 2))

    # ---- zijkolom als losse widgets (zoals ZimaOS) ----
    def card(x0, y0, x1, y1, r=34):
        cm = Image.new("L", img.size, 0)
        ImageDraw.Draw(cm).rounded_rectangle(k(x0, y0, x1, y1), radius=r * S, fill=70)
        cs = Image.new("RGBA", img.size, SHADOW + (0,))
        cs.putalpha(cm.filter(ImageFilter.GaussianBlur(18 * S)))
        img.alpha_composite(cs, (0, 8 * S))
        ImageDraw.Draw(img).rounded_rectangle(k(x0, y0, x1, y1), radius=r * S, fill=WIN, outline=EDGE, width=2 * S)
    cx = 300
    card(140, 222, 460, 640)
    d = ImageDraw.Draw(img)
    d.ellipse(k(cx - 110, 252, cx + 110, 472), fill=DISC)
    mark = Image.open(MARK).convert("RGBA")
    mark = mark.crop(mark.getbbox())
    mh = 190 * S
    mark = mark.resize((int(mark.width * mh / mark.height), mh), Image.LANCZOS)
    img.alpha_composite(mark, (cx * S - mark.width // 2, 266 * S))
    d = ImageDraw.Draw(img)
    d.text(k(cx, 528)[0:2], "Plug in.", font=sora(32 * S), fill=NAVYC, anchor="mm")
    d.text(k(cx, 570)[0:2], "Boot anything.", font=sora(32 * S), fill=NAVYC, anchor="mm")
    d.rounded_rectangle(k(cx - 40, 604, cx + 40, 610), radius=3 * S, fill=(31, 182, 240))
    # widget: bediening
    card(140, 664, 460, 800)
    d = ImageDraw.Draw(img)
    d.text(k(168, 702)[0:2], "CONTROLS", font=semi(16 * S), fill=GREY, anchor="lm")
    for i, (key, w) in enumerate([("\u2191", 56), ("\u2193", 56), ("Enter", 100)]):
        x = [168, 234, 300][i]
        d.rounded_rectangle(k(x, 728, x + w, 784), radius=18 * S, fill=SOFT, outline=KEYEDGE, width=2 * S)
        d.text(k(x + w / 2, 756)[0:2], key, font=semi(20 * S), fill=INK, anchor="mm")
    # widget: merk + kleine QR naar de donatiepagina (Buy Me a Coffee)
    card(140, 824, 460, 940, r=30)
    d = ImageDraw.Draw(img)
    import sys as _s; _s.path.insert(0, str(Path(__file__).parent))
    import qr_donate
    qs, qx, qy = 84, 162, 840
    if DARK:  # donker: QR op een licht plaatje, anders scant niet elke telefoon hem
        ImageDraw.Draw(img).rounded_rectangle(k(qx - 6, qy - 6, qx + qs + 6, qy + qs + 6), radius=14 * S, fill=(232, 238, 248))
    qr_donate.draw(img, qx * S, qy * S, qs * S, (2, 27, 69, 255) if DARK else NAVYC + (255,))
    d = ImageDraw.Draw(img)
    tx = 270
    d.text(k(tx, 856)[0:2], "made by", font=reg(16 * S), fill=GREY, anchor="lm")
    f = sora(22 * S)
    w2 = d.textlength("Compass", font=f)
    d.text(k(tx, 884)[0:2], "Compass", font=f, fill=INK, anchor="lm")
    d.text((tx * S + w2, 884 * S), "bytes", font=f, fill=FLASH, anchor="lm")
    d.text(k(tx, 913)[0:2], "Scan to donate", font=reg(15 * S), fill=GREY, anchor="lm")

    # ---- kop + status-chip ----
    d.text(k(560, 262)[0:2], "What do you want to boot?", font=sora(44 * S), fill=NAVYC, anchor="ls")
    d.text(k(562, 304)[0:2], os.environ.get("FLASHR_SUB", "Everything on this stick, checked by Flashr."), font=reg(22 * S), fill=GREY, anchor="ls")
    cw = int(os.environ.get("FLASHR_CHIPW", "178"))  # netboot: bredere chip voor servernaam + IP
    cx0 = 1738 - cw
    d.rounded_rectangle(k(cx0, 222, cx0 + cw, 266), radius=22 * S, fill=CHIP, outline=CHIP_EDGE, width=2 * S)
    d.ellipse(k(cx0 + 17, 234, cx0 + 37, 254), fill=CHIP_DOT)
    d.ellipse(k(cx0 + 21, 238, cx0 + 33, 250), fill=(34, 179, 94))
    # stipjes rond de versie-chip, vervagend richting de kop (alleen in het bootmenu)
    dl = Image.new("RGBA", img.size, (0, 0, 0, 0))
    dd = ImageDraw.Draw(dl)
    for gx in range(1000, 1822, 22):
        for gy in range(176, 322, 22):
            if cx0 - 10 <= gx <= 1748 and 212 <= gy <= 276: continue
            f = max(0.0, (gx - 1000) / 820) ** 1.8 * (1 - abs(gy - 244) / 110)
            if f <= 0.02: continue
            dd.ellipse(k(gx - 2.2, gy - 2.2, gx + 2.2, gy + 2.2), fill=DOTS + (int(150 * f),))
    img.alpha_composite(dl)
    d = ImageDraw.Draw(img)
    # ---- menukaart ----
    card(552, 330, 1800, 860, r=36)
    d = ImageDraw.Draw(img)
    # tip-regel onderin de kaart (de tekst komt van Ventoy menu_tip)
    d.line(k(584, 808, 1768, 808), fill=LINE, width=2 * S)
    # sneltoetsbalk
    card(552, 880, 1800, 940, r=30)
    d = ImageDraw.Draw(img)
    img = img.resize((W, H), Image.LANCZOS)
    img.convert("RGB").save(OUT / "background.png", optimize=True)


def icons(catalog):
    """App-tegels per menu-klasse: afgerond vierkant in de kleur van het product met de beginletter."""
    import json
    S = 4
    sz = 44
    out = OUT / "icons"
    out.mkdir(exist_ok=True)
    items = json.load(open(catalog))["items"]
    tiles = [(i["id"], i.get("color") or "#0B63E5", i["name"][0]) for i in items]
    tiles += [("flashr-own", "#021B45", None)]
    for cid, col, letter in tiles:
        rgb = tuple(int(col[j:j + 2], 16) for j in (1, 3, 5))
        im = Image.new("RGBA", (sz * S, sz * S), (0, 0, 0, 0))
        d = ImageDraw.Draw(im)
        d.rounded_rectangle([0, 0, sz * S - 1, sz * S - 1], radius=13 * S, fill=rgb + (255,))
        d.rounded_rectangle([0, 0, sz * S - 1, sz * S // 2], radius=13 * S, fill=(255, 255, 255, 22))
        d.rectangle([0, 13 * S, sz * S - 1, sz * S // 2], fill=rgb + (255,))
        if letter:
            d.text((sz * S / 2, sz * S / 2 + 2 * S), letter, font=sora(24 * S), fill=(255, 255, 255), anchor="mm")
        else:  # eigen ISO: schijfje
            c = sz * S / 2
            d.ellipse([c - 14 * S, c - 14 * S, c + 14 * S, c + 14 * S], outline=(255, 255, 255), width=3 * S)
            d.ellipse([c - 4 * S, c - 4 * S, c + 4 * S, c + 4 * S], fill=(31, 182, 240))
        im.resize((sz, sz), Image.LANCZOS).save(out / f"{cid}.png")


def stick_select():
    """Selectiebalk: strak blauw afgerond vlak. Kleine hoeken (12 px), want GRUB tekent de randen
    BUITEN de regel; grote randstukken laten de balk over de volgende regel vallen."""
    S, r = 4, 12
    size = r * 3
    big = Image.new("RGBA", (size * S, size * S), (0, 0, 0, 0))
    ImageDraw.Draw(big).rounded_rectangle([0, 0, size * S - 1, size * S - 1], radius=r * S, fill=SEL + (255,))
    big = big.resize((size, size), Image.LANCZOS)
    parts = {"nw": (0, 0), "n": (1, 0), "ne": (2, 0), "w": (0, 1), "c": (1, 1),
             "e": (2, 1), "sw": (0, 2), "s": (1, 2), "se": (2, 2)}
    for name, (cx, cy) in parts.items():
        big.crop((cx * r, cy * r, cx * r + r, cy * r + r)).save(OUT / f"select_{name}.png")


def nine_slice(prefix, size, radius, fill, edge=None, edge_w=0):
    """Maakt de 9 stukjes (prefix_nw.png ... prefix_c.png) van een afgeronde box."""
    s = size
    big = Image.new("RGBA", (s * 3, s * 3), (0, 0, 0, 0))
    d = ImageDraw.Draw(big)
    d.rounded_rectangle([0, 0, s * 3 - 1, s * 3 - 1], radius=radius, fill=fill, outline=edge, width=edge_w)
    parts = {"nw": (0, 0), "n": (1, 0), "ne": (2, 0), "w": (0, 1), "c": (1, 1),
             "e": (2, 1), "sw": (0, 2), "s": (1, 2), "se": (2, 2)}
    for name, (cx, cy) in parts.items():
        big.crop((cx * s, cy * s, cx * s + s, cy * s + s)).save(OUT / f"{prefix}_{name}.png")


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    MARK = Path(sys.argv[4]) if len(sys.argv) > 4 else MARK
    background()
    if len(sys.argv) > 5:
        icons(sys.argv[5])
    stick_select()
    nine_slice("scrollbar_frame", 4, 4, SCROLL[0] + (255,))
    nine_slice("scrollbar_thumb", 4, 4, SCROLL[1] + (255,))
    nine_slice("terminal_box", 24, 24, WIN + (255,), EDGE + (255,), 2)
    print("klaar:", OUT)
