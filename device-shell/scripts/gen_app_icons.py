#!/usr/bin/env python3
"""Draw the real-service app logos the apps grid and the store show.

A service that exists outside the bot keeps its own logo, so a person can
recognise it at a glance 50-80 cm away: YouTube (red rounded square, white
play triangle), YouTube Music (red disc, white ring, play), Telegram (blue
disc, white paper plane) and Spotify (green disc, three black arcs).

There is no network here, so every logo is drawn from geometry: shapes are
laid out on a 0..1 unit square, rendered at `SUPERSAMPLE` x the shipped
192x192 pixels and box-filtered down, which gives the clean antialiased edge
a vector export would have. Colours are the services' own brand values.

Outputs (committed, 192x192 PNG, drawn at 96 px in the grid):
  ui/assets/app-icons/youtube.png
  ui/assets/app-icons/youtube-music.png
  ui/assets/app-icons/telegram.png
  ui/assets/app-icons/spotify.png

Usage:
  python3 device-shell/scripts/gen_app_icons.py           # regenerate
  python3 device-shell/scripts/gen_app_icons.py --check   # verify, exit 1 on drift
"""

from __future__ import annotations

import argparse
import math
import sys
from pathlib import Path

from PIL import Image, ImageDraw

HERE = Path(__file__).resolve().parent
SHELL = HERE.parent
OUT = SHELL / "ui" / "assets" / "app-icons"

SIZE = 192
SS = 4  # supersampling factor: drawn at 4x, filtered down to SIZE

RED = "#FF0000"
TELEGRAM_BLUE = "#29A9EA"
SPOTIFY_GREEN = "#1DB954"
WHITE = "#FFFFFF"
BLACK = "#000000"

# Spotify's three waves: x0, x1, y0 (lower left), y1 (upper right), bulge, width.
WAVES = (
    (0.170, 0.830, 0.470, 0.325, 0.034, 0.086),
    (0.210, 0.790, 0.582, 0.462, 0.030, 0.072),
    (0.250, 0.750, 0.678, 0.578, 0.026, 0.058),
)


def px(v: float) -> float:
    return v * SIZE * SS


def disc(draw: ImageDraw.ImageDraw, color: str) -> None:
    draw.ellipse((0, 0, px(1) - 1, px(1) - 1), fill=color)


def rounded_square(draw: ImageDraw.ImageDraw, color: str, radius: float) -> None:
    draw.rounded_rectangle((0, 0, px(1) - 1, px(1) - 1), radius=px(radius), fill=color)


def play_triangle(draw: ImageDraw.ImageDraw, color: str, left: float, top: float,
                   width: float, height: float) -> None:
    draw.polygon(
        [
            (px(left), px(top)),
            (px(left), px(top + height)),
            (px(left + width), px(top + height / 2)),
        ],
        fill=color,
    )


def youtube() -> Image.Image:
    im = Image.new("RGBA", (SIZE * SS, SIZE * SS), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    rounded_square(d, RED, 0.225)
    # The play mark is optically centred: a little right of the geometric middle.
    play_triangle(d, WHITE, 0.395, 0.305, 0.265, 0.39)
    return im


def youtube_music() -> Image.Image:
    im = Image.new("RGBA", (SIZE * SS, SIZE * SS), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    disc(d, RED)
    ring = 0.082
    r = 0.318
    d.ellipse(
        (px(0.5 - r), px(0.5 - r), px(0.5 + r), px(0.5 + r)),
        outline=WHITE,
        width=int(px(ring)),
    )
    play_triangle(d, WHITE, 0.432, 0.378, 0.205, 0.244)
    return im


def telegram() -> Image.Image:
    im = Image.new("RGBA", (SIZE * SS, SIZE * SS), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    disc(d, TELEGRAM_BLUE)
    # Paper plane: the lit upper wing, the shaded lower wing and the tail.
    d.polygon(
        [(px(0.140), px(0.500)), (px(0.800), px(0.215)), (px(0.500), px(0.605))],
        fill=WHITE,
    )
    d.polygon(
        [(px(0.500), px(0.605)), (px(0.800), px(0.215)), (px(0.630), px(0.800))],
        fill="#D7E9F4",
    )
    d.polygon(
        [(px(0.316), px(0.566)), (px(0.500), px(0.605)), (px(0.368), px(0.762))],
        fill=WHITE,
    )
    return im


def spotify() -> Image.Image:
    im = Image.new("RGBA", (SIZE * SS, SIZE * SS), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    disc(d, SPOTIFY_GREEN)
    # Three sound waves: shallow curves rising to the right, the longest on
    # top, each drawn as a sampled polyline so the tilt and the bulge are
    # exact (an arc of a circle cannot be tilted at both ends).
    for i, (x0, x1, y0, y1, bulge, width) in enumerate(WAVES):
        points = []
        for k in range(33):
            t = k / 32
            x = x0 + (x1 - x0) * t
            y = y0 + (y1 - y0) * t - bulge * math.sin(math.pi * t)
            points.append((px(x), px(y)))
        d.line(points, fill=BLACK, width=int(px(width)), joint="curve")
    return im


ICONS = {
    "youtube": youtube,
    "youtube-music": youtube_music,
    "telegram": telegram,
    "spotify": spotify,
}


def render(fn) -> Image.Image:
    return fn().resize((SIZE, SIZE), Image.LANCZOS)


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--check", action="store_true", help="verify without writing")
    args = ap.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    drift: list[str] = []
    for name, fn in ICONS.items():
        path = OUT / f"{name}.png"
        img = render(fn)
        if args.check:
            if not path.exists():
                drift.append(f"{path.name}: missing")
                continue
            if path.read_bytes() != _png_bytes(img):
                drift.append(f"{path.name}: differs")
            continue
        path.write_bytes(_png_bytes(img))
        print(f"wrote {path.relative_to(SHELL)}")
    if args.check:
        for line in drift:
            print(f"drift: {line}")
        return 1 if drift else 0
    return 0


def _png_bytes(img: Image.Image) -> bytes:
    import io

    buf = io.BytesIO()
    img.save(buf, format="PNG", optimize=True)
    return buf.getvalue()


if __name__ == "__main__":
    sys.exit(main())
