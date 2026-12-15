"""Motion preview of the weather concept, rendered frame by frame.

Shows the three motions the concept relies on:
  * precipitation that falls continuously, with baked motion blur;
  * the number entering: rises, fades in, vertical motion blur while moving;
  * swipe between states: horizontal motion blur proportional to speed.
"""
import math, subprocess, numpy as np
from PIL import Image
M = '/Volumes/Builds/tmp/fc/out/motion/'; FX = '/Volumes/Builds/tmp/fc/gen/fx/'
W, H, FPS = 1280, 720, 30
ld = lambda p: np.asarray(Image.open(p).convert('RGBA'), np.float32) / 255
SC = [  # frame id, seconds, overlay tile, opacity, fall px/s, drift px/s, flash
    (420, 3.2, 'tile-rain-light.png', 0.30, 1500, 210, False),
    (573, 3.0, 'tile-rain-storm.png', 0.34, 1900, 540, True),
    (597, 3.2, 'tile-snow.png', 0.55, 150, 30, False),
    (669, 2.8, None, 0, 0, 0, False),
]
SK = {s[0]: ld(f'{M}sky-{s[0]}.png') for s in SC}
TX = {s[0]: ld(f'{M}text-{s[0]}.png') for s in SC}
OV = {s[2]: ld(FX + s[2]) for s in SC if s[2]}

def blur_axis(a, n, axis):
    """Box blur of length n along one axis (motion blur for straight moves)."""
    n = int(n)
    if n < 2: return a
    c = np.cumsum(np.pad(a, [(n, 0) if i == axis else (0, 0) for i in range(a.ndim)], mode='edge'), axis=axis)
    hi = np.take(c, range(n, c.shape[axis]), axis=axis); lo = np.take(c, range(0, c.shape[axis] - n), axis=axis)
    out = (hi - lo) / n
    return np.roll(out, -n // 2, axis=axis)

def over(dst, src, op=1.0):
    a = src[..., 3:4] * op
    dst[..., :3] = dst[..., :3] * (1 - a) + src[..., :3] * a
    return dst

def scene(fid, t, dur, tile, op, fall, drift, flash):
    img = SK[fid].copy()
    z = 1 + 0.025 * t / dur  # slow push-in on the sky
    if z > 1.001:
        im = Image.fromarray((img * 255).astype(np.uint8)); cw, ch = int(W / z), int(H / z)
        img = np.asarray(im.crop(((W - cw) // 2, 0, (W - cw) // 2 + cw, ch)).resize((W, H), Image.BILINEAR), np.float32) / 255
    if flash:
        for ft in (1.1, 1.22, 2.3):
            k = max(0, 1 - abs(t - ft) / 0.07)
            img[..., :3] = np.clip(img[..., :3] + k * 0.35 * np.array([0.85, 0.8, 1.0]), 0, 1)
    if tile:
        o = np.roll(OV[tile], (int(fall * t) % H, int(drift * t) % W), axis=(0, 1))
        img = over(img, o, op)
    # number enters: 0.7 s rise with vertical motion blur
    p = min(1, t / 0.7); e = 1 - (1 - p) ** 3
    tx = TX[fid]
    dy = int(60 * (1 - e)); v = 60 * 3 * (1 - p) ** 2 / 0.7 / FPS
    tx = np.roll(tx, dy, axis=0)
    tx = blur_axis(tx, v * 1.6, 0)
    return over(img, tx, e)

frames = []
def emit(a): frames.append((np.clip(a[..., :3], 0, 1) * 255).astype(np.uint8))
SW = 0.55
for i, (fid, dur, tile, op, fall, drift, flash) in enumerate(SC):
    for k in range(int(dur * FPS)):
        emit(scene(fid, k / FPS, dur, tile, op, fall, drift, flash))
    if i + 1 < len(SC):
        n = SC[i + 1]
        steps = int(SW * FPS)
        for k in range(steps):
            p = (k + 1) / steps; e = 0.5 - 0.5 * math.cos(math.pi * p)
            v = (math.pi / 2) * math.sin(math.pi * p) * W / steps  # px per frame
            a = scene(fid, dur + k / FPS, dur, tile, op, fall, drift, flash)
            b = scene(n[0], 0.0, n[1], n[2], n[3], n[4], n[5], False)
            b[...] = SK[n[0]]  # incoming card: sky only, the number enters after
            if n[2]: b = over(b, OV[n[2]], n[3])
            x = int(e * W)
            canvas = np.zeros_like(a); canvas[..., 3] = 1
            canvas[:, :W - x] = a[:, x:]; canvas[:, W - x:] = b[:, :x]
            emit(blur_axis(canvas, v * 0.9, 1))
out = '/Volumes/Builds/tmp/fc/out/weather-motion.mp4'
pr = subprocess.Popen(['ffmpeg', '-y', '-loglevel', 'error', '-f', 'rawvideo', '-pix_fmt', 'rgb24', '-s', f'{W}x{H}', '-r', str(FPS),
                       '-i', '-', '-c:v', 'libx264', '-pix_fmt', 'yuv420p', '-crf', '18', '-movflags', '+faststart', out], stdin=subprocess.PIPE)
for fr in frames: pr.stdin.write(fr.tobytes())
pr.stdin.close(); pr.wait(); print(out, len(frames), 'frames')
for t in (20, 100, 100 + int(SW * FPS / 2)):
    Image.fromarray(frames[t]).save(f'{M}check-{t}.jpg', quality=85)
