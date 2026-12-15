"""Player UX: scrubbing state and real touch targets.

Screen: 5" 1280x720 -> ~294 px per inch, so 1 mm ~ 11.6 px. Apple's 44 pt
minimum is ~7 mm ~ 81 px; we use 96 px tall targets (8.3 mm), wider than tall,
so a thumb can hit a 50 px glyph without aiming.
"""
import kit
from kit import *
from p_player import room, cover, tint_text
from p_player_ctl import transport
kit.FONT = 'Onest'
X, SY = 616, 446          # text column left, slider top (idle)
SW = 520                  # slider width
UX = '#5EE39A'            # annotation colour, never part of the product
MM = 11.56                # px per mm on this panel

def slider(pos, t0, t1, scrub=False):
    h = 14 if scrub else 6
    y = SY - (h - 6) / 2
    p = SW * pos
    played = GRAD(X, y, p, h, [{'position': 0, 'color': '#FFFFFF59'}, {'position': 0.25, 'color': '#FFFFFFE6'}, {'position': 1, 'color': '#FFFFFFFF'}],
                  frm=(0, 0.5), to=(1, 0.5), r=h / 2, name='Played')
    if scrub:
        played['props']['effects'] = [{'type': 'dropShadow', 'color': '#FFFFFF59', 'offset': [0, 0], 'radius': 18}]
    rest = GRAD(X + p, y, SW - p, h, [{'position': 0, 'color': '#FFFFFF4D' if scrub else '#FFFFFF40'}, {'position': 0.75, 'color': '#FFFFFF26'},
                                      {'position': 1, 'color': '#FFFFFF00'}], frm=(0, 0.5), to=(1, 0.5), r=h / 2, name='Remaining')
    c = '#FFFFFFFF' if scrub else '#F4F3EF80'
    s = 22 if scrub else 18
    return [played, rest, T(t0, X, SY + 24, s, 600 if scrub else 500, c, name='Elapsed'),
            T(t1, X + SW - 90, SY + 24, s, 500, c, width=90, align='right', name='Remaining time')]

def base(name, pos, t0, t1, scrub=False, extra=()):
    kids = [*room('album1_sq.jpg', '#2A0820'), cover('album1_sq.jpg', 88, 130, 460),
            tint_text('12:35', X - 6, 110, 120, '#FF9AC9F2', w=600, align='left'),
            T('Gradient Flow', X, 282, 52, 600, INK, width=600, ls=-1.2, name='Title'),
            T('Chillstep', X, 344, 52, 500, '#F4F3EF80', width=600, ls=-1.2, name='Artist'),
            *slider(pos, t0, t1, scrub), *transport(X, 528, True), *extra]
    return SCREEN(name, kids, '#2A0820')

def finger(x, y):
    return E(x - 38, y - 38, 76, 76, '#FFFFFF1F', name='Finger (touch point)', stroke='#FFFFFF80', strokeWeight=2)

def zone(x, y, w, h, icon=None, side=False):
    """Touch target outline + its size. side=True puts the spec right of the box."""
    t = f'{w}×{h}\n{w / MM:.1f}×{h / MM:.1f} mm' + (f'\nicon {icon}' if icon else '')
    lx, ly, lw, al = (x + w + 10, y + 8, 110, 'left') if side else (x, y + h + 8, w, 'center')
    return [R(x, y, w, h, UX + '1F', 14, name=f'Hit area {w}x{h}', stroke=UX, strokeWeight=2, strokeAlign='inside'),
            T(t, lx, ly, 13, 600, UX, width=lw, align=al, lh=17, name='Spec')]

def icon_box(x, y, w, h):
    return R(x, y, w, h, '#00000000', 2, name='Icon bounds', stroke='#FFFFFFCC', strokeWeight=1)

ux_icons = [icon_box(X + 105, 538, 50, 32), icon_box(X + 239, 528, 42, 52), icon_box(X + 365, 538, 50, 32)]
ux = [R(0, 0, W, H, '#00000033', name='UX dim'),
      *zone(X - 16, 412, SW + 32, 72, side=True),
      *zone(X + 66, 506, 128, 96, '50×32'), *zone(X + 196, 506, 128, 96, '42×52'), *zone(X + 326, 506, 128, 96, '50×32'),
      
      T('UX · real touch targets', 88, 40, 22, 700, UX, name='Legend title'),
      T('5" 1280×720 ≈ 294 ppi, 1 mm ≈ 11.6 px.  Target ≥ 96 px tall (8.3 mm) — above Apple’s 44 pt (~7 mm).\n'
        'Slider: whole 72 px strip is draggable, not just the 6 px line. Grows to 14 px while held.  White box = drawn icon.',
        88, 72, 14, 500, '#F4F3EFCC', width=1100, lh=20, name='Legend'), *ux_icons]

S = [
    base('Player · idle', 0.38, '1:24', '−2:17'),
    base('Player · scrubbing (bar grows 6→14 px, 150 ms)', 0.55, '2:05', '−1:36', scrub=True, extra=[finger(X + SW * 0.55, SY + 3)]),
    base('Player · UX: touch targets vs icons', 0.38, '1:24', '−2:17', extra=ux),
    base('Player · UX: scrubbing hit strip', 0.55, '2:05', '−1:36', scrub=True,
         extra=[R(0, 0, W, H, '#00000033', name='UX dim'), *zone(X - 16, 412, SW + 32, 72, side=True),
                finger(X + SW * 0.55, SY + 3),
                T('Finger can drift ±36 px vertically and keep scrubbing; time labels brighten and enlarge so the value under the thumb is readable.',
                  88, 40, 14, 500, '#F4F3EFCC', width=1100, lh=20, name='Legend')]),
]
if __name__ == '__main__':
    d = Doc()
    d.page('Player · UX'); d.clear_page()
    ids = [d.build(s, (i % 2) * 1400, (i // 2) * 840) for i, s in enumerate(S)]
    for i, fid in enumerate(ids):
        d.shot([fid], f'/Volumes/Builds/tmp/owner-edit/ux-{i}.png', scale=0.75)
    print(d.save())
