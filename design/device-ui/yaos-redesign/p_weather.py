from kit import *

CX = 590  # visual centre of the content area (rail on the right)

HOURS = [('Now', 'rain', '+8°'), ('15', 'rain', '+8°'), ('16', 'cloud', '+9°'), ('17', 'cloud', '+8°'),
         ('18', 'cloud', '+7°'), ('19', 'moon', '+6°'), ('20', 'moon', '+5°'), ('21', 'moon', '+5°'), ('22', 'moon', '+4°')]
DAYS = [('Today', 'rain', 80, 4, 10), ('Fri', 'cloud', 20, 3, 9), ('Sat', 'sun', 0, 2, 12), ('Sun', 'sun', 0, 5, 14),
        ('Mon', 'rain', 60, 6, 11), ('Tue', 'cloud', 30, 4, 9), ('Wed', 'cloud', 10, 1, 7)]

FROST = dict(tint='#FFFFFF1A', blur=48, edge='#FFFFFF2E')


def big_temp(text, y=118, size=380):
    """The YaOS signature: a huge thin numeral that fades out toward the bottom."""
    n = T(text, 20, y, size, 200, INK, width=1140, align='center', ls=-size * 0.045, name='Temperature')
    n['props'].pop('fill')
    n['props']['fills'] = [{'type': 'linearGradient', 'stops': ['#FFFFFFFF', '#FFFFFF33'], 'from': [0.5, 0.15], 'to': [0.5, 1]}]
    return n


def hero(name, bg, temp, cond, sub, chips=True):
    kids = [IMG(bg, 0, 0, W, H, name='Sky · video loop (cloud + falling rain)'),
            GRAD(0, 360, W, 360, ['#00000000', '#000000E6'], (0, 0), (0, 1), name='Fade to black'),
            STATUS('Lviv', '14:32'),
            big_temp(temp),
            T(cond, 20, 548, 40, 400, INK, width=1140, align='center', name='Condition'),
            T(sub, 20, 604, 18, 400, INK2, width=1140, align='center'),
            BOX(CX - 60, 660, 120, 40, 'Swipe hint', [I('chevron_up', 48, 0, 24, INK3), T('Forecast', 0, 22, 12, 500, INK3, width=120, align='center')]),
            RAIL('home')]
    return SCREEN(name, kids)


def hourly(x, y, w, accent=ICE):
    kids = [T('HOURLY', 28, 22, 12, 600, INK2, ls=1.6)]
    step = (w - 56) / len(HOURS)
    for i, (t, ic, tp) in enumerate(HOURS):
        cx = 28 + i * step
        if i == 0:
            kids.append(R(cx - 4, 48, step - 8, 116, '#FFFFFF24', 20, name='Now'))
        kids.append(T(t, cx, 60, 15, 600 if i == 0 else 500, INK if i == 0 else INK2, width=step - 16, align='center'))
        kids.append(I(ic, cx + (step - 16) / 2 - 13, 88, 26, accent if ic == 'rain' else INK))
        kids.append(T(tp, cx, 126, 20, 500, INK, width=step - 16, align='center'))
    return G(x, y, w, 184, r=30, name='Hourly', children=kids, **FROST)


def range_bar(x, y, w, lo, hi, tmin=0, tmax=15):
    a = x + w * (lo - tmin) / (tmax - tmin)
    b = x + w * (hi - tmin) / (tmax - tmin)
    return [R(x, y, w, 6, '#FFFFFF26', 3, name='Track'),
            GRAD(a, y, b - a, 6, [ICE, AMBER], (0, 0.5), (1, 0.5), r=3, name='Range')]


def days(x, y, w=560, h=440):
    rows = [T('7 DAYS', 28, 22, 12, 600, INK2, ls=1.6)]
    for i, (d, ic, p, lo, hi) in enumerate(DAYS):
        ry = 52 + i * 54
        rows += [T(d, 28, ry + 12, 19, 600 if i == 0 else 500, INK),
                 I(ic, 128, ry + 10, 26, ICE if ic == 'rain' else (AMBER if ic == 'sun' else INK)),
                 T(f'{p}%' if p else '', 162, ry + 14, 14, 600, ICE),
                 T(f'+{lo}°', 214, ry + 12, 19, 500, INK2, width=52, align='right'),
                 *range_bar(282, ry + 23, 190, lo, hi),
                 T(f'+{hi}°', 486, ry + 12, 19, 500, INK, width=52)]
        if i < len(DAYS) - 1:
            rows.append(R(28, ry + 52, w - 56, 1, '#FFFFFF1A'))
    return G(x, y, w, h, r=30, name='7 days', children=rows, **FROST)


def tile(x, y, icon, title, value, sub, extra=None, w=272, h=212):
    kids = [I(icon, 24, 24, 18, INK2), T(title.upper(), 50, 25, 12, 600, INK2, ls=1.4),
            T(value, 22, 60, 52, 300, INK, ls=-1), T(sub, 24, h - 52, 14, 400, INK2, width=w - 48)]
    if extra: kids += extra
    return G(x, y, w, h, r=30, name=title, children=kids, **FROST)


def sheet_screen():
    sun_arc = [V('M0 60 C 40 -10, 160 -10, 200 60', 36, 118, 200, 50, stroke='#FFFFFF40', weight=2, name='Sun arc'),
               E(176, 120, 14, 14, AMBER, name='Sun')]
    wind = [E(196, 64, 52, 52, 'none', stroke='#FFFFFF40', strokeWeight=2), V('M0 0 L 14 26', 214, 76, 14, 26, stroke=AMBER, weight=3)]
    kids = [IMG('c_rain.jpg', 0, 0, W, H, name='Sky · video loop'),
            BOX(0, 0, W, H, 'Frost', fill='#00000059', effects=[{'type': 'backgroundBlur', 'radius': 30}]),
            STATUS('Lviv  ·  +8°  Light rain', '14:32'),
            hourly(40, 72, 1124),
            days(40, 272),
            tile(616, 272, 'globe', 'Wind', '4 m/s', 'South-west, gusts to 9', wind),
            tile(892, 272, 'rain', 'Humidity', '91%', 'Dew point +7°'),
            tile(616, 500, 'sun', 'Daylight', '8 h 23', 'Sunrise 07:58 · sunset 16:21', sun_arc, h=212),
            tile(892, 500, 'sparkle', 'Feels like', '+5°', 'Wind makes it feel colder', h=212),
            RAIL('home')]
    # the 7-day card is 440 tall and ends at 712; keep it inside the frame
    kids[4]['height'] = 428
    return SCREEN('Weather · swipe up: forecast (frosted)', kids)


def build(doc):
    doc.page('Weather')
    doc.clear_page()
    screens = [
        hero('Weather · light rain', 'c_rain.jpg', '+8°', 'Light rain', 'Feels like +5°   ·   +10° / +4°   ·   stops at 15:10'),
        sheet_screen(),
        hero('Weather · thunderstorm', 'c_storm.jpg', '+17°', 'Thunderstorm', 'Feels like +15°   ·   gusts to 18 m/s'),
        hero('Weather · heavy snow', 'c_snow.jpg', '−4°', 'Heavy snow', 'Feels like −9°   ·   8 cm by evening'),
        hero('Weather · partly cloudy', 'c_partly.jpg', '+16°', 'Partly cloudy', 'Feels like +15°   ·   +18° / +9°'),
        hero('Weather · sunny', 'c_sun.jpg', '+25°', 'Sunny', 'UV 6, high until 16:00'),
        hero('Weather · clear evening', 'c_sunset.jpg', '+24°', 'Clear', 'Sunset at 20:41'),
        hero('Weather · clear night', 'c_clear_night.jpg', '+6°', 'Clear night', 'Down to +2° by morning'),
        hero('Weather · overcast', 'c_overcast.jpg', '+11°', 'Overcast', 'No rain expected today'),
        hero('Weather · fog', 'c_fog.jpg', '+3°', 'Fog', 'Visibility 200 m until 11:00'),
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
        d.shot([x], f'/Volumes/Builds/tmp/fc/w{i}.png')
    print(ids)
