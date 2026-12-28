#!/usr/bin/env python3
"""Checks src-tauri/catalog.json and release-notes.json. The app reads the catalog on main directly, so a mistake reaches everyone."""
import json
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).parent.parent
errors = []


def need(ok, text):
    if not ok:
        errors.append(text)


def unique(pairs):
    keys = [k for k, _ in pairs]
    need(len(keys) == len(set(keys)), f"The same field twice near {pairs[0]}")
    return dict(pairs)


def sha(value):
    return bool(re.fullmatch(r"[0-9a-fA-F]{64}", value or ""))


def https(value):
    return bool(re.fullmatch(r"https://[^\s/]+\.[^\s/]+/?\S*", value or ""))


def plain(name):
    return bool(name) and not re.search(r'[/\\:*?"<>|]|\.\.', name)


try:
    cat = json.loads((ROOT / "src-tauri/catalog.json").read_text(encoding="utf-8"), object_pairs_hook=unique)
except ValueError as e:
    sys.exit(f"catalog.json is not valid JSON: {e}")

need(isinstance(cat.get("version"), int), "version must be a number")
need(re.fullmatch(r"\d{4}-\d\d-\d\d", str(cat.get("updated"))), "updated must be a date")
for system in ("windows", "linux"):
    e = cat["engine"][system]
    need(e["url"].startswith("https://github.com/ventoy/Ventoy/releases/download/") and sha(e["sha256"]) and plain(e["file"]), f"engine {system}: link, checksum or file name is wrong")
n = cat["netserver"]
need(https(n["url"]) and sha(n["sha256"]) and n["version"], "netserver: link, checksum or version is wrong")

seen_ids, seen_files = set(), set()
for part in ("items", "moreItems", "drivers"):
    need(cat.get(part), f"{part} is empty")
    for i in cat.get(part, []):
        name = f"{part} {i.get('id')}"
        for field in ("id", "name", "version", "group", "category", "summary", "url", "file", "homepage", "color", "license"):
            need(isinstance(i.get(field), str) and (i[field].strip() or "manual" in i), f"{name}: {field} is missing")
        need(re.fullmatch(r"[a-z0-9][a-z0-9.-]*", i.get("id", "")), f"{name}: strange id")
        need(i.get("id") not in seen_ids, f"{name}: id is used twice")
        seen_ids.add(i.get("id"))
        need(https(i.get("url")) and https(i.get("homepage")), f"{name}: url and homepage must be https links")
        need(re.fullmatch(r"#[0-9a-fA-F]{6}", i.get("color", "")), f"{name}: color must look like #0b63e5")
        need(bool(i.get("family")) == bool(i.get("variant")), f"{name}: family and variant belong together")
        need("archiveSha256" not in i or (part == "moreItems" and sha(i["archiveSha256"]) and sha(i.get("sha256"))), f"{name}: packed files belong in moreItems, with a full archiveSha256 and sha256")
        if i.get("manual") is not None:
            continue
        need(plain(i.get("file")), f"{name}: strange file name")
        need(i.get("file") not in seen_files, f"{name}: file name is used twice")
        seen_files.add(i.get("file"))
        need(isinstance(i.get("sizeBytes"), int) and i["sizeBytes"] > 0, f"{name}: sizeBytes is wrong")
        need(sha(i.get("sha256")) or https(i.get("sha256Url")), f"{name}: no checksum")
        need(not i.get("sha256") or sha(i["sha256"]), f"{name}: sha256 is not a full checksum")

notes = json.loads((ROOT / "release-notes.json").read_text(encoding="utf-8"))
need(set(notes) == {"en", "nl", "de", "fr", "es", "it"}, "release-notes.json needs all six languages")
for lang, lines in notes.items():
    need(1 <= len(lines) <= 3 and all(0 < len(x) <= 160 for x in lines), f"release-notes.json {lang}: at most 3 lines of 160 characters")

if errors:
    sys.exit("\n".join(errors))
print(f"Catalog is fine: {len(seen_ids)} items")
