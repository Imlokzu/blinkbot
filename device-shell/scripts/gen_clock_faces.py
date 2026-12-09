#!/usr/bin/env python3
"""Bake original clock silhouettes at 2x; no reference screenshots are assets.

Run with /usr/bin/python3 device-shell/scripts/gen_clock_faces.py.
Inter 600 is bundled in ui/assets/fonts (OFL); Anton is in ui/fonts (OFL).
Only this face-specific table changes: ClockGlyphs retains its old metrics.
"""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFilter, ImageFont, ImageChops
import numpy as np

SHELL = Path(__file__).resolve().parents[1]
OUT = SHELL / "ui/assets/clock-faces"
S = 2
FONT = SHELL / "ui/assets/fonts/Inter-SemiBold.ttf"
ANTON = SHELL / "ui/fonts/Anton-Regular.ttf"
KINDS = {"monument": (116, 312, 420), "solid": (96, 200, 160),
         "outline": (96, 200, 160), "overlap": (176, 108, 136),
         "metal": (116, 203, 168), "transit": (96, 184, 160),
         "overlap-minute": (176, 108, 136), "italic": (124, 212, 246)}


def silhouette(c, kind, w, h, size):
    source = ANTON if kind == "monument" else SHELL / "ui/fonts/Inter-Italic.ttf" if kind == "italic" else FONT
    font = ImageFont.truetype(str(source), size * S)
    if kind == "italic":
        font.set_variation_by_axes([32, 900])
    box = font.getbbox(c)
    glyph = Image.new("L", (box[2] - box[0], box[3] - box[1]))
    ImageDraw.Draw(glyph).text((-box[0], -box[1]), c, font=font, fill=255)
    if kind == "monument":
        # Lock-screen proportions: 300px ink, optically equal condensed cells.
        glyph = glyph.resize((104 * S, 300 * S), Image.Resampling.LANCZOS)
    elif glyph.width > (w - 8) * S:
        # The bundled Inter cut has wider figures than the proposal's source.
        # Fit the silhouette to its fixed cell without clipping outer strokes.
        glyph = glyph.resize(((w - 8) * S, glyph.height), Image.Resampling.LANCZOS)
    mask = Image.new("L", (w * S, h * S))
    mask.paste(glyph, ((w * S - glyph.width) // 2, (h * S - glyph.height) // 2))
    return mask


def rgba(mask, color):
    image = Image.new("RGBA", mask.size, color)
    image.putalpha(mask)
    return image


def characters(kind):
    if kind == "overlap":
        return [f"{i:02}" for i in range(24)]
    if kind == "overlap-minute":
        return [f"{i:02}" for i in range(60)]
    return "0123456789"


def overlap_pair(c, kind, mode, ink):
    # Fixed centers 45/123. Erase only the crossing, never outline the perimeter.
    first = Image.new("L", (176*S, 108*S))
    second = Image.new("L", first.size)
    first.paste(silhouette(c[0], "solid", 100, 108, 136), (-5*S, 0))
    second.paste(silhouette(c[1], "solid", 100, 108, 136), (73*S, 0))
    expanded = second.filter(ImageFilter.MaxFilter(6*S+1))
    # Transparent knockout survives colourization and shows the real wallpaper.
    image = rgba(ImageChops.subtract(first, expanded), ink)
    image.alpha_composite(rgba(second, ink))
    return image


def generate():
    OUT.mkdir(parents=True, exist_ok=True)
    expected = set()
    for kind, (w, h, size) in KINDS.items():
        for c in characters(kind):
            mask = None if kind.startswith("overlap") else silhouette(c, kind, w, h, size)
            for mode in ("dark", "light"):
                ink = (242, 243, 245) if mode == "dark" else (20, 21, 24)
                if kind == "outline":
                    # A true 3px inward contour, including the counters; transparent interior.
                    edge = ImageChops.subtract(mask, mask.filter(ImageFilter.MinFilter(6 * S + 1)))
                    image = rgba(edge, ink if mode == "dark" else (61, 67, 76))
                elif kind in ("overlap", "overlap-minute"):
                    pair_ink = ((204, 208, 215) if mode == "dark" else (69, 74, 82)) if kind == "overlap-minute" else ink
                    image = overlap_pair(c, kind, mode, pair_ink)
                elif kind == "metal":
                    # Opaque static silver, with directional 2px upper/left and lower edges.
                    y = np.linspace(0, 1, h * S)
                    stops = [0, .25, .49, .53, .78, 1]
                    colors = [(225,229,235), (141,151,163), (231,235,240), (117,128,144), (192,201,212), (241,243,247)] if mode == "dark" else [(23,26,32),(58,65,76),(89,97,109),(38,43,52),(66,74,86),(37,42,50)]
                    arr = np.zeros((h*S, w*S, 4), dtype=np.uint8)
                    for channel in range(3):
                        arr[:,:,channel] = np.interp(y, stops, [v[channel] for v in colors])[:,None]
                    arr[:,:,3] = np.array(mask)
                    image = Image.fromarray(arr)
                    shifted = Image.new("L", mask.size)
                    shifted.paste(mask, (2*S, 2*S))
                    upper = ImageChops.subtract(mask, shifted)
                    shifted = Image.new("L", mask.size)
                    shifted.paste(mask, (-2*S, -2*S))
                    lower = ImageChops.subtract(mask, shifted)
                    image.alpha_composite(rgba(upper, (250,251,253) if mode == "dark" else (93,103,118)))
                    image.alpha_composite(rgba(lower, (62,71,84) if mode == "dark" else (15,18,24)))
                    if mode == "light":
                        rim = mask.filter(ImageFilter.MaxFilter(4*S+1))
                        base = rgba(rim, (20,23,29))
                        base.alpha_composite(image)
                        image = base
                else:
                    image = rgba(mask, ink)
                name = f"{kind}-{mode}-{c}.png"
                expected.add(name)
                image.save(OUT / name, optimize=True)
    # Original asymmetric molten loop, not a letter, logo, or crossed emblem.
    w, h = 520 * S, 260 * S
    yy, xx = np.mgrid[:h, :w]
    u, v = (xx / S - 260) / 182, (yy / S - 130) / 98
    angle = np.arctan2(v, u)
    radius = np.sqrt(u*u + v*v)
    contour = 1 + .13 * np.sin(3 * angle + .7) + .05 * np.cos(2 * angle)
    distance = np.abs(radius - contour)
    alpha = np.clip((.19 - distance) * 28, 0, 1)
    shine = np.clip(.40 + .36 * np.cos(angle - 2.1) + .30 * np.cos((radius - contour) * 18 + .8), 0, 1)
    for mode in ("dark", "light"):
        a = np.zeros((h, w, 4), dtype=np.uint8)
        for channel, (lo, hi) in enumerate([(65, 243), (69, 246), (75, 249)]):
            a[:, :, channel] = lo + (hi - lo) * shine if mode == "dark" else 16 + 115 * shine
        a[:, :, 3] = alpha * 255
        name = f"emblem-{mode}.png"
        expected.add(name)
        Image.fromarray(a).save(OUT / name, optimize=True)
        glow = Image.fromarray((alpha * 70).astype(np.uint8)).filter(ImageFilter.GaussianBlur(18 * S))
        name = f"emblem-glow-{mode}.png"
        expected.add(name)
        rgba(glow, (210, 221, 235) if mode == "dark" else (30, 42, 55)).save(OUT / name, optimize=True)
    # This directory is exclusively generated by this script.
    for old in OUT.glob("*.png"):
        if old.name not in expected:
            old.unlink()
    lines = ["// GENERATED by scripts/gen_clock_faces.py. Original OFL numeral renders.", "export global ClockArt {", "    public pure function glyph(kind: int, dark: bool, c: string) -> image {"]
    for index, kind in enumerate(KINDS):
        for mode in ("dark", "light"):
            for c in characters(kind):
                lines.append(f'        if kind == {index} && {"dark" if mode == "dark" else "!dark"} && c == "{c}" {{ return @image-url("assets/clock-faces/{kind}-{mode}-{c}.png"); }}')
    lines += ['        return @image-url("");', '    }', '}']
    (SHELL / "ui/clock-art.slint").write_text("\n".join(lines) + "\n")


if __name__ == "__main__":
    generate()
