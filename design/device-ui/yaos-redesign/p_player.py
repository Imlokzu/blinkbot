"""Ambient player: what the screen shows while music plays and nobody touches it.

YaOS rule: no controls on screen. Cover, clock, title, artist, a hairline of
progress. Tap = transient feedback (pause / like), voice does the rest.
Background is the cover's own colour, so every album paints the room differently.
"""
import sys
import kit
from kit import *
kit.FONT = 'Onest'
CLOCK = '12:35'

def tint_text(text, x, y, size, top, mid='#FFFFFFB8', w=None, align='center', name='Clock'):
    n = T(text, x, y, size, 500, INK, width=w, align=align, ls=-size * 0.03, name=name)
    n['props'].pop('fill')
    n['props']['fills'] = [{'type': 'linearGradient', 'from': [0.5, 0.0], 'to': [0.5, 1.0], 'stops': [
        {'position': 0.15, 'color': top}, {'position': 0.65, 'color': mid}, {'position': 1.0, 'color': '#FFFFFF33'}]}]
    return n

def room(img, bg, dim='#00000059'):
    """Cover colour filling the whole screen: huge blurred copy + soft vignette."""
    big = IMG(img, -260, -500, 1800, 1800, name='Cover → room colour (blurred)')
    big['props']['effects'] = [{'type': 'layerBlur', 'radius': 160}]
    big['props']['opacity'] = 0.75
    return [big, R(0, 0, W, H, dim, name='Dim'),
            GRAD(0, 0, W, H, [{'position': 0.4, 'color': '#00000000'}, {'position': 1, 'color': '#00000080'}],
                 frm=(0.5, 0.5), to=(1.1, 1.1), kind='radialGradient', name='Vignette')]

def cover(img, x, y, s, r=44):
    c = IMG(img, x, y, s, s, r=r, name='Cover')
    c['props']['effects'] = [{'type': 'dropShadow', 'color': '#00000073', 'offset': [0, 28], 'radius': 70}]
    return c

def hairline(pos=0.38):
    return [R(64, 690, 1152, 3, '#FFFFFF1F', 2, name='Progress'), R(64, 690, 1152 * pos, 3, '#FFFFFFB3', 2, name='Played')]

def ambient(name, img, bg, title, artist, top='#FFFFFFF2', pos=0.38, extra=()):
    kids = [*room(img, bg), cover(img, 88, 130, 460),
            tint_text(CLOCK, 610, 92, 230, top, w=620, align='left'),
            T(title, 616, 400, 62, 600, INK, width=620, ls=-1.5, name='Title'),
            T(artist, 616, 474, 62, 500, '#F4F3EF80', width=620, ls=-1.5, name='Artist'),
            *hairline(pos), *extra]
    return SCREEN(name, kids, bg)

def glow(img, accent, title, marquee):
    cols = []
    for i, (x, w, op) in enumerate([(60, 90, .35), (190, 70, .55), (300, 110, .8), (880, 110, .8), (1010, 70, .55), (1120, 90, .35),
                                    (420, 60, .5), (800, 60, .5)]):
        c = GRAD(x, 60, w, 560, [{'position': 0, 'color': accent + '00'}, {'position': 0.5, 'color': accent + 'FF'},
                                 {'position': 1, 'color': accent + '00'}], name='Light column (pulses to the beat)')
        c['props']['effects'] = [{'type': 'layerBlur', 'radius': 36}]; c['props']['opacity'] = op
        cols.append(c)
    kids = [*cols, tint_text(CLOCK, 0, 40, 150, '#FFFFFF66', mid='#FFFFFF33', w=W, name='Clock (behind)'),
            cover(img, 490, 150, 300, r=40),
            T(marquee, -140, 520, 112, 600, INK, ls=-3, name='Title · scrolls left, never wraps'),
            R(64, 690, 220, 3, '#FFFFFFB3', 2, name='Played')]
    return SCREEN(title, kids, '#000000')

def fullscreen(img, top):
    sky = IMG(img, 0, -280, 1280, 1280, name='Cover as the whole screen (slow drift)')
    kids = [sky, GRAD(0, 300, W, 420, [{'position': 0, 'color': '#00000000'}, {'position': 1, 'color': '#000000E6'}], name='Fade'),
            tint_text(CLOCK, 0, 96, 330, top, w=W),
            T('Golden Hour', 0, 540, 44, 600, INK, width=W, align='center', name='Title'),
            T('Halcyon', 0, 594, 30, 500, '#F4F3EF8C', width=W, align='center', name='Artist')]
    return SCREEN('Player · ambient: cover is the screen', kids)

def feedback(kind):
    if kind == 'pause':
        g = [R(0, 0, 46, 150, '#FFFFFF', 12), R(84, 0, 46, 150, '#FFFFFF', 12)]
        return BOX(253, 285, 130, 150, 'Tap feedback: pause (fades in 0.6 s)', g, opacity=0.9)
    return BOX(238, 280, 160, 160, 'Tap feedback: like', [I('heart', 0, 0, 160, '#FFFFFF', weight=1.6)])

S = [
    ambient('Player · ambient (magenta)', 'album1_sq.jpg', '#2A0820', 'Gradient Flow', 'Chillstep', top='#FF9AC9F2'),
    ambient('Player · ambient (pool)', 'album2_sq.jpg', '#506A66', 'Pool Days', 'Sunbleach', pos=0.12),
    ambient('Player · ambient (copper)', 'ribbons_sq.jpg', '#24120A', 'Copper Lines', 'Lumen', top='#FFC08AF2', pos=0.66),
    ambient('Player · ambient (sunset)', 'sunset_sq.jpg', '#2A1408', 'Golden Hour', 'Halcyon', top='#FFB25CF2', pos=0.8),
    glow('icy_sq.jpg', '#33C8FF', 'Player · light columns (cold)', 'Cold Light — North    Cold Light'),
    glow('album1_sq.jpg', '#FF3D8B', 'Player · light columns (magenta)', 'ly, Dual Sessions    I’m You'),
    fullscreen('sunset_sq.jpg', '#FFB25CFF'),
    ambient('Player · tap → pause', 'album1_sq.jpg', '#2A0820', 'Gradient Flow', 'Chillstep', top='#FF9AC9F2',
            extra=[R(88, 130, 460, 460, '#00000066', 44, name='Cover dims'), feedback('pause')]),
]
if __name__ == '__main__':
    d = Doc()
    if len(sys.argv) > 1:
        print(d.f.tool('open_file', {'path': sys.argv[1]})['document']['name'])
    d.page('Player · ambient'); d.clear_page()
    ids = []
    for i, s in enumerate(S):
        ids.append(d.build(s, (i % 2) * 1400, (i // 2) * 840))
    for i, fid in enumerate(ids):
        d.shot([fid], f'/Volumes/Builds/tmp/owner-edit/pl-{i}.png', scale=0.5)
    print(d.save())
