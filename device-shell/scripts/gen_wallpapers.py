#!/usr/bin/env python3
"""Render the launcher's photo wallpapers and their glass plates.

Sources: design/device-ui/assets/wallpapers/<name>.jpg (1600x960, 5:3, made
for this project on 2026-12-05). For each one this writes, into
device-shell/ui/assets/wallpapers/:

  <name>.jpg              the wallpaper at the panel's 800x480
  <name>-glass.png        what a GlassPanel shows: the same blur as the
                          mountains' glass-<mode>-800x480.png (sigma 13)
  <name>-frost.png        the listening screen's scrim over this wallpaper
  <name>-face.png         the plate for glass that sits over that scrim

The blur, scrim and halo are gen_assets.py's own functions, so a card over
the ridges is frosted exactly like a card over the mountains.

Usage:  python3 device-shell/scripts/gen_wallpapers.py
"""

from __future__ import annotations

import sys
from pathlib import Path

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import gen_assets as ga  # noqa: E402  (same folder; shares the blur and frost)

SRC = ga.DESIGN / "assets" / "wallpapers"
OUT = ga.ASSETS / "wallpapers"

# name -> the theme whose scrim and halo the listening frost uses.
WALLPAPERS = {
    "dark-ridges": "dark",
    "dark-lake": "dark",
    "dark-dunes": "dark",
    "light-fog": "light",
    "light-sea": "light",
}


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    for name, mode in WALLPAPERS.items():
        img = Image.open(SRC / f"{name}.jpg").convert("RGB").resize((ga.W, ga.H), Image.LANCZOS)
        img.save(OUT / f"{name}.jpg", quality=90, optimize=True)
        scene = np.asarray(img).astype(np.float32) / 255.0
        ga.to_png(ga.gauss(scene, ga.PARAMS["plate_sigma"]), OUT / f"{name}-glass.png")
        fr = ga.frost(mode, scene)
        ga.to_png(fr, OUT / f"{name}-frost.png")
        ga.to_png(ga.gauss(fr, ga.PARAMS["face_plate_sigma"]), OUT / f"{name}-face.png")
        print(name)


if __name__ == "__main__":
    main()
