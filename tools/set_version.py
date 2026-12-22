#!/usr/bin/env python3
"""Sets the version in every file that holds it. Usage: set_version.py 0.1.89"""
import pathlib
import re
import sys

root, version = pathlib.Path(__file__).parent.parent, sys.argv[1]
if not re.fullmatch(r"\d+\.\d+\.\d+", version):
    sys.exit("Use a version like 0.1.89")
for name, pattern, count in [
    ("package.json", r'("version": ")[^"]+', 1),
    ("package-lock.json", r'("name": "flashr-app",\s+"version": ")[^"]+', 2),
    ("src-tauri/tauri.conf.json", r'("version": ")[^"]+', 1),
    ("src-tauri/Cargo.toml", r'(name = "flashr-app"\nversion = ")[^"]+', 1),
    ("src-tauri/Cargo.lock", r'(name = "flashr-app"\nversion = ")[^"]+', 1),
]:
    file = root / name
    text, done = re.subn(pattern, rf"\g<1>{version}", file.read_text(encoding="utf-8"), count=count)
    if done != count:
        sys.exit(f"Version not found in {name}")
    file.write_text(text, encoding="utf-8")
print(f"Version is now {version}")
