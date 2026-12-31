#!/usr/bin/env python3
"""Makes app/resources/font/more.ttf: letters and signs that neither the console's fonts nor Noto Sans have. Call it with a folder that
holds NotoSansThai, NotoSansSymbols, NotoSansSymbols2, NotoSansMath and NotoEmoji (.ttf) from https://github.com/google/fonts.
Signs that show nothing, such as the zero-width space, get an empty picture, or they would show as a box. Needs fonttools (pip)."""
import pathlib
import sys
from fontTools.merge import Merger
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.subset import Options, Subsetter
from fontTools.ttLib import TTFont
from fontTools.ttLib.scaleUpem import scale_upem
from fontTools.fontBuilder import FontBuilder
from fontTools.varLib.instancer import instantiateVariableFont
import tempfile

folder = pathlib.Path(__file__).parent.parent / "app/resources/font"
have = set(TTFont(folder / "NotoSans-Regular.ttf").getBestCmap())
invisible = [*range(0x00, 0x20), *range(0x7F, 0xA0), 0xAD, 0x034F, 0x061C, 0x180E, *range(0x200B, 0x2010), *range(0x2028, 0x202F),
             *range(0x2060, 0x2070), *range(0xFE00, 0xFE10), 0xFEFF, *range(0x1F3FB, 0x1F400), *range(0xE0020, 0xE0080)]
have |= set(invisible)
# The mathematicians' font has some Arabic letters. Without joining them they are no words: better none than some.
have |= {*range(0x0600, 0x0780), *range(0x1EE00, 0x1EF00)}

with tempfile.TemporaryDirectory() as made:
    parts = []
    names = [".notdef", "nothing"]
    empty = FontBuilder(1000, isTTF=True)
    empty.setupGlyphOrder(names)
    empty.setupCharacterMap({code: "nothing" for code in invisible})
    empty.setupGlyf({name: TTGlyphPen(None).glyph() for name in names})
    empty.setupHorizontalMetrics({name: (0, 0) for name in names})
    empty.setupHorizontalHeader(ascent=1069, descent=-293)
    empty.setupNameTable({"familyName": "Asobiyomi More", "styleName": "Regular",
                          "licenseDescription": "SIL Open Font License 1.1. Made from Noto Sans Thai, Symbols, Symbols 2, Math and Noto Emoji."})
    empty.setupOS2(sTypoAscender=1069, sTypoDescender=-293, usWinAscent=1069, usWinDescent=293)
    empty.setupPost()
    parts.append(f"{made}/empty.ttf")
    empty.save(parts[-1])
    # The first font that has a sign draws it.
    for name in ("NotoSansThai", "NotoSansSymbols", "NotoSansSymbols2", "NotoSansMath", "NotoEmoji"):
        font = TTFont(pathlib.Path(sys.argv[1]) / f"{name}.ttf")
        if "fvar" in font:
            font = instantiateVariableFont(font, {axis.axisTag: axis.defaultValue if axis.axisTag != "wght" else 400
                                                  for axis in font["fvar"].axes})
        new = set(font.getBestCmap()) - have
        have |= new
        options = Options(layout_features=[], hinting=False, notdef_outline=False, name_IDs=[], glyph_names=False)
        options.drop_tables += ["GSUB", "GPOS", "GDEF", "MATH", "STAT", "vhea", "vmtx", "VORG", "meta", "BASE"]
        subset = Subsetter(options)
        subset.populate(unicodes=new)
        subset.subset(font)
        if font["head"].unitsPerEm != 1000:
            scale_upem(font, 1000)
        parts.append(f"{made}/{name}.ttf")
        font.save(parts[-1])
        print(f"{name}: {len(new)}")
    more = Merger().merge(parts)
    more["name"] = TTFont(parts[0])["name"]
    more["hhea"].ascent, more["hhea"].descent, more["hhea"].lineGap = 1069, -293, 0
    more.save(folder / "more.ttf")
print(f"{(folder / 'more.ttf').stat().st_size} bytes")
