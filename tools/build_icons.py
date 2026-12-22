"""Bouwt de iconen van het Flashr-bootmenu (thema/icons): een tegel per catalogus-item,
tegels voor de mappen (boomweergave) en voor terug/onbekend.
Gebruik: python3 build_icons.py <catalog.json> <themamap> <Sora.ttf> [donker]
Geen echte merklogo's: gekleurde tegel met beginletter of een eenvoudig symbool."""
import json, sys
from pathlib import Path
from PIL import Image, ImageChops, ImageDraw, ImageFont

CAT, OUT, SORA = sys.argv[1], Path(sys.argv[2]) / "icons", sys.argv[3]
S, SZ = 4, 44   # tekenen op een raster van 44
PX = 52         # grootte in het menu (icon_width in theme.txt)
N = SZ * S
NAVY, BLUE, SKY, WHITE = (2, 27, 69), (11, 99, 229), (31, 182, 240), (255, 255, 255)
# Op een donkere kaart valt navy weg: lichtere maptegels
DEEP = (28, 74, 148) if len(sys.argv) > 4 else NAVY
sora = lambda s: ImageFont.truetype(SORA, s)


def tile(rgb):
    im = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    d.rectangle([0, 0, N, N], fill=rgb + (255,))
    return im, d


def leaf():
    """Vorm van de tegel: twee ronde en twee strakkere hoeken, net als de gekozen regel."""
    a, b = Image.new("L", (N, N), 0), Image.new("L", (N, N), 0)
    ImageDraw.Draw(a).rounded_rectangle([0, 0, N - 1, N - 1], radius=17 * S, fill=255, corners=(True, False, True, False))
    ImageDraw.Draw(b).rounded_rectangle([0, 0, N - 1, N - 1], radius=8 * S, fill=255)
    return ImageChops.multiply(a, b)


def save(im, name):
    im.putalpha(leaf())
    im.resize((PX, PX), Image.LANCZOS).save(OUT / f"{name}.png", optimize=True)


def letter(name, rgb, text):
    im, d = tile(rgb)
    size = 24 if len(text) == 1 else (19 if len(text) == 2 else 15)
    d.text((N / 2, N / 2 + 2 * S), text, font=sora(size * S), fill=WHITE, anchor="mm")
    save(im, name)


def u(v): return v * S


def glyph(name, rgb, draw):
    im, d = tile(rgb)
    draw(d)
    save(im, name)


def g_window(d):   # algemeen venster met titelbalk
    d.rounded_rectangle([u(10), u(12), u(34), u(32)], radius=u(3), outline=WHITE, width=u(3))
    d.rectangle([u(10), u(12), u(34), u(17)], fill=WHITE)
    d.rectangle([u(14), u(21), u(22), u(28)], fill=SKY)


def g_terminal(d):  # >_
    d.line([(u(12), u(15)), (u(19), u(22)), (u(12), u(29))], fill=WHITE, width=u(3), joint="curve")
    d.line([(u(22), u(30)), (u(32), u(30))], fill=SKY, width=u(3))


def g_server(d):    # drie rack-units
    for y in (11, 19, 27):
        d.rounded_rectangle([u(10), u(y), u(34), u(y + 6)], radius=u(2), outline=WHITE, width=u(2))
        d.ellipse([u(28), u(y + 2), u(31), u(y + 5) - 1], fill=SKY)


def g_tools(d):     # reddingsboei
    c = N / 2
    d.ellipse([c - u(12), c - u(12), c + u(12), c + u(12)], outline=WHITE, width=u(6))
    for a, b in ((-1, -1), (1, 1)):
        pass
    for x0, y0, x1, y1 in ((c - u(3), c - u(13), c + u(3), c - u(6)), (c - u(3), c + u(6), c + u(3), c + u(13)),
                           (c - u(13), c - u(3), c - u(6), c + u(3)), (c + u(6), c - u(3), c + u(13), c + u(3))):
        d.rectangle([x0, y0, x1, y1], fill=SKY)


def g_disc(d):      # eigen ISO
    c = N / 2
    d.ellipse([c - u(14), c - u(14), c + u(14), c + u(14)], outline=WHITE, width=u(3))
    d.ellipse([c - u(4), c - u(4), c + u(4), c + u(4)], fill=SKY)


def g_net(d):       # netwerkserver: blok boven, twee blokken onder, verbonden
    d.rounded_rectangle([u(17), u(9), u(27), u(17)], radius=u(2), fill=WHITE)
    d.line([(u(22), u(17)), (u(22), u(22))], fill=WHITE, width=u(2))
    d.line([(u(13), u(22)), (u(31), u(22))], fill=WHITE, width=u(2))
    d.line([(u(13), u(22)), (u(13), u(26))], fill=WHITE, width=u(2))
    d.line([(u(31), u(22)), (u(31), u(26))], fill=WHITE, width=u(2))
    d.rounded_rectangle([u(8), u(26), u(18), u(34)], radius=u(2), fill=SKY)
    d.rounded_rectangle([u(26), u(26), u(36), u(34)], radius=u(2), fill=SKY)


def g_folder(d):
    d.rounded_rectangle([u(10), u(14), u(34), u(31)], radius=u(3), fill=WHITE)
    d.rounded_rectangle([u(10), u(11), u(21), u(17)], radius=u(2), fill=WHITE)
    d.rectangle([u(10), u(18), u(34), u(20)], fill=SKY)


def g_back(d):
    d.line([(u(30), u(22)), (u(15), u(22))], fill=NAVY, width=u(3))
    d.line([(u(21), u(15)), (u(14), u(22)), (u(21), u(29))], fill=NAVY, width=u(3), joint="curve")


def g_file(d):
    d.polygon([(u(14), u(10)), (u(26), u(10)), (u(31), u(15)), (u(31), u(34)), (u(14), u(34))], outline=WHITE, width=u(2))
    d.line([(u(18), u(22)), (u(27), u(22))], fill=SKY, width=u(2))
    d.line([(u(18), u(27)), (u(27), u(27))], fill=SKY, width=u(2))


if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    hexrgb = lambda c: tuple(int(c[j:j + 2], 16) for j in (1, 3, 5))
    cat = json.load(open(CAT))
    for i in cat["items"] + cat.get("moreItems", []):
        if i.get("folder", "").startswith("Drivers/"):
            continue
        rgb = hexrgb(i.get("color") or "#0B63E5")
        if i.get("group") == "Windows":
            letter(i["id"], rgb, {"win81": "8.1"}.get(i["id"], i["id"].replace("win", "")))
        else:
            letter(i["id"], rgb, i["name"][0].upper())
    glyph("folder-windows", BLUE, g_window)
    glyph("folder-linux", DEEP, g_terminal)
    glyph("folder-server", DEEP, g_server)
    glyph("folder-tools", DEEP, g_tools)
    glyph("folder-own", DEEP, g_disc)
    glyph("flashr-own", DEEP, g_disc)
    glyph("netserver", BLUE, g_net)
    glyph("vtoyret", (226, 232, 240), g_back)              # terug naar vorige menu
    # Geen vtoyiso/vtoydir-iconen: GRUB neemt het eerste icoon dat bestaat, en Ventoy noemt
    # de standaardklasse vóór onze eigen klasse. Dan zou elk item het algemene icoon krijgen.
    print(len(list(OUT.glob("*.png"))), "iconen")
