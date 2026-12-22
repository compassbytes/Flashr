# Achtergrond voor het iPXE-menu (1024x768), Flashr licht.
import sys
from PIL import Image, ImageDraw, ImageFont
logo, font, out = sys.argv[1:4]
W, H = 1024, 768
im = Image.new("RGB", (W, H), (244, 246, 250))
d = ImageDraw.Draw(im)
d.rounded_rectangle((72, 130, W - 72, H - 44), radius=18, fill=(255, 255, 255), outline=(222, 227, 236), width=2)
lg = Image.open(logo).convert("RGBA").resize((157, 48), Image.LANCZOS)
im.paste(lg, (72, 50), lg)
f = ImageFont.truetype(font, 20)
d.text((248, 64), "Network boot", font=f, fill=(122, 132, 153))
f2 = ImageFont.truetype(font, 15)
t = "by Compassbytes"
d.text((W - 72 - d.textlength(t, font=f2), 68), t, font=f2, fill=(160, 168, 184))
im.save(out)
