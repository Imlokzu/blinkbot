from kit import *

TRACK = ('Gradient Flow', 'Chillstep  ·  Night Drive')
FROST = dict(tint='#FFFFFF1A', blur=48, edge='#FFFFFF2E')


def blurred_cover(img='album1_sq.jpg', dim='#00000080'):
    return [IMG(img, -160, -440, 1600, 1600, name='Cover, blurred (album colours)'),
            BOX(0, 0, W, H, 'Blur', fill=dim, effects=[{'type': 'backgroundBlur', 'radius': 90}])]


def progress(x, y, w, pos=0.38, t0='1:24', t1='3:41', color=INK):
    return [R(x, y, w, 6, '#FFFFFF2E', 3, name='Track'), R(x, y, w * pos, 6, color, 3, name='Played'),
            E(x + w * pos - 9, y - 6, 18, 18, color, name='Thumb'),
            T(t0, x, y + 18, 14, 500, INK2), T(t1, x + w - 60, y + 18, 14, 500, INK2, width=60, align='right')]


def controls(x, y, big=84):
    s = 64
    return BOX(x, y, 420, big, 'Controls', [
        BTN('shuffle', 0, (big - 48) / 2, 48, size=20), BTN('prev', 70, (big - s) / 2, s, size=26),
        BTN('pause', 152, 0, big, active=True, size=32), BTN('next', 254, (big - s) / 2, s, size=26),
        BTN('repeat', 336, (big - 48) / 2, 48, size=20)])


def now_playing():
    kids = [*blurred_cover(), STATUS('Now playing', '14:32'),
            IMG('album1_sq.jpg', 64, 104, 440, 440, r=36, name='Cover'),
            T(TRACK[0], 560, 160, 56, 600, INK, ls=-1.5, width=580),
            T(TRACK[1], 562, 236, 22, 400, INK2, width=580),
            *progress(562, 360, 560),
            controls(632, 440),
            G(64, 584, 440, 72, r=36, name='Output', children=[I('volume', 24, 24, 24, INK), R(68, 33, 300, 6, '#FFFFFF2E', 3), R(68, 33, 190, 6, INK, 3), T('62', 384, 24, 17, 600, INK2)], **FROST),
            PILL('Lyrics', 562, 600, icon='note'), PILL('Queue', 682, 600, icon='list'), PILL('Visual', 806, 600, icon='sparkle'),
            RAIL('music')]
    return SCREEN('Music · now playing (cover colours)', kids)


def caption(y=620):
    return [IMG('album1_sq.jpg', 64, y, 56, 56, r=14), T(TRACK[0], 136, y + 4, 20, 600, INK), T(TRACK[1], 136, y + 32, 15, 400, INK2),
            T('14:32', 900, y + 2, 44, 300, INK, width=260, align='right', ls=-1)]


def spectrum():
    import math
    kids = [STATUS('Visual · spectrum', '')]
    n = 44
    for i in range(n):
        v = 0.25 + 0.75 * abs(math.sin(i * 0.37) * math.cos(i * 0.11 + 1))
        h = 40 + 380 * v
        x = 64 + i * 24.6
        kids.append(GRAD(x, 540 - h, 14, h, ['#FF4FA3', '#FF8A3C', '#7A3CFF33'], (0.5, 0), (0.5, 1), r=7, name='Bar'))
        kids.append(R(x, 552, 14, h * 0.22, '#FF8A3C26', 7, name='Reflection'))
    kids += caption() + [RAIL('music')]
    return SCREEN('Music · visual: spectrum (album colours)', kids)


def vu_meter(x, y, label, angle):
    """Analog meter. Paths are in meter coordinates and placed at 0,0 so they land where they are drawn."""
    import math
    cx, cy = 210, 270
    kids = [GRAD(0, 0, 420, 300, ['#FFE9BF', '#F0B35E'], (0.5, 0), (0.5, 1), r=26, name='Face (warm backlight)')]
    arc = []
    for i in range(21):
        a = math.radians(-48 + i * 4.8)
        r1, r2 = 186, (204 if i % 5 == 0 else 196)
        col = RED if i >= 15 else '#3A2A1A'
        kids.append(V(f'M{cx + r1 * math.sin(a):.1f} {cy - r1 * math.cos(a):.1f} L{cx + r2 * math.sin(a):.1f} {cy - r2 * math.cos(a):.1f}',
                      0, 0, stroke=col, weight=3 if i % 5 == 0 else 2, name='Tick'))
    for i, lab in enumerate(['-20', '-10', '-5', '0', '+3']):
        a = math.radians(-48 + i * 24)
        kids.append(T(lab, cx + 222 * math.sin(a) - 20, cy - 222 * math.cos(a) - 12, 14, 700, RED if lab == '+3' else '#3A2A1A', width=40, align='center'))
    a = math.radians(angle)
    kids += [T('VU', cx - 24, 190, 26, 700, '#3A2A1A', width=48, align='center'),
             T(label, 24, 262, 13, 700, '#3A2A1A99', ls=2),
             V(f'M{cx} {cy} L{cx + 214 * math.sin(a):.1f} {cy - 214 * math.cos(a):.1f}', 0, 0, stroke='#141414', weight=3, name='Needle'),
             E(cx - 16, cy - 16, 32, 32, '#141414', name='Pivot')]
    return [BOX(x, y, 420, 300, 'VU ' + label, kids, r=26, clip=True)]


def vu():
    kids = [STATUS('Visual · VU meters', '')]
    kids += vu_meter(140, 150, 'LEFT', 12) + vu_meter(620, 150, 'RIGHT', 22)
    kids += caption() + [RAIL('music')]
    return SCREEN('Music · visual: VU meters', kids)


def image_visual(name, img, title_color=INK):
    kids = [IMG(img, 0, 0, W, H, name='Visual (video loop, tinted by the cover)'),
            GRAD(0, 420, W, 300, ['#00000000', '#000000D9'], (0, 0), (0, 1)),
            STATUS('', ''), *caption(), RAIL('music')]
    return SCREEN(name, kids)


def lyrics():
    lines = [('We kept the lights on for the night', INK3), ('and the city hummed below', INK3),
             ('I can hear you in the static', INK), ('like a radio at home', INK2), ('every signal finds its way back', INK3)]
    kids = [*blurred_cover('album1_sq.jpg', '#000000A6'), STATUS('Lyrics', '14:32')]
    for i, (l, c) in enumerate(lines):
        kids.append(T(l, 72, 120 + i * 86, 46 if c == INK else 40, 700 if c == INK else 600, c, width=1060, ls=-1))
    kids += [G(64, 612, 1100, 72, r=36, name='Mini player', children=[
        IMG('album1_sq.jpg', 10, 10, 52, 52, r=26), T(TRACK[0], 78, 14, 17, 600, INK), T(TRACK[1], 78, 38, 14, 400, INK2),
        R(420, 33, 460, 5, '#FFFFFF2E', 3), R(420, 33, 180, 5, INK, 3), BTN('pause', 1030, 10, 52, active=True, size=22)], **FROST),
        RAIL('music')]
    return SCREEN('Music · lyrics (current line large)', kids)


def card(x, y, img, title, sub, s=220):
    return BOX(x, y, s, s + 64, 'Mix', [IMG(img, 0, 0, s, s, r=28), T(title, 4, s + 12, 17, 600, INK, width=s), T(sub, 4, s + 36, 14, 400, INK2, width=s)])


def music_home():
    kids = [*blurred_cover('album2_sq.jpg', '#000000C0'), STATUS('Music', '14:32'),
            T('Good afternoon', 64, 84, 40, 600, INK, ls=-1),
            PILL('Search', 958, 86, 200, icon='search'),
            T('CONTINUE', 64, 156, 12, 600, INK2, ls=1.6),
            card(64, 182, 'album1_sq.jpg', 'Gradient Flow', 'Chillstep', 200),
            card(286, 182, 'album2_sq.jpg', 'Pool Days', 'Mix · 42 songs', 200),
            card(508, 182, 'ribbons_sq.jpg', 'Copper', 'Ambient focus', 200),
            card(730, 182, 'icy_sq.jpg', 'Cold Light', 'Electronic', 200),
            card(952, 182, 'sunset_sq.jpg', 'Golden Hour', 'Radio', 200),
            G(64, 556, 1100, 120, r=34, name='Now playing bar', children=[
                IMG('album1_sq.jpg', 14, 14, 92, 92, r=22), T(TRACK[0], 124, 28, 22, 600, INK), T(TRACK[1], 124, 62, 16, 400, INK2),
                BTN('prev', 760, 32, 56, size=22), BTN('pause', 832, 24, 72, active=True, size=28), BTN('next', 920, 32, 56, size=22),
                R(124, 100, 560, 4, '#FFFFFF2E', 2), R(124, 100, 210, 4, INK, 2)], **FROST),
            RAIL('music')]
    return SCREEN('Music · home', kids)


def album():
    rows = []
    names = ['Gradient Flow', 'Night Drive', 'Static Radio', 'Copper Lines', 'Cold Light', 'Last Train']
    for i, n in enumerate(names):
        y = 22 + i * 64
        act = i == 0
        if act:
            rows.append(R(10, y - 8, 556, 58, '#FFFFFF1F', 18))
        rows += [T(str(i + 1), 28, y + 8, 17, 500, AMBER if act else INK3, width=24),
                 T(n, 68, y + 8, 19, 600 if act else 500, INK), T(f'3:{(i * 17 + 12) % 60:02d}', 480, y + 8, 16, 500, INK2, width=60, align='right')]
    kids = [*blurred_cover(), STATUS('Album', '14:32'),
            IMG('album1_sq.jpg', 64, 96, 380, 380, r=34),
            T('Gradient Flow', 64, 500, 34, 700, INK, ls=-1), T('Chillstep  ·  2026  ·  12 songs', 64, 546, 17, 400, INK2),
            PILL('Play', 64, 596, 130, active=True, icon='play'), PILL('Shuffle', 206, 596, 150, icon='shuffle'),
            G(588, 96, 576, 410, r=30, name='Tracks', children=rows, **FROST), RAIL('music')]
    return SCREEN('Music · album', kids)


def queue():
    rows = []
    for i, (img, n, a) in enumerate([('album1_sq.jpg', 'Gradient Flow', 'Chillstep'), ('album2_sq.jpg', 'Pool Days', 'Sunbleach'),
                                     ('ribbons_sq.jpg', 'Copper Lines', 'Lumen'), ('icy_sq.jpg', 'Cold Light', 'North'),
                                     ('sunset_sq.jpg', 'Golden Hour', 'Halcyon'), ('chrome_sq.jpg', 'Mercury', 'Liquid')]):
        y = 18 + i * 76
        rows += [IMG(img, 20, y, 56, 56, r=14), T(n, 96, y + 6, 18, 600, INK), T(a, 96, y + 32, 14, 400, INK2),
                 I('grip', 600, y + 16, 22, INK3)]
    kids = [*blurred_cover(), STATUS('Up next', '14:32'), T('Up next', 64, 84, 40, 600, INK, ls=-1),
            G(64, 150, 660, 476, r=30, name='Queue', children=rows, **FROST),
            G(760, 150, 404, 476, r=30, name='Playing', children=[IMG('album1_sq.jpg', 24, 24, 356, 300, r=22),
                T(TRACK[0], 24, 344, 22, 600, INK), T(TRACK[1], 24, 376, 15, 400, INK2), R(24, 420, 356, 4, '#FFFFFF2E', 2), R(24, 420, 130, 4, INK, 2)], **FROST),
            RAIL('music')]
    return SCREEN('Music · queue', kids)


def search():
    kids = [*blurred_cover('album2_sq.jpg', '#000000C8'), STATUS('Music search', '14:32'),
            G(64, 84, 1100, 72, r=36, name='Search field', children=[I('search', 26, 24, 24, INK2), T('night drive', 66, 22, 22, 500, INK), I('mic', 1048, 24, 24, INK)], **FROST),
            T('TOP RESULT', 64, 184, 12, 600, INK2, ls=1.6),
            G(64, 210, 420, 300, r=30, name='Top result', children=[IMG('album1_sq.jpg', 24, 24, 150, 150, r=24), T('Night Drive', 24, 196, 30, 700, INK), T('Song  ·  Chillstep', 24, 240, 16, 400, INK2), BTN('play', 340, 220, 56, active=True, size=22)], **FROST),
            T('SONGS', 516, 184, 12, 600, INK2, ls=1.6)]
    for i, (img, n) in enumerate([('album1_sq.jpg', 'Night Drive'), ('icy_sq.jpg', 'Drive Slow'), ('sunset_sq.jpg', 'Night Shift'), ('ribbons_sq.jpg', 'Nightfall')]):
        kids += [IMG(img, 516, 214 + i * 76, 56, 56, r=14), T(n, 590, 220 + i * 76, 18, 600, INK), T('Artist name', 590, 246 + i * 76, 14, 400, INK2)]
    kids.append(RAIL('music'))
    return SCREEN('Music · search', kids)


def build(doc):
    doc.page('Music')
    doc.clear_page()
    screens = [now_playing(), spectrum(), vu(),
               image_visual('Music · visual: liquid chrome', 'chrome.jpg'),
               image_visual('Music · visual: copper ribbons', 'ribbons.jpg'),
               image_visual('Music · visual: ice light', 'icy.jpg'),
               lyrics(), music_home(), album(), queue(), search()]
    ids = []
    for i, s in enumerate(screens):
        ids.append(doc.build(s, (i % 2) * 1400, (i // 2) * 840))
    return ids


if __name__ == '__main__':
    d = Doc()
    ids = build(d)
    d.save()
    for i, x in enumerate(ids):
        d.shot([x], f'/Volumes/Builds/tmp/fc/m{i}.png')
    print(ids)
