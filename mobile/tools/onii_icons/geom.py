"""Shapes for the Onii-Sound icons, on a 24-unit grid with y going down.

A shape (`G`) is a list of contours; a contour is a list of `(x, y, on)` points as a
TrueType outline has them: `on` points are corners, runs of off points are a smooth
curve through their midpoints. Shapes combine with `|`, `-` and `&` (skia-pathops).
"""
import math

from fontTools.pens.recordingPen import RecordingPen
from pathops import Path, PathOp, op

# The set's measures: the heavy end of a stroke, a lighter one, a hairline, and the
# side of a square dot.
W = 2.5
M = 1.8
T = 1.0
SQ = 2.5


def _mid(a, b):
    return ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2)


def _emit(contour, pen):
    pts = [p for p in contour]
    if len(pts) < 2:
        return
    k = next((i for i, p in enumerate(pts) if p[2]), None)
    if k is None:
        start = _mid(pts[-1], pts[0])
        seq = [(start[0], start[1], True)] + pts
    else:
        seq = pts[k:] + pts[:k]
    start = seq[0][:2]
    pen.moveTo(start)
    offs = []
    for p in seq[1:] + [seq[0]]:
        if not p[2]:
            offs.append(p[:2])
            continue
        if not offs:
            if p[:2] != start or p is not seq[0]:
                pen.lineTo(p[:2])
            continue
        # A run of off points: quads through their midpoints.
        for i, c in enumerate(offs):
            end = p[:2] if i == len(offs) - 1 else _mid(c, offs[i + 1])
            pen.qCurveTo(c, end)
        offs = []
    pen.closePath()


def _to_path(contours):
    path = Path()
    pen = path.getPen()
    for c in contours:
        _emit(c, pen)
    return path


def _from_path(path):
    rec = RecordingPen()
    path.draw(rec)
    out, cur = [], []
    for verb, pts in rec.value:
        if verb == 'moveTo':
            if cur:
                out.append(cur)
            cur = [(pts[0][0], pts[0][1], True)]
        elif verb == 'lineTo':
            cur.append((pts[0][0], pts[0][1], True))
        elif verb == 'qCurveTo':
            for c in pts[:-1]:
                cur.append((c[0], c[1], False))
            # A closed curve with no corner ends in None.
            if pts[-1] is not None:
                cur.append((pts[-1][0], pts[-1][1], True))
        elif verb == 'curveTo':
            # Never fed cubics, but flatten one rather than lose it.
            p0 = cur[-1]
            for i in range(1, 9):
                t = i / 8
                u = 1 - t
                x = u ** 3 * p0[0] + 3 * u * u * t * pts[0][0] + 3 * u * t * t * pts[1][0] + t ** 3 * pts[2][0]
                y = u ** 3 * p0[1] + 3 * u * u * t * pts[0][1] + 3 * u * t * t * pts[1][1] + t ** 3 * pts[2][1]
                cur.append((x, y, True))
        elif verb in ('closePath', 'endPath'):
            if len(cur) > 1 and cur[0][:2] == cur[-1][:2] and cur[-1][2]:
                cur.pop()
            if len(cur) > 2:
                out.append(cur)
            cur = []
    if len(cur) > 2:
        out.append(cur)
    return out


class G:
    def __init__(self, contours=None):
        self.cs = contours or []

    def _op(self, other, kind):
        if not self.cs and kind in (PathOp.UNION,):
            return G(list(other.cs))
        if not other.cs:
            return G([] if kind == PathOp.INTERSECTION else list(self.cs))
        return G(_from_path(op(_to_path(self.cs), _to_path(other.cs), kind, fix_winding=True)))

    def __or__(self, other):
        return self._op(other, PathOp.UNION)

    def __sub__(self, other):
        return self._op(other, PathOp.DIFFERENCE)

    def __and__(self, other):
        return self._op(other, PathOp.INTERSECTION)

    def clean(self):
        if not self.cs:
            return self
        p = _to_path(self.cs)
        p.simplify(fix_winding=True)
        return G(_from_path(p))

    def map(self, f):
        return G([[(*f(x, y), on) for x, y, on in c] for c in self.cs])

    def mv(self, dx, dy):
        return self.map(lambda x, y: (x + dx, y + dy))

    def rot(self, deg, c=(12, 12)):
        s, k = math.sin(math.radians(deg)), math.cos(math.radians(deg))
        return self.map(lambda x, y: (c[0] + (x - c[0]) * k - (y - c[1]) * s, c[1] + (x - c[0]) * s + (y - c[1]) * k))

    def flipx(self, cx=12):
        return self.map(lambda x, y: (2 * cx - x, y))

    def flipy(self, cy=12):
        return self.map(lambda x, y: (x, 2 * cy - y))

    def sc(self, s, c=(12, 12), sy=None):
        sy = s if sy is None else sy
        return self.map(lambda x, y: (c[0] + (x - c[0]) * s, c[1] + (y - c[1]) * sy))

    def bounds(self):
        xs = [p[0] for c in self.cs for p in c]
        ys = [p[1] for c in self.cs for p in c]
        return (min(xs), min(ys), max(xs), max(ys)) if xs else None


def union(*shapes):
    out = G()
    for s in shapes:
        out = out | s
    return out


def poly(pts):
    return G([[(x, y, True) for x, y in pts]])


def rect(x0, y0, x1, y1):
    return poly([(x0, y0), (x1, y0), (x1, y1), (x0, y1)])


def sq(c, s=SQ, rot=0):
    h = s / 2
    return rect(c[0] - h, c[1] - h, c[0] + h, c[1] + h).rot(rot, c)


def chamf(x0, y0, x1, y1, c, corners='1111'):
    """A box with corners cut by `c`: top-left, top-right, bottom-right, bottom-left."""
    k = [c if f == '1' else 0 for f in corners]
    pts = []
    pts += [(x0, y0 + k[0]), (x0 + k[0], y0)] if k[0] else [(x0, y0)]
    pts += [(x1 - k[1], y0), (x1, y0 + k[1])] if k[1] else [(x1, y0)]
    pts += [(x1, y1 - k[2]), (x1 - k[2], y1)] if k[2] else [(x1, y1)]
    pts += [(x0 + k[3], y1), (x0, y1 - k[3])] if k[3] else [(x0, y1)]
    return poly(pts)


def disc(c, r, n=12):
    big = r / (0.5 + 0.5 * math.cos(math.pi / n) ** 2)
    return G([[(c[0] + big * math.cos(2 * math.pi * i / n), c[1] + big * math.sin(2 * math.pi * i / n), False) for i in range(n)]])


def ellipse(c, rx, ry, n=12):
    return disc(c, 1, n).sc(rx, c, ry)


def ring(c, r, w, off=(0, 0), r_in=None):
    """A ring of outer radius `r`; its hole can sit off-centre, for a line that swells."""
    return disc(c, r) - disc((c[0] + off[0], c[1] + off[1]), (r - w) if r_in is None else r_in)


def _unit(a, b):
    dx, dy = b[0] - a[0], b[1] - a[1]
    n = math.hypot(dx, dy) or 1
    return dx / n, dy / n, n


def bar(a, b, w=W, ca=0, cb=0):
    """A straight bar; `ca`/`cb` slant its ends (the left edge runs that much further)."""
    dx, dy, _ = _unit(a, b)
    nx, ny = dy, -dx  # left of the direction, y down
    h = w / 2
    return poly([
        (a[0] + nx * h - dx * ca, a[1] + ny * h - dy * ca),
        (b[0] + nx * h + dx * cb, b[1] + ny * h + dy * cb),
        (b[0] - nx * h - dx * cb, b[1] - ny * h - dy * cb),
        (a[0] - nx * h + dx * ca, a[1] - ny * h + dy * ca),
    ])


def blade(a, b, w=W, tip=0.5, side=1, ca=0, w1=0):
    """The set's stroke: a bar from `a` whose far end is cut to a point at `b`.

    `side` is the edge that stays straight to the tip (1 left, -1 right, 0 both taper);
    `tip` is how much of the length the cut takes; `ca` slants the butt; `w1` blunts the tip.
    """
    dx, dy, n = _unit(a, b)
    nx, ny = dy, -dx
    h = w / 2
    sh = (a[0] + dx * n * (1 - tip), a[1] + dy * n * (1 - tip))
    if side == 0:
        e = w1 / 2
        pts = [(a[0] + nx * h - dx * ca, a[1] + ny * h - dy * ca), (sh[0] + nx * h, sh[1] + ny * h)]
        pts += [(b[0] + nx * e, b[1] + ny * e), (b[0] - nx * e, b[1] - ny * e)] if e else [b]
        pts += [(sh[0] - nx * h, sh[1] - ny * h), (a[0] - nx * h + dx * ca, a[1] - ny * h + dy * ca)]
        return poly(pts)
    s = side
    pts = [(a[0] + s * nx * h - s * dx * ca, a[1] + s * ny * h - s * dy * ca), (b[0] + s * nx * h, b[1] + s * ny * h)]
    if w1:
        pts.append((b[0] + s * nx * (h - w1), b[1] + s * ny * (h - w1)))
    pts += [(sh[0] - s * nx * h, sh[1] - s * ny * h), (a[0] - s * nx * h + s * dx * ca, a[1] - s * ny * h + s * dy * ca)]
    return poly(pts)


def pline(pts, w=W, closed=False):
    """A mitred line through `pts`; `w` is one width or one per point (a line that thins)."""
    n = len(pts)
    ws = list(w) if isinstance(w, (list, tuple)) else [w] * n
    left, right = [], []
    for i, p in enumerate(pts):
        prev = pts[i - 1] if (i > 0 or closed) else None
        nxt = pts[(i + 1) % n] if (i < n - 1 or closed) else None
        h = ws[i] / 2
        if prev is None:
            dx, dy, _ = _unit(p, nxt)
            ox, oy = dy * h, -dx * h
        elif nxt is None:
            dx, dy, _ = _unit(prev, p)
            ox, oy = dy * h, -dx * h
        else:
            ax, ay, _ = _unit(prev, p)
            bx, by, _ = _unit(p, nxt)
            mx, my = ay + by, -ax - bx
            ml = math.hypot(mx, my) or 1
            mx, my = mx / ml, my / ml
            cos = max(0.3, mx * ay + my * -ax)
            ox, oy = mx * h / cos, my * h / cos
        left.append((p[0] + ox, p[1] + oy))
        right.append((p[0] - ox, p[1] - oy))
    if closed:
        return poly(left) - poly(right) if _area(left) > _area(right) else poly(right) - poly(left)
    return poly(left + right[::-1])


def _area(pts):
    return abs(sum(pts[i][0] * pts[(i + 1) % len(pts)][1] - pts[(i + 1) % len(pts)][0] * pts[i][1] for i in range(len(pts)))) / 2


def pt(c, r, deg):
    """The point `r` from `c` at `deg`: 0 is east, 90 south (y goes down)."""
    return (c[0] + r * math.cos(math.radians(deg)), c[1] + r * math.sin(math.radians(deg)))


def arc(c, r, a0, a1, w0=W, w1=None, align=0, r1=None, step=15):
    """A band along a circle from `a0` to `a1` degrees, its width going from `w0` to `w1`.

    `align` keeps one edge on the circle: 1 the outer, -1 the inner, 0 neither.
    `r1` lets the radius change on the way (a spiral).
    """
    w1 = w0 if w1 is None else w1
    r1 = r if r1 is None else r1
    n = max(1, int(math.ceil(abs(a1 - a0) / step)))
    d = (a1 - a0) / n
    k = 1 / math.cos(math.radians(d) / 2)

    def radii(t):
        w = w0 + (w1 - w0) * t
        rr = r + (r1 - r) * t
        return rr + (w / 2 if align == 0 else 0 if align == 1 else w), rr - (w / 2 if align == 0 else w if align == 1 else 0)

    def edge(which):
        out = []
        for i in range(n + 1):
            p = pt(c, radii(i / n)[which], a0 + d * i)
            out.append((p[0], p[1], True))
            if i < n:
                # Where the tangents at this point and the next meet.
                q = pt(c, radii((i + 0.5) / n)[which] * k, a0 + d * (i + 0.5))
                out.append((q[0], q[1], False))
        return out

    return G([edge(0) + edge(1)[::-1]])


def curve(pts):
    """A closed outline: `(x, y)` is a corner, `(x, y, 0)` a control point."""
    return G([[(p[0], p[1], len(p) < 3 or bool(p[2])) for p in pts]])


def crescent(c, r, c2, r2):
    return disc(c, r) - disc(c2, r2)


def sector(c, r, a0, a1):
    """A pie slice."""
    n = max(2, int(abs(a1 - a0) / 15))
    return poly([c] + [pt(c, r * 1.5, a0 + (a1 - a0) * i / n) for i in range(n + 1)]) & disc(c, r)


def arrowhead(tip, deg, size=4.2, spread=40, notch=0.35):
    """A solid arrowhead pointing along `deg`, its back notched like the fletch of an arrow."""
    back = pt(tip, size * (1 - notch), deg + 180)
    return poly([tip, pt(tip, size * 1.25, deg + 180 - spread), back, pt(tip, size * 1.25, deg + 180 + spread)])
