#!/usr/bin/env python3
"""Draws the pictures of the Windows installer in the look of the boot menu.
Usage: build_installer_art.py <chrome>"""
import pathlib
import subprocess
import sys
import tempfile

from PIL import Image

root = pathlib.Path(__file__).parent.parent
glass = (root / "tools/boot-background/glass-light.webp").as_uri()
brand = (root / "src/assets/brand").as_uri()
FONT = f"@font-face{{font-family:Sora;src:url({brand}/Sora.ttf);font-weight:100 900}}*{{margin:0;box-sizing:border-box}}"
SIDE = f"""<style>{FONT}body{{width:164px;height:314px;overflow:hidden;background:url({glass}) -330px -40px/760px auto;position:relative;font-family:Sora;color:#0a1020;text-align:center}}
div{{position:absolute;left:14px;right:14px;top:36px;height:242px;border-radius:22px;background:#fff;box-shadow:0 8px 18px rgba(20,50,100,.18);padding-top:18px}}
i{{display:grid;place-items:center;width:100px;height:100px;margin:0 auto;border-radius:50px;background:#eaf1fd}}i img{{width:94px}}
.w{{width:92px;margin:16px auto 10px;display:block}}p{{font:600 12px/1.4 Sora;letter-spacing:-.02em}}p::after{{content:"";display:block;width:32px;height:3px;border-radius:2px;background:#1fb6f0;margin:9px auto 0}}</style>
<div><i><img src="{brand}/mark.svg"></i><img class="w" src="{(root / 'tools/boot-background/word-light.svg').as_uri()}"><p>Plug in.<br>Boot anything.</p></div>"""
HEAD = f"""<style>{FONT}body{{width:150px;height:57px;background:#fff;display:flex;align-items:center;justify-content:flex-end;padding-right:12px}}img{{width:92px}}</style>
<img src="{(root / 'tools/boot-background/word-light.svg').as_uri()}">"""

for name, html, size in (("sidebar", SIDE, (164, 314)), ("header", HEAD, (150, 57))):
    with tempfile.TemporaryDirectory() as tmp:
        page, shot = pathlib.Path(tmp, "a.html"), pathlib.Path(tmp, "a.png")
        page.write_text("<!DOCTYPE html><meta charset=utf-8>" + html, encoding="utf-8")
        # Chrome has a minimum window size, so draw on a larger page and cut out the picture.
        subprocess.run([sys.argv[1], "--headless", "--no-sandbox", "--allow-file-access-from-files", "--force-device-scale-factor=4",
                        "--window-size=600,400", "--virtual-time-budget=3000", f"--screenshot={shot}", page.as_uri()], check=True, capture_output=True)
        picture = Image.open(shot).convert("RGB").crop((0, 0, size[0] * 4, size[1] * 4)).resize(size, Image.LANCZOS)
    picture.save(root / f"src-tauri/installer/{name}.bmp")
