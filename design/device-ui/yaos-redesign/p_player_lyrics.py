"""Lyrics as the second player page: swipe left from the player, or tap the
small lyrics bubble. Two dots at the bottom say there are two pages; the active
one is a short pill (it stretches between dots during the swipe)."""
import copy
import kit
from kit import *
from p_player import room, cover, tint_text
from p_player_ux import base, zone, icon_box, X, UX
kit.FONT = 'Onest'
BG = '#2A0820'

BUBBLE = 'M6 0 H26 Q32 0 32 6 V18 Q32 24 26 24 H14 L7 30 V24 H6 Q0 24 0 18 V6 Q0 0 6 0 Z'
LINES = 'M8 9 H24 M8 15 H19'

def lyrics_btn(x, y, active=False):
    if active:
        return BOX(x, y, 32, 30, 'Lyrics button (on)', [
            {'type': 'vector', 'name': 'Bubble', 'path': BUBBLE, 'x': 0, 'y': 0, 'props': {'fill': '#FFFFFF', 'stroke': '#FFFFFF', 'strokeWeight': 1.5, 'strokeJoin': 'round'}},
            {'type': 'vector', 'name': 'Text lines', 'path': LINES, 'x': 8, 'y': 9, 'props': {'fill': 'none', 'stroke': BG, 'strokeWeight': 2.4, 'strokeCap': 'round'}}])
    return BOX(x, y, 32, 30, 'Lyrics button', [
        {'type': 'vector', 'name': 'Bubble', 'path': BUBBLE, 'x': 0, 'y': 0, 'props': {'fill': 'none', 'stroke': '#FFFFFFB3', 'strokeWeight': 2.2, 'strokeJoin': 'round'}},
        {'type': 'vector', 'name': 'Text lines', 'path': LINES, 'x': 8, 'y': 9, 'props': {'fill': 'none', 'stroke': '#FFFFFFB3', 'strokeWeight': 2.2, 'strokeCap': 'round'}}],
        opacity=1)

def dots(page, stretch=False):
    cx, y = 640, 682
    if stretch:  # mid-swipe: the active pill spans both dots
        return [R(cx - 19, y, 38, 8, '#FFFFFFE6', 4, name='Page pill (stretching)')]
    a, b = (cx - 19, cx + 3) if page == 0 else (cx - 11, cx - 3)
    if page == 0:
        return [R(cx - 19, y, 22, 8, '#FFFFFFE6', 4, name='Page 1 (active)'), R(cx + 11, y, 8, 8, '#FFFFFF59', 4, name='Page 2')]
    return [R(cx - 19, y, 8, 8, '#FFFFFF59', 4, name='Page 1'), R(cx - 3, y, 22, 8, '#FFFFFFE6', 4, name='Page 2 (active)')]

def player_kids(extra=()):
    s = base('tmp', 0.38, '1:24', '−2:17', extra=[lyrics_btn(X + 488, 539), *extra])
    return s['children']

LY = [  # (text, size, weight, opacity, blur)
    ('Neon on the water', 40, 600, 0.22, 3),
    ('we were moving slow', 40, 600, 0.38, 1.5),
    ('colours run like rivers\nthrough the night we know', 64, 700, 1.0, 0),
    ('hold the light a little longer', 40, 600, 0.42, 0),
    ('till the morning comes', 40, 600, 0.26, 2),
    ('and the city sleeps', 40, 600, 0.14, 4),
]

def lyrics_kids():
    kids = [cover('album1_sq.jpg', 88, 44, 64, r=14),
            T('Gradient Flow', 168, 50, 22, 700, INK, name='Title'),
            T('Chillstep', 168, 80, 18, 500, '#F4F3EF80', name='Artist'),
            lyrics_btn(1160, 58, active=True)]
    y = 150
    for text, size, wt, op, blur in LY:
        n = T(text, 88, y, size, wt, INK, width=1050, ls=-size * 0.02, lh=size * 1.15, name='Lyric line' if op < 1 else 'Current line')
        n['props']['opacity'] = op
        if blur: n['props']['effects'] = [{'type': 'layerBlur', 'radius': blur}]
        kids.append(n)
        y += (size * 1.15) * (2 if '\n' in text else 1) + (26 if size > 50 or (LY.index((text, size, wt, op, blur)) + 1 < len(LY) and LY[LY.index((text, size, wt, op, blur)) + 1][1] > 50) else 14)
    return kids

def shift(nodes, dx):
    out = copy.deepcopy(nodes)
    for n in out: n['x'] = n.get('x', 0) + dx
    return out

ROOM = room('album1_sq.jpg', BG)
pk = [n for n in player_kids() if n not in ROOM]

S = [
    SCREEN('Player · page 1 (lyrics button + dots)', [*ROOM, *pk, *dots(0)], BG),
    SCREEN('Player · swiping to lyrics', [*ROOM, BOX(-560, 0, W, H, 'Player (leaving)', pk, opacity=0.55),
                                          BOX(620, 0, W, H, 'Lyrics (arriving)', lyrics_kids()), *dots(0, stretch=True)], BG),
    SCREEN('Player · page 2: lyrics', [*ROOM, *lyrics_kids(), *dots(1)], BG),
    SCREEN('Player · UX: lyrics button + swipe', [*ROOM, *pk, *dots(0), R(0, 0, W, H, '#00000033', name='UX dim'),
            *zone(X + 468, 524, 72, 60, '32×30'), icon_box(X + 488, 539, 32, 30),
            R(0, 120, W, 280, UX + '0F', 0, name='Swipe area', stroke=UX, strokeWeight=1),
            T('swipe ← → anywhere above the controls  ·  or tap the bubble', 40, 372, 16, 600, UX, name='Spec'),
            *zone(560, 662, 160, 48), T('dots: tap to switch page', 730, 676, 13, 600, UX, name='Spec')], BG),
]
if __name__ == '__main__':
    d = Doc()
    d.page('Player · lyrics'); d.clear_page()
    ids = [d.build(s, (i % 2) * 1400, (i // 2) * 840) for i, s in enumerate(S)]
    for i, fid in enumerate(ids):
        d.shot([fid], f'/Volumes/Builds/tmp/owner-edit/ly-{i}.png', scale=0.75)
    print(d.save())
