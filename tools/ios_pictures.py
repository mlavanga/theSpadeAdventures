#!/usr/bin/env python3
"""Makes the pictures of the app for iPhone and iPad out of the drawings of the app for Android.

    python3 tools/ios_pictures.py

It writes xtask/package/ios/Assets.xcassets, which Xcode's `actool` turns into a part of the app: the icon, the emblem on the start picture and the
colour behind it. Run it again whenever a drawing in xtask/package/android/res/drawable changes. It needs `rsvg-convert` (Fedora: librsvg2-tools)
and Pillow.
"""

import io
import json
import re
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


def draw(names, square, pixels):
    """These drawings one above another, or rather this square of them, as a picture with so many pixels on each side."""
    left, top, side = square
    definitions = []
    parts = [part for name in names for part in shapes(xml.parse(DRAWINGS / f"{name}.xml").getroot(), definitions)]
    svg = (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{left} {top} {side} {side}" width="{pixels}" height="{pixels}">'
        f'<defs>{"".join(definitions)}</defs>{"".join(parts)}</svg>'
    )
    png = subprocess.run(["rsvg-convert"], input=svg.encode(), capture_output=True, check=True).stdout
    return Image.open(io.BytesIO(png))


def write(folder, contents):
    folder.mkdir(parents=True, exist_ok=True)
    (folder / "Contents.json").write_text(json.dumps({**contents, "info": AUTHOR}, indent=2) + "\n")


def night():
    """The colour of the start picture of the app for Android."""
    values = xml.parse(PACKAGE / "android" / "res" / "values" / "values.xml").getroot()
    colour = next(node.text for node in values.iter("color") if node.get("name") == "night")
    return dict(zip(("red", "green", "blue"), (f"0x{part}" for part in re.findall("[0-9A-F]{2}", colour.upper()))))


def main():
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
    print(f"written: {CATALOG}")


if __name__ == "__main__":
    main()
