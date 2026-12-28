#!/usr/bin/env python3
"""Which systems of the catalog start with Secure Boot on? Reads only the UEFI loader out of each ISO (nothing is downloaded whole).
Usage: find_signed.py [--write | --check] [id ...]    Needs: pip install pycdlib
--write puts "secureBoot": false in the catalog, --check fails when the catalog says something else."""
import bz2
import concurrent.futures
import io
import json
import pathlib
import re
import struct
import sys
import tempfile
import urllib.request
import zipfile

import pycdlib

ROOT = pathlib.Path(__file__).parent.parent
BLOCK = 1 << 18


KERNEL = re.compile(r"/(vmlinu[xz][^/]*|bzImage|linux)$", re.I)


def der(b):
    """One piece of DER: what is in it, and what follows."""
    n, at = b[1], 2
    if n > 127:
        at += n & 127
        n = int.from_bytes(b[2:at], "big")
    return b[at:at + n], b[at + n:]


def signed_with(b):
    """The names of the keys under a UEFI program, the way they are also inside the shim that trusts them."""
    pe = struct.unpack_from("<I", b, 60)[0]
    if b[:2] != b"MZ" or b[pe:pe + 4] != b"PE\0\0" or b[pe + 24:pe + 26] != b"\x0b\x02":
        return []
    at, n = struct.unpack_from("<II", b, pe + 24 + 112 + 32)
    all_, names = b[at:at + n] if at else b"", []
    while len(all_) > 8 and (n := struct.unpack_from("<I", all_)[0]) > 8:
        rest = der(der(der(der(all_[8:n])[0])[1])[0])[0]
        while rest:
            last, rest = der(rest)
        name = der(der(der(last)[0])[1])[0]
        names.append(name[:len(name) - len(der(name)[1])])
        all_ = all_[(n + 7) // 8 * 8:]
    return names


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


class Stream(io.RawIOBase):
    """A file that can only be read from the start (no pieces, or packed): keeps what went by."""
    LIMIT = 3 << 30

    def __init__(self, url, packed=False):
        self.src = urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "curl/8"}), timeout=60)
        self.size = int(self.src.headers.get("Content-Length") or 1 << 40) * (20 if packed else 1)
        if packed:
            self.src = bz2.open(self.src)
        self.kept, self.have, self.pos = tempfile.TemporaryFile(), 0, 0

    def readable(self): return True
    def seekable(self): return True
    def tell(self): return self.pos
    seek = Remote.seek

    def read(self, n=-1):
        end = self.pos + (n if n is not None and n >= 0 else 1 << 24)
        if end > self.LIMIT:
            raise OSError("too far into the file")
        self.kept.seek(self.have)
        while self.have < end and (b := self.src.read(1 << 20)):
            self.kept.write(b)
            self.have += len(b)
        self.kept.seek(self.pos)
        out = self.kept.read(end - self.pos)
        self.pos += len(out)
        return out


def source(url):
    if url.endswith(".zip"):
        z = zipfile.ZipFile(io.BytesIO(urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "curl/8"}), timeout=60).read()))
        return io.BytesIO(z.read(next(n for n in z.namelist() if n.endswith(".iso"))))
    if url.endswith(".bz2"):
        return Stream(url, True)
    try:
        return Remote(url)
    except OSError as e:
        if "pieces" not in str(e):
            raise
        return Stream(url)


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


def in_files(f):
    iso = pycdlib.PyCdlib()
    iso.open_fp(f)

    def get(kind, p):
        out = io.BytesIO()
        iso.get_file_from_iso_fp(out, **{kind: p})
        return out.getvalue()
    for kind, there in (("rr_path", iso.has_rock_ridge()), ("joliet_path", iso.has_joliet()), ("udf_path", iso.has_udf()), ("iso_path", True)):
        if not there:
            continue
        files = [f"{d.rstrip('/')}/{n}" for d, _, names in iso.walk(**{kind: "/"}) for n in names]
        shim = next((get(kind, p) for p in files if p.split(";")[0].lower() == "/efi/boot/bootx64.efi"), b"")
        s = signer(shim) if shim else None
        if s != "Microsoft":
            if s is not None:
                return s
            continue
        # The shim starts everything, but only lets a kernel through that is signed with a key it knows
        kernels = [get(kind, p) for p in files if KERNEL.search(p.split(";")[0])]
        if kernels and not any(n in shim for k in kernels if len(k) > 1 << 20 for n in signed_with(k)):
            return "KERNEL NOT TRUSTED"
        return s


def in_start_part(f):
    """The start part (El Torito) is a small FAT disk with the same loader in it."""
    def at(n, size):
        f.seek(n * 2048)
        return f.read(size)
    d = at(17, 2048)
    if d[7:30] != b"EL TORITO SPECIFICATION":
        return None
    table = at(struct.unpack_from("<I", d, 71)[0], 2048)
    efi, found = table[1] == 0xEF, []
    for i in range(32, 2048, 32):
        e = table[i:i + 32]
        if e[0] in (0x90, 0x91):
            efi = e[1] == 0xEF
        elif e[0] == 0x88 and efi:
            b = at(struct.unpack_from("<I", e, 8)[0], 16 << 20)
            for k in range(0, len(b) - 1024, 512):
                try:
                    s = signer(b, k)
                except struct.error:
                    s = None
                if s is not None:
                    found.append(s)
    return next((k for k in ("Microsoft", "own key", "") if k in found), None)


def loader(f):
    try:
        s = in_files(f)
    except pycdlib.pycdlibexception.PyCdlibException:
        s = None
    return in_start_part(f) if s is None else s


def look(i):
    if i.get("group") == "Windows" and "manual" in i or not i.get("url", "").startswith("http") or not i["file"].endswith(".iso"):
        return i, "skipped"
    for _ in range(3):
        try:
            s = loader(source(i["url"]))
            return i, {"": "NOT SIGNED", None: "no UEFI loader"}.get(s, s)
        except Exception as e:
            why = f"failed: {type(e).__name__} {str(e)[:80]}"
    return i, why


if __name__ == "__main__":
    path = ROOT / "src-tauri/catalog.json"
    text = path.read_text()
    c = json.loads(text)
    ids = [a for a in sys.argv[1:] if not a.startswith("--")]
    items = [i for i in c["items"] + c.get("moreItems", []) if not ids or i["id"] in ids]
    wrong = 0
    with concurrent.futures.ThreadPoolExecutor(12) as pool:
        for i, s in sorted(pool.map(look, items), key=lambda x: (x[1], x[0]["id"])):
            no = s in ("NOT SIGNED", "KERNEL NOT TRUSTED", "own key", "no UEFI loader")
            bad = (no or s == "Microsoft") and no != (i.get("secureBoot") is False)
            wrong += bad
            print(f"{s:22} {i['id']:28} {i['name']}{'   <- the catalog says something else' if bad else ''}", flush=True)
            if bad and "--write" in sys.argv:
                a = text.index(f'"id": "{i["id"]}"')
                b = text.index('      "file": ', a)
                text = text[:b] + '      "secureBoot": false,\n' + text[b:] if no else text[:a] + text[a:].replace('      "secureBoot": false,\n', "", 1)
    if "--write" in sys.argv:
        path.write_text(text)
    elif "--check" in sys.argv and wrong:
        sys.exit(f"{wrong} systems differ. Run tools/find_signed.py --write")
