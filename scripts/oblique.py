#!/usr/bin/env python3
"""Leans the bundled Inter faces 12 degrees, for *italic* and ***bold italic*** text.

Blood's UI draws the faces an app registers and has no synthetic slant, so the slanted faces are
made here once and kept in assets/fonts. Needs fontTools: `pip install fonttools`.
"""
import math
import pathlib

from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.recordingPen import DecomposingRecordingPen
from fontTools.ttLib import TTFont

FONTS = pathlib.Path(__file__).resolve().parent.parent / "assets" / "fonts"
LEAN = math.tan(math.radians(12))

for name in ("Regular", "SemiBold"):
    font = TTFont(FONTS / f"Inter-{name}.ttf")
    glyphs, glyf = font.getGlyphSet(), font["glyf"]
    leaned = {}
    for g in font.getGlyphOrder():
        flat = DecomposingRecordingPen(glyphs)
        glyphs[g].draw(flat)
        out = TTGlyphPen(None)
        flat.replay(TransformPen(out, (1, 0, LEAN, 1, 0, 0)))
        leaned[g] = out.glyph(dropImpliedOnCurves=False)
    for g, shape in leaned.items():
        glyf[g] = shape
        # A glyph is drawn from its left bearing, which leaning moved.
        shape.recalcBounds(glyf)
        font["hmtx"][g] = (font["hmtx"][g][0], getattr(shape, "xMin", 0))
    for table in ("fpgm", "prep", "cvt ", "gasp"):
        if table in font:
            del font[table]
    for record in font["name"].names:
        if record.nameID in (1, 3, 4, 6, 16):
            join = "" if record.nameID == 6 else " "
            record.string = f"{record.toUnicode()}{join}Oblique"
    font.save(FONTS / f"Inter-{name}Oblique.ttf")
