#!/usr/bin/env python3
"""Writes version.json, the file the app and the website read to find the newest release.

Usage: make_version_json.py <version> <folder with the release files> <download base URL>
"""
import hashlib
import json
import pathlib
import sys

version, folder, base = sys.argv[1], pathlib.Path(sys.argv[2]), sys.argv[3].rstrip("/")
files = {
    "windows": f"Flashr_{version}_x64-setup.exe",
    "portable": f"Flashr-{version}-portable.exe",
    "linux": f"Flashr-{version}-1.x86_64.rpm",
    "deb": f"Flashr_{version}_amd64.deb",
    "appimage": f"Flashr_{version}_amd64.AppImage",
}
notes = json.loads((pathlib.Path(__file__).parent.parent / "release-notes.json").read_text(encoding="utf-8"))
out = {"version": version, "notes": " ".join(notes["en"]), "page": "https://flashr.compassbytes.com"}
for key, name in files.items():
    digest = hashlib.sha256((folder / name).read_bytes()).hexdigest()
    out[key] = {"url": f"{base}/{name}", "sha256": digest, "file": name}
out["notesI18n"] = notes
(folder / "version.json").write_text(json.dumps(out, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
