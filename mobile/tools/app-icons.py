"""Draw the app's icons and logo from the Onii-Sound mark (onii-sound-mark.json).

    python mobile/tools/app-icons.py        (needs pillow and resvg_py)

For Android, into mobile/app/assets: the launcher's icons (appicons/, one per colourway,
with its adaptive foreground and the themed one), Expo's own icon files, the splash logo
and the top bar's logo. plugins/withAppIcons.js puts them in the Android project.

For the desktop and the website: assets/icon (the classic icon; then run
`cargo test --locked -- --ignored regenerate_the_bundle_icon` for macOS's), assets/brand
(the sidebar's logo) and site's icons.
"""
import io, json, os
import resvg_py
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, '..', 'app', 'assets')
M = json.load(open(os.path.join(HERE, 'onii-sound-mark.json')))
INK, PAPER, RED = '#0A0A0B', '#F4F1EA', '#F0412E'
RAD, EXT = 688.5, 858.0                 # the disc's radius and the threads' reach, in the mark's box
# The launcher's colourways (settings.rs APP_ICONS): background, bars, threads.
WAYS = {'sumi': (INK, PAPER, RED), 'washi': (PAPER, INK, RED), 'shu': (RED, PAPER, INK)}


def mark(x, y, r, bars=PAPER, threads=RED, heavier=0.0):
    """The mark with its disc centred at x,y and radius r. `heavier` thickens the threads, in the mark's own units."""
    k = r / RAD
    s = f'<g transform="translate({x},{y}) scale({k}) translate(-1024,-1024)">'
    if bars:
        s += f'<path fill="{bars}" d="{M["bars"]}"/>'
    if threads:
        s += f'<path fill="{threads}" stroke="{threads}" stroke-width="{heavier}" stroke-linejoin="round" d="{M["threads"]}"/>'
    return s + '</g>'


def draw(size, body, bg=None, corner=0.0, height=None):
    h = height or size
    back = f'<rect width="{size}" height="{h}" rx="{corner * size}" fill="{bg}"/>' if bg else ''
    svg = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {size} {h}" width="{size}" height="{h}">{back}{body}</svg>'
    return Image.open(io.BytesIO(bytes(resvg_py.svg_to_bytes(svg_string=svg))))


def png(name, size, body, bg=None, corner=0.0, height=None, root=OUT):
    path = os.path.join(root, name)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    draw(size, body, bg, corner, height).save(path, optimize=True)


# An adaptive icon is 108 dp with the middle 72 shown, and only the middle 66 safe from
# every mask: the threads' tips stay inside that.
SAFE = 33 / 108
DISC = SAFE * RAD / EXT                  # the disc's radius, as a part of the 108 dp
HEAVY = 22                               # at a launcher's size the threads are drawn heavier

for way, (bg, bars, threads) in WAYS.items():
    # What Settings shows and Android 7 uses: the icon as a rounded square, cut to the middle 72 dp.
    png(f'appicons/{way}.png', 512, mark(256, 256, 512 * DISC * 108 / 72, bars, threads, HEAVY), bg, corner=0.22)
    png(f'appicons/{way}-foreground.png', 432, mark(216, 216, 432 * DISC, bars, threads, HEAVY))
# The themed icon (Material You): the bars alone, one colour.
png('appicons/monochrome.png', 432, mark(216, 216, 432 * DISC * 1.12, '#FFFFFF', None))

# Expo's own: the app's icon (app info, the installer) and its adaptive parts.
png('icon.png', 1024, mark(512, 512, 1024 * DISC * 108 / 72, PAPER, RED, HEAVY), INK)
png('android-icon-foreground.png', 1024, mark(512, 512, 1024 * DISC, PAPER, RED, HEAVY))
png('android-icon-monochrome.png', 1024, mark(512, 512, 1024 * DISC * 1.12, '#FFFFFF', None))
png('favicon.png', 48, mark(24, 24, 48 * DISC * 108 / 72, PAPER, RED, 60), INK, corner=0.22)

# The splash's logo, 288 dp square, one file per density.
for density, k in (('mdpi', 1), ('hdpi', 1.5), ('xhdpi', 2), ('xxhdpi', 3), ('xxxhdpi', 4)):
    s = round(288 * k)
    png(f'splash/{density}.png', s, mark(s / 2, s / 2, s * 0.26, PAPER, RED))

# The top bar's logo: the bars (white, tinted to the theme's text) and the threads over
# them, in one box the threads fill; and the wordmark, white too.
B = 192
png('brand/mark-bars.png', B, mark(B / 2, B / 2, B / 2 * RAD / EXT, '#FFFFFF', None))
png('brand/mark-threads.png', B, mark(B / 2, B / 2, B / 2 * RAD / EXT, None, RED, 34))
x0, y0, x1, y1 = M['wordmark_bounds']
H = 96
k = H / (y1 - y0)
png('brand/wordmark.png', round((x1 - x0) * k), f'<path fill="#FFFFFF" transform="scale({k}) translate({-x0},{-y0})" d="{M["wordmark"]}"/>', height=H)

# The desktop's classic icon and the website's: the mark on ink, a rounded square (the
# site's touch icon and the Discord badge are squares, cut round by who shows them). The
# smaller it is drawn, the heavier its threads.
REPO = os.path.join(HERE, '..', '..')


def icon(size, corner=0.22):
    heavier = 70 if size <= 32 else 44 if size <= 64 else HEAVY
    return draw(size, mark(size / 2, size / 2, size * DISC * 108 / 72, PAPER, RED, heavier), INK, corner)


def ico(name, sizes):
    pics = [icon(s) for s in sizes]
    pics[-1].save(os.path.join(REPO, name), format='ICO', sizes=[(s, s) for s in sizes], append_images=pics[:-1])


icon(256).save(os.path.join(REPO, 'assets/icon/icon.png'), optimize=True)
ico('assets/icon/icon.ico', [16, 24, 32, 48, 64, 128, 256])
ico('site/favicon.ico', [16, 32, 48])
for name, size, corner in (('favicon-32.png', 32, 0.22), ('icon-192.png', 192, 0.22), ('icon-512.png', 512, 0.22), ('apple-touch-icon.png', 180, 0), ('badge/classic.png', 128, 0)):
    icon(size, corner).save(os.path.join(REPO, 'site', name), optimize=True)
B = 128
png('assets/brand/mark-bars.png', B, mark(B / 2, B / 2, B / 2 * RAD / EXT, '#FFFFFF', None), root=REPO)
png('assets/brand/mark-threads.png', B, mark(B / 2, B / 2, B / 2 * RAD / EXT, None, RED, 34), root=REPO)
