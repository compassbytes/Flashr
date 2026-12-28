#!/usr/bin/env python3
"""Which systems of the catalog start with Secure Boot on? Reads only the UEFI loader out of each ISO (nothing is downloaded whole).
Usage: find_signed.py [id ...]    Needs: pip install pycdlib"""
import concurrent.futures
import io
import json
import pathlib
import re
import struct
import sys
import urllib.request

import pycdlib

ROOT = pathlib.Path(__file__).parent.parent
BLOCK = 1 << 18


class Remote(io.RawIOBase):
    """A file on a web server, read in pieces."""

    def __init__(self, url):
        self.url, self.pos, self.kept = url, 0, {}
        with self.ask(0, 0) as r:
            size = r.headers.get("Content-Range", "").rpartition("/")[2]
            self.url = r.url
        if not size.isdigit():
            raise OSError("no reading in pieces")
        self.size = int(size)

    def ask(self, a, b):
        return urllib.request.urlopen(urllib.request.Request(self.url, headers={"Range": f"bytes={a}-{b}", "User-Agent": "curl/8"}), timeout=60)

    def readable(self): return True
    def seekable(self): return True
    def tell(self): return self.pos

    def seek(self, n, how=0):
        self.pos = n + (0 if how == 0 else self.pos if how == 1 else self.size)
        return self.pos

    def read(self, n=-1):
        end = self.size if n is None or n < 0 else min(self.size, self.pos + n)
        out = b""
        while self.pos < end:
            k = self.pos // BLOCK
            if k not in self.kept:
                with self.ask(k * BLOCK, min(self.size, (k + 1) * BLOCK) - 1) as r:
                    self.kept[k] = r.read()
            part = self.kept[k][self.pos % BLOCK:][:end - self.pos]
            if not part:
                break
            out += part
            self.pos += len(part)
        return out


def signer(b, at=0):
    """Who signed this UEFI program for 64-bit PCs: Microsoft, someone else, nobody ("") or no such program (None)."""
    if b[at:at + 2] != b"MZ":
        return None
    pe = at + struct.unpack_from("<I", b, at + 60)[0]
    if b[pe:pe + 6] != b"PE\0\0\x64\x86" or b[pe + 24:pe + 26] != b"\x0b\x02":
        return None
    off, n = struct.unpack_from("<II", b, pe + 24 + 112 + 32)
    if not n:
        return ""
    cert = b[at + off:at + off + n]
    if re.search(rb"Microsoft (Corporation )?UEFI CA|Microsoft Windows Production|Windows UEFI CA", cert):
        return "Microsoft"
    return "own key"


def loader(f):
    iso = pycdlib.PyCdlib()
    iso.open_fp(f)
    boot = iso.eltorito_boot_catalog
    for kind in ("udf_path", "rr_path", "joliet_path", "iso_path"):
        for p in ("/EFI/BOOT/BOOTX64.EFI", "/EFI/BOOT/BOOTx64.EFI", "/EFI/boot/bootx64.efi", "/efi/boot/bootx64.efi", "/EFI/BOOT/BOOTX64.EFI;1", "/EFI/boot/BOOTX64.EFI", "/EFI/boot/BOOTx64.EFI", "/EFI/BOOT/bootx64.efi", "/efi/boot/BOOTX64.EFI"):
            try:
                out = io.BytesIO()
                iso.get_file_from_iso_fp(out, **{kind: p})
                s = signer(out.getvalue())
                if s is not None:
                    return s
            except Exception:
                pass
    # Only in the start image: a small FAT disk with the same loader in it
    found = []
    for e in [x for s in (boot.sections if boot else []) for x in s.section_entries] + ([boot.initial_entry] if boot else []):
        f.seek(e.load_rba * 2048)
        b = f.read(16 << 20)
        for at in range(0, len(b) - 1024, 512):
            if b[at:at + 2] == b"MZ":
                try:
                    s = signer(b, at)
                except struct.error:
                    s = None
                if s is not None:
                    found.append(s)
        if found:
            break
    return next((k for k in ("Microsoft", "own key", "") if k in found), None)


def look(i):
    if not i.get("url", "").startswith("http") or not i["file"].endswith(".iso"):
        return i, "not an ISO"
    try:
        s = loader(Remote(i["url"]))
        return i, {"": "NOT SIGNED", None: "no UEFI loader found"}.get(s, s)
    except Exception as e:
        return i, f"failed: {type(e).__name__} {str(e)[:80]}"


if __name__ == "__main__":
    c = json.loads((ROOT / "src-tauri/catalog.json").read_text())
    items = [i for i in c["items"] + c.get("moreItems", []) if not sys.argv[1:] or i["id"] in sys.argv[1:]]
    with concurrent.futures.ThreadPoolExecutor(12) as pool:
        for i, s in sorted(pool.map(look, items), key=lambda x: (x[1], x[0]["id"])):
            print(f"{s:22} {i['id']:28} {i['name']}")
