import json
from kit import *

VA = '/Users/hhh/projects/maintained/claude bot/design/device-ui/assets/video/'
_d = json.load(open(VA + 'videos.json'))
VIDS = _d if isinstance(_d, list) else _d['videos']
BY = {v['id']: v for v in VIDS}
FROST = dict(tint='#FFFFFF1A', blur=48, edge='#FFFFFF2E')


def th(i):
    return VA + 'img/thumb-' + i + '.jpg'


def av(c):
    return VA + 'img/avatar-' + c + '.jpg'


def dur(s):
    s = int(s); h, m, sec = s // 3600, s % 3600 // 60, s % 60
    return f'{h}:{m:02d}:{sec:02d}' if h else f'{m}:{sec:02d}'


def views(n):
    n = int(n or 0)
    return f'{n / 1e6:.1f}M views' if n >= 1e6 else (f'{n // 1000}K views' if n >= 1000 else f'{n} views')


def clamp(n, lines=2):
    n['props']['maxLines'] = lines
    n['props']['textAutoResize'] = 'height'
    return n


def vcard(x, y, vid, w=340):
    v = BY[vid]; h = w * 9 / 16
    return BOX(x, y, w, h + 84, 'Video', [
        IMG(th(vid), 0, 0, w, h, r=22),
        BOX(w - 74, h - 36, 62, 26, 'Duration', [T(dur(v['duration']), 0, 4, 13, 600, INK, width=62, align='center')], fill='#000000B3', r=13),
        clamp(T(v['title'], 2, h + 12, 17, 600, INK, width=w - 4, lh=22)),
        T(f"{v['channel']}  ·  {views(v['views'])}", 2, h + 58, 14, 400, INK2, width=w - 4)])


def topbar(title, active='Home'):
    tabs = ['Home', 'Subscriptions', 'Library', 'Shorts']
    kids = [STATUS(''), BOX(56, 72, 40, 40, 'Logo', [V('M4 4 L22 13 L4 22 Z', 0, 0, stroke='none', fill=RED, weight=0)]),
            T(title, 106, 74, 30, 700, INK, ls=-0.5)]
    x = 420
    for t in tabs:
        p = PILL(t, x, 72, active=(t == active)); kids.append(p); x += p['width'] + 10
    kids.append(BTN('search', 1100, 66, 56, size=22))
    return kids


def video_home():
    ids = ['t5-NlTpmOhw', 'ydyOKIzOp5I', 'gwOrbr8KWDs', 'FdRN-LZIZrw', 'E-b1-2OJu-g', 'tCY7p6dVAGE']
    kids = [*topbar('Video'),
            BOX(56, 140, 1104, 0, 'Grid', []),
            vcard(56, 140, ids[0]), vcard(418, 140, ids[1]), vcard(780, 140, ids[2]),
            vcard(56, 434, ids[3]), vcard(418, 434, ids[4]), vcard(780, 434, ids[5]), RAIL('screen')]
    return SCREEN('Video · home', kids)


def hero_feature():
    v = BY['t5-NlTpmOhw']
    kids = [IMG(th('t5-NlTpmOhw'), 0, 0, W, H, name='Feature, full bleed'), GRAD(0, 0, W, H, ['#000000E6', '#00000000'], (0, 0.5), (0.75, 0.5)),
            GRAD(0, 420, W, 300, ['#00000000', '#000000F2'], (0, 0), (0, 1)),
            *topbar('Video'),
            T('CONTINUE WATCHING', 64, 200, 12, 600, AMBER, ls=1.6), T(v['title'], 62, 226, 46, 700, INK, width=640, ls=-1),
            T(f"{v['channel']}  ·  12 min left", 64, 350, 17, 500, INK2),
            R(64, 386, 300, 4, '#FFFFFF33', 2), R(64, 386, 120, 4, RED, 2),
            PILL('Resume', 64, 414, 150, 52, active=True, icon='play'), PILL('Summary', 226, 414, 160, 52, icon='sparkle'),
            T('RECOMMENDED', 64, 516, 12, 600, INK2, ls=1.6)]
    for i, vid in enumerate(['ydyOKIzOp5I', 'evLObxKOiEQ', '7_eajtCx36I', 'pEK4Xjxs2Bg', 'tAjjJtN7wj4']):
        kids.append(IMG(th(vid), 64 + i * 222, 542, 206, 116, r=18))
    kids.append(RAIL('screen'))
    return SCREEN('Video · home, feature hero', kids)


def search():
    res = ['evLObxKOiEQ', 'ydyOKIzOp5I', 'FdRN-LZIZrw']
    kids = [*topbar('Search'), G(56, 140, 1104, 64, r=32, name='Field', children=[I('search', 22, 20, 24, INK2), T('lviv', 62, 18, 22, 500, INK), I('mic', 1046, 20, 24, INK)], **FROST)]
    for i, vid in enumerate(res):
        v = BY[vid]; y = 226 + i * 150
        kids += [IMG(th(vid), 56, y, 240, 135, r=20), clamp(T(v['title'], 320, y + 8, 22, 600, INK, width=640)),
                 T(f"{v['channel']}  ·  {views(v['views'])}  ·  {dur(v['duration'])}", 320, y + 74, 15, 400, INK2)]
        if i == 0:
            kids.append(BOX(1040, y + 8, 120, 30, 'Badge', [T('Top result', 0, 6, 13, 600, '#0B0B0B', width=120, align='center')], fill=AMBER, r=15))
    kids.append(RAIL('screen'))
    return SCREEN('Video · search', kids)


def subs():
    chans = [('UCXKouECowMMRtZBm0SxLwZA', 'Improbable Matter'), ('UC_iD0xppBwwsrM9DegC5cQQ', 'Jon Gjengset'), ('UCXrBsphhnDzaUnVr4Nt4DpA', 'space to live'),
             ('UCv6k5WVENPhHXosNoPBlMXA', 'Fragmenta Vitae'), ('UCFDGPQ06YvJNOal6G_-WBTw', 'Harmony Jazz'), ('UCgOt1ywVc-aAe5zLBFjHtww', 'Hank Orion')]
    kids = [*topbar('Subscriptions', 'Subscriptions')]
    for i, (c, n) in enumerate(chans):
        x = 56 + i * 184
        kids += [IMG(av(c), x + 42, 140, 96, 96, r=48), T(n, x, 246, 14, 500, INK2, width=180, align='center')]
    kids += [T('NEW', 56, 292, 12, 600, INK2, ls=1.6), vcard(56, 318, 'gwOrbr8KWDs'), vcard(418, 318, 'tCY7p6dVAGE'), vcard(780, 318, 'evLObxKOiEQ'), RAIL('screen')]
    return SCREEN('Video · subscriptions', kids)


def channel():
    c = 'UCXKouECowMMRtZBm0SxLwZA'
    kids = [IMG(VA + 'img/banner-' + c + '.jpg', 0, 0, W, 240), GRAD(0, 80, W, 160, ['#00000000', '#000000'], (0, 0), (0, 1)),
            STATUS(''), IMG(av(c), 56, 170, 120, 120, r=60), T('Improbable Matter', 196, 196, 36, 700, INK, ls=-1), T('48K subscribers  ·  62 videos', 198, 244, 16, 400, INK2),
            PILL('Subscribed', 940, 206, 170, 48, icon='check'),
            vcard(56, 316, 'gwOrbr8KWDs'), vcard(418, 316, 'mxmxZI2Ltvs'), vcard(780, 316, '2DzKXN1pcwY'), RAIL('screen')]
    return SCREEN('Video · channel', kids)


def player():
    v = BY['t5-NlTpmOhw']
    kids = [IMG(th('t5-NlTpmOhw'), 0, 0, W, H), GRAD(0, 0, W, 160, ['#000000B3', '#00000000'], (0, 0), (0, 1)),
            GRAD(0, 480, W, 240, ['#00000000', '#000000D9'], (0, 0), (0, 1)),
            BTN('back', 40, 32, 56, size=22), T(v['title'], 112, 44, 20, 600, INK, width=900),
            BTN('rewind', 440, 316, 72, size=28), BOX(564, 300, 104, 104, 'Play', [I('pause', 32, 32, 40, '#0B0B0B')], fill=INK, r=52), BTN('forward', 720, 316, 72, size=28),
            T('6:42', 40, 616, 15, 600, INK), R(100, 624, 1000, 6, '#FFFFFF33', 3), R(100, 624, 410, 6, RED, 3), E(500, 618, 18, 18, INK), T('17:59', 1112, 616, 15, 600, INK2),
            PILL('Captions', 40, 650, 140, 48, icon='captions'), PILL('1×', 190, 650, 70, 48), PILL('Summary', 1036, 650, 160, 48, icon='sparkle')]
    return SCREEN('Video · player (controls shown)', kids)


def watch():
    v = BY['t5-NlTpmOhw']
    kids = [*[IMG(th('t5-NlTpmOhw'), -200, -200, 1680, 945, name='Thumbnail, blurred')], BOX(0, 0, W, H, 'Blur', fill='#000000B3', effects=[{'type': 'backgroundBlur', 'radius': 90}]),
            STATUS(''), IMG(th('t5-NlTpmOhw'), 56, 72, 720, 405, r=28), BTN('back', 72, 88, 52, size=20), BOX(380, 238, 80, 80, 'Play', [I('play', 26, 24, 32, '#0B0B0B')], fill=INK, r=40),
            T(v['title'], 56, 500, 26, 700, INK, width=720, ls=-0.5),
            IMG(av(v['channel_id']), 56, 580, 48, 48, r=24), T(v['channel'], 118, 584, 17, 600, INK), T('1.2K subscribers', 118, 608, 14, 400, INK2),
            PILL('Subscribe', 640, 584, 136, 44, active=True),
            G(808, 72, 352, 604, r=30, name='Up next', children=[T('UP NEXT', 22, 22, 12, 600, INK2, ls=1.6)] + sum(
                [[IMG(th(x), 22, 52 + i * 108, 150, 84, r=14), clamp(T(BY[x]['title'], 186, 54 + i * 108, 14, 600, INK, width=148, lh=18), 3), T(BY[x]['channel'], 186, 110 + i * 108, 12, 400, INK2, width=148)]
                 for i, x in enumerate(['7_eajtCx36I', 'ydyOKIzOp5I', 'evLObxKOiEQ', 'pEK4Xjxs2Bg', 'tAjjJtN7wj4'])], []), **FROST),
            RAIL('screen')]
    return SCREEN('Video · watch page', kids)


def summary():
    kids = [IMG(th('gwOrbr8KWDs'), -200, -200, 1680, 945), BOX(0, 0, W, H, 'Blur', fill='#000000C0', effects=[{'type': 'backgroundBlur', 'radius': 90}]),
            STATUS(''), BTN('back', 56, 64, 52, size=20), T('Summary', 124, 72, 30, 700, INK),
            IMG(th('gwOrbr8KWDs'), 56, 140, 400, 225, r=24), T('How nuclear fusion works (3) — magnetic confinement, tokamaks', 56, 384, 20, 600, INK, width=400),
            T('23:55  ·  Improbable Matter', 56, 448, 14, 400, INK2),
            G(488, 140, 672, 536, r=32, name='Summary', children=[I('sparkle', 26, 26, 22, AMBER), T('IN SHORT', 58, 28, 12, 600, INK2, ls=1.6)] + sum(
                [[T(t, 26, 70 + i * 92, 13, 600, AMBER), T(s, 96, 66 + i * 92, 18, 500, INK, width=540, lh=25)] for i, (t, s) in enumerate([
                    ('0:00', 'Plasma is too hot for any wall, so it is held by magnetic fields instead.'),
                    ('4:12', 'A tokamak twists the field into a ring so particles never reach the edge.'),
                    ('11:30', 'Turbulence leaks heat; bigger machines leak proportionally less.'),
                    ('18:05', 'ITER should show more fusion power out than heating power in.'),
                    ('21:40', 'Practical reactors still need materials that survive the neutrons.')])], []), **FROST),
            RAIL('screen')]
    return SCREEN('Video · summary', kids)


def comments():
    cs = [('Alex', 'The tokamak animation at 4:12 finally made it click for me.', '214'), ('Marta', 'Could you do one on stellarators next?', '96'),
          ('Ivan', 'Best explanation of magnetic confinement on the internet.', '58'), ('Sofia', 'Watched it twice. The part about turbulence is gold.', '31')]
    kids = [IMG(th('gwOrbr8KWDs'), -200, -200, 1680, 945), BOX(0, 0, W, H, 'Blur', fill='#000000C0', effects=[{'type': 'backgroundBlur', 'radius': 90}]),
            STATUS(''), BTN('back', 56, 64, 52, size=20), T('Comments', 124, 72, 30, 700, INK), PILL('Top', 940, 68, 100, 44, active=True), PILL('Newest', 1050, 68, 110, 44)]
    for i, (n, t, l) in enumerate(cs):
        y = 140 + i * 132
        kids.append(G(56, y, 1104, 116, r=28, name='Comment', children=[E(22, 22, 44, 44, ['#FF9A3C', '#8FD3FF', '#5EE39A', '#FF5A4F'][i]), T(n[0], 22, 32, 18, 700, '#0B0B0B', width=44, align='center'),
            T(n, 84, 20, 15, 600, INK2), T(t, 84, 44, 19, 500, INK, width=860), I('thumbsup', 980, 44, 20, INK2), T(l, 1010, 44, 15, 500, INK2), T('Reply', 1050, 44, 15, 600, INK)], **FROST))
    kids.append(RAIL('screen'))
    return SCREEN('Video · comments', kids)


def library():
    kids = [*topbar('Library', 'Library'),
            T('WATCH LATER', 56, 146, 12, 600, INK2, ls=1.6), vcard(56, 172, 'pEK4Xjxs2Bg', 260), vcard(334, 172, 'tAjjJtN7wj4', 260), vcard(612, 172, 'xpfGkudyhhE', 260), vcard(890, 172, '9efT-kbclyE', 260),
            T('HISTORY', 56, 436, 12, 600, INK2, ls=1.6), vcard(56, 462, 'ROYk9_7Dyrk', 260), vcard(334, 462, 'FUFWGhuHwh8', 260), vcard(612, 462, 'mh6T_SEDN3Q', 260), vcard(890, 462, 'E7r0wUHrgjM', 260),
            RAIL('screen')]
    return SCREEN('Video · library', kids)


def shorts():
    kids = [IMG(th('ydyOKIzOp5I'), -300, -100, 1600, 900), BOX(0, 0, W, H, 'Blur', fill='#000000B3', effects=[{'type': 'backgroundBlur', 'radius': 80}]),
            STATUS(''), BOX(440, 24, 400, 672, 'Short', [IMG(th('ydyOKIzOp5I'), -400, 0, 1195, 672)], r=32, clip=True),
            GRAD(440, 476, 400, 220, ['#00000000', '#000000D9'], (0, 0), (0, 1), r=32),
            T('Walking in Lviv at golden hour', 466, 600, 19, 600, INK, width=340), T('POPtravel', 466, 650, 14, 500, INK2),
            BTN('thumbsup', 868, 380, 60, size=24), T('12K', 868, 446, 13, 600, INK2, width=60, align='center'),
            BTN('comment', 868, 476, 60, size=24), T('318', 868, 542, 13, 600, INK2, width=60, align='center'),
            BTN('share', 868, 572, 60, size=24), BTN('chevron_up', 360, 300, 56, size=22), BTN('chevron_down', 360, 370, 56, size=22), RAIL('screen')]
    return SCREEN('Video · shorts', kids)


def settings():
    rows = [('Quality', 'Auto (up to 1080p)'), ('Captions', 'Off'), ('Skip sponsors', 'On'), ('Autoplay next', 'On'), ('Account', 'Signed in')]
    kids = [*topbar('Video settings', ''), G(56, 140, 1104, 540, r=32, name='Settings', children=sum(
        [[T(a, 28, 28 + i * 100, 20, 600, INK), T(b, 28, 60 + i * 100, 15, 400, INK2), I('chevron', 1050, 40 + i * 100, 22, INK2), R(28, 96 + i * 100, 1048, 1, '#FFFFFF14')]
         for i, (a, b) in enumerate(rows)], []), **FROST), RAIL('screen')]
    return SCREEN('Video · settings', kids)


def build(doc):
    doc.page('Video')
    doc.clear_page()
    screens = [hero_feature(), video_home(), search(), subs(), channel(), player(), watch(), summary(), comments(), library(), shorts(), settings()]
    ids = []
    for i, s in enumerate(screens):
        ids.append(doc.build(s, (i % 2) * 1400, (i // 2) * 840))
    return ids


if __name__ == '__main__':
    d = Doc()
    ids = build(d)
    d.save()
    for i, x in enumerate(ids):
        d.shot([x], f'/Volumes/Builds/tmp/fc/v{i}.png')
    print(ids)
