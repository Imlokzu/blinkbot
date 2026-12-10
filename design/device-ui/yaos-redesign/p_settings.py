from kit import *

FROST = dict(tint='#FFFFFF1A', blur=48, edge='#FFFFFF2E')
NAV = [('wifi', 'Wi-Fi'), ('volume', 'Sound'), ('sun', 'Display'), ('mic', 'Voice'), ('shield', 'Privacy'), ('globe', 'Accounts'), ('screen', 'Video'), ('info', 'About')]


def frame(active, title, body):
    nav = []
    for i, (ic, n) in enumerate(NAV):
        y = 20 + i * 64
        on = n == active
        if on:
            nav.append(R(12, y - 6, 252, 56, INK, 28))
        nav += [I(ic, 32, y + 10, 22, '#0B0B0B' if on else INK2), T(n, 70, y + 10, 18, 600 if on else 500, '#0B0B0B' if on else INK)]
    kids = [IMG('c_overcast.jpg', 0, 0, W, H), BOX(0, 0, W, H, 'Frost', fill='#000000B3', effects=[{'type': 'backgroundBlur', 'radius': 60}]),
            STATUS('Settings', '14:32'), G(40, 72, 276, 540, r=32, name='Sections', children=nav, **FROST),
            T(title, 348, 72, 36, 600, INK, ls=-1), *body, RAIL('info' if active == 'About' else 'grip')]
    return SCREEN('Settings · ' + active, kids)


def rows(y0, items, x=348, w=812):
    kids = []
    for i, it in enumerate(items):
        n, s, ctl = it
        y = 20 + i * 84
        c = [T(n, 26, y + 6, 19, 600, INK), T(s, 26, y + 36, 14, 400, INK2, width=w - 200)]
        if ctl == 'on' or ctl == 'off':
            on = ctl == 'on'
            c.append(BOX(w - 98, y + 14, 72, 40, 'Switch', [E(36 if on else 4, 4, 32, 32, '#0B0B0B' if on else INK2)], fill=AMBER if on else '#FFFFFF26', r=20))
        elif ctl == 'chev':
            c.append(I('chevron', w - 50, y + 22, 22, INK2))
        elif isinstance(ctl, str):
            c.append(T(ctl, w - 220, y + 22, 16, 500, INK2, width=190, align='right'))
        kids += c
        if i < len(items) - 1:
            kids.append(R(26, y + 72, w - 52, 1, '#FFFFFF14'))
    return G(x, y0, w, 20 + len(items) * 84, r=32, name='Rows', children=kids, **FROST)


def slider_row(x, y, w, icon, label, v):
    return G(x, y, w, 110, r=32, name=label, children=[I(icon, 26, 24, 22, INK2), T(label, 60, 24, 18, 600, INK), T(f'{int(v * 100)}%', w - 90, 24, 18, 600, INK2, width=64, align='right'),
                                                       R(26, 72, w - 52, 10, '#FFFFFF26', 5), R(26, 72, (w - 52) * v, 10, INK, 5), E(26 + (w - 52) * v - 13, 64, 26, 26, INK)], **FROST)


def build(doc):
    doc.page('Settings')
    doc.clear_page()
    screens = [
        frame('Wi-Fi', 'Wi-Fi', [rows(132, [('Wi-Fi', 'Connected to Home 5G', 'on'), ('Home 5G', 'Strong signal  ·  192.168.1.42', 'chev'), ('Home', 'Saved', 'chev'), ('Other network', 'Join a hidden network', 'chev')])]),
        frame('Sound', 'Sound', [slider_row(348, 132, 812, 'volume', 'Volume', 0.6), slider_row(348, 258, 812, 'moon', 'Night volume', 0.25),
                                 rows(384, [('Alarm sound', 'Sunrise chimes', 'chev'), ('Touch sounds', 'Soft clicks', 'off')])]),
        frame('Display', 'Display', [slider_row(348, 132, 812, 'sun', 'Brightness', 0.8),
                                     rows(258, [('Auto brightness', 'Follows the room light', 'on'), ('Night mode', 'Dim red clock 22:00–07:00', 'on'), ('Wallpaper', 'Live weather sky', 'chev'), ('Frosted glass', 'Blur behind cards and panels', 'on')])]),
        frame('Voice', 'Voice', [rows(132, [('Wake word', '“Blink”', 'chev'), ('Voice', 'Calm, Ukrainian', 'chev'), ('Answer on screen', 'Show the answer as text too', 'on'), ('Continuous conversation', 'Keep listening for 8 s after an answer', 'off')])]),
        frame('Privacy', 'Privacy', [rows(132, [('Microphone', 'On  ·  press the top button to mute', 'on'), ('Voice history', 'Kept for 7 days', 'chev'), ('Camera', 'Not present on this device', '—'), ('Delete my data', 'Everything stored on the device', 'chev')])]),
        frame('Accounts', 'Accounts', [rows(132, [('YouTube', 'Signed in as Olena', 'chev'), ('Spotify', 'Not connected', 'chev'), ('Telegram', 'Messages from 3 chats', 'chev'), ('Calendar', 'Google · 2 calendars', 'chev')])]),
        frame('Video', 'Video', [rows(132, [('Quality', 'Auto (up to 1080p)', 'chev'), ('Skip sponsors', 'Jump over sponsor segments', 'on'), ('Captions', 'When the video has them', 'off'), ('Autoplay next', 'Play the next video', 'on')])]),
        frame('About', 'About', [G(348, 132, 812, 160, r=32, name='Device', children=[R(26, 26, 108, 108, '#FFFFFF14', 28), T('Blink', 160, 34, 30, 700, INK), T('Orange Pi 5  ·  8 GB  ·  5" 1280×720', 162, 78, 16, 400, INK2),
                                                                                   R(162, 116, 400, 6, '#FFFFFF26', 3), R(162, 116, 90, 6, INK, 3), T('12 of 64 GB', 580, 108, 14, 500, INK2)], **FROST),
                                 rows(310, [('Version 0.5.0', 'Up to date, checked today', 'Check'), ('Network', '192.168.1.42  ·  blink.local', 'chev'), ('Restart', '', 'chev')])]),
    ]
    ids = []
    for i, s in enumerate(screens):
        ids.append(doc.build(s, (i % 2) * 1400, (i // 2) * 840))
    return ids


if __name__ == '__main__':
    d = Doc()
    ids = build(d)
    d.save()
    for i, x in enumerate(ids):
        d.shot([x], f'/Volumes/Builds/tmp/fc/s{i}.png')
    print(ids)
