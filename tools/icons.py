#!/usr/bin/env python3
"""Makes the icons of the game for Windows, macOS, iPhone and iPad out of the drawings of the app for Android.

    python3 tools/icons.py

It writes xtask/package/icon.ico, which the programs for Windows carry inside, xtask/package/icon.icns for the app on a Mac, and
xtask/package/ios/Assets.xcassets, which Xcode's `actool` turns into a part of the app: the icon, the emblem on the start picture and the colour
behind it. Run it again whenever a drawing in xtask/package/android/res/drawable changes. It needs `rsvg-convert` (Fedora: librsvg2-tools) and
Pillow.
"""

import io
import json
import re
import struct
import subprocess
import xml.etree.ElementTree as xml
from pathlib import Path

from PIL import Image

PACKAGE = Path(__file__).resolve().parent.parent / "xtask" / "package"
DRAWINGS = PACKAGE / "android" / "res" / "drawable"
CATALOG = PACKAGE / "ios" / "Assets.xcassets"
ANDROID = "{http://schemas.android.com/apk/res/android}"

# Android cuts a circle out of the middle of its 108 units, and iOS only takes the corners away. So the icon shows this square of them.
ICON = (16, 16, 76)
ICON_PIXELS = 1024
# The emblem alone, on the start picture. In points, of which a device has up to three pixels each.
EMBLEM = (24, 24, 60)
EMBLEM_POINTS = 120

# Windows and macOS show an icon as it is, so its corners are round already. In parts of its side.
CORNERS = 0.2
# From the corner of a window to the largest icons in a folder, on screens from 100 to 200 %. Up to SMALL pixels only the emblem can still be made
# out, so it fills the whole square.
WINDOWS_PIXELS = (16, 20, 24, 32, 40, 48, 64, 256)
SMALL = 32
# Apple leaves room around the square, for the shadow and the neighbours: 824 of 1024 pixels.
MAC_PIXELS = (32, 64, 128, 256, 512, 1024)
MAC_SQUARE = 824 / 1024

AUTHOR = {"author": "xcode", "version": 1}


def attribute(node, name, otherwise=None):
    return node.get(ANDROID + name, otherwise)


def fill_of(path, definitions):
    """The colour of a path, or its gradient, which Android describes inside of it."""
    gradient = path.find(".//gradient")
    if gradient is None:
        return attribute(path, "fillColor", "none")
    if attribute(gradient, "type") != "radial":
        raise SystemExit("only radial gradients are known here")
    stops = "".join(
        f'<stop offset="{offset}" stop-color="{attribute(gradient, name)}"/>'
        for offset, name in ((0, "startColor"), (0.5, "centerColor"), (1, "endColor"))
    )
    place = " ".join(
        f'{to}="{attribute(gradient, name)}"' for to, name in (("cx", "centerX"), ("cy", "centerY"), ("r", "gradientRadius"))
    )
    name = f"g{len(definitions)}"
    definitions.append(f'<radialGradient id="{name}" gradientUnits="userSpaceOnUse" {place}>{stops}</radialGradient>')
    return f"url(#{name})"


def shapes(node, definitions):
    for child in node:
        if child.tag == "group":
            numbers = [attribute(child, name, otherwise) for name, otherwise in
                       (("translateX", "0"), ("translateY", "0"), ("scaleX", "1"), ("scaleY", "1"))]
            inside = "".join(shapes(child, definitions))
            yield '<g transform="translate({} {}) scale({} {})">{}</g>'.format(*numbers, inside)
        elif child.tag == "path":
            yield (
                f'<path d="{attribute(child, "pathData")}" fill="{fill_of(child, definitions)}"'
                f' stroke="{attribute(child, "strokeColor", "none")}" stroke-width="{attribute(child, "strokeWidth", "0")}"'
                f' stroke-linecap="{attribute(child, "strokeLineCap", "butt")}"'
                f' stroke-linejoin="{attribute(child, "strokeLineJoin", "miter")}"/>'
            )
        else:
            raise SystemExit(f"unknown part of a drawing: {child.tag}")


def draw(names, square, pixels, corners=0, filled=1):
    """These drawings one above another, or rather this square of them, as a picture with so many pixels on each side. The square has corners as
    round as this part of its side, and fills this part of the picture."""
    left, top, side = square
    definitions = [f'<clipPath id="square"><rect x="{left}" y="{top}" width="{side}" height="{side}" rx="{side * corners}"/></clipPath>']
    parts = [part for name in names for part in shapes(xml.parse(DRAWINGS / f"{name}.xml").getroot(), definitions)]
    whole = side / filled
    free = (whole - side) / 2
    svg = (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{left - free} {top - free} {whole} {whole}" width="{pixels}" height="{pixels}">'
        f'<defs>{"".join(definitions)}</defs><g clip-path="url(#square)">{"".join(parts)}</g></svg>'
    )
    png = subprocess.run(["rsvg-convert"], input=svg.encode(), capture_output=True, check=True).stdout
    return Image.open(io.BytesIO(png))


def write(folder, contents):
    folder.mkdir(parents=True, exist_ok=True)
    (folder / "Contents.json").write_text(json.dumps({**contents, "info": AUTHOR}, indent=2) + "\n")


def ico(pictures):
    """Several sizes in one file. Windows reads small ones surely only if they are not compressed, and a large one is a PNG."""
    entries, contents = [], []
    for picture in pictures:
        file = io.BytesIO()
        picture.save(file, "ICO", sizes=[picture.size], bitmap_format="bmp" if picture.width < 256 else "png")
        # Behind the 6 bytes of the head: 16 that describe the only picture, the last four of them where it begins.
        entries.append(file.getvalue()[6:18])
        contents.append(file.getvalue()[22:])
    begin = 6 + 16 * len(pictures)
    head = struct.pack("<HHH", 0, 1, len(pictures))
    for entry, content in zip(entries, contents):
        head += entry + struct.pack("<I", begin)
        begin += len(content)
    return head + b"".join(contents)


def night():
    """The colour of the start picture of the app for Android."""
    values = xml.parse(PACKAGE / "android" / "res" / "values" / "values.xml").getroot()
    colour = next(node.text for node in values.iter("color") if node.get("name") == "night")
    return dict(zip(("red", "green", "blue"), (f"0x{part}" for part in re.findall("[0-9A-F]{2}", colour.upper()))))


def desktop():
    both = ["forest", "emblem"]
    windows = [draw(both, EMBLEM if side <= SMALL else ICON, side, CORNERS).convert("RGBA") for side in WINDOWS_PIXELS]
    (PACKAGE / "icon.ico").write_bytes(ico(windows))
    *smaller, largest = [draw(both, ICON, side, CORNERS, MAC_SQUARE).convert("RGBA") for side in MAC_PIXELS]
    largest.save(PACKAGE / "icon.icns", append_images=smaller)


def main():
    desktop()
    write(CATALOG, {})

    icon = CATALOG / "AppIcon.appiconset"
    entry = {"filename": "AppIcon.png", "idiom": "universal", "platform": "ios", "size": "1024x1024"}
    write(icon, {"images": [entry]})
    # Apple refuses an icon that knows transparency, even if it has none.
    draw(["forest", "emblem"], ICON, ICON_PIXELS).convert("RGB").save(icon / "AppIcon.png", optimize=True)

    emblem = CATALOG / "Emblem.imageset"
    files = {1: "Emblem.png", 2: "Emblem@2x.png", 3: "Emblem@3x.png"}
    write(emblem, {"images": [{"filename": file, "idiom": "universal", "scale": f"{n}x"} for n, file in files.items()]})
    for n, file in files.items():
        draw(["emblem"], EMBLEM, EMBLEM_POINTS * n).convert("RGBA").save(emblem / file, optimize=True)

    colour = {"color-space": "srgb", "components": {**night(), "alpha": "1.000"}}
    write(CATALOG / "Night.colorset", {"colors": [{"color": colour, "idiom": "universal"}]})
    print(f"written: icon.ico, icon.icns and {CATALOG.relative_to(PACKAGE)} in {PACKAGE}")


if __name__ == "__main__":
    main()
