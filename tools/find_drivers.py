#!/usr/bin/env python3
"""Finds the newest network drivers for Windows 11 (x64) in the Microsoft Update Catalog and prints the item "Drivers" for catalog.json.

Needs cabextract. Usage: find_drivers.py [file.tar] > item.json   (file.tar: also save the package the app makes of it)
"""
import concurrent.futures, datetime, hashlib, json, pathlib, re, subprocess, sys, tempfile, time, urllib.parse, urllib.request

SITE = "https://www.catalog.update.microsoft.com"
# One chip per driver package: a package covers the whole family of that chip
CHIPS = {
    "Intel Wi-Fi 6E and 7": "PCI\\VEN_8086&DEV_272B", "Intel Wi-Fi 6": "PCI\\VEN_8086&DEV_2723", "Intel Wi-Fi 5": "PCI\\VEN_8086&DEV_2526",
    "Intel Ethernet I219": "PCI\\VEN_8086&DEV_550A", "Intel Ethernet I226": "PCI\\VEN_8086&DEV_125C", "Intel storage (RST VMD)": "PCI\\VEN_8086&DEV_A77F",
    "Realtek Wi-Fi 8852BE": "PCI\\VEN_10EC&DEV_B852", "Realtek Wi-Fi 8852CE": "PCI\\VEN_10EC&DEV_C852", "Realtek Wi-Fi 8922AE": "PCI\\VEN_10EC&DEV_8922",
    "Realtek Wi-Fi 8822CE": "PCI\\VEN_10EC&DEV_C822", "Realtek Wi-Fi 8821CE": "PCI\\VEN_10EC&DEV_C821",
    "Realtek Ethernet 1G": "PCI\\VEN_10EC&DEV_8168", "Realtek Ethernet 2.5G": "PCI\\VEN_10EC&DEV_8125", "Realtek USB Ethernet": "USB\\VID_0BDA&PID_8153", "Realtek USB Ethernet 2.5G": "USB\\VID_0BDA&PID_8156",
    "MediaTek Wi-Fi 6E": "PCI\\VEN_14C3&DEV_7922", "MediaTek Wi-Fi 6": "PCI\\VEN_14C3&DEV_7961", "MediaTek Wi-Fi 7": "PCI\\VEN_14C3&DEV_7925",
    "Qualcomm Wi-Fi 6E": "PCI\\VEN_17CB&DEV_1103", "Qualcomm Wi-Fi 7": "PCI\\VEN_17CB&DEV_1107",
    "ASIX USB Ethernet": "USB\\VID_0B95&PID_1790", "Marvell AQtion Ethernet": "PCI\\VEN_1D6A&DEV_94C0",
}


def get(url, data=None):
    for n in range(3):
        try:
            r = urllib.request.Request(url, data=urllib.parse.urlencode(data).encode() if data else None, headers={"User-Agent": "Mozilla/5.0"})
            with urllib.request.urlopen(r, timeout=90) as f:
                return f.read()
        except OSError:
            if n == 2:
                raise
            time.sleep(3)


def rows(chip):
    html = get(f"{SITE}/Search.aspx?q={urllib.parse.quote(chip)}").decode("utf-8", "replace")
    found = []
    for m in re.finditer(r'(?s)<tr id="([0-9a-f-]{36})_R\d+".*?</tr>', html):
        text = " ".join(re.sub(r"<[^>]+>", " ", m[0]).split())
        d = re.search(r"\b(\d{1,2})/(\d{1,2})/(\d{4})\b", text)
        # "24H2 and later" also fits 25H2; older ones fit too, but rank lower on the same date
        v = re.search(r"Windows 11[^,]*, version (\d\dH\d)", text)
        if d and v and v[1] <= "24H2":
            found.append(((int(d[3]), int(d[1]), int(d[2]), v[1]), m[1], text))
    return sorted(found, reverse=True)[:6]


def look(name, chip):
    for (y, mo, da, _), uid, text in rows(chip):
        page = get(f"{SITE}/DownloadDialog.aspx", {"updateIDs": json.dumps([{"size": 0, "languages": "", "uidInfo": uid, "updateID": uid}])}).decode("utf-8", "replace")
        link = re.search(r"https?://[a-z0-9.]+\.(?:windowsupdate|microsoft)\.com/[^'\"]+\.cab", page)
        if not link:
            continue
        cab = get(link[0].replace("http://", "https://"))
        with tempfile.TemporaryDirectory() as t:
            p = pathlib.Path(t, "d.cab")
            p.write_bytes(cab)
            subprocess.run(["cabextract", "-q", "-d", f"{t}/x", p], check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            files = [f for f in pathlib.Path(t, "x").rglob("*") if f.is_file()]
            infs = {}
            for f in files:
                if f.suffix.lower() == ".inf":
                    b = f.read_bytes()
                    infs[f.name] = b.decode("utf-16" if b[:2] in (b"\xff\xfe", b"\xfe\xff") else "latin-1", "replace")
            # The right chip, and made for x64
            if not any(chip.lower() in s.lower() and "ntamd64" in s.lower() for s in infs.values()):
                continue
            chips = {c.upper() for s in infs.values() for c in re.findall(r"(?i)(?:PCI\\VEN_[0-9A-F]{4}&DEV_[0-9A-F]{4}|USB\\VID_[0-9A-F]{4}&PID_[0-9A-F]{4})", s)}
            return {"name": name, "version": text.split("(")[1].split(")")[0] if "(" in text else "", "date": f"{y}-{mo:02}-{da:02}", "url": link[0].replace("http://", "https://"),
                    "sha256": hashlib.sha256(cab).hexdigest(), "size": len(cab), "unpacked": sum(f.stat().st_size for f in files), "inf": sorted(infs), "chips": len(chips)}, chips, cab
    return None, set(), b""


def tar(parts):
    """The same file as src-tauri/src/drivers.rs makes: no dates and no owner, so the checksum is the same for everyone."""
    out = b""
    for name, data in parts:
        h = bytearray(512)
        for at, text in ((0, "-".join(re.findall(r"[A-Za-z0-9]+", name)) + ".cab"), (100, "0000644"), (108, "0000000"), (116, "0000000"), (124, f"{len(data):011o}"), (136, "0" * 11), (148, " " * 8), (156, "0"), (257, "ustar"), (263, "00")):
            h[at:at + len(text)] = text.encode()
        h[148:156] = f"{sum(h):06o}\0 ".encode()
        out += bytes(h) + data + b"\0" * (-len(data) % 512)
    return out + b"\0" * 1024


def main():
    out, seen, cabs = {}, {}, {}
    with concurrent.futures.ThreadPoolExecutor(4) as ex:
        for (name, chip), (d, chips, cab) in zip(CHIPS.items(), ex.map(lambda x: look(*x), CHIPS.items())):
            if not d:
                print(f"NOT FOUND {name} {chip}", file=sys.stderr)
            elif d["sha256"] in out:
                print(f"same as {out[d['sha256']]['name']}: {name}", file=sys.stderr)
            else:
                out[d["sha256"]] = d
                print(f"{d['size'] / 1e6:7.1f} MB, {d['unpacked'] / 1e6:7.1f} MB unpacked, {d['chips']:4} chips, {d['date']} {d['version']} {name} {d['inf']}", file=sys.stderr)
                seen[name], cabs[name] = chips, cab
    print(f"total {sum(d['size'] for d in out.values()) / 1e6:.0f} MB, unpacked {sum(d['unpacked'] for d in out.values()) / 1e6:.0f} MB, {len(set().union(*seen.values()))} chips", file=sys.stderr)
    data = tar([(d["name"], cabs[d["name"]]) for d in out.values()])
    if len(sys.argv) > 1:
        pathlib.Path(sys.argv[1]).write_bytes(data)
    version = datetime.date.today().strftime("%Y.%m")
    json.dump({"id": "drivers", "name": "Drivers", "version": version, "category": "tool", "group": "Tools", "sub": "drivers",
               "summary": "Network and Wi-Fi drivers from all big brands, straight from Microsoft. Windows Setup on this stick uses them by itself (Windows 10 and 11).",
               "sizeBytes": len(data) + sum(d["unpacked"] for d in out.values()), "url": f"{SITE}/", "sha256": hashlib.sha256(data).hexdigest(), "folder": "Drivers/Network",
               "file": f"flashr-drivers-{version}.tar", "license": "From the makers, via Microsoft", "homepage": f"{SITE}/", "color": "#0B63E5",
               "parts": [{k: d[k] for k in ("name", "url", "sha256", "size")} for d in out.values()]}, sys.stdout, indent=2)


if __name__ == "__main__":
    main()
