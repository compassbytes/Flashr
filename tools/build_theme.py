#!/usr/bin/env python3
"""Builds the boot menu theme in its three styles and all skins, for the stick and for netboot.

Usage: build_theme.py [chrome] [style or skin ...]   (chrome: a Chrome or Chromium program, default google-chrome)
A skin is drawn in tools/boot-background/skins.js. It only holds what differs from its base style: the app puts it on top.
The picture comes from tools/boot-background, the positions and colours below go to theme.txt.
Change a position? Then change it here, in the picture and in src/BootScreen.tsx. Raise THEME_VERSION in builder.rs.
"""
import json
import subprocess
import sys
import tempfile
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
THEME, NETBOOT, LOOKS = ROOT / "src-tauri/theme", ROOT / "src-tauri/netboot", ROOT / "src/assets/skins"
CHROME = sys.argv[1] if len(sys.argv) > 1 else "google-chrome"
BLUE = (11, 99, 229)
# folder, text, muted text, card, card edge, version chip, scrollbar track and thumb, accent
STYLES = {
    "light": ("flashr", "#0A1020", "#566176", "#FFFFFF", "#E1E7EF", "#116A45", "#E8EDF4", "#B9C7DB", "#0B63E5"),
    "dark": ("flashr-dark", "#EEF0F3", "#A5ABB5", "#1E1F22", "#34363B", "#6FDCAE", "#2A2C30", "#5A5E66", "#77AEFF"),
}
# The first object in skins.js is plain JSON
SKINS = json.JSONDecoder().raw_decode((ROOT / "tools/boot-background/skins.js").read_text(encoding="utf-8").split("const SKINS = ", 1)[1])[0]
ONLY = sys.argv[2:] or [*STYLES, *SKINS]
TXT = """# Flashr boot menu ({style}), made by tools/build_theme.py. Drawn for 1920x1080, in percentages so it fits other screens.
# Netboot text screen: sel {sel} track {track}
title-text: ""
desktop-image: "background.png"
desktop-color: "{card}"
terminal-font: "Inter Regular 18"
terminal-box: "terminal_box_*.png"
terminal-left: "10%"
terminal-top: "12%"
terminal-width: "80%"
terminal-height: "76%"

+ boot_menu {{
    left = 27%
    top = 25%+2
    width = 68%+6
    height = 56%+4
    item_font = "Inter Regular 24"
    item_color = "{ink}"
    selected_item_font = "Inter SemiBold Regular 24"
    selected_item_color = "#FFFFFF"
    selected_item_pixmap_style = "select_*.png"
    item_height = 74
    item_padding = 2
    item_spacing = 10
    icon_width = 52
    icon_height = 52
    item_icon_space = 22
    scrollbar = true
    scrollbar_width = 8
    scrollbar_slice = "center"
    scrollbar_thumb_overlay = true
    scrollbar_left_pad = 0
    scrollbar_right_pad = 12
    scrollbar_top_pad = 14
    scrollbar_bottom_pad = 14
    scrollbar_frame = "scrollbar_frame_*.png"
    scrollbar_thumb = "scrollbar_thumb_*.png"
}}

# Keys (F1 help, F2 browse, ...)
+ hbox {{
    left = 28%+10
    top = 87%+9
    width = 66%
    height = 34
    + label {{ text = "@VTOY_HOTKEY_TIP@" color = "{mute}" font = "Inter Regular 24" align = "left" }}
}}

# Countdown, only when a timeout is set
+ label {{ id = "__timeout__" left = 82% top = 88%+1 width = 12% height = 30 text = "Boot in %d s" color = "{accent}" font = "Inter Regular 18" align = "right" }}

# Shown when an ISO runs from memory
+ hbox {{
    left = 76%
    top = 16%+4
    width = 18%
    height = 30
    + label {{ text = "@VTOY_MEM_DISK@" color = "{accent}" font = "Inter Regular 18" align = "right" }}
}}

# Flashr version, filled in when the stick is written
+ label {{ left = 83% top = 8%+3 width = 134 height = 24 text = "Flashr @FLASHR_VERSION@" color = "{chip}" font = "Inter Regular 18" align = "left" }}
"""


def rgb(h):
    return tuple(int(h[i:i + 2], 16) for i in (1, 3, 5))


def picture(name, size=(1920, 1080)):
    """Chrome draws the page; saved without transparency because GRUB and iPXE read plain RGB best."""
    with tempfile.TemporaryDirectory() as tmp:
        png = Path(tmp) / "page.png"
        subprocess.run([CHROME, "--headless", "--no-sandbox", "--hide-scrollbars", "--allow-file-access-from-files", "--virtual-time-budget=3000",
                        f"--user-data-dir={tmp}/profile", f"--window-size={size[0]},{size[1] + 200}", f"--screenshot={png}",
                        (ROOT / "tools/boot-background/index.html").as_uri() + "#" + name], check=True, stderr=subprocess.DEVNULL)
        return Image.open(png).convert("RGB").crop((0, 0, *size))


def shot(name, out, size=(1920, 1080)):
    picture(name, size).save(out, optimize=True)


def text_screen(name, out, word=False):
    """The picture behind the Netboot text screen of iPXE, which is 1024x768 and gets stretched by a wide screen."""
    img = picture(name + ("-text-word" if word else "-text")).resize((1024, 768), Image.LANCZOS)
    if not word:
        img.save(out / "netboot.webp", quality=90, method=6)
    return img


def server_screen(name, out):
    """The screen of the FlashrNet server on the stick is the boot menu picture with another title and other keys.
    Only those two pieces, below each other; the app puts them in place (SERVER_PARTS in builder.rs)."""
    img, both = picture(name + "-server"), Image.new("RGB", (980, 368))
    both.paste(img.crop((520, 76, 1500, 212)), (0, 0))
    both.paste(img.crop((64, 600, 488, 832)), (0, 136))
    both.save(out / "netserver.webp", quality=92, method=6)


def selection(out, color=BLUE, shape="flow"):
    """The selected row. The left and right piece are as high as a row (item_height) and hold the round corners;
    the other edges are 1 pixel and empty, because GRUB moves the row down by the height of the top edge.
    All nine files must exist: GRUB hangs on a missing file when it reads the theme over the network."""
    h, r, k = 74, 37, 4
    size = (r * 3 * k, h * k)
    round_, tight = Image.new("L", size, 0), Image.new("L", size, 0)
    ImageDraw.Draw(round_).rounded_rectangle([0, 0, size[0] - 1, size[1] - 1], radius=r * k, fill=255, corners=(True, False, True, False))
    ImageDraw.Draw(tight).rounded_rectangle([0, 0, size[0] - 1, size[1] - 1], radius=16 * k, fill=255)
    big, full = Image.new("RGBA", size, color), (0, 0, size[0] - 1, size[1] - 1)
    if shape == "round":
        tight = Image.new("L", size, 255)
        round_ = Image.new("L", size, 0)
        ImageDraw.Draw(round_).rounded_rectangle(full, radius=r * k, fill=255)
    elif shape == "cut":
        tight, round_, c = Image.new("L", size, 255), Image.new("L", size, 0), 20 * k
        ImageDraw.Draw(round_).polygon([(c, 0), (full[2], 0), (full[2], full[3] - c), (full[2] - c, full[3]), (0, full[3]), (0, c)], fill=255)
    elif shape == "pixel":
        tight, round_, c = Image.new("L", size, 255), Image.new("L", size, 0), 6 * k
        for n in range(3):
            ImageDraw.Draw(round_).rectangle([n * c, (2 - n) * c, full[2] - n * c, full[3] - (2 - n) * c], fill=255)
    big.putalpha(ImageChops.multiply(round_, tight))
    big = big.resize((r * 3, h), Image.LANCZOS)
    for x, names in enumerate((("nw", "w", "sw"), ("n", "c", "s"), ("ne", "e", "se"))):
        big.crop((x * r, 0, x * r + r, h)).save(out / f"select_{names[1]}.png")
        for name in (names[0], names[2]):
            Image.new("RGBA", (r, 1), (0, 0, 0, 0)).save(out / f"select_{name}.png")


def nine_slice(out, prefix, size, radius, fill, edge=None):
    """The nine pieces of a rounded box. Keep them small: GRUB draws the edges outside the box."""
    s, k = size, 4
    big = Image.new("RGBA", (s * 3 * k, s * 3 * k), (0, 0, 0, 0))
    ImageDraw.Draw(big).rounded_rectangle([0, 0, s * 3 * k - 1, s * 3 * k - 1], radius=radius * k, fill=fill, outline=edge, width=2 * k if edge else 0)
    big = big.resize((s * 3, s * 3), Image.LANCZOS)
    for y, row in enumerate((("nw", "n", "ne"), ("w", "c", "e"), ("sw", "s", "se"))):
        for x, name in enumerate(row):
            big.crop((x * s, y * s, x * s + s, y * s + s)).save(out / f"{prefix}_{name}.png")


def badge(out, color=BLUE, shape="flow"):
    """Netboot only: a network icon in the colour of the selected row. GRUB writes "FlashrNet" with the version in it and the address next to it.
    The size is also in netd.rs (net_badge) and in netboot-image/rootfs/lib/flashr/gfx.sh."""
    w, h, k = 232, 40, 4
    big = Image.new("RGBA", (w * k, h * k), (*color, 0))
    d = ImageDraw.Draw(big)
    d.rounded_rectangle([0, 0, w * k - 1, h * k - 1], radius=(5 if shape in ("cut", "pixel") else h // 2) * k, fill=color)
    white = (255, 255, 255, 255)
    for x, y, x2, y2 in ((26, 15, 28, 20), (18, 19, 36, 21), (18, 19, 20, 25), (34, 19, 36, 25)):
        d.rectangle([x * k, y * k, x2 * k - 1, y2 * k - 1], fill=white)
    for x, y in ((22, 9), (14, 24), (30, 24)):
        d.rounded_rectangle([x * k, y * k, (x + 10) * k - 1, (y + 8) * k - 1], radius=2 * k, fill=white)
    big.resize((w, h), Image.LANCZOS).save(out / "pill.png")
    # GRUB does not scale an image component: a small one for the safe screen mode
    big.resize((162, 28), Image.LANCZOS).save(out / "pill-small.png")


def boxes(out, card, line, track, thumb):
    nine_slice(out, "scrollbar_frame", 3, 3, rgb(track))
    nine_slice(out, "scrollbar_thumb", 3, 3, rgb(thumb))
    nine_slice(out, "terminal_box", 24, 24, rgb(card), rgb(line))


for style, (folder, ink, mute, card, line, chip, track, thumb, accent) in STYLES.items():
    if style not in ONLY:
        continue
    out = THEME / folder
    shot(style, out / "background.png")
    selection(out)
    badge(out)
    text_screen(style, out)
    server_screen(style, out)
    boxes(out, card, line, track, thumb)
    (out / "theme.txt").write_text(TXT.format(style=style, ink=ink, mute=mute, card=card, chip=chip, accent=accent, track=track, sel="#0B63E5"), encoding="utf-8")
if ONLY == [*STYLES, *SKINS]:
    text_screen("light", THEME / "flashr", True).save(NETBOOT / "bg.png", optimize=True)
    # For a stick with a theme from before the server screen
    shot("light-server", ROOT / "netboot-image/rootfs/lib/flashr/screen/server.png")

LOOKS.mkdir(exist_ok=True)
for name, s in SKINS.items():
    if name not in ONLY:
        continue
    out = THEME / "skins" / name
    out.mkdir(parents=True, exist_ok=True)
    big = picture(name)
    # The app turns this into the PNG that GRUB wants, which is ten times as large
    big.save(out / "background.webp", quality=90, method=6)
    picture(name + "-demo").resize((400, 225), Image.LANCZOS).save(LOOKS / f"{name}.webp", quality=80, method=6)
    # Netboot has a wider version chip: only that piece, put in place by the app (NET_CHIP in builder.rs)
    picture(name + "-net").crop((1524, 72, 1840, 128)).save(out / "netchip.webp", lossless=True)
    selection(out, rgb(s["sel"]), s["shape"])
    badge(out, rgb(s["sel"]), s["shape"])
    text_screen(name, out)
    server_screen(name, out)
    boxes(out, s["card"], s["line"], s["track"], s["thumb"])
    (out / "theme.txt").write_text(TXT.format(style=name, ink=s["ink"], mute=s["mute"], card=s["card"], chip=s["chipText"], accent=s["accent"], track=s["track"], sel=s["sel"]), encoding="utf-8")
    (out / "skin.json").write_text(json.dumps({"base": s["base"], "mute": s["mute"]}) + "\n", encoding="utf-8")
