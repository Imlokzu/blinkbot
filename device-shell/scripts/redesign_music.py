"""Generate individual player assets from the approved music-v2/art directory.

Run with Python 3 and Pillow. No screens, labels or controls are rasterized.
"""
from pathlib import Path
import argparse
from PIL import Image, ImageDraw, ImageFilter, ImageStat

DEST = Path(__file__).resolve().parents[1] / 'ui/redesign/assets/music'
ART = {
    'currents': 'currents', 'ram': 'ram', 'exploder': 'song+exploder',
    'billie': 'hmhas', 'rainbows': 'rainbows', 'spaces': 'spaces',
    'radiolab': 'radiolab', 'invisible': '99%25+invisible', 'daily': 'the+daily',
    'hertz': 'twenty+thousand+hertz', 'slow': 'slow', 'loner': 'loner', 'inner': 'inner',
}
HALOS = {
    'currents': [(460,44), (444,42), (445,38), (392,38), (94,18)],
    'exploder': [(460,44), (444,42), (407,39), (420,39), (392,38), (94,18)],
    'ram': [(460,44)],
}


def halo(art, name, size, radius):
    # The outer 10% band contributes once, including at the four corners.
    band = Image.new("L", (200, 200), 255)
    ImageDraw.Draw(band).rectangle((20, 20, 179, 179), fill=0)
    r, g, b = ImageStat.Stat(art.resize((200, 200)), band).mean
    edge = (0.2126*r + 0.7152*g + 0.0722*b) / 255
    alpha = min(.8, max(.3, .11 / max(edge, 1e-12)))
    # Reserve 96 px for blur falloff outside the 12 px enlargement.
    glow = Image.new('RGBA', (size+216,)*2)
    glow.paste(art.resize((size+24,)*2), (96, 96))
    mask = Image.new('L', glow.size)
    ImageDraw.Draw(mask).rounded_rectangle((96, 96, size+119, size+119), radius+16, fill=255)
    glow.putalpha(mask)
    glow = glow.convert('RGBa').filter(ImageFilter.GaussianBlur(30)).convert('RGBA')
    glow.putalpha(glow.getchannel('A').point(lambda a: a*alpha))
    # Opacity is baked; Slint only needs to composite this once per cover.
    glow.save(DEST / f'{name}-{size}.png', optimize=True)


def main(source):
    DEST.mkdir(parents=True, exist_ok=True)
    for name, key in ART.items():
        art = Image.open(source / f'{key}.jpg').convert('RGB')
        art.resize((640 if name in HALOS else 320,)*2, Image.Resampling.LANCZOS).save(
            DEST / f'{name}.jpg', quality=95, optimize=True)
        for size, radius in HALOS.get(name, []):
            halo(art, name, size, radius)
        if name == 'currents':
            # Listening atmosphere is deliberately distinct from the cover halo.
            art.resize((450,450)).filter(ImageFilter.GaussianBlur(40)).save(DEST / 'atmosphere.png')
        if name in ('currents', 'exploder'):
            field = Image.new('RGBA', (380,380))
            field.paste(art.resize((132,132)), (124,124))
            mask = Image.new('L', field.size)
            ImageDraw.Draw(mask).rounded_rectangle((124,124,255,255), 55, fill=255)
            field.putalpha(mask)
            field.convert('RGBa').filter(ImageFilter.GaussianBlur(40)).convert('RGBA').save(
                DEST / f'{name}-field.png')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('source', type=Path)
    main(parser.parse_args().source)
