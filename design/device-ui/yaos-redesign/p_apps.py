from kit import *

AI = '/Volumes/Builds/claude-bot/shell/wt-uiwave/device-shell/ui/assets/app-icons/'
FROST = dict(tint='#FFFFFF1A', blur=48, edge='#FFFFFF2E')
APPS = [('weather', 'Weather'), ('youtube', 'Video'), ('youtube-music', 'Music'), ('spotify', 'Spotify'), ('radio', 'Radio'), ('alarm', 'Alarm'),
        ('hourglass', 'Timers'), ('calendar', 'Calendar'), ('checklist', 'Shopping'), ('note', 'Notes'), ('convert', 'Converter'), ('tomato', 'Focus'),
        ('telegram', 'Telegram'), ('home', 'Smart home'), ('notebook', 'Recipes'), ('gear', 'Settings')]


def wall(img='c_partly.jpg', dim='#000000A6', blur=60):
    return [IMG(img, 0, 0, W, H), BOX(0, 0, W, H, 'Frost', fill=dim, effects=[{'type': 'backgroundBlur', 'radius': blur}])]


def apps():
    kids = [*wall(), STATUS('Apps', '14:32'), T('Apps', 64, 70, 40, 600, INK, ls=-1), PILL('Store', 1040, 72, 120, 48, icon='bag')]
    for i, (ic, n) in enumerate(APPS):
        x = 64 + (i % 8) * 138; y = 150 + (i // 8) * 196
        kids += [IMG(AI + ic + '.png', x + 14, y, 104, 104, r=30), T(n, x, y + 118, 15, 500, INK, width=132, align='center')]
    kids += [G(64, 560, 1096, 112, r=32, name='Suggested', children=[I('sparkle', 24, 24, 20, AMBER), T('SUGGESTED NOW', 54, 26, 12, 600, INK2, ls=1.6),
             T('Rain until 15:10 — Timers and Recipes are good for an afternoon in.', 24, 60, 18, 500, INK)], **FROST), RAIL('grip')]
    return SCREEN('Apps · grid over frosted wallpaper', kids)


def store():
    feat = BOX(64, 140, 700, 300, 'Featured', [IMG('c_sunset.jpg', 0, 0, 700, 300), GRAD(0, 0, 700, 300, ['#000000D9', '#00000000'], (0, 0.5), (0.8, 0.5)),
                                              T('FEATURED', 32, 40, 12, 700, AMBER, ls=1.6), T('Golden Hour Radio', 32, 66, 38, 700, INK, ls=-1),
                                              T('Live stations that follow the time of day.', 32, 120, 17, 400, INK2, width=360),
                                              PILL('Get', 32, 214, 110, 48, active=True)], r=32, clip=True)
    kids = [*wall('c_sunset.jpg', '#000000B3'), STATUS('Store', '14:32'), T('Store', 64, 70, 40, 600, INK, ls=-1),
            G(820, 72, 340, 52, r=26, name='Search', children=[I('search', 18, 14, 22, INK2), T('Search apps', 52, 14, 17, 500, INK3)], **FROST), feat]
    for i, (ic, n, s) in enumerate([('tomato', 'Focus', 'Pomodoro timer'), ('notebook', 'Recipes', 'Cook along, hands free'), ('home', 'Smart home', 'Lights and plugs')]):
        y = 140 + i * 104
        kids.append(G(788, y, 372, 92, r=26, name='App', children=[IMG(AI + ic + '.png', 14, 14, 64, 64, r=18), T(n, 92, 20, 18, 600, INK), T(s, 92, 46, 14, 400, INK2),
                                                                     PILL('Get', 290, 24, 64, 40)], **FROST))
    kids += [T('POPULAR', 64, 470, 12, 600, INK2, ls=1.6)]
    for i, (ic, n) in enumerate(APPS[:7]):
        kids += [IMG(AI + ic + '.png', 64 + i * 158, 498, 120, 120, r=34), T(n, 64 + i * 158, 628, 15, 500, INK, width=120, align='center')]
    kids.append(RAIL('grip'))
    return SCREEN('Store', kids)


def detail():
    kids = [*wall('c_sunset.jpg', '#000000B3'), STATUS('Store', '14:32'), BTN('back', 64, 64, 52, size=20),
            IMG(AI + 'radio.png', 64, 140, 180, 180, r=48), T('Golden Hour Radio', 276, 150, 44, 700, INK, ls=-1), T('Blink Labs  ·  Music', 278, 210, 18, 400, INK2),
            PILL('Install', 276, 260, 150, 52, active=True), PILL('Try on screen', 438, 260, 190, 52, icon='play'),
            T('4.8 ★   ·   12K installs   ·   2 MB', 64, 352, 17, 500, INK2)]
    for i in range(3):
        kids.append(IMG(['c_sunset.jpg', 'ribbons.jpg', 'icy.jpg'][i], 64 + i * 368, 400, 352, 198, r=24))
    kids += [T('Stations change with the light: calm in the morning, warm at golden hour.', 64, 620, 17, 400, INK2, width=1000), RAIL('grip')]
    return SCREEN('Store · app detail', kids)


def shopping():
    items = [('Milk', True), ('Eggs', False), ('Bread', False), ('Tomatoes', False), ('Coffee beans', True), ('Lemons', False)]
    rows = []
    for i, (n, done) in enumerate(items):
        y = 24 + i * 70
        rows += [BOX(24, y + 6, 36, 36, 'Check', [I('check', 6, 6, 24, '#0B0B0B')] if done else [], fill=GREEN if done else 'none', r=18,
                     stroke='#FFFFFF40' if not done else 'none', strokeWeight=2), T(n, 80, y + 10, 21, 500, INK3 if done else INK),
                 R(24, y + 62, 600, 1, '#FFFFFF14')]
    kids = [*wall('c_partly.jpg', '#000000B3'), STATUS('Shopping', '14:32'), T('Shopping list', 64, 70, 40, 600, INK, ls=-1), T('4 left  ·  shared with Olia', 64, 122, 17, 400, INK2),
            G(64, 170, 650, 470, r=32, name='List', children=rows, **FROST),
            G(746, 170, 414, 200, r=32, name='Add', children=[I('mic', 24, 26, 26, AMBER), T('Say “add oat milk”', 62, 26, 20, 600, INK), T('or type it on your phone', 24, 74, 15, 400, INK2),
                                                              PILL('Add item', 24, 120, 150, 48, icon='plus')], **FROST),
            RAIL('grip')]
    return SCREEN('Shopping list', kids)


def converter():
    keys = '789456123,0⌫'
    kb = []
    for i, k in enumerate(keys):
        x = 24 + (i % 3) * 132; y = 24 + (i // 3) * 104
        kb += [BOX(x, y, 120, 92, 'Key', [T(k, 0, 26, 32, 400, INK, width=120, align='center')], fill='#FFFFFF14', r=26)]
    kids = [*wall('c_clear_night.jpg', '#00000099'), STATUS('Converter', '14:32'),
            G(64, 96, 600, 260, r=32, name='Values', children=[T('KILOGRAMS', 28, 26, 12, 600, INK2, ls=1.6), T('2.5', 26, 46, 72, 300, INK, ls=-2),
                R(28, 140, 544, 1, '#FFFFFF1A'), T('POUNDS', 28, 158, 12, 600, AMBER, ls=1.6), T('5.51', 26, 176, 56, 300, AMBER, ls=-1)], **FROST),
            BOX(64, 380, 600, 96, 'Units', [PILL('Weight', 0, 0, 130, 48, active=True), PILL('Length', 140, 0, 130, 48), PILL('Temp', 280, 0, 110, 48), PILL('Currency', 400, 0, 150, 48)]),
            G(700, 96, 460, 444, r=32, name='Keypad', children=kb, **FROST), RAIL('grip')]
    return SCREEN('Converter', kids)


def build(doc):
    doc.page('Apps')
    doc.clear_page()
    screens = [apps(), store(), detail(), shopping(), converter()]
    ids = []
    for i, s in enumerate(screens):
        ids.append(doc.build(s, (i % 2) * 1400, (i // 2) * 840))
    return ids


if __name__ == '__main__':
    d = Doc()
    ids = build(d)
    d.save()
    for i, x in enumerate(ids):
        d.shot([x], f'/Volumes/Builds/tmp/fc/a{i}.png')
    print(ids)
