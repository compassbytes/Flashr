#!/usr/bin/env python3
"""Points the catalog to the FlashrNet ISO that comes out with this Flashr. Usage: set_flashrnet.py FlashrNet-27.1.iso (or its SHA-256)

FlashrNet has the year and the number of the update, never a fix: Flashr 27.1.1 keeps FlashrNet 27.1, and then this changes nothing."""
import hashlib
import json
import pathlib
import re
import sys

root, iso = pathlib.Path(__file__).parent.parent, sys.argv[1]
app = json.loads((root / "package.json").read_text(encoding="utf-8"))["version"]
net, fix = app.rsplit(".", 1)
if fix != "0":
    sys.exit(print(f"Flashr {app} is a fix: FlashrNet stays as it is"))
sha = iso.lower() if re.fullmatch(r"[0-9a-fA-F]{64}", iso) else hashlib.sha256(pathlib.Path(iso).read_bytes()).hexdigest()
file = root / "src-tauri/catalog.json"
text, done = re.subn(r'"netserver": \{[^}]*\}', f'''"netserver": {{
    "version": "{net}",
    "url": "https://github.com/compassbytes/Flashr/releases/download/v{app}/FlashrNet-{net}.iso",
    "sha256": "{sha}",
    "file": "flashr-netserver-{net}.iso"
  }}''', file.read_text(encoding="utf-8"))
if done != 1:
    sys.exit("FlashrNet not found in the catalog")
file.write_text(text, encoding="utf-8")
print(f"The catalog has FlashrNet {net}: {sha}")
