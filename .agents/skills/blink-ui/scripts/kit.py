"""Small design kit for building device-shell mockups in FigCraft over MCP."""
import json, base64
from pathlib import Path
import svgelements
from fcmcp import FC

ICONS = json.load(open(Path(__file__).with_name('icons.json')))
GEN = '/Volumes/Builds/tmp/fc/gen/'
W, H = 1280, 720
INK = '#F4F3EF'
INK2 = '#F4F3EFA6'
INK3 = '#F4F3EF5C'
AMBER = '#FF9A3C'
ICE = '#8FD3FF'
GREEN = '#5EE39A'
RED = '#FF5A4F'
FONT = 'Wix Madefor Display'


def T(text, x, y, size=17, weight=400, color=INK, width=None, align=None, ls=None, lh=None, name=None):
    props = {'fontSize': size, 'fontWeight': weight, 'fontFamily': FONT, 'fill': color}
    if align: props['textAlign'] = align
    if ls is not None: props['letterSpacing'] = ls
    if lh is not None: props['lineHeight'] = lh
    n = {'type': 'text', 'text': text, 'x': x, 'y': y, 'props': props}
    if width:
        n['width'] = width
        props['textAutoResize'] = 'height'
    if name: n['name'] = name
    return n


def R(x, y, w, h, fill='#FFFFFF14', r=0, name=None, **props):
    p = {'fill': fill, 'cornerRadius': r}
    p.update(props)
    n = {'type': 'rectangle', 'x': x, 'y': y, 'width': w, 'height': h, 'props': p}
    if name: n['name'] = name
    return n


def E(x, y, w, h, fill='#FFFFFF', name=None, **props):
    p = {'fill': fill}; p.update(props)
    n = {'type': 'ellipse', 'x': x, 'y': y, 'width': w, 'height': h, 'props': p}
    if name: n['name'] = name
    return n


def glass_props(r=28, tint='#FFFFFF14', blur=40, edge='#FFFFFF24'):
    return {'fill': tint, 'cornerRadius': r, 'effects': [{'type': 'backgroundBlur', 'radius': blur}],
            'stroke': edge, 'strokeWeight': 1, 'strokeAlign': 'inside'}


def G(x, y, w, h, r=28, tint='#FFFFFF14', blur=40, name='Glass', children=None, edge='#FFFFFF24'):
    """A frosted-glass card. Children are positioned relative to the card."""
    n = {'type': 'frame', 'name': name, 'x': x, 'y': y, 'width': w, 'height': h,
         'props': dict(glass_props(r, tint, blur, edge), clip=True)}
    if children: n['children'] = children
    return n


def BOX(x, y, w, h, name='Group', children=None, fill=None, r=0, clip=False, **props):
    p = {'fill': fill if fill else 'none', 'cornerRadius': r, 'clip': clip}
    p.update(props)
    n = {'type': 'frame', 'name': name, 'x': x, 'y': y, 'width': w, 'height': h, 'props': p}
    if children: n['children'] = children
    return n


def I(kind, x, y, size=24, color=INK, weight=1.8, name=None):
    """Icon on the 24-unit grid: scaled by size/24, aspect and position kept."""
    k = size / 24
    x0, y0, x1, y1 = svgelements.Path(ICONS[kind]).bbox()
    sw = weight * k
    return {'type': 'vector', 'name': name or ('icon/' + kind), 'path': ICONS[kind],
            'x': x + x0 * k - x0, 'y': y + y0 * k - y0,
            'width': max(0.01, (x1 - x0) * k), 'height': max(0.01, (y1 - y0) * k),
            'props': {'fill': 'none', 'stroke': color, 'strokeWeight': sw,
                      'strokeCap': 'round', 'strokeJoin': 'round'}}


def V(path, x, y, w=None, h=None, stroke=INK, weight=2, fill='none', name='Shape', closed=False):
    n = {'type': 'vector', 'name': name, 'path': path, 'x': x, 'y': y,
         'props': {'fill': fill, 'stroke': stroke, 'strokeWeight': weight, 'strokeCap': 'round', 'strokeJoin': 'round'}}
    if w: n['width'] = w
    if h: n['height'] = h
    return n


def IMG(file, x, y, w, h, r=0, name=None, opacity=None):
    """A placeholder that gets an image fill after the tree is created."""
    p = {'fill': '#222222', 'cornerRadius': r}
    if opacity is not None: p['opacity'] = opacity
    return {'type': 'rectangle', 'name': name or ('IMG|' + file), 'x': x, 'y': y, 'width': w, 'height': h, 'props': p,
            '_img': file}


def GRAD(x, y, w, h, stops, frm=(0, 0), to=(0, 1), r=0, name='Gradient', kind='linearGradient'):
    return {'type': 'rectangle', 'name': name, 'x': x, 'y': y, 'width': w, 'height': h,
            'props': {'fills': [{'type': kind, 'stops': stops, 'from': list(frm), 'to': list(to)}], 'cornerRadius': r}}


def PILL(label, x, y, w=None, h=44, active=False, icon=None, size=15):
    tw = len(label) * size * 0.56
    w = w or (tw + 40 + (26 if icon else 0))
    kids = []
    content = tw + (26 if icon else 0)
    left = (w - content) / 2
    col = '#0B0B0B' if active else INK
    if icon:
        kids.append(I(icon, left, (h - 18) / 2, 18, col))
    kids.append(T(label, left + (26 if icon else 0) - 4, (h - size * 1.25) / 2, size, 600 if active else 500, col,
                  width=tw + 8, align='center'))
    if active:
        return BOX(x, y, w, h, 'Pill', kids, fill=INK, r=h / 2)
    return G(x, y, w, h, r=h / 2, name='Pill', children=kids)


def BTN(icon, x, y, d=56, active=False, size=24, name=None):
    kids = [I(icon, (d - size) / 2, (d - size) / 2, size, '#0B0B0B' if active else INK)]
    if active:
        return BOX(x, y, d, d, name or 'Button', kids, fill=INK, r=d / 2)
    return G(x, y, d, d, r=d / 2, name=name or 'Button', children=kids)


RAIL_ITEMS = ['home', 'music', 'screen', 'sliders', 'grip', 'info']


def RAIL(active='home'):
    kids = []
    for i, k in enumerate(RAIL_ITEMS):
        y = 26 + i * 72
        if k == active:
            kids.append(BOX(10, y - 6, 44, 44, 'Active', [I(k, 10, 10, 24, '#0B0B0B')], fill=INK, r=22))
        else:
            kids.append(I(k, 20, y + 4, 24, INK2))
    kids.append(R(22, 600, 20, 2, INK3, 1, name='Divider'))
    kids.append(I('mic', 20, 620, 24, INK))
    return G(1196, 24, 64, 672, r=32, name='Rail', children=kids, tint='#FFFFFF0F')


def STATUS(left='Lviv  ·  Thu 10 Dec', time=None, dark_text=False):
    c = INK2
    kids = [T(left, 40, 26, 15, 500, c)]
    if time:
        kids.append(T(time, 560, 26, 15, 600, c, width=160, align='center'))
    kids += [I('wifi', 1116, 26, 18, c), I('battery', 1144, 26, 20, c)]
    return BOX(0, 0, 1180, 64, 'Status', kids)


def SCREEN(name, children, bg='#000000'):
    return {'type': 'frame', 'name': name, 'width': W, 'height': H,
            'props': {'fill': bg, 'clip': True}, 'children': children}


class Doc:
    def __init__(self):
        self.f = FC()

    def page(self, name):
        doc = self.f.tool('inspect_document', {'depth': 0})
        for p in doc['pages']:
            if p['name'] == name:
                self.f.tool('run_command', {'command': 'page.select', 'params': {'id': p['id']}})
                return p['id']
        if len(doc['pages']) == 1 and doc['pages'][0]['name'] == 'Page 1' and doc['pages'][0].get('childCount', 0) == 0:
            self.f.tool('run_command', {'command': 'page.rename', 'params': {'id': doc['pages'][0]['id'], 'name': name}})
            return doc['pages'][0]['id']
        self.f.tool('run_command', {'command': 'page.add', 'params': {'name': name}})
        doc = self.f.tool('inspect_document', {'depth': 0})
        p = [p for p in doc['pages'] if p['name'] == name][0]
        self.f.tool('run_command', {'command': 'page.select', 'params': {'id': p['id']}})
        return p['id']

    def clear_page(self):
        doc = self.f.tool('inspect_document', {'depth': 1})
        cur = [p for p in doc['pages'] if p['id'] == doc['currentPage']][0]
        ids = [c['id'] for c in cur.get('children', [])]
        if ids:
            self.f.tool('run_command', {'command': 'edit.delete', 'params': {'ids': ids}})

    def build(self, node, x, y):
        imgs = []

        def strip(n):
            n = dict(n)
            img = n.pop('_img', None)
            if 'children' in n:
                n['children'] = [strip(c) for c in n['children']]
            if img:
                imgs.append(img)
                n['name'] = n.get('name', 'IMG')
            return n

        clean = strip(node)
        clean['x'], clean['y'] = x, y
        res = self.f.tool('create_node', clean)
        # walk the result alongside the source to find image placeholders
        def walk(src, out):
            if src.get('_img'):
                self.f.tool('run_command', {'command': 'image.place', 'params': {
                    'path': GEN + src['_img'] if not src['_img'].startswith('/') else src['_img'],
                    'target': out['id'], 'mode': 'fill'}})
            for s, o in zip(src.get('children', []), out.get('children', []) or []):
                walk(s, o)
        walk(node, res)
        return res['id']

    def shot(self, ids, path, scale=1):
        s = self.f.rpc('tools/call', {'name': 'screenshot', 'arguments': {'ids': ids, 'scale': scale}})
        for c in s['result']['content']:
            if c.get('type') == 'image':
                open(path, 'wb').write(base64.b64decode(c['data']))
                return path

    def save(self):
        return self.f.tool('save_file', {})
