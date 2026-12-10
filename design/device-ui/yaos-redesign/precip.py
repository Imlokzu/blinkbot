"""Precipitation overlays with baked motion blur (RGBA PNG, 1280x720).

Streaks are drawn as short segments, then smeared along the fall direction
with a line kernel, so each drop reads as a fast-moving blur rather than a
hard line. Three depth layers: far drops are thin, dim and short; near drops
are wide, brighter and longer (more motion blur, like a camera at 1/30 s).
"""
import sys, math, numpy as np
from PIL import Image, ImageDraw, ImageFilter
W, H = 1280, 720
OUT = '/Volumes/Builds/tmp/fc/gen/fx/'
rng = np.random.default_rng(7)

def line_kernel(length, angle_deg):
    k = max(3, int(length) | 1)
    im = Image.new('L', (k, k), 0); d = ImageDraw.Draw(im)
    a = math.radians(angle_deg); c = k / 2
    dx, dy = math.sin(a) * k / 2, math.cos(a) * k / 2
    d.line([(c - dx, c - dy), (c + dx, c + dy)], fill=255, width=1)
    arr = np.asarray(im, np.float32); return arr / arr.sum()

def conv(img, kern):
    from numpy.fft import rfft2, irfft2
    h, w = img.shape; kh, kw = kern.shape
    pad = np.zeros((h + kh, w + kw), np.float32); pad[:h, :w] = img
    kp = np.zeros_like(pad); kp[:kh, :kw] = kern
    out = irfft2(rfft2(pad) * rfft2(kp), s=pad.shape)
    return out[kh // 2:kh // 2 + h, kw // 2:kw // 2 + w]

def rain(name, n, angle, bright, top_fade=0.12, tile=False, layers=((0.55, 2, 40, 1), (0.3, 3, 80, 2), (0.15, 5, 150, 3))):
    acc = np.zeros((H, W), np.float32)
    a = math.radians(angle)
    for share, width, blur, depth in layers:
        im = Image.new('L', (W, H), 0); d = ImageDraw.Draw(im)
        for _ in range(int(n * share)):
            x, y = rng.uniform(-100, W + 100), rng.uniform(-50, H)
            L = rng.uniform(6, 14) * depth
            d.line([(x, y), (x + math.sin(a) * L, y + math.cos(a) * L)], fill=int(rng.uniform(120, 255)), width=width)
        arr = np.asarray(im, np.float32) / 255
        arr = conv(arr, line_kernel(blur, angle)) * (blur / 6) ** 0.5
        acc += arr * (0.55 + 0.25 * depth)
    acc = np.clip(acc * bright, 0, 1)
    yy = np.linspace(0, 1, H)[:, None]
    if not tile:
        acc *= np.clip(yy / top_fade, 0, 1) * np.clip((1 - yy) / 0.25, 0.25, 1)
    rgba = np.zeros((H, W, 4), np.uint8); rgba[..., :3] = (225, 232, 245); rgba[..., 3] = (acc * 255).astype(np.uint8)
    Image.fromarray(rgba).save(OUT + name)

def snow(name, n, tile=False):
    """Flakes as soft streaks: near flakes fall faster on screen, so they get
    longer, softer trails (motion blur); far flakes stay small sharp dots."""
    acc = np.zeros((H, W), np.float32)
    a = math.radians(10)
    for share, rmin, rmax, trail, soft, op in ((0.6, 1, 2, 3, 0.6, .6), (0.3, 2, 3.5, 14, 1.6, .7), (0.1, 4, 7, 40, 4.5, .45)):
        im = Image.new('L', (W, H), 0); d = ImageDraw.Draw(im)
        for _ in range(int(n * share)):
            x, y, r = rng.uniform(0, W), rng.uniform(0, H), rng.uniform(rmin, rmax)
            L = trail * rng.uniform(0.7, 1.3)
            d.line([(x, y), (x + math.sin(a) * L, y + math.cos(a) * L)], fill=255, width=int(r * 2))
            d.ellipse([x - r, y - r, x + r, y + r], fill=255)
        im = im.filter(ImageFilter.GaussianBlur(soft))
        acc += np.asarray(im, np.float32) / 255 * op
    acc = np.clip(acc, 0, 1)
    yy = np.linspace(0, 1, H)[:, None]
    if not tile: acc *= np.clip(yy / 0.15, 0, 1)
    rgba = np.zeros((H, W, 4), np.uint8); rgba[..., :3] = (240, 246, 255); rgba[..., 3] = (acc * 255).astype(np.uint8)
    Image.fromarray(rgba).save(OUT + name)

rain('rain-light.png', 700, 8, 0.9)
rain('rain-storm.png', 1600, 16, 1.1, layers=((0.5, 2, 60, 1), (0.35, 3, 110, 2), (0.15, 5, 200, 3)))
snow('snow-heavy.png', 900)
if 'tile' in sys.argv:
    rain('tile-rain-light.png', 700, 8, 0.9, tile=True)
    rain('tile-rain-storm.png', 1600, 16, 1.1, tile=True, layers=((0.5, 2, 60, 1), (0.35, 3, 110, 2), (0.15, 5, 200, 3)))
    snow('tile-snow.png', 900, tile=True)
print('ok')
