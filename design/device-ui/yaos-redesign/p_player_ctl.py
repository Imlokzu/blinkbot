"""Player with controls, Apple-clean: bare filled glyphs, no plates or circles,
and a short soft slider under the text column instead of a full-width bar."""
import sys
import kit
from kit import *
from p_player import room, cover, tint_text
kit.FONT = 'Onest'
WHITE = '#FFFFFF'

def glyph(path, x, y, name, color=WHITE):
    # stroke in the fill colour rounds the triangle corners, like SF Symbols
    return {'type': 'vector', 'name': name, 'path': path, 'x': x, 'y': y,
            'props': {'fill': color, 'stroke': color, 'strokeWeight': 5, 'strokeJoin': 'round', 'strokeCap': 'round'}}

NEXT = 'M0 0 L24 16 L0 32 Z M26 0 L50 16 L26 32 Z'
PREV = 'M50 0 L26 16 L50 32 Z M24 0 L0 16 L24 32 Z'
PLAY = 'M0 0 L40 24 L0 48 Z'

def transport(x, y, playing=True):
    mid = ([R(x + 239, y, 15, 52, WHITE, 4, name='Pause bar'), R(x + 266, y, 15, 52, WHITE, 4, name='Pause bar')]
           if playing else [glyph(PLAY, x + 244, y + 2, 'Play')])
    return [glyph(PREV, x + 105, y + 10, 'Previous'), *mid, glyph(NEXT, x + 365, y + 10, 'Next')]

def slider(x, y, w, pos, t0, t1):
    """Thin track; played part bright, rest dim, both ends fade out softly."""
    p = w * pos
    return [GRAD(x, y, p, 6, [{'position': 0, 'color': '#FFFFFF59'}, {'position': 0.25, 'color': '#FFFFFFE6'}, {'position': 1, 'color': '#FFFFFFF2'}],
                 frm=(0, 0.5), to=(1, 0.5), r=3, name='Played'),
            GRAD(x + p, y, w - p, 6, [{'position': 0, 'color': '#FFFFFF40'}, {'position': 0.75, 'color': '#FFFFFF26'}, {'position': 1, 'color': '#FFFFFF00'}],
                 frm=(0, 0.5), to=(1, 0.5), r=3, name='Remaining'),
            T(t0, x, y + 20, 18, 500, '#F4F3EF80', name='Elapsed'),
            T(t1, x + w - 80, y + 20, 18, 500, '#F4F3EF80', width=80, align='right', name='Remaining time')]

def screen(name, img, bg, title, artist, top, pos, t0, t1, playing=True):
    X = 616
    kids = [*room(img, bg), cover(img, 88, 130, 460),
            tint_text('12:35', X - 6, 110, 120, top, w=600, align='left'),
            T(title, X, 282, 52, 600, INK, width=600, ls=-1.2, name='Title'),
            T(artist, X, 344, 52, 500, '#F4F3EF80', width=600, ls=-1.2, name='Artist'),
            *slider(X, 446, 520, pos, t0, t1),
            *transport(X, 528, playing)]
    return SCREEN(name, kids, bg)

S = [
    screen('Player · controls (magenta)', 'album1_sq.jpg', '#2A0820', 'Gradient Flow', 'Chillstep', '#FF9AC9F2', 0.38, '1:24', '−2:17'),
    screen('Player · controls (copper)', 'ribbons_sq.jpg', '#24120A', 'Copper Lines', 'Lumen', '#FFC08AF2', 0.66, '2:31', '−1:18'),
    screen('Player · controls (sunset, paused)', 'sunset_sq.jpg', '#2A1408', 'Golden Hour', 'Halcyon', '#FFB25CF2', 0.8, '3:02', '−0:45', playing=False),
    screen('Player · controls (pool)', 'album2_sq.jpg', '#506A66', 'Pool Days', 'Sunbleach', '#CFF3EEF2', 0.12, '0:26', '−3:05'),
]
if __name__ == '__main__':
    d = Doc()
    d.page('Player · controls'); d.clear_page()
    ids = [d.build(s, (i % 2) * 1400, (i // 2) * 840) for i, s in enumerate(S)]
    for i, fid in enumerate(ids):
        d.shot([fid], f'/Volumes/Builds/tmp/owner-edit/pc-{i}.png', scale=0.5)
    print(d.save())
