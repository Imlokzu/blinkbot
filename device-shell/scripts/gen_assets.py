#!/usr/bin/env python3
"""Generate every image the shell embeds, and the manifest that guards them.

Outputs (all under device-shell/ui/assets/, all committed):

  backdrop-<mode>-800x480.png   the sharp scene (port of build_prototypes.backdrop)
  glass-<mode>-800x480.png      the plate every GlassPanel shows: blur(backdrop)
  frost-<mode>-800x480.png      the listening screen's full-window scrim
  glass-face-<mode>-800x480.png plate for glass that sits over the frost (tier B)
  clock/<mode>-<glyph>.png      liquid-metal clock glyphs (live clock, metal look)
  metal/*.png                   copied 1:1 from design/device-ui/assets/metal
  glass-manifest.json           params + crc32/size of every generated file

and ui/clock-glyphs.slint, the glyph table the clock component reads.

The invariant is plate = f(backdrop, params). `--check` regenerates into a
temporary directory and exits 1 naming every file that drifted, which is how a
forgotten regeneration is caught. Pillow + numpy only; no network.

Usage:
  python3 device-shell/scripts/gen_assets.py            # regenerate
  python3 device-shell/scripts/gen_assets.py --check    # verify, exit 1 on drift
  python3 device-shell/scripts/gen_assets.py --from-dark scene.png   # import a backdrop
"""

from __future__ import annotations

import argparse
import json
import math
import random
import shutil
import sys
import tempfile
import zlib
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

HERE = Path(__file__).resolve().parent
SHELL = HERE.parent
REPO = SHELL.parent
ASSETS = SHELL / "ui" / "assets"
DESIGN = REPO / "design" / "device-ui"
METAL_SRC = DESIGN / "assets" / "metal"

W, H = 800, 480
SS = 4  # supersampling factor for the scene

VERSION = 2
PARAMS = {
    # Figma's background blur "radius" is about two gaussian sigmas, so the
    # prototype's blur=26 glass is sigma 13 here, and its scrim blur=22 is 11.
    "plate_sigma": 13.0,
    "frost_sigma": 11.0,
    "frost_scrim": 0.5,
    "face_plate_sigma": 13.0,
    "glow_alpha": 0.367,
}

# Values copied from build_prototypes.py THEMES so the scene matches the
# prototype screens pixel for pixel where it can.
THEMES = {
    "dark": {
        "sky": ["#2E3034", "#141518", "#060607"],
        "glow": ("#FFFFFF", 0.13),
        "ridges": [("#4A4C52", "#1E1F23", 5.0), ("#26272B", "#0E0F11", 2.0),
                   ("#0D0D0F", "#020203", 0.0)],
        "fog": ("#FFFFFF", 0.07),
        "stars": True,
        "scrim": "#000000",
        "eye_glow": "#FFFFFF",
    },
    "light": {
        "sky": ["#FCFCFB", "#EDEDEB", "#DCDCD9"],
        "glow": ("#FFFFFF", 0.9),
        "ridges": [("#CFCFCC", "#DDDDDA", 5.0), ("#AEAEAB", "#C4C4C1", 2.0),
                   ("#858582", "#9A9A97", 0.0)],
        "fog": ("#FFFFFF", 0.55),
        "stars": False,
        "scrim": "#F2F2F0",
        "eye_glow": "#000000",
    },
}
RIDGE_SPECS = [(11, 236, 46, 0.10), (23, 300, 40, 0.08), (31, 372, 30, 0.05)]

METAL_FILES = [
    "chrome-e-48x48-r0.png",    # play disc
    "chrome-e-64x64-r0.png",    # cancel disc
    "chrome-e-32x32-r0.png",    # mute badge
    "chrome-r-62x144-r31.png",  # eye (all pill states scale this one)
    "gunmetal-r-62x144-r31.png",
    "gunmetal-e-48x48-r0.png",
    "gunmetal-e-64x64-r0.png",
    "gunmetal-e-32x32-r0.png",
]

CLOCK = {"size": 168, "tracking": -6, "weight": "Regular", "pad": 8, "colon_lift": 0.1}
CLOCK_GLYPHS = "0123456789:"


# --- helpers -----------------------------------------------------------------

def rgb(hex_: str) -> np.ndarray:
    h = hex_.lstrip("#")
    return np.array([int(h[i:i + 2], 16) for i in (0, 2, 4)], np.float32) / 255.0


def over(dst: np.ndarray, color: np.ndarray, alpha: np.ndarray) -> None:
    """Source-over a colour (HxWx3 or 3) with coverage alpha (HxW) onto dst."""
    a = alpha[..., None]
    dst *= 1.0 - a
    dst += color * a


def _box(a: np.ndarray, r: int, axis: int) -> np.ndarray:
    """Box blur of radius r along one axis with edge clamping (cumulative sum)."""
    if r <= 0:
        return a
    pad = [(0, 0)] * a.ndim
    pad[axis] = (r + 1, r)
    c = np.cumsum(np.pad(a, pad, mode="edge"), axis=axis, dtype=np.float64)
    n = a.shape[axis]
    hi = np.take(c, np.arange(2 * r + 1, 2 * r + 1 + n), axis=axis)
    lo = np.take(c, np.arange(0, n), axis=axis)
    return ((hi - lo) / (2 * r + 1)).astype(np.float32)


def gauss(a: np.ndarray, sigma: float) -> np.ndarray:
    """Gaussian blur, approximated by three box passes per axis (deterministic,
    numpy only). Box radius from the standard sigma -> 3-box formula."""
    if sigma <= 0:
        return a
    r = max(1, round((math.sqrt(12 * sigma * sigma / 3 + 1) - 1) / 2))
    out = a.astype(np.float32)
    for axis in (0, 1):
        for _ in range(3):
            out = _box(out, r, axis)
    return out


def to_png(a: np.ndarray, path: Path) -> None:
    img = Image.fromarray((np.clip(a, 0, 1) * 255 + 0.5).astype(np.uint8))
    path.parent.mkdir(parents=True, exist_ok=True)
    # optimize=False and no metadata keep the bytes reproducible.
    img.save(path, format="PNG", optimize=False, compress_level=9)


def load(path: Path) -> np.ndarray:
    return np.asarray(Image.open(path).convert("RGB")).astype(np.float32) / 255.0


def down(a: np.ndarray, k: int) -> np.ndarray:
    h, w = a.shape[0] // k, a.shape[1] // k
    return a.reshape(h, k, w, k, -1).mean(axis=(1, 3)) if a.ndim == 3 else \
        a.reshape(h, k, w, k).mean(axis=(1, 3))


def ridge_points(seed, base, amp, rough):
    rnd = random.Random(seed)
    phases = [rnd.uniform(0, math.tau) for _ in range(4)]
    pts = []
    for i in range(0, 41):
        x = i * W / 40
        y = base
        for k, (freq, a) in enumerate([(1.3, 1.0), (2.9, 0.45), (6.1, 0.22), (11.7, rough)]):
            y -= amp * a * math.sin(x / W * math.tau * freq / 2 + phases[k])
        pts.append((x, y))
    return pts


# --- the scene -----------------------------------------------------------------

def backdrop(mode: str) -> np.ndarray:
    """Sky, light source, stars and three ridges with fog: build_prototypes.backdrop."""
    t = THEMES[mode]
    w, h = W * SS, H * SS
    yy, xx = np.mgrid[0:h, 0:w].astype(np.float32)
    yy = (yy + 0.5) / SS
    xx = (xx + 0.5) / SS

    # Sky: three evenly spaced stops.
    s0, s1, s2 = (rgb(c) for c in t["sky"])
    f = (yy / H)[..., None]
    img = np.where(f < 0.5, s0 + (s1 - s0) * (f / 0.5), s1 + (s2 - s1) * ((f - 0.5) / 0.5))
    img = img.astype(np.float32)

    # Light: a 560 px radial ellipse at (470, -260), alpha fading to the rim.
    gc, ga = t["glow"]
    d = np.hypot(xx - 750.0, yy - 20.0) / 280.0
    over(img, rgb(gc), np.clip(1.0 - d, 0, 1) * ga)

    if t["stars"]:
        rnd = random.Random(7)
        layer = Image.new("L", (w, h), 0)
        draw = ImageDraw.Draw(layer)
        for _ in range(90):
            s = rnd.choice([1.2, 1.4, 1.6, 2.0, 2.6])
            sy = rnd.uniform(4, 250)
            sx = rnd.uniform(4, W - 4)
            op = round(rnd.uniform(0.18, 0.85) * (1 - sy / 330), 2)
            # Stars almost never overlap; the later one wins if they do.
            draw.ellipse((sx * SS, sy * SS, (sx + s) * SS, (sy + s) * SS), fill=round(op * 255))
        alpha_img = np.asarray(layer, np.float32) / 255.0
        over(img, rgb("#FFFFFF"), alpha_img)

    fc, fa = t["fog"]
    for i, ((top, bottom, blur), spec) in enumerate(zip(t["ridges"], RIDGE_SPECS)):
        pts = ridge_points(*spec)
        poly = [(0, H)] + pts + [(W, H)]
        mask = Image.new("L", (w, h), 0)
        ImageDraw.Draw(mask).polygon([(x * SS, y * SS) for x, y in poly], fill=255)
        m = np.asarray(mask, np.float32) / 255.0
        # The fill gradient spans the vector's bounding box: highest point to H.
        y0 = min(y for _, y in pts)
        g = np.clip((yy - y0) / (H - y0), 0, 1)[..., None]
        col = rgb(top) + (rgb(bottom) - rgb(top)) * g
        if blur:
            # Figma layer blur radius ~ 2 sigma; blur colour premultiplied.
            sig = blur / 2 * SS
            m3 = gauss(col * m[..., None], sig)
            m = gauss(m, sig)
            col = m3 / np.maximum(m[..., None], 1e-6)
        over(img, col, m)
        if i < 2:
            base = spec[1]
            fog = np.zeros((h, w), np.float32)
            y_top, y_bot = base - 30, base + 90
            inside = (yy >= y_top) & (yy < y_bot)
            p = (yy - y_top) / 120.0
            # three stops 0 -> a -> 0
            fog = np.where(inside, np.where(p < 0.5, p / 0.5, (1 - p) / 0.5) * fa, 0.0)
            fog = gauss(fog.astype(np.float32), 18 / 2 * SS)
            over(img, rgb(fc), fog)
    return down(img, SS)


def frost(mode: str, scene: np.ndarray) -> np.ndarray:
    """Listening screen scrim: blur + 50% scrim colour + the eyes' halo."""
    t = THEMES[mode]
    a = gauss(scene, PARAMS["frost_sigma"])
    over(a, rgb(t["scrim"]), np.full(a.shape[:2], PARAMS["frost_scrim"], np.float32))
    # The halo build_prototypes.eyes() draws behind the listening eyes:
    # ellipse (gap + 2w) * 2.8 by h * 2.5 at (400, 160), w=62.4 h=144 gap=62.4.
    yy, xx = np.mgrid[0:H, 0:W].astype(np.float32) + 0.5
    rx, ry = (62.4 * 3) * 2.8 / 2, 144 * 2.5 / 2
    d = np.hypot((xx - 400) / rx, (yy - 160) / ry)
    over(a, rgb(t["eye_glow"]), np.clip(1 - d, 0, 1) * PARAMS["glow_alpha"])
    return a


# --- clock glyphs --------------------------------------------------------------

def clock_glyphs(out: Path) -> dict:
    """Render each clock glyph in liquid metal, the way metal_clock() renders
    the whole string, so the live clock looks like the prototype's."""
    sys.path.insert(0, str(DESIGN))
    import liquid_metal  # read-only use of the design pipeline's renderer

    size, tracking, pad = CLOCK["size"], CLOCK["tracking"], CLOCK["pad"]
    s = 3
    font = ImageFont.truetype(str(Path.home() / f"Library/Fonts/Inter-{CLOCK['weight']}.ttf"),
                              size * s)
    lh = round(size * 1.21)
    table = {}
    for mode, tone in (("dark", "chrome"), ("light", "gunmetal")):
        for ch in CLOCK_GLYPHS:
            adv = font.getlength(ch) / s
            gw = math.ceil(adv) + 2 * pad
            mask = Image.new("L", (gw * s, lh * s), 0)
            lift = size * s * CLOCK["colon_lift"] if ch == ":" else 0
            ImageDraw.Draw(mask).text((pad * s, -lift), ch, font=font, fill=255, anchor="la")
            img = liquid_metal.render(mask, bevel=max(3, round(size * 0.04)) * s, depth=0.9,
                                      spread=0.4)
            if tone == "gunmetal":
                a = np.asarray(img).astype(np.float32)
                a[..., :3] = a[..., :3] * 0.36 + 10
                img = Image.fromarray(a.clip(0, 255).astype(np.uint8))
            name = "colon" if ch == ":" else ch
            path = out / "clock" / f"{mode}-{name}.png"
            path.parent.mkdir(parents=True, exist_ok=True)
            img.resize((gw * 2, lh * 2), Image.LANCZOS).save(path, optimize=False)
            table[ch] = {"advance": round(adv, 2), "w": gw}
    return {"line_height": lh, "pad": pad, "tracking": tracking, "glyphs": table}


def clock_slint(info: dict) -> str:
    lines = [
        "// GENERATED by scripts/gen_assets.py -- do not edit by hand.",
        "// Liquid-metal clock glyphs: Inter Regular 168 px, tracking -6 px,",
        "// rendered at 2x by design/device-ui/liquid_metal.py.",
        "",
        "export global ClockGlyphs {",
        f"    out property <length> line-height: {info['line_height']}px;",
        f"    out property <length> pad: {info['pad']}px;",
        f"    out property <length> tracking: {info['tracking']}px;",
        "",
        "    // Advance width of one glyph, without the bevel padding.",
        "    public pure function advance(c: string) -> length {",
    ]
    for ch, g in info["glyphs"].items():
        lines.append(f'        if (c == "{ch}") {{ return {g["advance"]}px; }}')
    lines += ["        return 0px;", "    }", ""]
    for mode in ("dark", "light"):
        lines.append(f"    public pure function {mode}(c: string) -> image {{")
        for ch in CLOCK_GLYPHS:
            name = "colon" if ch == ":" else ch
            lines.append(f'        if (c == "{ch}") {{ return @image-url("assets/clock/{mode}-{name}.png"); }}')
        lines += ["        return @image-url(\"\");", "    }", ""]
    lines.append("}")
    return "\n".join(lines) + "\n"


# --- pipeline ------------------------------------------------------------------

def crc_of(path: Path) -> dict:
    b = path.read_bytes()
    w, h = Image.open(path).size
    return {"w": w, "h": h, "bytes": len(b), "crc32": f"{zlib.crc32(b) & 0xFFFFFFFF:08x}"}


def generate(out: Path, imports: dict[str, Path | None], with_clock: bool) -> dict:
    out.mkdir(parents=True, exist_ok=True)
    files = {}
    sources = {}
    for mode in ("dark", "light"):
        bd = out / f"backdrop-{mode}-800x480.png"
        if imports.get(mode):
            Image.open(imports[mode]).convert("RGB").resize((W, H), Image.LANCZOS).save(bd)
        elif not bd.exists() or out != ASSETS or imports.get("regen"):
            to_png(backdrop(mode), bd)
        sources[bd.name] = crc_of(bd)["crc32"]
        scene = load(bd)
        plate = gauss(scene, PARAMS["plate_sigma"])
        to_png(plate, out / f"glass-{mode}-800x480.png")
        fr = frost(mode, scene)
        to_png(fr, out / f"frost-{mode}-800x480.png")
        to_png(gauss(fr, PARAMS["face_plate_sigma"]), out / f"glass-face-{mode}-800x480.png")
        for name in (f"glass-{mode}-800x480.png", f"frost-{mode}-800x480.png",
                     f"glass-face-{mode}-800x480.png"):
            files[name] = crc_of(out / name)
    if with_clock:
        info = clock_glyphs(out)
        (SHELL / "ui" / "clock-glyphs.slint").write_text(clock_slint(info))
        (out / "metal").mkdir(exist_ok=True)
        for f in METAL_FILES:
            shutil.copyfile(METAL_SRC / f, out / "metal" / f)
    return {"generator": "scripts/gen_assets.py", "version": VERSION, "params": PARAMS,
            "files": files, "source_crc32": sources}


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--check", action="store_true", help="verify committed plates, exit 1 on drift")
    ap.add_argument("--regen-backdrop", action="store_true",
                    help="re-render the procedural backdrops too")
    ap.add_argument("--no-clock", action="store_true", help="skip the (slow) clock glyphs")
    ap.add_argument("--from-dark", type=Path)
    ap.add_argument("--from-light", type=Path)
    args = ap.parse_args()
    manifest_path = ASSETS / "glass-manifest.json"

    if args.check:
        committed = json.loads(manifest_path.read_text())
        bad = []
        for name, want in committed["source_crc32"].items():
            have = crc_of(ASSETS / name)["crc32"]
            if have != want:
                bad.append(f"{name}: backdrop changed ({want} -> {have}); regenerate the plates")
        for name, want in committed["files"].items():
            have = crc_of(ASSETS / name)
            if have != want:
                bad.append(f"{name}: committed file differs from manifest ({want['crc32']} -> {have['crc32']})")
        with tempfile.TemporaryDirectory() as tmp:
            tmp = Path(tmp)
            for name in committed["source_crc32"]:
                shutil.copyfile(ASSETS / name, tmp / name)
            fresh = generate(tmp, {}, with_clock=False)
            for name, want in committed["files"].items():
                got = fresh["files"].get(name)
                if got != want:
                    bad.append(f"{name}: stale, regenerated crc32 is {got and got['crc32']}")
            if fresh["params"] != committed["params"]:
                bad.append("params changed; regenerate")
        if bad:
            print("gen_assets --check: FAILED", file=sys.stderr)
            for b in bad:
                print("  " + b, file=sys.stderr)
            return 1
        print(f"gen_assets --check: ok ({len(committed['files'])} plates fresh)")
        return 0

    imports = {"dark": args.from_dark, "light": args.from_light, "regen": args.regen_backdrop}
    manifest = generate(ASSETS, imports, with_clock=not args.no_clock)
    manifest_path.write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n")
    print(f"wrote {len(manifest['files'])} plates + manifest to {ASSETS}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
