from kit import *

FROST = dict(tint='#FFFFFF1A', blur=48, edge='#FFFFFF2E')


def widgets(y=520, x=64):
    """Home widget row: weather (live sky), music, timer — frosted glass."""
    return [
        BOX(x, y, 300, 152, 'Weather widget', [IMG('c_rain.jpg', -60, -40, 420, 236), GRAD(0, 0, 300, 152, ['#00000000', '#000000B3'], (0, 0), (0, 1)),
            T('+8°', 20, 54, 56, 200, INK, ls=-2), T('Light rain', 22, 116, 15, 500, INK2), I('rain', 254, 20, 26, ICE)], r=30, clip=True,
            stroke='#FFFFFF2E', strokeWeight=1, strokeAlign='inside'),
        G(x + 316, y, 420, 152, r=30, name='Music widget', children=[
            IMG('album1_sq.jpg', 16, 16, 120, 120, r=20), T('Gradient Flow', 152, 26, 20, 600, INK), T('Chillstep', 152, 54, 15, 400, INK2),
            BTN('prev', 152, 88, 44, size=18), BTN('pause', 206, 82, 56, active=True, size=22), BTN('next', 272, 88, 44, size=18),
            R(152, 140, 250, 3, '#FFFFFF2E', 2), R(152, 140, 90, 3, INK, 2)], **FROST),
        G(x + 752, y, 300, 152, r=30, name='Timer widget', children=[
            I('timer', 20, 20, 22, AMBER), T('Pasta', 52, 21, 15, 600, INK2),
            T('07:42', 20, 58, 56, 200, INK, ls=-1), R(20, 128, 260, 4, '#FFFFFF2E', 2), R(20, 128, 170, 4, AMBER, 2)], **FROST)]


def thin_clock(text='14:32', y=96, size=300, color=INK, weight=200, ls=-10):
    return T(text, 20, y, size, weight, color, width=1140, align='center', ls=ls, name='Clock')


def home_ice():
    kids = [IMG('icy.jpg', 0, 0, W, H, name='Wallpaper · video loop'),
            STATUS('Lviv  ·  Thursday, 10 December'),
            thin_clock(), T('Thursday, 10 December   ·   +8°  Light rain', 20, 402, 20, 400, INK2, width=1140, align='center'),
            *widgets(), RAIL('home')]
    return SCREEN('Home · ice light clock', kids)


def home_ribbons():
    kids = [IMG('ribbons.jpg', 0, 0, W, H, name='Wallpaper · video loop'),
            GRAD(0, 0, W, H, ['#000000B3', '#00000000'], (0, 0.5), (0.7, 0.5)),
            STATUS('Lviv  ·  Thursday, 10 December'),
            T('14', 64, 60, 260, 200, INK, ls=-8), T('32', 64, 290, 260, 200, AMBER, ls=-8),
            T('Thu 10 Dec', 70, 560, 22, 500, INK2),
            G(800, 420, 360, 252, r=30, name='Next up', children=[
                I('calendar', 22, 22, 20, AMBER), T('NEXT', 52, 24, 12, 600, INK2, ls=1.6),
                T('Standup', 22, 64, 28, 600, INK), T('15:00  ·  in 28 min', 22, 104, 16, 400, INK2),
                R(22, 146, 316, 1, '#FFFFFF1A'), I('rain', 22, 166, 22, ICE), T('+8°  Rain stops at 15:10', 56, 168, 16, 500, INK2),
                I('alarm', 22, 206, 22, INK2), T('Alarm 07:00', 56, 208, 16, 500, INK2)], **FROST),
            RAIL('home')]
    return SCREEN('Home · copper ribbons clock', kids)


def home_chrome():
    kids = [IMG('chrome.jpg', 0, 0, W, H, name='Wallpaper · liquid chrome loop'), R(0, 0, W, H, '#00000066'),
            STATUS('Lviv  ·  Thursday, 10 December'),
            thin_clock('14:32', 150, 260, INK, 700, -6),
            T('+8°  ·  Light rain', 20, 430, 22, 500, INK2, width=1140, align='center'),
            RAIL('home')]
    return SCREEN('Home · heavy clock on chrome', kids)


def home_split():
    import math
    ticks = []
    for i in range(60):
        a = math.radians(i * 6)
        r1, r2 = (150, 170) if i % 5 == 0 else (160, 170)
        ticks.append(V(f'M{200 + r1 * math.sin(a):.1f} {200 - r1 * math.cos(a):.1f} L{200 + r2 * math.sin(a):.1f} {200 - r2 * math.cos(a):.1f}', 0, 0,
                       stroke=INK if i % 5 == 0 else INK3, weight=3 if i % 5 == 0 else 1.5))
    def hand(deg, ln, w, c):
        a = math.radians(deg)
        return V(f'M200 200 L{200 + ln * math.sin(a):.1f} {200 - ln * math.cos(a):.1f}', 0, 0, stroke=c, weight=w)
    dial = BOX(80, 120, 400, 400, 'Analog', [E(20, 20, 360, 360, '#FFFFFF08', stroke='#FFFFFF1F', strokeWeight=1), *ticks,
                                             hand(14 * 30 + 16, 100, 7, INK), hand(32 * 6, 150, 4, INK), hand(200, 160, 2, AMBER), E(190, 190, 20, 20, AMBER)])
    kids = [GRAD(0, 0, W, H, ['#0B1520', '#000000'], (0.2, 0), (0.6, 1)), STATUS('Lviv  ·  Thursday, 10 December'), dial,
            T('14:32', 560, 150, 140, 200, INK, ls=-5), T('Thursday, 10 December', 566, 310, 22, 500, INK2),
            BOX(560, 380, 280, 140, 'Weather', [IMG('c_rain.jpg', -100, -40, 480, 270), GRAD(0, 0, 280, 140, ['#00000000', '#000000B3'], (0, 0), (0, 1)),
                T('+8°', 20, 46, 52, 200, INK), T('Light rain', 22, 106, 14, 500, INK2)], r=28, clip=True),
            G(856, 380, 300, 140, r=28, name='Room', children=[I('globe', 20, 20, 20, INK2), T('ROOM', 48, 22, 12, 600, INK2, ls=1.6),
                T('+22°', 20, 50, 44, 300, INK), T('Humidity 41%', 22, 106, 14, 500, INK2)], **FROST),
            RAIL('home')]
    return SCREEN('Home · analog + weather card', kids)


def night_clock():
    kids = [T('07:00 alarm', 20, 120, 18, 500, '#FF5A3C66', width=1140, align='center'),
            thin_clock('02:47', 170, 300, '#FF5A3C', 200, -10),
            T('Do not disturb until 07:00', 20, 520, 18, 500, '#FF5A3C59', width=1140, align='center'),
            BOX(1196, 24, 64, 672, 'Rail (hidden at night)', [])]
    return SCREEN('Night clock · dim red, no rail', kids)


def controls():
    def slider(x, y, icon, label, v):
        return G(x, y, 160, 420, r=40, name=label, children=[
            BOX(0, 420 * (1 - v), 160, 420 * v, 'Level', fill='#F4F3EFE6'),
            I(icon, 64, 360, 32, '#0B0B0B'), T(f'{int(v * 100)}%', 0, 24, 18, 600, INK if v < 0.9 else '#0B0B0B', width=160, align='center')], **FROST)

    def tile(x, y, icon, label, sub, on):
        kids = [BOX(20, 20, 48, 48, 'Icon', [I(icon, 12, 12, 24, '#0B0B0B' if on else INK)], fill=AMBER if on else '#FFFFFF1F', r=24),
                T(label, 20, 88, 19, 600, INK), T(sub, 20, 116, 14, 400, INK2)]
        return G(x, y, 250, 160, r=34, name=label, children=kids, **FROST)
    kids = [IMG('icy.jpg', 0, 0, W, H), T('14:32', 20, 96, 300, 200, INK, width=1140, align='center', ls=-10),
            BOX(0, 0, W, H, 'Frost', fill='#00000080', effects=[{'type': 'backgroundBlur', 'radius': 40}]),
            STATUS('Controls', '14:32'),
            tile(64, 96, 'wifi', 'Wi-Fi', 'Home 5G', True), tile(330, 96, 'moon', 'Night', 'From 22:00', False),
            tile(64, 272, 'dnd', 'Do not disturb', 'Off', False), tile(330, 272, 'mic', 'Microphone', 'Listening for “Blink”', True),
            tile(64, 448, 'screen', 'Screen', 'Clock when idle', False), tile(330, 448, 'focus', 'Focus', 'Off', False),
            slider(640, 120, 'sun', 'Brightness', 0.8), slider(820, 120, 'volume', 'Volume', 0.6),
            G(1000, 120, 160, 420, r=40, name='Now playing', children=[IMG('album1_sq.jpg', 20, 20, 120, 120, r=22), T('Gradient Flow', 20, 160, 16, 600, INK, width=130),
                T('Chillstep', 20, 204, 13, 400, INK2), BTN('pause', 52, 300, 56, active=True, size=22)], **FROST),
            T('Swipe up to close', 640, 600, 14, 500, INK3, width=520, align='center'),
            RAIL('sliders')]
    return SCREEN('Controls · frosted over the clock', kids)


def timers():
    import math
    ring = V(f'M200 20 A180 180 0 1 1 {200 + 180 * math.sin(math.radians(250)):.1f} {200 - 180 * math.cos(math.radians(250)):.1f}', 0, 0,
             stroke=AMBER, weight=14, name='Progress')
    kids = [GRAD(0, 0, W, H, ['#1A1006', '#000000'], (0.3, 0), (0.6, 1)), STATUS('Timers', '14:32'),
            BOX(80, 110, 400, 400, 'Ring', [E(20, 20, 360, 360, 'none', stroke='#FFFFFF1A', strokeWeight=14), ring,
                T('07:42', 0, 150, 92, 200, INK, width=400, align='center', ls=-3), T('Pasta  ·  of 10:00', 0, 262, 17, 500, INK2, width=400, align='center')]),
            BTN('pause', 210, 560, 72, active=True, size=28), BTN('plus', 298, 568, 56, size=22, name='+1 min'),
            T('OTHERS', 580, 116, 12, 600, INK2, ls=1.6),
            G(580, 142, 580, 96, r=30, name='Timer', children=[T('Tea', 24, 20, 18, 600, INK), T('02:51', 24, 46, 30, 300, INK), BTN('pause', 500, 20, 56, size=20)], **FROST),
            G(580, 254, 580, 96, r=30, name='Timer', children=[T('Washing machine', 24, 20, 18, 600, INK), T('38:07', 24, 46, 30, 300, INK), BTN('pause', 500, 20, 56, size=20)], **FROST),
            PILL('New timer', 580, 374, 170, icon='plus'),
            RAIL('home')]
    return SCREEN('Timers', kids)


def alarm():
    def row(y, t, rep, on):
        return G(560, y, 600, 112, r=32, name='Alarm', children=[
            T(t, 26, 18, 52, 200 if on else 200, INK if on else INK3, ls=-1), T(rep, 28, 80, 14, 500, INK2 if on else INK3),
            BOX(500, 38, 72, 40, 'Switch', [E(36 if on else 4, 4, 32, 32, '#0B0B0B' if on else INK2)], fill=AMBER if on else '#FFFFFF26', r=20)], **FROST)
    kids = [IMG('c_sunset.jpg', 0, 0, W, H), GRAD(0, 0, W, H, ['#000000E6', '#00000066'], (0, 0.5), (1, 0.5)), STATUS('Alarm', '14:32'),
            T('Next alarm', 64, 120, 20, 500, INK2), T('07:00', 56, 150, 180, 200, INK, ls=-6),
            T('Tomorrow  ·  in 16 h 28 min', 64, 360, 20, 500, INK2), T('Sunrise light starts at 06:40', 64, 396, 16, 400, AMBER),
            row(110, '07:00', 'Weekdays  ·  sunrise light', True), row(238, '08:30', 'Weekends', False), row(366, '13:00', 'Once', False),
            PILL('New alarm', 560, 500, 170, icon='plus'), RAIL('home')]
    return SCREEN('Alarm · sunrise backdrop', kids)


def ringing():
    kids = [IMG('c_sunset.jpg', 0, 0, W, H), GRAD(0, 380, W, 340, ['#00000000', '#000000E6'], (0, 0), (0, 1)),
            T('07:00', 20, 120, 300, 200, INK, width=1140, align='center', ls=-10),
            T('Good morning · +8° and light rain today', 20, 430, 22, 500, INK2, width=1140, align='center'),
            PILL('Snooze 9 min', 340, 540, 240, 72, size=19), PILL('Stop', 600, 540, 240, 72, active=True, size=19)]
    return SCREEN('Alarm · ringing', kids)


def message():
    kids = [IMG('icy.jpg', 0, 0, W, H), thin_clock(), *widgets(),
            G(240, 40, 760, 120, r=34, name='Telegram notification', tint='#141A20B3', blur=50, children=[
                E(22, 26, 68, 68, '#2AABEE'), T('O', 22, 40, 30, 700, INK, width=68, align='center'),
                T('Olia  ·  Telegram', 110, 26, 15, 600, INK2), T('Are you coming to lunch at 13?', 110, 52, 22, 600, INK, width=440),
                PILL('Reply', 610, 36, 120, 48, icon='mic')]),
            RAIL('home')]
    return SCREEN('Message · frosted banner over Home', kids)


def day():
    ev = [('09:30', 'Standup', 'Online', False), ('13:00', 'Lunch with Olia', 'Market Square Cafe', True), ('18:00', 'Workout', 'Gym', False), ('21:00', 'Call Mom', '', False)]
    rows = []
    for i, (t, n, s, now) in enumerate(ev):
        y = 24 + i * 100
        rows += [T(t, 24, y + 6, 22, 300, AMBER if now else INK2), R(110, y, 3, 76, AMBER if now else '#FFFFFF26', 2),
                 T(n, 132, y + 4, 22, 600, INK), T(s, 132, y + 38, 15, 400, INK2)]
    kids = [IMG('c_partly.jpg', 0, 0, W, H), R(0, 0, W, H, '#00000099'), STATUS('Today', '14:32'),
            T('Good afternoon', 64, 96, 52, 600, INK, ls=-1.5), T('Three events, +8° and rain until 15:10.', 64, 164, 22, 400, INK2),
            G(64, 230, 560, 420, r=32, name='Agenda', children=rows, **FROST),
            G(656, 230, 504, 200, r=32, name='Weather', children=[I('rain', 24, 24, 26, ICE), T('+8°', 24, 64, 72, 200, INK, ls=-2), T('Rain stops at 15:10, then cloudy', 24, 156, 16, 400, INK2)], **FROST),
            G(656, 450, 504, 200, r=32, name='Reminders', children=[I('check', 24, 24, 22, GREEN), T('Buy milk', 60, 24, 18, 500, INK), I('check', 24, 64, 22, INK3), T('Return the book', 60, 64, 18, 500, INK2), I('check', 24, 104, 22, INK3), T('Water the plants', 60, 104, 18, 500, INK2)], **FROST),
            RAIL('home')]
    return SCREEN('Day · morning brief', kids)


def listening():
    kids = [IMG('icy.jpg', 0, 0, W, H), thin_clock(), BOX(0, 0, W, H, 'Frost', fill='#0000008C', effects=[{'type': 'backgroundBlur', 'radius': 50}]),
            E(470, 150, 240, 240, '#8FD3FF', name='Glow', effects=[{'type': 'layerBlur', 'radius': 60}]),
            E(510, 190, 160, 160, '#FFFFFF', name='Orb'),
            T('Listening…', 20, 440, 40, 500, INK, width=1140, align='center'),
            T('“What’s the weather tomorrow?”', 20, 500, 24, 400, INK2, width=1140, align='center'),
            RAIL('home')]
    return SCREEN('Voice · listening', kids)


def offline():
    kids = [GRAD(0, 0, W, H, ['#141414', '#000000'], (0.5, 0), (0.5, 1)), STATUS('Lviv'),
            BOX(530, 160, 120, 120, 'Icon', [I('wifi_off', 30, 30, 60, INK2)], fill='#FFFFFF14', r=60),
            T('No internet', 20, 310, 44, 600, INK, width=1140, align='center'),
            T('Clock, timers and alarms still work. Music and weather come back on their own.', 240, 376, 19, 400, INK2, width=700, align='center'),
            PILL('Wi-Fi settings', 495, 470, 190, active=True, icon='wifi'), RAIL('home')]
    return SCREEN('Offline', kids)


def setup():
    kids = [IMG('c_sun.jpg', 0, 0, W, H), R(0, 0, W, H, '#00000099'), STATUS(''),
            T('Hello. I’m Blink.', 64, 120, 64, 600, INK, ls=-2), T('Let’s connect to Wi-Fi to get started.', 64, 206, 24, 400, INK2),
            G(64, 290, 560, 340, r=32, name='Networks', children=[
                *sum([[I('wifi', 24, 28 + i * 72, 24, INK), T(n, 64, 28 + i * 72, 19, 600 if i == 0 else 500, INK), T(s, 420, 30 + i * 72, 14, 500, INK2, width=110, align='right'), R(24, 76 + i * 72, 512, 1, '#FFFFFF14')]
                      for i, (n, s) in enumerate([('Home 5G', 'Saved'), ('Home', ''), ('Neighbour', 'Locked'), ('Cafe Guest', 'Open')])], [])], **FROST),
            G(660, 290, 500, 340, r=32, name='Or use the phone', children=[R(150, 30, 200, 200, INK, 20), T('Or scan with the Blink app', 0, 260, 18, 500, INK, width=500, align='center'), T('Settings come over in one step', 0, 290, 15, 400, INK2, width=500, align='center')], **FROST)]
    return SCREEN('Setup · first run', kids)


def build(doc):
    doc.page('Home & system')
    doc.clear_page()
    screens = [home_ice(), home_ribbons(), home_chrome(), home_split(), night_clock(), controls(), timers(), alarm(), ringing(),
               message(), day(), listening(), offline(), setup()]
    ids = []
    for i, s in enumerate(screens):
        ids.append(doc.build(s, (i % 2) * 1400, (i // 2) * 840))
    return ids


if __name__ == '__main__':
    d = Doc()
    ids = build(d)
    d.save()
    for i, x in enumerate(ids):
        d.shot([x], f'/Volumes/Builds/tmp/fc/h{i}.png')
    print(ids)
