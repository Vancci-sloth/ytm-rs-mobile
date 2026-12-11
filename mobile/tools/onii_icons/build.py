"""Builds Onii-Sound's icon fonts from the drawings in icons.py.

    python mobile/tools/onii_icons/build.py            # writes the three fonts in assets/fonts
    python mobile/tools/onii_icons/build.py --sheet out.png [name ...]   # a sheet to look at
    python mobile/tools/onii_icons/build.py --path name                  # one as SVG path data

Each icon is two glyphs: the drawing at its codepoint, in the text's colour, and its red
seal at SEAL + (codepoint - 0xE000), a glyph that takes no room and sits over the one
before it, so "icon, then seal in red" draws both in one line of text.

The fonts keep the codepoints the app already names (`theme::icon`, `ui/icon.tsx`):
- OniiIcons.ttf: the line drawings (and three solid ones), at the codepoints of the
  Lucide subset it replaced, and ours from 0xEE00 on for what that subset never had.
- OniiSymbols-Line.ttf / OniiSymbols-Solid.ttf: the line and the solid drawings, at the
  codepoints of the Material Symbols subset they replaced.

After a change, copy the three into mobile/app/android/app/src/main/assets/fonts too
(or run prebuild), and rebuild the phone's core if the lyrics' note changed.

Needs fontTools, skia-pathops and, for the sheet, Pillow.
"""
import os
import sys

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import geom  # noqa: E402
import icons  # noqa: E402
from tables import ICONS, SYMBOLS  # noqa: E402

FONTS = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..', '..', 'assets', 'fonts')
SEAL = 0xF0000
MOAT = 0.5

_cache = {}


def drawing(name, solid=False):
    """An icon's drawing and its seal, the drawing cleared a hair around the seal."""
    key = (name, solid)
    if key not in _cache:
        d = icons.ICONS[name]()
        base = d.get('solid') if solid and d.get('solid') is not None else d['line']
        dot = d.get('solid_dot', d.get('dot')) if solid else d.get('dot')
        seal = geom.G()
        if dot is not None:
            c, rot = (dot[0], dot[1]), (dot[2] if len(dot) > 2 else 0)
            seal = geom.sq(c, geom.SQ, rot)
            moat = d.get('moat', MOAT)
            base = base - geom.sq(c, geom.SQ + 2 * moat, rot)
        _cache[key] = (base.clean(), seal)
    return _cache[key]


def glyph_of(shape, upm, dx=0):
    pen = TTGlyphPen(None)
    k = upm / 24
    geom_shape = shape.map(lambda x, y: (round(x * k + dx), round((24 - y) * k)))
    for c in geom_shape.cs:
        geom._emit(c, pen)
    g = pen.glyph()
    xs = [p[0] for c in geom_shape.cs for p in c]
    return g, (min(xs) if xs else 0)


def build(path, table, solid, upm, ascent, descent, family):
    order, cmap, glyphs, metrics = ['.notdef'], {}, {}, {}
    glyphs['.notdef'] = TTGlyphPen(None).glyph()
    metrics['.notdef'] = (upm, 0)
    for cp in sorted(table):
        # An entry can ask for the solid drawing whatever the font.
        name, filled = table[cp] if isinstance(table[cp], tuple) else (table[cp], solid)
        base, seal = drawing(name, filled)
        for code, shape, adv, dx in ((cp, base, upm, 0), (SEAL + cp - 0xE000, seal, 0, -upm)):
            glyph = 'u%05X' % code if code > 0xFFFF else 'uni%04X' % code
            g, lsb = glyph_of(shape, upm, dx)
            order.append(glyph)
            cmap[code] = glyph
            glyphs[glyph] = g
            metrics[glyph] = (adv, lsb)
    fb = FontBuilder(upm, isTTF=True)
    fb.setupGlyphOrder(order)
    fb.setupCharacterMap(cmap)
    fb.setupGlyf(glyphs)
    fb.setupHorizontalMetrics(metrics)
    fb.setupHorizontalHeader(ascent=ascent, descent=descent)
    fb.setupNameTable({'familyName': family, 'styleName': 'Regular'})
    fb.setupOS2(sTypoAscender=ascent, sTypoDescender=descent, sTypoLineGap=0, usWinAscent=ascent, usWinDescent=abs(descent))
    fb.setupPost()
    fb.save(path)


def build_all(out=FONTS):
    build(os.path.join(out, 'OniiIcons.ttf'), ICONS, False, 1000, 1000, 0, 'Onii Icons')
    build(os.path.join(out, 'OniiSymbols-Line.ttf'), SYMBOLS, False, 960, 1056, -96, 'Onii Symbols Line')
    build(os.path.join(out, 'OniiSymbols-Solid.ttf'), SYMBOLS, True, 960, 1056, -96, 'Onii Symbols Solid')


def sheet(path, names, big=84, cols=7):
    """Every icon named, line then solid, large and at the sizes the app draws them."""
    import tempfile

    from PIL import Image, ImageDraw, ImageFont

    names = names or list(icons.ICONS)
    table = {0xE000 + i: n for i, n in enumerate(names)}
    tmp = tempfile.mkdtemp()
    fonts = []
    for solid in (False, True):
        f = os.path.join(tmp, 'solid.ttf' if solid else 'line.ttf')
        build(f, table, solid, 1000, 1000, 0, 'sheet')
        fonts.append(f)
    ink, paper, red = (10, 10, 11), (244, 241, 234), (240, 65, 46)
    cw, ch = big * 2 + 22, big + 58
    rows = (len(names) + cols - 1) // cols
    im = Image.new('RGB', (cols * cw, rows * ch), ink)
    d = ImageDraw.Draw(im)
    label = ImageFont.load_default()
    for i, name in enumerate(names):
        x0, y0 = (i % cols) * cw + 8, (i // cols) * ch + 6
        d.rectangle((x0 - 6, y0 - 4, x0 + cw - 12, y0 + ch - 8), outline=(28, 28, 30))
        has_solid = icons.ICONS[name]().get('solid') is not None
        for k, f in enumerate(fonts):
            if k and not has_solid:
                continue
            for size, x, y in ((big, x0 + k * (big + 4), y0), (24, x0 + k * 30, y0 + big + 4), (18, x0 + 70 + k * 24, y0 + big + 7), (14, x0 + 128 + k * 20, y0 + big + 9)):
                font = ImageFont.truetype(f, size)
                d.text((x, y), chr(0xE000 + i), font=font, fill=paper)
                d.text((x + size, y), chr(SEAL + i), font=font, fill=red)
        d.text((x0, y0 + big + 32), name, font=label, fill=(150, 150, 150))
    im.save(path)


def path_data(name, solid=False):
    """A drawing as SVG path data in the 24-unit grid (M, L, Q and Z only), for the few
    places that draw one themselves: the lyrics' note (src/ui/karaoke.rs)."""
    from fontTools.pens.svgPathPen import SVGPathPen

    pen = SVGPathPen(None, ntos=lambda v: ('%.2f' % v).rstrip('0').rstrip('.'))
    for c in drawing(name, solid)[0].cs:
        geom._emit(c, pen)
    return pen.getCommands()


if __name__ == '__main__':
    if len(sys.argv) > 1 and sys.argv[1] == '--sheet':
        sheet(sys.argv[2], sys.argv[3:])
    elif len(sys.argv) > 1 and sys.argv[1] == '--path':
        print(path_data(sys.argv[2]))
    else:
        build_all(*sys.argv[1:2])
        print('built', len(ICONS), 'and', len(SYMBOLS), 'icons')
