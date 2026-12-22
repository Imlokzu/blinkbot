"""Blink UI parts (System 4) and a renderer that checks its own output.

    import blink as b
    s = b.Set('/Volumes/Builds/tmp/dot/my-screens')      # new, empty folder
    s.add('volume', 'Volume', [*b.wall(1280, 720, .64), b.C('64%', 377, 161, x=1031, w=404)])
    s.render()                                           # PNGs, sheet.png, checks.txt, screens.figcraft
"""
import json, math, os, sys
from functools import lru_cache
from itertools import combinations
from pathlib import Path
import svgelements
from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import kit
from kit import R, E, BOX, I, V, GRAD, IMG, SCREEN, ICONS

kit.FONT = 'Onest'
ASSETS = HERE.parents[3] / 'design/device-ui/system-4/assets'
FONT = str(Path.home() / 'Library/Fonts/Onest-Variable.ttf')
W, K = '#FFFFFF', '#000000'
SOFT, DIM = '#FFFFFFCC', '#FFFFFFA6'            # secondary, inactive
AMBER, CREAM, ICE, CORAL, GREEN = '#FFBB68', '#FFE5B9', '#BFDDF8', '#FF9D8F', '#5EE39A'


# ---- type -------------------------------------------------------------------
@lru_cache(None)
def font(size, weight):
    f = ImageFont.truetype(FONT, size)
    f.set_variation_by_axes([weight])
    return f


def tracking(size):
    return -.03 * size if size >= 95 else -.022 * size if size >= 40 else -.01 * size


def width(s, size, weight=500):
    return font(100, weight).getlength(s) * size / 100 + tracking(size) * (len(s) - 1)


def T(s, x, y, size, weight=500, color=W, w=None, align='left', name=None):
    """One line of text, top-left at x, y. Fails instead of wrapping."""
    tw = width(s, size, weight)
    w = w or math.ceil(tw) + 12
    if size < 18: raise ValueError(f'{s!r}: {size} px is below the 18 px floor')
    if tw > w - 2: raise ValueError(f'{s!r} needs {tw:.0f} px at size {size}, it has {w}. Shorten it or go smaller.')
    return kit.T(s, x, y, size, weight, color, width=w, align=align, ls=tracking(size), lh=round(size * 1.24), name=name or s)


def C(s, cy, size, weight=500, color=W, x=640, w=1180, name=None):
    """One line of text centred on x, cy."""
    return T(s, x - w / 2, cy - size * .62, size, weight, color, w, 'center', name)


def numeral(s, cx, cy, size, w=1180, top='#FFFFFF', name='Number'):
    """The hero number: tinted at the top, soft grey at the foot. Use one per screen."""
    n = C(s, cy, size, 500, W, cx, w, name)
    n['props'].pop('fill')
    n['props']['fills'] = [dict(type='linearGradient', **{'from': [.5, 0], 'to': [.5, 1]}, stops=[
        dict(position=.15, color=top), dict(position=.73, color='#FFFFFFCA'), dict(position=1, color='#FFFFFF60')])]
    return n


def heading(s):
    return T(s, 64, 48, 46, 700)


# ---- controls ---------------------------------------------------------------
def pill(label, cx, cy, w=None):
    """The single primary action. 72 px drawn inside a 96 px target."""
    w = w or math.ceil(width(label, 28, 700)) + 108
    return BOX(cx - w / 2, cy - 48, w, 96, 'Touch • ' + label,
               [R(0, 12, w, 72, W, 36, 'Primary pill'), C(label, 48, 28, 700, K, w / 2, w - 8)])


def btn(label, cx, cy, w=None, icon=None, color=W):
    """A secondary action: bare words, optional icon, no plate."""
    tw = width(label, 34, 600)
    w = w or max(180, math.ceil(tw) + 72 + (48 if icon else 0))
    if icon:
        x = (w - tw - 48) / 2
        kids = [I(icon, x, 32, 32, color), T(label, x + 48, 27, 34, 600, color)]
    else:
        kids = [C(label, 48, 34, 600, color, w / 2, w - 8)]
    return BOX(cx - w / 2, cy - 48, w, 96, 'Touch • ' + label, kids)


def glyph(icon, cx, cy, size=46, w=128, weight=2.6):
    return BOX(cx - w / 2, cy - 48, w, 96, 'Touch • ' + icon, [I(icon, w / 2 - size / 2, 48 - size / 2, size, W, weight)])


def item(big, small, x, y, on=True, w=500, size=53):
    """A two-line choice. Lists are typography: no plates, dividers or chevrons."""
    return BOX(x, y, w, 124, 'Touch • ' + big, [T(big, 0, 6, size, 600, W if on else DIM, w),
                                              T(small, 2, 76, 30, 500, DIM, w)])


def slider(label, icon, level, cy, pressed=False):
    """Thick level for quick controls. The 162 px drag strip stays put, the track grows while held."""
    h = 154 if pressed else 132
    split = 1152 * level

    def ink(color, dx):
        return [I(icon, 39 - dx, (h - 60) / 2, 60, color, 2.1), T(label, 125 - dx, h / 2 - 30, 47, 600, color),
                T(f'{round(100 * level)}%', 887 - dx, h / 2 - 38, 60, 600, color, 216, 'right')]
    return BOX(64, cy - 81, 1152, 162, 'Touch • ' + label + ' drag', [
        BOX(0, 81 - h / 2, 1152, h, label + ' track', [
            BOX(0, 0, split, h, 'Fill', ink(K, 0), fill='#FAFAFB', clip=True),
            BOX(split, 0, 1152 - split, h, 'Rest', ink(W, split), clip=True)], fill='#28282B', r=h / 2, clip=True)])


def pages(which, count=2):
    kids, x = [], 640 - (26 + 22 * (count - 1)) / 2
    for i in range(count):
        w = 26 if which == i else 12
        kids.append(R(x, 674, w, 12, W if which == i else '#555555', 6, 'Page position'))
        x += w + 10
    return kids


def swipe(x, y, w, h, what):
    return BOX(x, y, w, h, 'Swipe • ' + what)


# ---- Blink ------------------------------------------------------------------
def eyes(cx, cy, state='idle', u=4, color=W):
    """Blink's face. u = size: 0.85 in a corner, 2 above an answer, 4-4.6 as the hero."""
    w, h, g = {'idle': (22, 48, 22), 'listening': (26, 60, 26), 'thinking': (20, 40, 22), 'speaking': (24, 34, 22),
               'asleep': (26, 6, 22), 'confused': (22, 48, 22), 'muted': (18, 18, 22), 'happy': (27, 16, 20)}[state]
    w, h, g = w * u, h * u, g * u
    if state == 'thinking': cx, cy = cx + 8 * u, cy - 10 * u
    kids = []
    for i in range(2):
        x = cx + g / 2 if i else cx - w - g / 2
        if state == 'happy':
            kids.append(V(f'M0 {h * .85} Q{w / 2} {-h * .85} {w} {h * .85}', x, cy - h / 2, stroke=color, weight=8 * u, name='Happy eye'))
            continue
        hh = 28 * u if state == 'confused' and i else h
        kids.append(R(x, cy - hh / 2, w, hh, color, min(w, hh) / 2, 'Right eye' if i else 'Left eye'))
    return kids


def turn(cx, cy, size):
    """The Turn logo mark, only at start-up, update and About."""
    from xml.etree import ElementTree
    p = ElementTree.parse(ASSETS / 'turn-kiln.svg').getroot()[0].attrib
    k = size / 96
    return V(p['d'], cx - size / 2 + 8 * (k - 1), cy - size / 2 + 15 * (k - 1), 80 * k, 66 * k,
             stroke='none', weight=0, fill=p['fill'], name='Turn')


# ---- light and pictures -----------------------------------------------------
def shade(x, y, w, h, stops, across=False, name='Shade'):
    """Black gradient. stops = [(0, 'C4'), (1, '00')] with alpha as hex."""
    return GRAD(x, y, w, h, [dict(position=p, color='#000000' + a) for p, a in stops],
                (0, .5) if across else (.5, 0), (1, .5) if across else (.5, 1), name=name)


def wall(w, h, level, neutral=False, n=25):
    """Fluted light for ONE level. Amber = sound or capacity, neutral = brightness.

    The light has no edge: ribs fade one after another around the level, cooling to an ember.
    """
    step, edge = w / n, w * level
    ease = lambda v: (lambda t: t * t * (3 - 2 * t))(min(1, max(0, v)))
    soft = min(.22 * w, edge * .7 + .016 * w)
    full = ease((level - .7) / .3) * .31 * w
    kids = []
    for i in range(n):
        x = (i + .5) * step
        t = (x - (edge - soft + full)) / (1.85 * soft)
        lit = (1 - ease(t)) * ease(edge / (.02 * w))
        rel = min(1, x / max(edge, 1))
        amp = (.13 + .87 * rel ** (1.05 + .85 * level)) * (1 - .2 * ease((level - .45) / .55))

        def tint(k):
            base = (255, 255, 255) if neutral else (255, 156 + rel * 38, 66 + rel * 55)
            fall = (1.3, 1.3, 1.3) if neutral else (1.15, 1.5, 1.9)
            return '#%02X%02X%02X' % tuple(min(255, int(c * k * amp * 1.3 * lit ** f + 15 * k)) for c, f in zip(base, fall))
        kids.append(GRAD(i * step, 0, step + .05, h, [dict(position=p, color=tint(k)) for p, k in
                    [(0, .22), (.35, .5), (.93, .96), (1, .9)]], (0, .5), (1, .5), name=f'Rib {i + 1}'))
    return kids + [shade(0, 0, w, h, [(0, 'FF'), (.22, '96'), (.5, '00'), (.78, '96'), (1, 'FF')], name='Falloff')]


def pic(path, x=0, y=0, w=1280, h=720, r=0, opacity=1):
    """A real picture. A bare name is looked up in the System 4 assets (g_dawn.jpg, c_rain2.jpg, icy.jpg ...)."""
    p = Path(path)
    p = p if p.is_absolute() else ASSETS / p
    assert p.exists(), f'{p} does not exist'
    return IMG(str(p), x, y, w, h, r, p.stem, opacity)


def ring(cx, cy, r, part, color=AMBER, weight=12):
    a = 2 * math.pi * min(part, .9999)
    return [E(cx - r, cy - r, 2 * r, 2 * r, 'none', 'Whole', stroke='#35312C', strokeWeight=weight),
            V(f'M{r} 0 A{r} {r} 0 {int(part > .5)} 1 {r + math.sin(a) * r:.2f} {r - math.cos(a) * r:.2f}',
              cx - r, cy - r, stroke=color, weight=weight, name='Part')]


def light(cx, cy, w, h, color='#FFBB6866', blur=100):
    """A soft pool of light with no edge. Keep it 2 x blur away from anything it must not touch."""
    return E(cx - w / 2, cy - h / 2, w, h, color, 'Light', effects=[dict(type='layerBlur', radius=blur)])


def floor(h, color='#FFBB68', strength=.8):
    """Light lying on the bottom of the screen, h px high, melting upwards into black without a cut."""
    ease = lambda t: t * t * (3 - 2 * t)
    return GRAD(0, 720 - h, 1280, h, [dict(position=i / 8, color=color[:7] + '%02X' % round(255 * strength * ease(i / 8) ** 1.3))
                                      for i in range(9)], (.5, 0), (.5, 1), name='Floor light')


def waves(cx, cy, radii=(90, 150, 210), side=0, spread=45, color=W, weight=10):
    """Sound leaving a point: concentric arcs, fading outwards. Over a dot they read as Wi-Fi. side = direction in degrees, 0 right, -90 up."""
    kids = []
    for i, q in enumerate(radii):
        a, z = math.radians(side - spread), math.radians(side + spread)
        kids.append(V(f'M{q * math.cos(a):.1f} {q * math.sin(a):.1f} A{q} {q} 0 0 1 {q * math.cos(z):.1f} {q * math.sin(z):.1f}',
                      cx, cy, stroke=color[:7] + ('FF', 'A6', '59', '2E')[min(i, 3)], weight=weight, name=f'Wave {i + 1}'))
    return kids


# ---- render and check ---------------------------------------------------------
def walk(n, x=0, y=0):
    x, y = x + n.get('x', 0), y + n.get('y', 0)
    yield n, x, y
    for c in n.get('children', []): yield from walk(c, x, y)


def bare(n):
    n = dict(n)
    if 'children' in n: n['children'] = [bare(c) for c in n['children'] if c['type'] != 'text']
    return n


class Set:
    def __init__(self, out):
        self.out = Path(out)
        self.out.mkdir(parents=True, exist_ok=True)
        if (self.out / 'screens.figcraft').exists():
            raise SystemExit(f'{self.out} already holds a version. Use a new folder (r2, r3 ...), never overwrite.')
        os.environ['FC_HEADLESS'] = str(self.out)
        self.rows = []

    def add(self, key, title, children):
        self.rows.append((key, title, SCREEN(title, children)))

    def layout(self, key, node):
        bad, taps, texts, drawn = [], [], [], []
        for n, x, y in walk(node):
            box = (x, y, x + n.get('width', 0), y + n.get('height', 0))
            name = n.get('name', '')
            if name.startswith(('Touch •', 'Swipe •')):
                taps.append((*box, name))
                if box[2] - x < 96 or box[3] - y < 96: bad.append(f'{name}: target under 96 px')
                if x < 0 or y < 0 or box[2] > 1280 or box[3] > 720: bad.append(f'{name}: target leaves the screen')
            if n['type'] == 'vector' and name != 'Turn' and not name.startswith(('icon/', 'Wave')):
                bx = svgelements.Path(n['path']).bbox()
                if bx and min(bx[0], bx[1]) > 24 and n.get('x') and n.get('y'):
                    bad.append(f'{name}: the path starts at {bx[0]:.0f}, {bx[1]:.0f} and is moved by x, y as well. Draw it from 0, 0')
            if name.endswith(' eye') or name.startswith('Wave'):
                if n['type'] == 'vector':
                    q, half = svgelements.Path(n['path']).bbox(), n['props'].get('strokeWeight', 0) / 2
                    drawn.append((x + q[0] - half, y + q[1] - half, x + q[2] + half, y + q[3] + half, name))
                else:
                    drawn.append((*box, name))
            if n['type'] == 'text':
                size, w = n['props']['fontSize'], n['width']
                tw = width(n['text'], size, n['props']['fontWeight'])
                left = x + {'center': (w - tw) / 2, 'right': w - tw}.get(n['props'].get('textAlign'), 0)
                texts.append((left, y + size * .28, left + tw, y + size * .98, n['text']))
        hit = lambda a, c: min(a[2], c[2]) - max(a[0], c[0]) > 1 and min(a[3], c[3]) - max(a[1], c[1]) > 1
        for a, c in combinations(taps, 2):
            if hit(a, c): bad.append(f'{a[4]} and {c[4]}: targets overlap')
        for a, c in combinations(texts, 2):
            if hit(a, c) and a[4] != c[4]: bad.append(f'{a[4]!r} and {c[4]!r}: text overlaps')
        for a, c in ((a, c) for a in drawn for c in texts):
            if hit((a[0], a[1] - 16, a[2], a[3] + 16), c): bad.append(f'{a[4]} is too close to {c[4]!r}')
        for t in texts:
            if t[0] < 0 or t[2] > 1280 or t[1] < 0 or t[3] > 720: bad.append(f'{t[4]!r}: text leaves the screen')
        return bad, texts

    def render(self):
        import numpy as np
        lum = lambda p: (lambda c: .05 + np.where(c > .04045, ((c + .055) / 1.055) ** 2.4, c / 12.92) @ np.array([.2126, .7152, .0722]))(
            np.asarray(Image.open(p).convert('RGB'), float) / 255)
        d = kit.Doc()
        d.f.tool('run_command', {'command': 'file.new'})
        d.page('Screens')
        report, tmp = [], self.out / '_bare.png'
        for i, (key, title, node) in enumerate(self.rows):
            bad, texts = self.layout(key, node)
            png = self.out / f'{key}.png'
            fid = d.build(node, i % 3 * 1400, i // 3 * 840)
            assert d.shot([fid], str(png)), f'{key}: no screenshot'
            assert Image.open(png).size == (1280, 720), key
            ghost = d.build(bare(node), 6000, 0)
            d.shot([ghost], str(tmp))
            d.f.tool('run_command', {'command': 'edit.delete', 'params': {'ids': [ghost]}})
            a, z = lum(png), lum(tmp)
            ratio = np.maximum(a / z, z / a)
            for l, t, r, b, s in texts:
                cut = ratio[max(0, int(t)):int(b), max(0, int(l)):int(r)]
                ink = cut[cut > 1.15]
                got = float(np.quantile(ink, .6)) if ink.size else 1
                if got < 4.5: bad.append(f'{s!r}: contrast about {got:.1f}:1, needs 4.5')
            report += [f'{"FIX" if bad else "ok "}  {key}'] + ['       ' + x for x in bad]
        tmp.unlink(missing_ok=True)
        d.f.tool('save_file', {'path': str(self.out / 'screens.figcraft')})
        d.f.p.stdin.close()
        d.f.p.wait(timeout=20)
        self.sheet()
        (self.out / 'checks.txt').write_text('\n'.join(report) + '\n')
        print('\n'.join(report), f'\n{self.out}/sheet.png')

    def sheet(self, cols=2, w=800):
        h = w * 9 // 16
        s = Image.new('RGB', (cols * (w + 20) + 20, math.ceil(len(self.rows) / cols) * (h + 56) + 10), '#17171A')
        dr = ImageDraw.Draw(s)
        for i, (key, title, _) in enumerate(self.rows):
            x, y = 20 + i % cols * (w + 20), i // cols * (h + 56)
            dr.text((x, y + 14), title, font=font(24, 600), fill=W)
            s.paste(Image.open(self.out / f'{key}.png').convert('RGB').resize((w, h), Image.Resampling.LANCZOS), (x, y + 50))
        s.save(self.out / 'sheet.png')
