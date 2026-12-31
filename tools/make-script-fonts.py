#!/usr/bin/env python3
"""Makes app/resources/font/scripts: one font for each script whose letters join or move (app/text). Call it with a folder that holds the
fonts named below (.ttf) from https://github.com/google/fonts. Each keeps its own letters and the rules for joining them. What other
fonts have too, such as Latin letters and digits, is left out. Needs fonttools and skia-pathops (pip)."""
import pathlib
import sys
from fontTools.subset import Options, Subsetter
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import OverlapMode, instantiateVariableFont

out = pathlib.Path(__file__).parent.parent / "app/resources/font/scripts"
# The same blocks as in app/text/Shaping.cpp.
SCRIPTS = {
    "Hebrew": [(0x0590, 0x05FF), (0xFB1D, 0xFB4F)],
    "Arabic": [(0x0600, 0x06FF), (0x0750, 0x077F), (0x0870, 0x08FF), (0xFB50, 0xFDFF), (0xFE70, 0xFEFC)],
    "Devanagari": [(0x0900, 0x097F), (0xA8E0, 0xA8FF)],
    "Bengali": [(0x0980, 0x09FF)],
    "Gurmukhi": [(0x0A00, 0x0A7F)],
    "Gujarati": [(0x0A80, 0x0AFF)],
    "Oriya": [(0x0B00, 0x0B7F)],
    "Tamil": [(0x0B80, 0x0BFF)],
    "Telugu": [(0x0C00, 0x0C7F)],
    "Kannada": [(0x0C80, 0x0CFF)],
    "Malayalam": [(0x0D00, 0x0D7F)],
    "Sinhala": [(0x0D80, 0x0DFF)],
}
# The full stops of Indian scripts, the signs that join or part letters, and the ring that carries a mark without a letter.
SHARED = {0x0964, 0x0965, 0x200C, 0x200D, 0x25CC}

out.mkdir(exist_ok=True)
total = 0
for script, blocks in SCRIPTS.items():
    font = TTFont(pathlib.Path(sys.argv[1]) / f"NotoSans{script}.ttf")
    font = instantiateVariableFont(font, {axis.axisTag: 400 if axis.axisTag == "wght" else axis.defaultValue
                                          for axis in font["fvar"].axes}, overlap=OverlapMode.REMOVE)
    options = Options(hinting=False, glyph_names=False, name_IDs=[0, 1, 2, 13, 14], notdef_outline=False)
    options.drop_tables += ["STAT", "MATH", "vhea", "vmtx", "meta", "BASE"]
    subset = Subsetter(options)
    subset.populate(unicodes={c for first, last in blocks for c in range(first, last + 1)} | SHARED)
    subset.subset(font)
    path = out / f"{script}.ttf"
    font.save(path)
    total += path.stat().st_size
    print(f"{script}: {len(font.getBestCmap())} letters, {font['maxp'].numGlyphs} shapes, {path.stat().st_size} bytes")
print(f"{total} bytes")
