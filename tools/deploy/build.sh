#!/bin/sh
# Builds src-tauri/deploy/flashr-deployer.exe. Needs: g++-mingw-w64-x86-64, python3 with fonttools, brotli, pillow and cairosvg or rsvg-convert.
set -e
cd "$(dirname "$0")"; R=../..; T=$(mktemp -d)
rsvg-convert -h 128 $R/src/assets/brand/logo-deployer.svg -o "$T/logo.png"
python3 - "$R" "$T" <<'P'
import sys
from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.varLib import instancer
from PIL import Image
r, t = sys.argv[1:]
for m in "happy cheer think sad wave".split(): Image.open(f"{r}/src/assets/flashy/{m}.webp").convert("RGBA").quantize(200, method=Image.Quantize.FASTOCTREE).save(f"{t}/{m}.png", optimize=True)
Image.open(f"{r}/src/assets/flashy/throw.webp").convert("RGBA").quantize(200, method=Image.Quantize.FASTOCTREE).save(f"{t}/throw.png", optimize=True)
def font(src, name, out, wght=None):
    f = TTFont(src)
    if wght and "fvar" in f: f = instancer.instantiateVariableFont(f, {a.axisTag: wght if a.axisTag == "wght" else a.defaultValue for a in f["fvar"].axes})
    o = subset.Options(); o.layout_features = ["kern"]; o.name_IDs = [1, 2, 4, 6]; s = subset.Subsetter(o); s.populate(unicodes=[*range(32, 383), 0x2013, 0x2014, 0x2018, 0x2019, 0x201c, 0x201d, 0x2026, 0x20ac]); s.subset(f)
    n = f["name"]; n.names = []
    for i, v in ((1, name), (2, "Regular"), (4, name), (6, name.replace(" ", ""))): n.setName(v, i, 3, 1, 0x409)
    f["OS/2"].usWeightClass = 400; f["OS/2"].fsSelection = 64; f["head"].macStyle = 0; f.flavor = None; f.save(f"{t}/{out}")
font(f"{r}/src/assets/bootmenu/inter-Regular.woff2", "FD Text", "a.ttf"); font(f"{r}/src/assets/bootmenu/inter-SemiBold.woff2", "FD Strong", "b.ttf"); font(f"{r}/src/assets/brand/Sora.ttf", "FD Head", "c.ttf", 700)
P
V=$(sed -n 's/^version = "\(.*\)"/\1/p' $R/src-tauri/Cargo.toml | head -1); C=$(echo "$V" | tr . ,)
cat > "$T/r.rc" <<P
1 ICON "$PWD/$R/src-tauri/icons/icon.ico"
1 24 "$PWD/app.manifest"
10 RCDATA "$T/logo.png"
11 RCDATA "$T/happy.png"
12 RCDATA "$T/cheer.png"
13 RCDATA "$T/think.png"
14 RCDATA "$T/sad.png"
15 RCDATA "$T/wave.png"
16 RCDATA "$T/throw.png"
20 RCDATA "$T/a.ttf"
21 RCDATA "$T/b.ttf"
22 RCDATA "$T/c.ttf"
1 VERSIONINFO FILEVERSION $C,0 PRODUCTVERSION $C,0
{ BLOCK "StringFileInfo" { BLOCK "040904b0" { VALUE "CompanyName", "Compassbytes" VALUE "FileDescription", "Flashr-Deployer" VALUE "ProductName", "Flashr-Deployer" VALUE "FileVersion", "$V" VALUE "ProductVersion", "$V" } } BLOCK "VarFileInfo" { VALUE "Translation", 0x409, 1200 } }
P
x86_64-w64-mingw32-windres "$T/r.rc" "$T/r.o"
x86_64-w64-mingw32-g++ -Os -s -std=c++17 -municode -mwindows -static -fno-rtti -ffunction-sections -Wl,--gc-sections -Wl,--no-insert-timestamp -Wall -o $R/src-tauri/deploy/flashr-deployer.exe flashr-deployer.cpp "$T/r.o" -lgdiplus -lole32 -luuid -lshlwapi -lshell32 -ladvapi32 -lgdi32 -luser32
rm -r "$T"; ls -l $R/src-tauri/deploy/flashr-deployer.exe
