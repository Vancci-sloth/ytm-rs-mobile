"""Onii-Sound's icons, drawn in the style called Sello: a few heavy strokes cut to a blade's
point, and one small red square (the seal).

The seal is never an extra beside the drawing: it is a piece of it. It is a real part of
the thing (the door, the record's label, the pupil, a knob, the collar of a person), the
joint where strokes meet or turn (a chevron's point, the corner of the repeat loop), or
the spot a stroke starts from or points at (an arrow's origin, the tray a download lands
in). Taken away, the drawing is missing something.

Each icon is a function giving `line` (the drawing), optionally `solid` (drawn where the
app wants an icon filled: what is on, what is liked) and `dot`, the seal's middle
(`(x, y)` or `(x, y, degrees)`). The grid is 24 units, y down; drawings keep to 1.5..22.5.
"""
import math

from geom import G, M, SQ, T, W, arc, arrowhead, bar, blade, chamf, crescent, curve, disc, ellipse, pline, poly, pt, rect, ring, sector, sq, union

ICONS = {}


def icon(name):
    def deco(fn):
        ICONS[name] = fn
        return fn
    return deco


def I(line, dot=None, solid=None, **kw):
    return dict(line=line, dot=dot, solid=solid, **kw)


def _cross(p1, p2, p3, p4):
    """Where the line p1-p2 meets the line p3-p4."""
    d = (p1[0] - p2[0]) * (p3[1] - p4[1]) - (p1[1] - p2[1]) * (p3[0] - p4[0])
    a = p1[0] * p2[1] - p1[1] * p2[0]
    b = p3[0] * p4[1] - p3[1] * p4[0]
    return ((a * (p3[0] - p4[0]) - (p1[0] - p2[0]) * b) / d, (a * (p3[1] - p4[1]) - (p1[1] - p2[1]) * b) / d)


def _inward(a, b, c, d):
    """The side a-b moved `d` towards `c`."""
    dx, dy = b[0] - a[0], b[1] - a[1]
    n = math.hypot(dx, dy)
    nx, ny = -dy / n, dx / n
    if (c[0] - a[0]) * nx + (c[1] - a[1]) * ny < 0:
        nx, ny = -nx, -ny
    return (a[0] + nx * d, a[1] + ny * d), (b[0] + nx * d, b[1] + ny * d)


def tri(a, b, c, wa=(W, 0.7), wb=W, wc=(W, 0.8), slit=0.75):
    """A triangle of blade strokes, as play is drawn: side a-c thins from `a` to `c`
    (`wa`), side a-b keeps `wb`, side b-c thins from `b` to `c` (`wc`), and a slit at `c`
    parts the first stroke from the last."""
    l0 = _inward(a, c, b, wa[0])[0], _inward(a, c, b, wa[1])[1]
    u = _inward(a, b, c, wb)
    lo = _inward(b, c, a, wc[0])[0], _inward(b, c, a, wc[1])[1]
    ha, hb, hc = _cross(*l0, *u), _cross(*u, *lo), _cross(*l0, *lo)
    out = poly([a, b, c]) - poly([ha, hb, hc])
    if slit:
        # Along the first stroke's inner edge, out through the corner.
        dx, dy = hc[0] - ha[0], hc[1] - ha[1]
        n = math.hypot(dx, dy)
        dx, dy = dx / n, dy / n
        out = out - bar((hc[0] - dx * 1.2, hc[1] - dy * 1.2), (hc[0] + dx * 6, hc[1] + dy * 6), slit)
    return out


def heart_shape(x0=2, y0=3.2, x1=22, y1=21.6):
    pts = []
    n = 48
    for i in range(n):
        t = 2 * math.pi * i / n
        pts.append((16 * math.sin(t) ** 3, -(13 * math.cos(t) - 5 * math.cos(2 * t) - 2 * math.cos(3 * t) - math.cos(4 * t))))
    xs, ys = [p[0] for p in pts], [p[1] for p in pts]
    sx, sy = (x1 - x0) / (max(xs) - min(xs)), (y1 - y0) / (max(ys) - min(ys))
    out = [(x0 + (x - min(xs)) * sx, y0 + (y - min(ys)) * sy) for x, y in pts]
    # The notch (first point) and the tip (half way round) are corners.
    return G([[(x, y, i in (0, n // 2)) for i, (x, y) in enumerate(out)]])


def gear(c=(12, 12), r=10.2, root=7.7, teeth=8, top=0.42, foot=0.62):
    pts = []
    step = 360 / teeth
    for i in range(teeth):
        a = i * step
        pts += [pt(c, root, a - step * foot / 2), pt(c, r, a - step * top / 2), pt(c, r, a + step * top / 2), pt(c, root, a + step * foot / 2)]
    return poly(pts) | disc(c, root)


# --- the sixteen of the chosen sheet -------------------------------------------------

def _roof():
    return pline([(0.6, 13.2), (12, 2.7), (23.4, 13.2)], [1.5, 2.7, 1.5]) & rect(0, 0, 24, 12.4)


@icon('home')
def home():
    body = poly([(5, 12.4), (12, 5.9), (19, 12.4), (19, 21.6), (5, 21.6)])
    chimney = rect(16.4, 3.4, 18.6, 9)
    walls = body - poly([(7, 13.3), (12, 8.6), (17, 13.3), (17, 19.6), (7, 19.6)])
    # The seal is the door, standing on the ground line.
    return I(_roof() | chimney | walls, (12, 20.35), solid=_roof() | chimney | body)


@icon('search')
def search():
    lens = ring((8.8, 8.8), 7.1, 0, off=(-0.5, -0.5), r_in=5.0)
    handle = blade((16.6, 16.6), (22.9, 22.9), 3.4, tip=0.32, side=1)
    # The seal is the collar where the handle takes the lens.
    return I(lens | handle, (14.75, 14.75))


def _vinyl(label=3.5):
    c = (12, 12)
    grooves = union(
        arc(c, 7.9, 200, 335, 0.15, 1.5), arc(c, 7.9, 20, 155, 0.15, 1.5),
        arc(c, 5.7, 110, 245, 0.15, 1.2), arc(c, 5.7, 290, 425, 0.15, 1.2),
    )
    return (disc(c, 10.2) - grooves - disc(c, label + 1.0)) | disc(c, label)


@icon('album')
def album():
    return I(_vinyl(), (12, 12))


@icon('play')
def play():
    return I(tri((4, 2), (21.6, 12), (4, 22), slit=0), (5.25, 20.75))


@icon('pause')
def pause():
    bars = blade((7.2, 2.4), (7.2, 21.8), 2.9, tip=0.42, side=-1) | blade((16.8, 2.4), (16.8, 21.8), 2.9, tip=0.42, side=-1)
    # The seal is the head of the first bar.
    return I(bars - rect(5, 0, 9.4, 5.6), (7.2, 3.85), moat=0)


def _skip():
    mark = blade((19.4, 2.4), (19.4, 16.4), 2.9, tip=1.0, side=0, w1=1.1)
    return tri((2.6, 2.4), (15, 12), (2.6, 21.6), wa=(2.4, 0.7), wb=2.4, wc=(2.4, 0.8)) | mark


@icon('next')
def next_():
    return I(_skip(), (19.4, 20.2))


@icon('previous')
def previous():
    return I(_skip().flipx(), (4.6, 20.2))


def _shuffle_path():
    return pline([(1.8, 7), (7.2, 7), (15.6, 17), (18.6, 17)], [0.5, 1.7, 2.1, 2.1]) | arrowhead((22.6, 17), 0, 4.6, 42)


@icon('shuffle')
def shuffle():
    a = _shuffle_path()
    return I(a | a.flipy(), (11.4, 12))


def _repeat_half(tail=11.2):
    return pline([(3.2, tail), (3.2, 6.6), (17.6, 6.6)], [0.5, 2.0, 2.2]) | arrowhead((22.4, 6.6), 0, 4.8, 42)


def _repeat():
    # The seal is the corner the loop turns on.
    return _repeat_half(13.2) | _repeat_half().rot(180)


@icon('repeat')
def repeat():
    return I(_repeat(), (3.2, 6.6))


@icon('repeat_one')
def repeat_one():
    one = (blade((11, 9), (11, 15.2), 1.9, tip=0.5, side=1) | poly([(10.05, 9), (10.05, 10.9), (8.4, 10.9)])).mv(1.7, 0)
    return I(_repeat() | one, (3.2, 6.6))


@icon('heart')
def heart():
    h = heart_shape()
    return I(h - h.sc(0.76, (12, 14.6)), (12, 7.9, 45), solid=h)


def _tray():
    return blade((2.4, 20.6), (21.8, 20.6), 2.4, tip=0.5, side=1)


@icon('download')
def download():
    arrow = blade((12, 13.3), (12, 1.8), 2.4, tip=1.0, side=0) | arrowhead((12, 17.2), 90, 5.6, 46)
    return I(arrow | _tray(), (12, 20.6))


@icon('upload')
def upload():
    arrow = blade((12, 5.6), (12, 18.2), 2.4, tip=1.0, side=0) | arrowhead((12, 1.8), -90, 5.6, 46)
    return I(arrow | _tray(), (12, 20.6))


def _rows(ys=(6, 12, 18), x0=2.4, x1=21.8, w=2.5, tip=0.62):
    return [blade((x0, y), (x1, y), w, tip=tip, side=1) for y in ys]


@icon('queue_music')
def queue_music():
    a, b, c = _rows()
    return I(a | (b - rect(0, 0, 6.2, 24)) | c, (3.7, 12))


@icon('mic')
def mic():
    cap = union(disc((12, 6.4), 3.9), rect(8.1, 6.4, 15.9, 11), disc((12, 11), 3.9))
    cradle = pline([(4.6, 9.4), (4.6, 13.2), (9.4, 18), (14.6, 18), (19.4, 13.2), (19.4, 9.4)], [0.5, 1.9, 2.2, 2.2, 1.9, 0.5])
    stand = rect(11, 17.6, 13, 20.4) | blade((6.2, 21), (18.6, 21), 1.9, tip=0.6, side=1)
    return I(cap | cradle | stand, (12, 8.7))


@icon('settings')
def settings():
    g = gear()
    return I(g - disc((12, 12), 5.2), (12, 12), solid=g)


@icon('share')
def share():
    up = blade((21.6, 3.4), (6.4, 11), 2.7, tip=0.35, side=-1, ca=-1.2)
    return I(up | up.flipy(), (3.8, 12))


@icon('headphones')
def headphones():
    # The seal is the band's keystone: the two halves meet in it.
    band = ((disc((12, 12.6), 10.2) - disc((12, 13.5), 7.6)) & rect(0, 0, 24, 12.9)) - rect(10.25, 0, 13.75, 8)
    cup = chamf(2, 13.4, 3.2, 20.2, 0.0) | poly([(4.1, 13.4), (7.2, 13.4), (7.2, 21.8), (4.1, 20.4)])
    return I(band | cup | cup.flipx(), (12, 4.15), moat=0)


# --- shared pieces -------------------------------------------------------------------

def lens(c, r, mid, half, w):
    """A stroke along a circle that swells to `w` in the middle and ends in two points:
    the piece of the circle `half` degrees either side of `mid`."""
    e = (2 * r * w - w * w) / (2 * ((r - w) - r * math.cos(math.radians(half))))
    rho = r - w + e
    shape = (disc(c, r) - disc((c[0] - e, c[1]), rho)) & rect(c[0] + r * math.cos(math.radians(half)) - 0.01, c[1] - r - 1, c[0] + r + 1, c[1] + r + 1)
    return shape.rot(mid, c)


def star(c, r, r_in, n=5, a0=-90):
    return poly([pt(c, r if i % 2 == 0 else r_in, a0 + 180 * i / n) for i in range(2 * n)])


def outline(pts, w):
    """The outline of a polygon, `w` wide, drawn inside it."""
    return pline(pts, w * 2, closed=True) & poly(pts)


def slashed(shape, a=(3.2, 3.2), b=(21, 21), w=2.2):
    """Struck through: a blade across it, the drawing cleared either side."""
    return (shape - bar(a, b, w + 1.9)) | blade(a, b, w, tip=0.45, side=1)


def arrow(tip, deg, length, size=6.2, spread=44, w=2.4):
    """A blade arrow: a solid head, the shaft thinning to a point at its tail."""
    back = pt(tip, size * 0.55, deg + 180)
    return arrowhead(tip, deg, size, spread) | blade(back, pt(tip, length, deg + 180), w, tip=1.0, side=0)


def chevron(apex, deg, size=9.5, w=2.8):
    """Two strokes meeting at `apex`, which points along `deg`."""
    a, b = pt(apex, size * 1.25, deg + 180 - 45), pt(apex, size * 1.25, deg + 180 + 45)
    back = pt(apex, size * 0.86, deg + 180)
    cut = poly([pt(back, 30, deg + 90), pt(back, 30, deg - 90), pt(pt(back, 30, deg - 90), 40, deg), pt(pt(back, 30, deg + 90), 40, deg)])
    # The point itself is the seal's: the strokes stop short of it.
    return (pline([a, apex, b], [1.2, w, 1.2]) & cut) - sq(apex, 4.4, deg + 45)


def pinwheel(c, r, w=2.8, turn=0):
    """A cross of four strokes from `c`, each cut to a point the same way round."""
    arm = blade(c, (c[0], c[1] - r), w, tip=0.26, side=1)
    return union(*[arm.rot(turn + 90 * i, c) for i in range(4)])


# --- arrows, marks and the small parts of the interface ------------------------------

@icon('check')
def check():
    return I(pline([(3, 12.2), (9.2, 18.6), (21.6, 4.6)], [1.0, 2.9, 0.5]) - rect(7.45, 18.5, 10.95, 24), (9.2, 18.5))


@icon('chevron_down')
def chevron_down():
    return I(chevron((12, 16.6), 90), (12, 15.4))


@icon('chevron_up')
def chevron_up():
    return I(chevron((12, 7.4), -90), (12, 8.6))


@icon('chevron_left')
def chevron_left():
    return I(chevron((7.4, 12), 180), (8.6, 12))


@icon('chevron_right')
def chevron_right():
    return I(chevron((16.6, 12), 0), (15.4, 12))


@icon('drop_down')
def drop_down():
    return I(poly([(5.4, 8.6), (18.6, 8.6), (12, 16.6)]), (12, 11.4))


@icon('arrow_back')
def arrow_back():
    return I(arrow((2, 12), 180, 15.6, 7.4), (20.4, 12))


@icon('arrow_forward')
def arrow_forward():
    return I(arrow((22, 12), 0, 15.6, 7.4), (3.6, 12))


@icon('north_west')
def north_west():
    return I(arrow((4, 4), 225, 19, 7.4), (19.6, 19.6))


@icon('close')
def close():
    return I(pinwheel((12, 12), 11.6, 3.0, 45), (12, 12))


@icon('add')
def add():
    return I(pinwheel((12, 12), 9.8, 3.0), (12, 12))


@icon('remove')
def remove():
    return I(blade((6.4, 12), (21.8, 12), 3.0, tip=0.6, side=1), (3.9, 12))


@icon('more_vert')
def more_vert():
    return I(sq((12, 4.6), 3.0) | sq((12, 19.4), 3.0), (12, 12), moat=0)


@icon('more_horiz')
def more_horiz():
    return I(sq((4.6, 12), 3.0) | sq((19.4, 12), 3.0), (12, 12), moat=0)


@icon('menu')
def menu():
    a, b, c = _rows()
    return I((a - rect(0, 0, 6.2, 24)) | b | c, (3.7, 6))


@icon('drag')
def drag():
    return I(blade((2.4, 8.8), (21.8, 8.8), 2.4, tip=0.6, side=1) | blade((21.6, 15.2), (2.2, 15.2), 2.4, tip=0.6, side=1), None)


@icon('filter')
def filter_():
    return I(blade((2.4, 6), (21.8, 6), 2.5, tip=0.5, side=1) | blade((6.4, 12), (17.8, 12), 2.5, tip=0.5, side=1), (12, 18))


@icon('sort')
def sort():
    return I(blade((2.4, 6), (21.8, 6), 2.5, tip=0.5, side=1) | blade((2.4, 12), (15.4, 12), 2.5, tip=0.5, side=1) | blade((2.4, 18), (7.2, 18), 2.5, tip=0.6, side=1), (10.6, 18))


@icon('list')
def list_():
    rows = union(*[blade((8, y), (21.8, y), 2.5, tip=0.6, side=1) for y in (6, 12, 18)])
    return I(rows | sq((3.7, 12), 2.6) | sq((3.7, 18), 2.6), (3.7, 6), moat=0)


@icon('grid')
def grid():
    tiles = union(*[chamf(x, y, x + 8, y + 8, 1.2, k) for x, y, k in ((2.6, 2.6, '1000'), (13.4, 2.6, '0100'), (2.6, 13.4, '0001'), (13.4, 13.4, '0010'))])
    return I(tiles, (17.4, 17.4))


def _corner(deg, r=9.3, arm=6.4):
    c = pt((12, 12), r * math.sqrt(2), deg)
    return pline([pt(c, arm, deg + 135), c, pt(c, arm, deg - 135)], [0.7, 2.7, 0.7])


@icon('fullscreen')
def fullscreen():
    return I(union(*[_corner(a) for a in (45, 135, 225, 315)]), (21.3, 2.7))


@icon('fullscreen_exit')
def fullscreen_exit():
    def inner(deg):
        c = pt((12, 12), 3.3 * math.sqrt(2), deg)
        return pline([pt(c, 6.6, deg + 45), c, pt(c, 6.6, deg - 45)], [0.7, 2.7, 0.7])
    return I(union(*[inner(a) for a in (45, 135, 225, 315)]), (15.3, 8.7))


@icon('open_full')
def open_full():
    a = arrow((21.6, 2.4), -45, 10.6, 6.6)
    return I(a | a.rot(180), (12, 12))


@icon('close_full')
def close_full():
    a = arrow((14.4, 9.6), 135, 10.6, 6.6)
    return I(a | a.rot(180), (12, 12))


@icon('open_in_new')
def open_in_new():
    box = pline([(10.6, 5), (4.4, 5), (4.4, 19.6), (19, 19.6), (19, 13.4)], [0.6, 2.3, 2.5, 2.3, 0.6])
    return I(box | arrow((21.8, 2.2), -45, 11, 6.4), (11.6, 12.4))


@icon('swap')
def swap():
    up = arrow((7.2, 1.8), -90, 16.4, 6.4)
    return I(up | arrow((16.8, 22.2), 90, 18.6, 6.4), (7.2, 20.3))


def _turn(a0=35, a1=300, head=True):
    c = (12, 12)
    out = arc(c, 8.5, a0, a1, 0.5, 2.6)
    if head:
        out = out | arrowhead(pt(c, 8.5, a1 + 36), a1 + 36 + 82, 6.6, 44)
    return out


@icon('refresh')
def refresh():
    return I(_turn(20), pt((12, 12), 8.5, 6))


@icon('sync')
def sync():
    c = (12, 12)
    half = arc(c, 8.8, 196, 306, 0.5, 2.5) | arrowhead(pt(c, 8.8, 340), 340 + 78, 5.6, 46)
    return I(half | half.rot(180), pt(c, 8.8, -2))


@icon('loader')
def loader():
    return I(arc((12, 12), 8.8, -62, 215, 2.8, 0.3), (12, 3.2))


@icon('history')
def history():
    hands = blade((12, 9.6), (12, 5.2), 2.2, tip=0.7, side=0) | blade((14.2, 13.3), (17.4, 15.2), 2.2, tip=0.8, side=0)
    return I(_turn().flipx() | hands, (12, 12))


@icon('timer')
def timer():
    c = (12, 13.4)
    hand = blade(pt(c, 2.4, -50), pt(c, 6.6, -50), 2.2, tip=0.8, side=0)
    return I(ring(c, 8.8, 2.0) | rect(9.2, 1.6, 14.8, 3.5) | hand, c)


@icon('trending')
def trending():
    line = pline([(1.8, 17.8), (8.4, 11.2), (12.4, 15.2), (18.2, 9.4)], [0.5, 1.9, 2.3, 2.5])
    return I(line | arrowhead((22.2, 5.4), -45, 6.4, 44), (12.4, 15.2))


@icon('stop')
def stop():
    box = [(5, 5), (19, 5), (19, 19), (5, 19)]
    return I(outline(box, 2.5), (12, 12), solid=poly(box))


# --- sound, screens and what plays ----------------------------------------------------

def _horn():
    # A horn opening to the right; the driver behind it is the seal.
    return poly([(6.6, 9.9), (12.4, 3.6), (12.4, 20.4), (6.6, 14.1)])


@icon('volume')
def volume():
    return I(_horn() | lens((11.2, 12), 5.6, 0, 52, 2.1) | lens((11.2, 12), 10.4, 0, 50, 2.4), (4.85, 12), moat=0)


@icon('volume_low')
def volume_low():
    return I(_horn() | lens((11.2, 12), 5.6, 0, 52, 2.1), (4.85, 12), moat=0)


@icon('volume_off')
def volume_off():
    return I(_horn() | (pinwheel((18.6, 12), 5.2, 2.3, 45) - sq((18.6, 12), 1.2)), (4.85, 12), moat=0)


def _box(x0, y0, x1, y1, w=2.1, c=1.4):
    return chamf(x0, y0, x1, y1, c) - chamf(x0 + w, y0 + w, x1 - w, y1 - w, c * 0.4)


@icon('speaker')
def speaker():
    body = chamf(4.6, 1.8, 19.4, 22.2, 1.6)
    cone = ring((12, 14.4), 4.3, 1.7)
    return I(_box(4.6, 1.8, 19.4, 22.2) | cone | sq((12, 6.2), 2.3), (12, 14.4), solid=(body - disc((12, 14.4), 4.6) - sq((12, 6.2), 2.6)) | disc((12, 14.4), 2.9))


@icon('monitor_speaker')
def monitor_speaker():
    screen = pline([(11.4, 16.2), (2.8, 16.2), (2.8, 4.8), (11.4, 4.8)], [0.6, 2.1, 2.1, 0.6]) | blade((2.2, 20.4), (10.6, 20.4), 2.0, tip=0.6, side=1)
    box = _box(13.6, 3.4, 21.8, 20.8, 1.9, 1.2) | sq((17.7, 7.6), 1.9)
    return I(screen | box, (17.7, 14.6))


@icon('devices')
def devices():
    screen = pline([(12.6, 15.6), (3.6, 15.6), (3.6, 4.4), (18.4, 4.4), (18.4, 6.6)], [0.6, 2.1, 2.1, 2.1, 0.6]) | blade((1.8, 19.8), (12.2, 19.8), 2.1, tip=0.6, side=1)
    return I(screen | _box(14.6, 8.8, 22.2, 21.6, 1.8, 1.2), (18.4, 16.2))


@icon('smartphone')
def smartphone():
    body = chamf(5.6, 1.8, 18.4, 22.2, 1.8)
    return I(_box(5.6, 1.8, 18.4, 22.2, 2.2, 1.8) | rect(10.2, 4.9, 13.8, 6.2), (12, 17.2), solid=body - rect(9.8, 4.6, 14.2, 6.2))


def _cast_frame():
    return pline([(2.9, 8.6), (2.9, 4.6), (21.1, 4.6), (21.1, 19.4), (14.6, 19.4)], [0.6, 2.2, 2.2, 2.2, 0.6])


def _cast_waves():
    c = (2.2, 20.2)
    return arc(c, 5.6, -90, 0, 0.6, 2.0) | arc(c, 10, -90, 0, 0.6, 2.2)


@icon('cast')
def cast():
    return I(_cast_frame() | _cast_waves(), (3.2, 19.2))


@icon('cast_connected')
def cast_connected():
    return I(_cast_frame() | _cast_waves() | chamf(12.4, 8, 18, 14.6, 1.0, '0100'), (3.2, 19.2))


@icon('airplay')
def airplay():
    frame = pline([(6.2, 17.4), (2.9, 17.4), (2.9, 3.8), (21.1, 3.8), (21.1, 17.4), (17.8, 17.4)], [0.6, 2.2, 2.2, 2.2, 2.2, 0.6])
    return I(frame | poly([(5.4, 22.4), (12, 13.4), (18.6, 22.4)]), (12, 19.6))


@icon('radio')
def radio():
    waves = lens((12, 12), 6, 0, 56, 2.0) | lens((12, 12), 10.6, 0, 52, 2.3)
    return I(waves | waves.flipx(), (12, 12))


@icon('podcasts')
def podcasts():
    c = (12, 9.6)
    waves = lens(c, 5.6, 0, 62, 1.9) | lens(c, 9.8, 0, 58, 2.2)
    stem = blade((12, 13.4), (12, 22.4), 2.6, tip=0.8, side=0)
    return I(waves | waves.flipx(c[0]) | stem, c)


@icon('equalizer')
def equalizer():
    bars = [(4.2, 6), (9.4, 14), (14.6, 20), (19.8, 9)]
    shape = union(*[blade((x, 12 - h / 2), (x, 12 + h / 2), 2.5, tip=0.4, side=-1) for x, h in bars])
    # The seal is the peak, held over the last band.
    return I(shape, (19.8, 5.75))


def _note(head, top, w=2.1):
    """A note: its head, and the stem up its right side to `top`."""
    return ellipse(head, 3.0, 2.3).rot(-22, head) | rect(head[0] + 2.7 - w, top, head[0] + 2.7, head[1])


@icon('music')
def music():
    beam = poly([(6.6, 5.6), (20.8, 2.6), (20.8, 6.2), (6.6, 9.2)])
    return I(_note((6, 18.2), 5.6) | _note((18.1, 15.6), 3) | beam, (7.65, 7.1))


@icon('music_note')
def music_note():
    flag = poly([(11.4, 2.4), (18.6, 4.2), (18.6, 8.4), (11.4, 6.6)])
    return I(_note((8.8, 18), 2.4, 2.3) | flag, (10.35, 3.65))


@icon('library')
def library():
    books = blade((4, 21.6), (4, 2.6), 2.6, tip=0.3, side=-1) | blade((8.9, 21.6), (8.9, 2.6), 2.6, tip=0.3, side=-1) | rect(12.55, 3.6, 15.05, 21.6)
    lean = bar((17.6, 6.2), (21, 20.9), 2.5, ca=0.3, cb=0.3)
    # The seal is the label on a spine.
    return I(books | lean, (13.8, 7.35))


@icon('mic_vocal')
def mic_vocal():
    c = (16, 8)
    collar = bar((10.2, 10.6), (13.4, 13.8), 1.5)
    handle = blade((10.4, 13.6), (2.6, 21.4), 4.2, tip=1.0, side=0, w1=1.5)
    return I(disc(c, 5.9) | collar | handle, c)


@icon('quote')
def quote():
    one = poly([(3.4, 5), (9.6, 5), (9.6, 11.6), (5.6, 18.6), (3.6, 17.4), (6.2, 11.6), (3.4, 11.6)])
    return I(one | one.mv(9.4, 0), (6.5, 8.3))


@icon('pip')
def pip():
    frame = pline([(8.8, 19.4), (2.9, 19.4), (2.9, 4.6), (21.1, 4.6), (21.1, 8.6)], [0.6, 2.2, 2.2, 2.2, 0.6])
    return I(frame | chamf(11.6, 11.2, 21.6, 20.2, 1.2, '0010'), (16.6, 15.7))


@icon('video')
def video():
    box = chamf(2.4, 3.8, 21.6, 20.2, 1.6)
    tri_ = poly([(9.4, 7.6), (16.8, 12), (9.4, 16.4)])
    return I(_box(2.4, 3.8, 21.6, 20.2, 2.1, 1.6) | tri_, (20.35, 5.05), solid=box - poly([(8.8, 6.6), (17.6, 12), (8.8, 17.4)]))


@icon('clapperboard')
def clapperboard():
    stick = bar((3, 8.1), (20.6, 3.1), 3.2)
    cuts = union(*[bar((x, 9.6), (x + 2.2, 1.6), 0.9) for x in (6.6, 11.4, 16.2)])
    # The seal is the hinge.
    return I((stick - cuts) | _box(2.8, 10.4, 21.2, 21.4, 2.1, 1.2), (4.05, 11.65))


@icon('image')
def image():
    hills = poly([(4.4, 19.6), (9.6, 12.6), (12.6, 16.4), (15.6, 13), (19.6, 19.6)])
    return I(_box(2.4, 3, 21.6, 21, 2.1, 1.6) | hills, (8, 8.4))


@icon('comment')
def comment():
    bubble = poly([(2.6, 3.4), (21.4, 3.4), (21.4, 17.2), (9.2, 17.2), (4.2, 22), (4.2, 17.2), (2.6, 17.2)])
    inner = poly([(4.7, 5.5), (19.3, 5.5), (19.3, 15.1), (8.3, 15.1), (6.3, 17.1), (6.3, 15.1), (4.7, 15.1)])
    return I((bubble - inner) | blade((10.4, 10.3), (17.6, 10.3), 2.1, tip=0.7, side=1), (7.6, 10.3), solid=bubble - blade((10.4, 10.3), (18.4, 10.3), 2.3, tip=0.7, side=1), solid_dot=(7.6, 10.3))


# --- lists ----------------------------------------------------------------------------

def _two_rows(short_to=None):
    rows = blade((2.4, 5.6), (21.8, 5.6), 2.5, tip=0.62, side=1) | blade((2.4, 11.2), (21.8, 11.2), 2.5, tip=0.62, side=1)
    if short_to:
        rows = rows | blade((short_to[0], 17), (short_to[1], 17), 2.5, tip=0.62, side=1)
    return rows


@icon('playlist_add')
def playlist_add():
    c = (17.4, 17.4)
    rows = blade((2.4, 5), (21.8, 5), 2.5, tip=0.62, side=1) | blade((2.4, 10.6), (12.4, 10.6), 2.5, tip=0.6, side=1) | blade((2.4, 16.2), (8.8, 16.2), 2.5, tip=0.6, side=1)
    return I(rows | pinwheel(c, 6, 2.6), c)


@icon('playlist_remove')
def playlist_remove():
    c = (17.4, 17.4)
    rows = blade((2.4, 5), (21.8, 5), 2.5, tip=0.62, side=1) | blade((2.4, 10.6), (12.4, 10.6), 2.5, tip=0.6, side=1) | blade((2.4, 16.2), (8.8, 16.2), 2.5, tip=0.6, side=1)
    return I(rows | pinwheel(c, 6.6, 2.5, 45), c)


@icon('playlist_added')
def playlist_added():
    tick = pline([(11.8, 17), (14.8, 20.2), (22.2, 13)], [0.7, 2.5, 0.5])
    return I(_two_rows((6.4, 10.2)) | tick, (3.7, 17))


@icon('playlist_play')
def playlist_play():
    return I(_two_rows((6.4, 10.6)) | poly([(13.6, 13.6), (21.8, 17.8), (13.6, 22)]), (3.7, 17))


@icon('play_next')
def play_next():
    rows = blade((6.4, 6), (21.8, 6), 2.5, tip=0.62, side=1) | blade((7.4, 12), (21.8, 12), 2.5, tip=0.62, side=1) | blade((7.4, 18), (21.8, 18), 2.5, tip=0.62, side=1)
    return I(rows | arrowhead((3.7, 9.8), -90, 5.2, 40) | rect(2.9, 13.6, 4.5, 19.2), (3.7, 6))


@icon('add_to_queue')
def add_to_queue():
    rows = blade((7.4, 6), (21.8, 6), 2.5, tip=0.62, side=1) | blade((7.4, 12), (21.8, 12), 2.5, tip=0.62, side=1) | blade((6.4, 18), (21.8, 18), 2.5, tip=0.62, side=1)
    return I(rows | arrowhead((3.7, 14.2), 90, 5.2, 40) | rect(2.9, 4.8, 4.5, 10.4), (3.7, 18))


# --- people ---------------------------------------------------------------------------

def _person(cx=12, head=3.8, top=6.6, r=8.6, base=21.8, line=True):
    """A head, and shoulders as an arch; the seal goes between them, as a collar."""
    c = (cx, base + 1.2)
    body = disc(c, r) & rect(cx - r - 1, 0, cx + r + 1, base)
    if line:
        body = body - (disc((cx, base + 2.6), r - 1.4) & rect(cx - r - 1, 0, cx + r + 1, base + 1))
    return disc((cx, top), head) | body


@icon('person')
def person():
    return I(_person(), (12, 12.4), solid=_person(line=False))


@icon('account')
def account():
    c = (12, 12)
    inner = disc(c, 8.1)
    who = (disc((12, 8.4), 2.9) | disc((12, 23.1), 7.8)) & inner
    return I(ring(c, 10.3, 1.8) | who, (12, 13.3))


@icon('account_box')
def account_box():
    inner = chamf(4.5, 4.5, 19.5, 19.5, 0.6)
    who = (disc((12, 8.6), 2.9) | disc((12, 23.5), 8.0)) & inner
    return I(_box(2.4, 2.4, 21.6, 21.6, 2.1, 1.6) | who, (12, 13.5))


@icon('group')
def group():
    front = lambda line: _person(cx=9.2, head=3.7, top=7.4, r=7.9, line=line)
    head = disc((17.6, 7.6), 3.1)
    clear = disc((9.2, 23), 9.1)
    back = (head | (ring((17.4, 22.6), 7.2, 2.2) & rect(17.6, 0, 24, 21.8))) - clear
    back_solid = (head | (disc((17.4, 22.6), 7.2) & rect(17.6, 0, 24, 21.8))) - clear
    return I(front(True) | back, (9.2, 13.1), solid=front(False) | back_solid)


@icon('groups')
def groups():
    side = disc((4.6, 9.4), 2.4) | (disc((4.2, 21.6), 4.9) & rect(0, 0, 6.2, 19.6))
    mid = _person(cx=12, head=3.3, top=6.6, r=6.6, base=19.6, line=False)
    return I(mid | side | side.flipx(), (12, 12.05))


@icon('artist')
def artist():
    who = lambda line: _person(cx=8.6, head=3.6, top=7.2, r=7.8, line=line) - rect(14.6, 12, 24, 24)
    note = rect(18.2, 9.4, 20, 18.2) | ellipse((17.2, 18.6), 2.5, 1.9).rot(-22, (17.2, 18.6)) | poly([(18.2, 9.4), (22.6, 10.6), (22.6, 13.4), (18.2, 12.2)])
    return I(who(True) | note, (8.6, 13.0), solid=who(False) | note)


@icon('person_add')
def person_add():
    c = (18.6, 7.4)
    who = lambda line: _person(cx=8.6, head=3.6, top=7.2, r=7.8, line=line) - sq(c, 10.4)
    return I(who(True) | pinwheel(c, 4.8, 2.4), c, solid=who(False) | pinwheel(c, 4.8, 2.4))


# --- things ----------------------------------------------------------------------------

@icon('crown')
def crown():
    body = poly([(2.4, 6.6), (7.6, 12), (12, 3.4), (16.4, 12), (21.6, 6.6), (19.4, 17.4), (4.6, 17.4)])
    return I(body | blade((4.6, 20.6), (20.4, 20.6), 2.3, tip=0.5, side=1), (12, 12.8))


def _thumb():
    hand = [(8, 10), (11.4, 2.4), (13.6, 2.4), (15.4, 4.4), (14.4, 9.2), (20.2, 9.2), (21.8, 11), (19.8, 20), (18, 21.6), (8, 21.6)]
    cuff = rect(3.3, 10, 5.8, 21.6)
    return hand, cuff


@icon('thumb_up')
def thumb_up():
    hand, cuff = _thumb()
    return I(outline(hand, 2.2) | cuff, (4.55, 15.8), solid=poly(hand) | cuff)


@icon('thumb_down')
def thumb_down():
    hand, cuff = _thumb()
    return I((outline(hand, 2.2) | cuff).flipy(), (4.55, 8.2), solid=(poly(hand) | cuff).flipy())


@icon('delete')
def delete():
    can = [(5.2, 8.8), (18.8, 8.8), (17.4, 21.8), (6.6, 21.8)]
    lid = blade((2.6, 6), (21.6, 6), 2.3, tip=0.4, side=1)
    # The seal is the lid's handle.
    return I(outline(can, 2.2) | lid, (12, 3.1), solid=poly(can) | lid)


@icon('folder')
def folder():
    shape = [(2.4, 7.6), (21.6, 7.6), (21.6, 20), (2.4, 20)]
    # The seal is the tab.
    return I(outline(shape, 2.2), (3.65, 5.85), solid=poly(shape))


def _pin():
    return rect(6.6, 2.2, 17.4, 4.6) | poly([(8.6, 4.6), (15.4, 4.6), (15.4, 9.6), (18.6, 14), (5.4, 14), (8.6, 9.6)]) | blade((12, 14), (12, 22.6), 2.4, tip=1.0, side=0)


@icon('pin')
def pin():
    return I(_pin(), (12, 9.6))


@icon('pin_off')
def pin_off():
    return I(slashed(_pin() - sq((12, 9.6), SQ + 1)), (12, 9.6), moat=0)


def _bookmark(x0=5.4, x1=18.6):
    return [(x0, 2.4), (x1, 2.4), (x1, 22), ((x0 + x1) / 2, 16.8), (x0, 22)]


@icon('bookmark')
def bookmark():
    return I(outline(_bookmark(), 2.3), (12, 3.65), solid=poly(_bookmark()))


@icon('bookmark_added')
def bookmark_added():
    tick = pline([(13.4, 5.4), (16.4, 8.4), (22.4, 2.2)], [0.7, 2.4, 0.5])
    clear = poly([(11.6, 0), (24, 0), (24, 10.4), (16.4, 10.4), (11.6, 6.4)])
    mark = _bookmark(3.6, 16.4)
    return I((outline(mark, 2.2) - clear) | tick, (10, 3.65), solid=(poly(mark) - clear) | tick)


@icon('link')
def link():
    half = arc((7.4, 12), 4.3, 90, 270, 2.4) | rect(7.3, 6.5, 10.2, 8.9) | rect(7.3, 15.1, 10.2, 17.5)
    return I(half | half.flipx() | rect(7.4, 10.85, 16.6, 13.15), (12, 12))


@icon('copy')
def copy():
    back = pline([(3.6, 15.6), (3.6, 3.4), (14.6, 3.4)], [0.6, 2.3, 0.6])
    return I(back | _box(8, 7.6, 20.8, 21.4, 2.1, 1.4), (3.6, 3.4), solid=back | chamf(8, 7.6, 20.8, 21.4, 1.4))


def _door(flip=False):
    d = pline([(9.6, 3.4), (3.4, 3.4), (3.4, 20.6), (9.6, 20.6)], [0.6, 2.3, 2.3, 0.6])
    return d.flipx() if flip else d


@icon('logout')
def logout():
    return I(_door() | arrow((22.4, 12), 0, 11.4, 6.6), (8.6, 12))


@icon('login')
def login():
    return I(_door(True) | arrow((16.4, 12), 0, 10.6, 6.6), (3.6, 12))


@icon('lock')
def lock():
    shackle = arc((12, 9.6), 4.7, 180, 360, 2.2) | rect(6.2, 9.4, 8.4, 11.4) | rect(15.6, 9.4, 17.8, 11.4)
    return I(shackle | _box(4.2, 10.6, 19.8, 22, 2.2, 1.4), (12, 16.3), solid=shackle | chamf(4.2, 10.6, 19.8, 22, 1.4))


def _bell():
    return (disc((12, 10.4), 6.6) & rect(0, 0, 24, 10.6)) | poly([(5.4, 10.4), (18.6, 10.4), (18.6, 14.6), (21.4, 18.4), (2.6, 18.4), (5.4, 14.6)]) | rect(10.8, 1.6, 13.2, 4.4)


@icon('notifications')
def notifications():
    hollow = (disc((12, 10.6), 4.5) & rect(0, 0, 24, 10.8)) | poly([(7.5, 10.6), (16.5, 10.6), (16.5, 15.2), (17.5, 16.4), (6.5, 16.4), (7.5, 15.2)])
    return I(_bell() - hollow, (12, 21.2), solid=_bell())


@icon('flag')
def flag():
    cloth = [(6.6, 3.2), (20.6, 3.2), (17, 8.6), (20.6, 14), (6.6, 14)]
    pole = blade((4.4, 2.2), (4.4, 22.4), 2.4, tip=0.4, side=-1)
    return I(pole | outline(cloth, 2.1), (11.6, 8.6), solid=pole | poly(cloth))


@icon('star')
def star_():
    s = star((12, 12.8), 11, 4.6)
    return I(s - star((12, 12.8), 6.2, 2.6), (12, 12.8), solid=s)


@icon('sleep')
def sleep():
    return I(disc((10.8, 12.6), 9.4) - disc((16.4, 8.4), 8.4), (18.6, 6.4))


@icon('mood')
def mood():
    c = (12, 12)
    return I(ring(c, 10.3, 1.9) | sq((8.5, 9.6), 2.5) | lens((12, 10.2), 6.6, 90, 56, 2.3), (15.5, 9.6), moat=0)


def _palette():
    return disc((12, 12), 10.3) - disc((17.4, 17), 4.2)


@icon('palette')
def palette():
    dabs = disc((7.6, 12.6), 1.5) | disc((12.2, 6.8), 1.5) | disc((8.4, 17.4), 1.5)
    inner = disc((11.8, 11.8), 8.3) - disc((17.4, 17), 6.2)
    return I((_palette() - inner) | dabs, (16.4, 9.4), solid=_palette() - dabs)


@icon('paintbrush')
def paintbrush():
    handle = blade((21.6, 2.4), (13.4, 10.6), 3.0, tip=0.0, side=0)
    bristles = poly([(8.2, 12.6), (11.4, 15.8), (7.4, 20.6), (2.4, 21.6), (3.4, 16.6)])
    return I(handle | bristles, (11.6, 12.4))


@icon('edit')
def edit():
    body = bar((20.2, 3.8), (9.8, 14.2), 4.4)
    nib = poly([(8.5, 12.4), (11.6, 15.5), (5.6, 18.4)])
    return I((body - bar((17.9, 2.3), (21.7, 6.1), 0.9).mv(-1.9, 1.9)) | nib, (3.8, 20.2))


@icon('wrench')
def wrench():
    c = (16.2, 7.8)
    jaw = ring(c, 5.9, 2.5) - poly([c, pt(c, 9, -78), pt(c, 9, -12)])
    return I(jaw | bar((12.2, 11.8), (4.4, 19.6), 3.4, cb=0), c, moat=0.3)


@icon('gamepad')
def gamepad():
    body = poly([(5.4, 6.2), (18.6, 6.2), (22.2, 18), (18.4, 18), (15.4, 14.2), (8.6, 14.2), (5.6, 18), (1.8, 18)])
    pad = rect(6.4, 9.6, 10.4, 10.8) | rect(7.8, 8.2, 9, 12.2)
    return I(body - pad, (16, 10.2))


@icon('keyboard')
def keyboard():
    keys = sq((6.8, 9.8), 2.1) | sq((10.8, 9.8), 2.1) | blade((7, 14.4), (17.4, 14.4), 2.0, tip=0.5, side=1)
    return I(_box(2.2, 5.2, 21.8, 18.8, 2.0, 1.4) | keys, (16.2, 10))


@icon('shield')
def shield():
    shape = [(12, 1.8), (20.6, 5.2), (20.6, 12.4), (12, 22.4), (3.4, 12.4), (3.4, 5.2)]
    return I(outline(shape, 2.3), (12, 10.6), solid=poly(shape))


# --- signs ------------------------------------------------------------------------------

def _round(w=1.9):
    return ring((12, 12), 10.3, w)


@icon('info')
def info():
    return I(_round() | blade((12, 10.6), (12, 18.2), 2.6, tip=0.5, side=0, w1=1.2), (12, 7))


@icon('help')
def help_():
    hook = arc((12, 9.2), 3.3, 180, 420, 2.2, 2.2) | blade((13.4, 11.8), (12, 14.6), 2.2, tip=0.0, side=0)
    return I(_round() | hook, (12, 17.4))


@icon('error')
def error():
    return I(_round() | blade((12, 5.6), (12, 13.8), 2.8, tip=1.0, side=0, w1=1.2), (12, 17.2))


@icon('cancel')
def cancel():
    return I(_round() | pinwheel((12, 12), 6.6, 2.5, 45), (12, 12))


@icon('block')
def block():
    return I(_round(2.1) | bar((5.6, 5.6), (18.4, 18.4), 2.4), (12, 12))


@icon('compass')
def compass():
    needle = poly([(17.4, 6.6), (13.9, 13.9), (6.6, 17.4), (10.1, 10.1)])
    return I(_round() | needle, (12, 12), solid=disc((12, 12), 10.3) - poly([(18, 6), (14.4, 14.4), (6, 18), (9.6, 9.6)]))


@icon('language')
def language():
    c = (12, 12)
    mer = ellipse(c, 4.9, 9.4) - ellipse(c, 3.3, 8.4)
    return I(_round() | mer | rect(2.6, 11.2, 21.4, 12.8), c)


@icon('visibility')
def visibility():
    eye = disc((12, 20.2), 12.6) & disc((12, 3.8), 12.6)
    return I(eye - (disc((12, 19.6), 10.2) & disc((12, 4.4), 10.2)), (12, 12), solid=eye)


@icon('speed')
def speed():
    c = (12, 14.6)
    dial = arc(c, 9, 162, 378, 2.2)
    return I(dial | blade(pt(c, 2.6, -48), pt(c, 8, -48), 2.4, tip=0.9, side=0), c)


@icon('qr')
def qr():
    eye = lambda x, y: _box(x, y, x + 8, y + 8, 2.0, 0.8)
    bits = sq((19.9, 19.9), 2.6) | sq((19.9, 14.9), 2.6) | sq((14.9, 19.9), 2.6)
    return I(eye(2.4, 2.4) | eye(13.6, 2.4) | eye(2.4, 13.6) | bits, (14.9, 14.9), moat=0)


@icon('new_releases')
def new_releases():
    burst = star((12, 12), 10.8, 8.2, 8)
    return I(burst - star((12, 12), 7.6, 5.8, 8), (12, 12), solid=burst)


def _spark(c, r, k=0.3):
    return poly([pt(c, r if i % 2 == 0 else r * k, 90 * i / 2 * 1.0 + 0) for i in range(8)]).rot(-90, c)


@icon('sparkles')
def sparkles():
    return I(_spark((10, 13), 9.2) | _spark((19.2, 5), 3.6), (19.4, 19))


@icon('tune')
def tune():
    lines = blade((2.4, 6), (21.8, 6), 1.7, tip=0.4, side=1) | blade((2.4, 12), (21.8, 12), 1.7, tip=0.4, side=1) | blade((2.4, 18), (21.8, 18), 1.7, tip=0.4, side=1)
    knob = lambda x, y: rect(x - 1.3, y - 2.7, x + 1.3, y + 2.7)
    clear = lambda x, y: rect(x - 2, y - 1.5, x + 2, y + 1.5)
    return I((lines - clear(15.6, 6) - clear(13.2, 18)) | knob(15.6, 6) | knob(13.2, 18), (7.6, 12))


@icon('sliders')
def sliders():
    d = tune()
    return I(d['line'].rot(-90).flipx(), (12, 16.4))


@icon('wifi_off')
def wifi_off():
    c = (12, 20)
    waves = arc(c, 8.2, -136, -44, 2.4) | arc(c, 14.4, -132, -48, 2.6)
    return I(slashed(waves, (4.4, 2.6), (19.4, 17.6), 2.0), (12, 19.6))


@icon('download_done')
def download_done():
    tick = pline([(4.6, 9.6), (10, 15.2), (20.4, 3)], [0.9, 2.8, 0.5])
    return I((tick - rect(8.25, 15.3, 11.75, 18.6)) | _tray(), (10, 15.3))
