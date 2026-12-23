#!/usr/bin/env python3
"""Makes the faces a table's cells are set in: Inter with its tabular digits in place of the usual
ones, so numbers line up down a column. (Blood's window takes no font features on Linux.)

Run after changing Inter: `python3 scripts/figures.py` (needs fonttools)."""
from pathlib import Path

from fontTools.ttLib import TTFont

FONTS = Path(__file__).resolve().parent.parent / "assets/fonts"

for name in ("Regular", "SemiBold"):
    font = TTFont(FONTS / f"Inter-{name}.ttf")
    gsub = font["GSUB"].table
    swaps = {}
    for record in gsub.FeatureList.FeatureRecord:
        if record.FeatureTag == "tnum":
            for index in record.Feature.LookupListIndex:
                for table in gsub.LookupList.Lookup[index].SubTable:
                    swaps.update(getattr(getattr(table, "ExtSubTable", table), "mapping", {}))
    for table in font["cmap"].tables:
        table.cmap = {code: swaps.get(glyph, glyph) for code, glyph in table.cmap.items()}
    # Its own name, so no system font cache takes it for Inter itself.
    for record in font["name"].names:
        if record.nameID in (1, 3, 4, 6, 16):
            record.string = f"PlateletFigures-{name}" if record.nameID == 6 else f"Platelet Figures {name}"
    font.save(FONTS / f"Figures-{name}.ttf")
