#!/usr/bin/env python3
"""Makes the icon font and its names from assets/icons.txt.

An icon in a font is drawn like any letter: sharp at every size, in any colour, and wherever text can
be painted. Needs fontTools and skia-pathops: `pip install fonttools skia-pathops`.
"""
import pathlib
import re

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.cu2quPen import Cu2QuPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.svgLib.path import parse_path
from pathops import FillType, LineCap, LineJoin, Path, simplify

ROOT = pathlib.Path(__file__).resolve().parent.parent
EM = 2400
FIRST = 0xE000


def shape(tag, attrs):
    """One SVG element as a path."""
    path, pen = Path(), None
    pen = path.getPen()
    n = lambda k, d=0.0: float(attrs.get(k, d))
    if tag == "path":
        parse_path(attrs["d"], pen)
    elif tag == "circle":
        x, y, r = n("cx"), n("cy"), n("r")
        parse_path(f"M{x - r} {y}A{r} {r} 0 1 1 {x + r} {y}A{r} {r} 0 1 1 {x - r} {y}Z", pen)
    elif tag == "rect":
        x, y, w, h, r = n("x"), n("y"), n("width"), n("height"), n("rx")
        parse_path(
            f"M{x + r} {y}H{x + w - r}A{r} {r} 0 0 1 {x + w} {y + r}V{y + h - r}A{r} {r} 0 0 1 {x + w - r} {y + h}"
            f"H{x + r}A{r} {r} 0 0 1 {x} {y + h - r}V{y + r}A{r} {r} 0 0 1 {x + r} {y}Z",
            pen,
        )
    if attrs.get("fill") == "currentColor":
        if attrs.get("fill-rule") == "evenodd":
            path.fillType = FillType.EVEN_ODD
    else:
        path.stroke(float(attrs.get("stroke-width", 1.75)), LineCap.ROUND_CAP, LineJoin.ROUND_JOIN, 4)
    path.convertConicsToQuads(0.005)
    path.simplify(fix_winding=True)
    return path


glyphs, names = {".notdef": TTGlyphPen(None).glyph()}, []
for line in (ROOT / "assets/icons.txt").read_text().splitlines():
    if line.startswith("#"):
        continue
    name, view, body = line.split(" ", 2)
    whole = Path()
    for tag, attrs in re.findall(r"<(\w+)([^>]*?)/?>", body):
        shape(tag, dict(re.findall(r'([\w-]+)="([^"]*)"', attrs))).draw(whole.getPen())
    whole = simplify(whole, fix_winding=True, clockwise=True)
    out, k = TTGlyphPen(None), EM / float(view)
    # A font's y goes up.
    whole.draw(TransformPen(Cu2QuPen(out, 1.0), (k, 0, 0, -k, 0, EM)))
    glyphs[name] = out.glyph(dropImpliedOnCurves=False)
    names.append(name)

font = FontBuilder(EM, isTTF=True)
font.setupGlyphOrder([".notdef", *names])
font.setupCharacterMap({FIRST + i: n for i, n in enumerate(names)})
font.setupGlyf(glyphs)
font.setupHorizontalMetrics({n: (EM, getattr(g, "xMin", 0)) for n, g in glyphs.items()})
font.setupHorizontalHeader(ascent=EM, descent=0)
font.setupNameTable({"familyName": "platelet icons", "styleName": "Regular"})
# Family class 12, symbols: a Mac doesn't thicken those as it does letters.
font.setupOS2(sTypoAscender=EM, sTypoDescender=0, usWinAscent=EM, usWinDescent=0, sFamilyClass=12 << 8)
font.setupPost()
font.save(ROOT / "assets/fonts/platelet-icons.ttf")

with open(ROOT / "libs/look/icons.blood", "w") as f:
    f.write("/// The icons, as the letters of platelet-icons.ttf. Made by scripts/icons.py from assets/icons.txt.\nnamespace look\n\n")
    f.write("@derive(Copy, Eq, Show)\npub enum Icon {\n" + "".join(f"    {''.join(w.title() for w in n.split('_'))}\n" for n in names) + "}\n\n")
    f.write("pub fn Icon.letter(i: Icon) -> str {\n    match i {\n")
    f.writelines(f"        .{''.join(w.title() for w in n.split('_'))} => \"{chr(FIRST + i)}\"\n" for i, n in enumerate(names))
    f.write("    }\n}\n")
