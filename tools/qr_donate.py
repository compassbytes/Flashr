"""Doneer-QR (buymeacoffee.com/compassbytes) in de stijl van Compassie's eigen QR:
ronde stippen, afgeronde hoekblokken, Compassbytes-logo in het midden. Transparant, geen jpg.
draw(img, x, y, size, color) tekent hem in een PIL-afbeelding; als script schrijft hij een SVG."""
import json, base64, sys
from pathlib import Path
HERE = Path(__file__).parent
DATA = json.loads((HERE / "qr_donate.json").read_text())
G, (L0, L1) = DATA["grid"], DATA["logo"]
N = len(G)
LOGO = HERE.parent / "brand" / "qr-logo.png"

def finder_cells(x, y):
    return (x < 7 and y < 7) or (x >= N - 7 and y < 7) or (x < 7 and y >= N - 7)

def in_logo(x, y):
    return L0 - 0.3 <= x + 0.5 <= L1 + 0.3 and L0 - 0.3 <= y + 0.5 <= L1 + 0.3

def dots():
    return [(x, y) for y in range(N) for x in range(N) if G[y][x] and not finder_cells(x, y) and not in_logo(x, y)]

FINDERS = [(0, 0), (N - 7, 0), (0, N - 7)]

def draw(img, x0, y0, size, color):
    from PIL import Image, ImageDraw
    m = size / N
    base, img = img, Image.new("RGBA", img.size, (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    for x, y in dots():
        cx, cy = x0 + (x + .5) * m, y0 + (y + .5) * m
        r = m * 0.47
        d.ellipse((cx - r, cy - r, cx + r, cy + r), fill=color)
    for fx, fy in FINDERS:
        ox, oy = x0 + fx * m, y0 + fy * m
        d.rounded_rectangle((ox, oy, ox + 7 * m, oy + 7 * m), radius=2.2 * m, fill=color)
        d.rounded_rectangle((ox + m, oy + m, ox + 6 * m, oy + 6 * m), radius=1.4 * m, fill=(0, 0, 0, 0))
        d.rectangle((ox + 2 * m, oy + 2 * m, ox + 5 * m, oy + 5 * m), fill=color)
    base.alpha_composite(img)
    img = base
    lg = Image.open(LOGO).convert("RGBA")
    ls = int((L1 - L0) * m)
    lg = lg.resize((ls, ls), Image.LANCZOS)
    img.alpha_composite(lg, (int(x0 + L0 * m), int(y0 + L0 * m)))

def svg(color="#000000"):  # alleen zwart of wit (leesbaar), nooit blauw
    p = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {N} {N}">', f'<g fill="{color}">']
    p += [f'<circle cx="{x + .5}" cy="{y + .5}" r=".47"/>' for x, y in dots()]
    for fx, fy in FINDERS:
        p.append(f'<path fill-rule="evenodd" d="M{fx + 2.2} {fy}h2.6a2.2 2.2 0 0 1 2.2 2.2v2.6a2.2 2.2 0 0 1-2.2 2.2h-2.6a2.2 2.2 0 0 1-2.2-2.2v-2.6a2.2 2.2 0 0 1 2.2-2.2zM{fx + 2.4} {fy + 1}h2.2a1.4 1.4 0 0 1 1.4 1.4v2.2a1.4 1.4 0 0 1-1.4 1.4h-2.2a1.4 1.4 0 0 1-1.4-1.4v-2.2a1.4 1.4 0 0 1 1.4-1.4z"/>')
        p.append(f'<rect x="{fx + 2}" y="{fy + 2}" width="3" height="3"/>')
    p.append("</g>")
    b = base64.b64encode(LOGO.read_bytes()).decode()
    p.append(f'<image x="{L0:.3f}" y="{L0:.3f}" width="{L1 - L0:.3f}" height="{L1 - L0:.3f}" href="data:image/png;base64,{b}"/>')
    p.append("</svg>")
    return "\n".join(p)

if __name__ == "__main__":
    Path(sys.argv[1]).write_text(svg())
