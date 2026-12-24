#!/usr/bin/env python3
"""Builds the letters for the screen of the FlashrNet server on the stick (netboot-image/screen.rs).

Usage: build_screen_font.py [chrome]
For each letter: font number, code, width of the step in 1/64 pixel (2 bytes), picture width and height, then one byte per pixel.
"""
import re
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
chrome = sys.argv[1] if len(sys.argv) > 1 else "google-chrome"
with tempfile.TemporaryDirectory() as tmp:
    page = subprocess.run([chrome, "--headless", "--no-sandbox", "--allow-file-access-from-files", "--virtual-time-budget=5000", f"--user-data-dir={tmp}",
                           "--dump-dom", (ROOT / "tools/boot-background/font.html").as_uri()], check=True, capture_output=True, text=True).stdout
rows = re.findall(r"^(?:.*>)?(\d+) (\d+) (\d+) (\d+) (\d+) ([0-9a-f]+)$", page, re.M)
assert "\nend" in page and len(rows) > 400, "the page did not finish"
out = b"".join(struct.pack("<BBHBB", *map(int, r[:5])) + bytes.fromhex(r[5]) for r in rows)
(ROOT / "netboot-image/rootfs/lib/flashr/screen/font.bin").write_bytes(out)
print(len(rows), "letters,", len(out), "bytes")
