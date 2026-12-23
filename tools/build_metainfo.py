#!/usr/bin/env python3
"""Writes the software store page of the Linux packages: texts, screenshots and the notes of this version.
Reads the version from package.json and the notes from release-notes.json. Usage: build_metainfo.py [YYYY-MM-DD]
The id has to be the name of the .desktop file: GNOME Software looks an opened .deb up by that name.
On Fedora it looks an opened .rpm up by the name of the package instead, and only in a software catalog.
So the same page is also written as a catalog (flashr.xml) with that package name in it. Without it Fedora shows
the bare package name and no icon."""
import copy
import datetime
import json
import pathlib
import sys
import xml.etree.ElementTree as ET
from xml.sax.saxutils import escape

root = pathlib.Path(__file__).parent.parent
version = json.loads((root / "package.json").read_text(encoding="utf-8"))["version"]
notes = json.loads((root / "release-notes.json").read_text(encoding="utf-8"))
day = sys.argv[1] if len(sys.argv) > 1 else datetime.date.today().isoformat()

SUMMARY = {"en": "Make one USB stick that boots everything", "nl": "Maak één USB-stick die alles opstart"}
INTRO = [
    {"en": "Flashr makes a bootable USB stick with several operating systems and rescue tools on it. Pick a stick, choose systems from the catalog and start any PC from one clean menu.",
     "nl": "Flashr maakt een opstartbare USB-stick met meerdere besturingssystemen en hulptools. Kies een stick, kies systemen uit de catalogus en start elke pc vanuit één duidelijk menu."},
    {"en": "Every download comes from its official source and is checked after it is written to the stick. Flashr is free and open source, without an account, tracking or advertising.",
     "nl": "Elke download komt van de officiële bron en wordt gecontroleerd nadat hij op de stick staat. Flashr is gratis en open source, zonder account, tracking of reclame."},
]
POINTS = [
    {"en": "Linux, Windows, server and rescue systems on one stick, plus your own ISO files", "nl": "Linux, Windows, server- en hulpsystemen op één stick, plus je eigen ISO-bestanden"},
    {"en": "Check, clone, wipe and update your sticks", "nl": "Sticks controleren, klonen, wissen en bijwerken"},
    {"en": "Start other PCs over your own network, without a stick", "nl": "Andere pc's opstarten via je eigen netwerk, zonder stick"},
    {"en": "Boot menu in light or dark, or with one of 20 skins", "nl": "Bootmenu in licht of donker, of met een van de 20 skins"},
]
SHOTS = [
    ("home", {"en": "Your sticks at a glance", "nl": "Je sticks in één overzicht"}),
    ("catalog", {"en": "Choose systems from the catalog", "nl": "Kies systemen uit de catalogus"}),
    ("stick", {"en": "Everything about one stick", "nl": "Alles over één stick"}),
    ("repair", {"en": "Help with a PC that does not start", "nl": "Hulp bij een pc die niet opstart"}),
]
IMAGES = "https://raw.githubusercontent.com/compassbytes/Flashr/main/docs/screenshots/"


def tag(name, texts, pad):
    """One element per language; English has no language mark."""
    return "".join(f'{pad}<{name}{"" if lang == "en" else f" xml:lang={chr(34)}{lang}{chr(34)}"}>{escape(text)}</{name}>\n' for lang, text in texts.items())


release = [{lang: notes[lang][i] for lang in notes if i < len(notes[lang])} for i in range(len(notes["en"]))]
xml = f"""<?xml version="1.0" encoding="UTF-8"?>
<!-- Made by tools/build_metainfo.py -->
<component type="desktop-application">
  <id>Flashr.desktop</id>
  <name>Flashr</name>
{tag("summary", SUMMARY, "  ")}  <metadata_license>CC0-1.0</metadata_license>
  <project_license>GPL-3.0-or-later</project_license>
  <developer id="com.compassbytes">
    <name>Compassbytes</name>
  </developer>
  <description>
{"".join(tag("p", p, "    ") for p in INTRO)}    <ul>
{"".join(tag("li", p, "      ") for p in POINTS)}    </ul>
  </description>
  <launchable type="desktop-id">Flashr.desktop</launchable>
  <icon type="stock">flashr-app</icon>
  <url type="homepage">https://flashr.compassbytes.com</url>
  <url type="donation">https://buymeacoffee.com/compassbytes</url>
  <url type="bugtracker">https://github.com/compassbytes/Flashr/issues</url>
  <url type="vcs-browser">https://github.com/compassbytes/Flashr</url>
  <categories>
    <category>Utility</category>
    <category>System</category>
  </categories>
  <keywords>
    <keyword>usb</keyword>
    <keyword>boot</keyword>
    <keyword>iso</keyword>
    <keyword>multiboot</keyword>
    <keyword>rescue</keyword>
  </keywords>
  <branding>
    <color type="primary" scheme_preference="light">#dbe8ff</color>
    <color type="primary" scheme_preference="dark">#0a2a5e</color>
  </branding>
  <screenshots>
"""
for i, (name, caption) in enumerate(SHOTS):
    xml += f'    <screenshot{" type=" + chr(34) + "default" + chr(34) if i == 0 else ""}>\n{tag("caption", caption, "      ")}      <image>{IMAGES}{name}.png</image>\n    </screenshot>\n'
xml += f"""  </screenshots>
  <provides>
    <id>com.compassbytes.flashr</id>
    <binary>flashr-app</binary>
  </provides>
  <content_rating type="oars-1.1"/>
  <releases>
    <release version="{version}" date="{day}">
      <description>
        <ul>
{"".join(tag("li", n, "          ") for n in release)}        </ul>
      </description>
    </release>
  </releases>
</component>
"""
out = root / "src-tauri/linux/com.compassbytes.flashr.metainfo.xml"
out.parent.mkdir(exist_ok=True)
out.write_text(xml, encoding="utf-8")


def catalog(source, package):
    """The page as a software catalog: with the package name, and one description per language."""
    lang = "{http://www.w3.org/XML/1998/namespace}lang"
    comp = ET.fromstring(source)
    name = ET.Element("pkgname")
    name.text = package
    comp.insert(1, name)
    for image in comp.iter("image"):
        image.set("type", "source")
    for parent in list(comp.iter()):
        for desc in parent.findall("description"):
            at = list(parent).index(desc)
            parent.remove(desc)
            langs = sorted({e.get(lang, "") for e in desc.iter() if e.text and e.text.strip()})
            for n, code in enumerate(langs):
                part = copy.deepcopy(desc)
                for box in list(part.iter()):
                    for e in list(box):
                        if e.text and e.text.strip() and e.get(lang, "") != code:
                            box.remove(e)
                        else:
                            e.attrib.pop(lang, None)
                if code:
                    part.set(lang, code)
                parent.insert(at + n, part)
    top = ET.Element("components", version="1.0", origin="flashr")
    top.append(comp)
    ET.indent(top)
    return '<?xml version="1.0" encoding="UTF-8"?>\n<!-- Made by tools/build_metainfo.py -->\n' + ET.tostring(top, encoding="unicode") + "\n"


(out.parent / "flashr.xml").write_text(catalog(xml, "flashr"), encoding="utf-8")
print(f"{out.relative_to(root)}: version {version}, {day}")
