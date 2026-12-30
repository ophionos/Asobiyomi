#!/usr/bin/env python3
"""Draws app/resources/font/buttons.ttf: our own pictures of the controller's buttons, for where the console's font is missing.
The letters come from Noto Sans, so the result is under the OFL too. Needs fonttools and skia-pathops (pip)."""
import pathlib
from fontTools.fontBuilder import FontBuilder
from fontTools.misc.transform import Transform
from fontTools.pens.recordingPen import DecomposingRecordingPen
from fontTools.pens.transformPen import TransformPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.pens.cu2quPen import Cu2QuPen
from fontTools.ttLib import TTFont
import pathops

folder = pathlib.Path(__file__).parent.parent / "app/resources/font"
noto = TTFont(folder / "NotoSans-Regular.ttf")
glyphs, cmap = noto.getGlyphSet(), noto.getBestCmap()
CIRCLE = 0.5523


def circle(pen, x, y, r):
    k = r * CIRCLE
    pen.moveTo((x + r, y))
    pen.curveTo((x + r, y + k), (x + k, y + r), (x, y + r))
    pen.curveTo((x - k, y + r), (x - r, y + k), (x - r, y))
    pen.curveTo((x - r, y - k), (x - k, y - r), (x, y - r))
    pen.curveTo((x + k, y - r), (x + r, y - k), (x + r, y))
    pen.closePath()


def box(pen, left, bottom, right, top, r):
    k = r * (1 - CIRCLE)
    pen.moveTo((left + r, bottom))
    pen.lineTo((right - r, bottom))
    pen.curveTo((right - k, bottom), (right, bottom + k), (right, bottom + r))
    pen.lineTo((right, top - r))
    pen.curveTo((right, top - k), (right - k, top), (right - r, top))
    pen.lineTo((left + r, top))
    pen.curveTo((left + k, top), (left, top - k), (left, top - r))
    pen.lineTo((left, bottom + r))
    pen.curveTo((left, bottom + k), (left + k, bottom), (left + r, bottom))
    pen.closePath()


def text(pen, words, scale, x, y):
    width = sum(glyphs[cmap[ord(c)]].width for c in words) * scale
    at = x - width / 2
    for c in words:
        glyph = glyphs[cmap[ord(c)]]
        flat = DecomposingRecordingPen(glyphs)
        glyph.draw(flat)
        flat.replay(TransformPen(pen, Transform(scale, 0, 0, scale, at, y - 357 * scale)))
        at += glyph.width * scale


def polygon(pen, points):
    pen.moveTo(points[0])
    for point in points[1:]:
        pen.lineTo(point)
    pen.closePath()


def picture(ground, sign):
    a, b, result = pathops.Path(), pathops.Path(), pathops.Path()
    ground(a.getPen(glyphSet=None))
    sign(b.getPen(glyphSet=None))
    pathops.simplify(b, clockwise=False)
    result = pathops.op(a, b, pathops.PathOp.DIFFERENCE)
    pen = TTGlyphPen(None)
    result.draw(Cu2QuPen(pen, 1.0, reverse_direction=False))
    return pen.glyph()


X, Y = 500, 350
round_ = lambda pen: circle(pen, X, Y, 420)
wide = lambda pen: box(pen, 40, 60, 960, 640, 130)
arrows = {"up": [(500, 560), (300, 230), (700, 230)], "down": [(500, 140), (300, 470), (700, 470)],
          "left": [(270, 350), (600, 550), (600, 150)], "right": [(730, 350), (400, 550), (400, 150)]}


def plus(pen):
    polygon(pen, [(450, 120), (550, 120), (550, 300), (730, 300), (730, 400), (550, 400), (550, 580), (450, 580), (450, 400),
                  (270, 400), (270, 300), (450, 300)])


def minus(pen):
    polygon(pen, [(270, 300), (730, 300), (730, 400), (270, 400)])


pictures = {}
for code, letter in {0xE0E0: "A", 0xE0E1: "B", 0xE0E2: "X", 0xE0E3: "Y", 0xE104: "L", 0xE105: "R"}.items():
    pictures[code] = picture(round_, lambda pen: text(pen, letter, 0.75, X, Y))
for code, letters in {0xE0E4: "L", 0xE0E5: "R", 0xE0E6: "ZL", 0xE0E7: "ZR"}.items():
    pictures[code] = picture(wide, lambda pen: text(pen, letters, 0.58, X, Y))
pictures[0xE0EF] = picture(round_, plus)
pictures[0xE0F0] = picture(round_, minus)
for code, name in {0xE0EB: "up", 0xE0EC: "down", 0xE0ED: "left", 0xE0EE: "right"}.items():
    pictures[code] = picture(round_, lambda pen: polygon(pen, arrows[name]))
pictures[0xE152] = picture(round_, lambda pen: text(pen, "?", 0.75, X, Y))

names = [".notdef", *(f"u{code:04X}" for code in pictures)]
builder = FontBuilder(1000, isTTF=True)
builder.setupGlyphOrder(names)
builder.setupCharacterMap({code: f"u{code:04X}" for code in pictures})
builder.setupGlyf({".notdef": TTGlyphPen(None).glyph(), **{f"u{code:04X}": glyph for code, glyph in pictures.items()}})
builder.setupHorizontalMetrics({name: (1000, 0) for name in names})
builder.setupHorizontalHeader(ascent=1069, descent=-293)
builder.setupNameTable({"familyName": "Asobiyomi Buttons", "styleName": "Regular",
                        "licenseDescription": "SIL Open Font License 1.1. Letters from Noto Sans."})
builder.setupOS2(sTypoAscender=1069, sTypoDescender=-293, usWinAscent=1069, usWinDescent=293)
builder.setupPost()
builder.save(folder / "buttons.ttf")
print(f"{len(pictures)} buttons, {(folder / 'buttons.ttf').stat().st_size} bytes")
