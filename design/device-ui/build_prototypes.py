"""Build the device UI prototypes as a FigCraft file.

Monochrome UI for the bot's 4" touch screen (800x480) in a dark and a light
mode. Depth comes from an atmospheric full-bleed backdrop (night sky with
ridges, or morning fog), frosted glass widgets over it, a thin oversized
clock, and a glowing face, rather than from colour.

Fifteen screens per mode in three rows: the core loop (home, listening,
thinking, answer, controls), time and media (alarm, timers, music, night
clock, the day), and system (message, apps, offline, first start, face
states). Design decisions behind them are in DESIGN.md next to this file.

Usage:
    python3 design/device-ui/build_prototypes.py

Needs the Inter static weights (Thin..Bold) installed as system fonts so
FigCraft can render the light clock weights. FigCraft assigns node ids
sequentially from 2 in a fresh document; the script predicts them so later
steps can parent layers to frames created earlier, and verifies the guess.
"""

from __future__ import annotations

import json
import math
import random
import re
import subprocess
import sys
from pathlib import Path

FIGCRAFT = Path.home() / ".local/share/figcraft-cli/figcraft-cli"
HERE = Path(__file__).resolve().parent
OUT_FILE = HERE / "device-ui-prototypes.figcraft"
OUT_PNG = HERE / "device-ui-prototypes.png"

W, H = 800, 480
COL_GAP, ROW_GAP = 100, 170
FONT = "Inter"

# Lucide-style icons on a 24 px grid (stroke paths).
ICONS = {
    "wifi": "M5 12.55a11 11 0 0 1 14.08 0 M1.42 9a16 16 0 0 1 21.16 0 "
    "M8.53 16.11a6 6 0 0 1 6.95 0 M12 20h.01",
    "battery": "M4 7h13a2 2 0 0 1 2 2v6a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V9a2 2 0 0 1 2-2z M22 11v2",
    "mic": "M12 2a3 3 0 0 0-3 3v7a3 3 0 0 0 6 0V5a3 3 0 0 0-3-3z M19 10v2a7 7 0 0 1-14 0v-2 M12 19v3",
    "cloud": "M17.5 19H9a7 7 0 1 1 6.71-9h1.79a4.5 4.5 0 1 1 0 9z",
    "rain": "M4 14.9A7 7 0 1 1 15.71 8h1.79a4.5 4.5 0 0 1 2.5 8.24 M16 14v6 M8 14v6 M12 16v6",
    "timer": "M10 2h4 M12 14l3-3 M12 6a8 8 0 1 0 0 16a8 8 0 1 0 0-16z",
    "moon": "M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9z",
    "volume": "M11 5L6 9H2v6h4l5 4V5z M15.54 8.46a5 5 0 0 1 0 7.07 "
    "M19.07 4.93a10 10 0 0 1 0 14.14",
    "mute": "M11 5L6 9H2v6h4l5 4V5z M22 9l-6 6 M16 9l6 6",
    "sun": "M12 8a4 4 0 1 0 0 8a4 4 0 1 0 0-8z M12 2v2 M12 20v2 M4.93 4.93l1.41 1.41 "
    "M17.66 17.66l1.41 1.41 M2 12h2 M20 12h2 M6.34 17.66l-1.41 1.41 M19.07 4.93l-1.41 1.41",
    "dnd": "M12 3a9 9 0 1 0 0 18a9 9 0 1 0 0-18z M8 12h8",
    "close": "M18 6L6 18 M6 6l12 12",
    "play": "M7 4l13 8-13 8z",
    "pause": "M8 5v14 M16 5v14",
    "music": "M9 18V5l12-2v13 M6 15a3 3 0 1 0 0 6a3 3 0 1 0 0-6z M18 13a3 3 0 1 0 0 6a3 3 0 1 0 0-6z",
    "prev": "M19 20L9 12l10-8v16z M5 19V5",
    "next": "M5 4l10 8-10 8V4z M19 5v14",
    "alarm": "M12 21a8 8 0 1 0 0-16a8 8 0 1 0 0 16z M12 9v4l2 2 M5 3L2 6 M22 6l-3-3",
    "wifi_off": "M2 2l20 20 M8.5 16.5a5 5 0 0 1 7 0 M2 8.82a15 15 0 0 1 4.17-2.65 "
    "M10.66 5c4.01-.36 8.14.9 11.34 3.76 M16.85 11.25a10 10 0 0 1 2.22 1.68 "
    "M5 13a10 10 0 0 1 5.24-2.76 M12 20h.01",
    "note": "M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z M14 2v6h6 M16 13H8 M16 17H8",
    "list": "M8 6h13 M8 12h13 M8 18h13 M3 6h.01 M3 12h.01 M3 18h.01",
    "radio": "M4.9 19.1C1 15.2 1 8.8 4.9 4.9 M7.8 16.2c-2.3-2.3-2.3-6.1 0-8.5 "
    "M12 10a2 2 0 1 0 0 4a2 2 0 1 0 0-4z M16.2 7.8c2.3 2.3 2.3 6.1 0 8.5 M19.1 4.9C23 8.8 23 15.1 19.1 19",
    "focus": "M12 22a10 10 0 1 0 0-20a10 10 0 1 0 0 20z M12 18a6 6 0 1 0 0-12a6 6 0 1 0 0 12z "
    "M12 14a2 2 0 1 0 0-4a2 2 0 1 0 0 4z",
    "home": "M3 9l9-7 9 7v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z M9 22V12h6v10",
    "bag": "M6 2L3 6v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V6l-3-4z M3 6h18 M16 10a4 4 0 0 1-8 0",
    "convert": "M16 3l4 4-4 4 M20 7H4 M8 21l-4-4 4-4 M4 17h16",
    "calendar": "M8 2v4 M16 2v4 M5 4h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z M3 10h18",
    "sliders": "M4 21v-7 M4 10V3 M12 21v-9 M12 8V3 M20 21v-5 M20 12V3 M1 14h6 M9 8h6 M17 16h6",
    "plus": "M12 5v14 M5 12h14",
    "stop": "M6 6h12v12H6z",
    "search": "M11 19a8 8 0 1 0 0-16a8 8 0 1 0 0 16z M21 21l-4.35-4.35",
    "shuffle": "M16 3h5v5 M4 20L21 3 M21 16v5h-5 M15 15l6 6 M4 4l5 5",
    "repeat": "M17 1l4 4-4 4 M3 11V9a4 4 0 0 1 4-4h14 M7 23l-4-4 4-4 M21 13v2a4 4 0 0 1-4 4H3",
    "grip": "M9 6h.01 M15 6h.01 M9 12h.01 M15 12h.01 M9 18h.01 M15 18h.01",
    "back": "M15 18l-6-6 6-6",
    "chevron": "M9 18l6-6-6-6",
    "rewind": "M11 17l-5-5 5-5 M18 17l-5-5 5-5",
    "forward": "M13 17l5-5-5-5 M6 17l5-5-5-5",
    "captions": "M3 5h18v14H3z M7 15h4 M15 15h2 M7 11h2 M13 11h4",
    "check": "M20 6L9 17l-5-5",
    "backspace": "M21 4H8l-7 8 7 8h13a2 2 0 0 0 2-2V6a2 2 0 0 0-2-2z M18 9l-6 6 M12 9l6 6",
    "bookmark": "M19 21l-7-5-7 5V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2z",
    "sparkle": "M12 3l1.9 5.8L20 10.7l-5.6 2.4L12 21l-2.4-7.9L4 10.7l6.1-1.9z",
    "shield": "M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z",
    "globe": "M12 22a10 10 0 1 0 0-20a10 10 0 1 0 0 20z M2 12h20 "
    "M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10z",
    "info": "M12 22a10 10 0 1 0 0-20a10 10 0 1 0 0 20z M12 16v-4 M12 8h.01",
    "screen": "M3 4h18v12H3z M8 20h8 M12 16v4",
    "thumbsup": "M7 10v12 M15 5.88L14 10h5.83a2 2 0 0 1 1.92 2.56l-2.33 8A2 2 0 0 1 17.5 22H4"
    "a2 2 0 0 1-2-2v-8a2 2 0 0 1 2-2h2.76a2 2 0 0 0 1.79-1.11L12 2a3.13 3.13 0 0 1 3 3.88z",
    "thumbsdown": "M17 14V2 M9 18.12L10 14H4.17a2 2 0 0 1-1.92-2.56l2.33-8A2 2 0 0 1 6.5 2H20"
    "a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-2.76a2 2 0 0 0-1.79 1.11L12 22a3.13 3.13 0 0 1-3-3.88z",
    "comment": "M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z",
    "share": "M4 12v8a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-8 M16 6l-4-4-4 4 M12 2v13",
    "chevron_up": "M18 15l-6-6-6 6",
    "chevron_down": "M6 9l6 6 6-6",
}

THEMES = {
    "dark": {
        "label": "Темний",
        "sky": ["#2E3034", "#141518", "#060607"],
        "glow": ("#FFFFFF", 0.13),
        "ridges": [("#4A4C52", "#1E1F23", 5.0), ("#26272B", "#0E0F11", 2.0),
                   ("#0D0D0F", "#020203", 0.0)],
        "fog": ("#FFFFFF", 0.07),
        "stars": True,
        "fg": "#FFFFFF", "muted": "#FFFFFFA8", "faint": "#FFFFFF4D",
        "glass": ["#FFFFFF26", "#FFFFFF0F"], "glass_stroke": "#FFFFFF30",
        "shadow": "#00000099", "solid": "#FFFFFF", "on_solid": "#000000",
        "scrim": "#000000", "eye": ["#FFFFFF", "#DADADA"], "eye_glow": "#FFFFFFAA",
    },
    "light": {
        "label": "Світлий",
        "sky": ["#FCFCFB", "#EDEDEB", "#DCDCD9"],
        "glow": ("#FFFFFF", 0.9),
        "ridges": [("#CFCFCC", "#DDDDDA", 5.0), ("#AEAEAB", "#C4C4C1", 2.0),
                   ("#858582", "#9A9A97", 0.0)],
        "fog": ("#FFFFFF", 0.55),
        "stars": False,
        "fg": "#0B0B0C", "muted": "#0B0B0CA3", "faint": "#0B0B0C47",
        "glass": ["#FFFFFFC2", "#FFFFFF7A"], "glass_stroke": "#FFFFFFE6",
        "shadow": "#0000001F", "solid": "#0B0B0C", "on_solid": "#FFFFFF",
        "scrim": "#F2F2F0", "eye": ["#2A2A2C", "#000000"], "eye_glow": "#00000040",
    },
}


class Doc:
    """Collects FigCraft commands and predicts the id each one creates."""

    def __init__(self) -> None:
        self.steps: list[dict] = []
        self.expected: list[int | None] = []
        self.next_id = 2

    def create(self, command: str, params: dict) -> int:
        params.setdefault("select", False)
        self.steps.append({"command": command, "params": params})
        node_id = self.next_id
        self.expected.append(node_id)
        self.next_id += 1
        return node_id

    def image_fill(self, target: int, path: Path) -> None:
        """Fill an existing shape with a picture; this creates no new layer."""
        self.steps.append({"command": "image.place",
                           "params": {"path": str(path), "target": target, "mode": "fill"}})
        self.expected.append(target)

    def frame(self, x, y, w, h, name, parent=None, **props) -> int:
        props.setdefault("clip", True)
        params = {"x": x, "y": y, "width": w, "height": h, "name": name, "props": props}
        if parent is not None:
            params["parent"] = parent
        return self.create("frame.create", params)

    def rect(self, parent, x, y, w, h, name="rect", **props) -> int:
        return self.create("shape.rectangle", {"x": x, "y": y, "width": w, "height": h,
                                               "parent": parent, "name": name, "props": props})

    def ellipse(self, parent, x, y, w, h, name="ellipse", **props) -> int:
        return self.create("shape.ellipse", {"x": x, "y": y, "width": w, "height": h,
                                             "parent": parent, "name": name, "props": props})

    def vector(self, parent, path, name, **props) -> int:
        return self.create("vector.create", {"path": path, "x": 0, "y": 0, "parent": parent,
                                             "name": name, "props": props})

    def text(self, parent, x, y, s, size, color, style="Regular", width=None, align="left",
             tracking=None, line_height=None, tnum=False, upper=False, name=None, **extra) -> int:
        props = {"fontFamily": FONT, "fontStyle": style, "fontSize": size, "fill": color,
                 "textAlign": align, **extra}
        if tracking is not None:
            props["letterSpacing"] = tracking
        if line_height is not None:
            props["lineHeight"] = line_height
        if tnum:
            props["features"] = {"tnum": True}
        if upper:
            props["textCase"] = "upper"
        params = {"text": s, "x": x, "y": y, "parent": parent, "props": props}
        if width is not None:
            params["width"] = width
            props.setdefault("textAutoResize", "height")
        if name:
            params["name"] = name
        return self.create("text.create", params)

    def icon(self, parent, key, x, y, color, weight=2.0, size=None) -> int:
        params = {"path": ICONS[key], "x": x, "y": y, "parent": parent, "name": f"icon/{key}",
                  "props": {"fill": "none", "stroke": color, "strokeWeight": weight,
                            "strokeCap": "round", "strokeJoin": "round"}}
        if size:
            params["width"] = size
        return self.create("vector.create", params)


def vgrad(*stops):
    return [{"type": "linearGradient", "stops": list(stops), "from": [0.5, 0], "to": [0.5, 1]}]


def radial(color_hex_rgb, alpha):
    a = f"{round(alpha * 255):02X}"
    return [{"type": "radialGradient", "stops": [f"{color_hex_rgb}{a}", f"{color_hex_rgb}00"]}]


def shadow(t, y=14, r=36):
    return {"type": "dropShadow", "color": t["shadow"], "offset": [0, y], "radius": r, "spread": 0}


FLAT = {
    # The video client is flat and bold: solid surfaces, no blur, no rims.
    "dark": {"bg": "#0A0A0B", "surface": "#1C1C1F", "surface2": "#2C2C30"},
    "light": {"bg": "#FFFFFF", "surface": "#F0F0F2", "surface2": "#E2E2E5"},
}


def flat(t):
    """A theme variant where glass() draws solid surfaces and screen() a plain page."""
    key = "dark" if t["label"] == "Темний" else "light"
    c = FLAT[key]
    return {**t, "flat": True, "glass": [c["surface"], c["surface"]], "glass_stroke": "#00000000",
            "sky": [c["bg"]] * 3, "surface2": c["surface2"]}


def glass(d, t, parent, x, y, w, h, r, name, blur=26, depth=True) -> int:
    """A frosted panel: blurred backdrop, a lighter top edge, a hairline rim, a soft drop."""
    if t.get("flat"):
        return d.rect(parent, x, y, w, h, name=name, fill=t["glass"][0], cornerRadius=r,
                      cornerSmoothing=0.6)
    effects = [{"type": "backgroundBlur", "radius": blur}]
    if depth:
        effects.append(shadow(t))
    return d.rect(parent, x, y, w, h, name=name, fills=vgrad(*t["glass"]), cornerRadius=r,
                  cornerSmoothing=0.6, stroke=t["glass_stroke"], strokeWeight=1,
                  strokeAlign="inside", effects=effects)


def glass_frame(d, t, parent, x, y, w, h, r, name, blur=26) -> int:
    """Like glass(), but a clipping frame so children (slider fills) stay inside the corners."""
    return d.frame(x, y, w, h, name, parent=parent, fills=vgrad(*t["glass"]), cornerRadius=r,
                   cornerSmoothing=0.6, stroke=t["glass_stroke"], strokeWeight=1,
                   strokeAlign="inside", effects=[{"type": "backgroundBlur", "radius": blur},
                                                  shadow(t)])


def ridge_path(seed, base, amp, rough):
    rnd = random.Random(seed)
    phases = [rnd.uniform(0, math.tau) for _ in range(4)]
    pts = []
    for i in range(0, 41):
        x = i * W / 40
        y = base
        for k, (freq, a) in enumerate([(1.3, 1.0), (2.9, 0.45), (6.1, 0.22), (11.7, rough)]):
            y -= amp * a * math.sin(x / W * math.tau * freq / 2 + phases[k])
        pts.append((x, y))
    path = f"M0 {H} L{pts[0][0]:.1f} {pts[0][1]:.1f} "
    path += " ".join(f"L{x:.1f} {y:.1f}" for x, y in pts[1:])
    return path + f" L{W} {H} Z"


def backdrop(d, t, f) -> None:
    """Sky, light source, stars, and three ridges with fog between them."""
    d.rect(f, 0, 0, W, H, name="bg/sky", fills=vgrad(*t["sky"]))
    glow_rgb, glow_a = t["glow"]
    d.ellipse(f, 470, -260, 560, 560, name="bg/light", fills=radial(glow_rgb, glow_a))
    if t["stars"]:
        rnd = random.Random(7)
        for _ in range(90):
            s = rnd.choice([1.2, 1.4, 1.6, 2.0, 2.6])
            sy = rnd.uniform(4, 250) ** 1.0
            d.ellipse(f, rnd.uniform(4, W - 4), sy, s, s, name="bg/star", fill="#FFFFFF",
                      opacity=round(rnd.uniform(0.18, 0.85) * (1 - sy / 330), 2))
    specs = [(11, 236, 46, 0.10), (23, 300, 40, 0.08), (31, 372, 30, 0.05)]
    fog_rgb, fog_a = t["fog"]
    for i, ((top, bottom, blur), (seed, base, amp, rough)) in enumerate(zip(t["ridges"], specs)):
        props = {"fills": vgrad(top, bottom)}
        if blur:
            props["effects"] = [{"type": "layerBlur", "radius": blur}]
        d.vector(f, ridge_path(seed, base, amp, rough), f"bg/ridge-{i}", **props)
        if i < 2:
            a = f"{round(fog_a * 255):02X}"
            d.rect(f, -40, base - 30, W + 80, 120, name=f"bg/fog-{i}",
                   fills=vgrad(f"{fog_rgb}00", f"{fog_rgb}{a}", f"{fog_rgb}00"),
                   effects=[{"type": "layerBlur", "radius": 18}])


def scrim(d, t, f, alpha, blur) -> None:
    a = f"{round(alpha * 255):02X}"
    d.rect(f, 0, 0, W, H, name="scrim", fill=f"{t['scrim']}{a}",
           effects=[{"type": "backgroundBlur", "radius": blur}])


def eyes(d, t, f, cx, cy, w, h, gap, glow=True, name="face") -> None:
    if glow:
        d.ellipse(f, cx - (gap + 2 * w) * 1.4, cy - h * 1.25, (gap + 2 * w) * 2.8, h * 2.5,
                  name=f"{name}/glow", fills=radial(t["eye_glow"][:7], int(t["eye_glow"][7:], 16) / 255 * 0.55))
    for side, ex in (("left", cx - gap / 2 - w), ("right", cx + gap / 2)):
        d.rect(f, ex, cy - h / 2, w, h, name=f"{name}/eye-{side}", fills=vgrad(*t["eye"]),
               cornerRadius=w / 2,
               effects=[{"type": "dropShadow", "color": t["eye_glow"], "offset": [0, 0],
                         "radius": max(8, w * 0.45), "spread": 0}])


def status(d, t, f) -> None:
    d.text(f, 600, 21, "87%", 15, t["muted"], "Medium", width=86, align="right", tnum=True)
    d.icon(f, "wifi", 694, 18, t["fg"], 1.8)
    d.icon(f, "battery", 730, 18, t["fg"], 1.8)


# --- Shared pieces ----------------------------------------------------------

def screen(d, t, x, y, name, depth_scrim=None):
    """A frame with the atmospheric backdrop and, optionally, a frosted scrim over it."""
    f = d.frame(x, y, W, H, f"{t['label']} · {name}", fill=t["sky"][-1])
    if t.get("flat"):
        return f
    backdrop(d, t, f)
    if depth_scrim:
        scrim(d, t, f, *depth_scrim)
    return f


def face(d, t, f, cx, cy, state, s=1.0, glow=None):
    """The bot's face in one of its states, centred on (cx, cy), scaled by s."""
    pills = {
        "idle": (22, 48, 22, 0, 0),
        "listen": (26, 60, 26, 0, 0),
        "think": (20, 40, 22, 8, -10),
        "speak": (24, 34, 22, 0, 0),
        "squint": (22, 20, 22, 0, 4),
    }
    if state in pills:
        w, h, gap, dx, dy = pills[state]
        eyes(d, t, f, cx + dx * s, cy + dy * s, w * s, h * s, gap * s,
             glow=(state == "listen") if glow is None else glow, name=f"face/{state}")
    elif state == "happy":
        for side in (-1, 1):
            x0 = cx + side * (11 * s + 12 * s) - 12 * s
            path = (f"M{x0:.1f} {cy + 6 * s:.1f} Q {x0 + 12 * s:.1f} {cy - 14 * s:.1f} "
                    f"{x0 + 24 * s:.1f} {cy + 6 * s:.1f}")
            d.vector(f, path, "face/happy", fill="none", stroke=t["eye"][0],
                     strokeWeight=9 * s, strokeCap="round",
                     effects=[{"type": "dropShadow", "color": t["eye_glow"], "offset": [0, 0],
                               "radius": 10 * s, "spread": 0}])
    elif state == "sleep":
        for side in (-1, 1):
            d.rect(f, cx + side * 23 * s - 13 * s, cy - 3 * s, 26 * s, 6 * s, name="face/sleep",
                   fill=t["eye"][0], cornerRadius=3 * s, opacity=0.8)
        d.text(f, cx + 40 * s, cy - 40 * s, "z", 18 * s, t["muted"], "Medium")
        d.text(f, cx + 54 * s, cy - 58 * s, "z", 13 * s, t["faint"], "Medium")
    elif state == "confused":
        glow_fx = [{"type": "dropShadow", "color": t["eye_glow"], "offset": [0, 0],
                    "radius": 10 * s, "spread": 0}]
        d.rect(f, cx - 34 * s, cy - 24 * s, 22 * s, 48 * s, name="face/confused-l",
               fills=vgrad(*t["eye"]), cornerRadius=11 * s, effects=glow_fx)
        d.rect(f, cx + 12 * s, cy - 6 * s, 22 * s, 30 * s, name="face/confused-r",
               fills=vgrad(*t["eye"]), cornerRadius=11 * s, effects=glow_fx)


def solid_button(d, t, f, x, y, w, h, label, icon=None, size=17):
    d.rect(f, x, y, w, h, name=f"button/{label}", fill=t["solid"], cornerRadius=h / 2,
           cornerSmoothing=0.6, effects=[shadow(t, 8, 20)])
    if icon:
        d.icon(f, icon, x + 22, y + (h - 24) / 2, t["on_solid"], 2.0)
        d.text(f, x + 54, y + (h - size * 1.2) / 2, label, size, t["on_solid"], "SemiBold")
    else:
        d.text(f, x, y + (h - size * 1.2) / 2, label, size, t["on_solid"], "SemiBold", width=w,
               align="center")


def glass_button(d, t, f, x, y, w, h, label, icon=None, size=17):
    glass(d, t, f, x, y, w, h, h / 2, f"button/{label}", depth=False)
    if icon and not label:
        d.icon(f, icon, x + (w - 24) / 2, y + (h - 24) / 2, t["fg"], 1.9)
    elif icon:
        d.icon(f, icon, x + 20, y + (h - 24) / 2, t["fg"], 1.9)
        d.text(f, x + 52, y + (h - size * 1.2) / 2, label, size, t["fg"], "Medium")
    else:
        d.text(f, x, y + (h - size * 1.2) / 2, label, size, t["fg"], "Medium", width=w,
               align="center")


def eyebrow(d, t, f, x, y, s, width=None, align="left"):
    d.text(f, x, y, s, 15, t["muted"], "SemiBold", tracking=1.4, upper=True, width=width,
           align=align)


def music_art(d, t, f, x, y, size, r):
    d.rect(f, x, y, size, size, name="music/art", cornerRadius=r, cornerSmoothing=0.6,
           fills=[{"type": "linearGradient", "stops": ["#E9E9E7", "#5C5C5E", "#151516"],
                   "from": [0, 0], "to": [1, 1]}],
           effects=[shadow(t, size * 0.08, size * 0.2)])
    d.ellipse(f, x + size * 0.25, y + size * 0.16, size / 2, size / 2, name="music/art-sun",
              fills=radial("#FFFFFF", 0.95))


# --- Core loop --------------------------------------------------------------

def home_content(d, t, f) -> None:
    status(d, t, f)
    d.text(f, 40, 21, "Львів", 15, t["muted"], "Medium")
    d.text(f, 0, 70, "Четвер, 4 грудня", 19, t["muted"], "Medium", width=W, align="center")
    d.text(f, 0, 82, "14:32", 168, t["fg"], "ExtraLight", width=W, align="center",
           tracking=-6, tnum=True, effects=[{"type": "dropShadow", "color": t["shadow"],
                                             "offset": [0, 8], "radius": 30, "spread": 0}])
    wy, wh = 330, 114
    glass(d, t, f, 40, wy, 288, wh, 30, "widget/music")
    music_art(d, t, f, 56, wy + 17, 80, 18)
    d.text(f, 152, wy + 26, "Says", 20, t["fg"], "SemiBold", tracking=-0.3)
    d.text(f, 152, wy + 52, "Nils Frahm", 15, t["muted"], "Medium")
    d.rect(f, 152, wy + 86, 96, 3, name="music/track", fill=t["faint"], cornerRadius=2)
    d.rect(f, 152, wy + 86, 58, 3, name="music/progress", fill=t["fg"], cornerRadius=2)
    d.ellipse(f, 264, wy + 64, 48, 48, name="music/play", fill=t["solid"],
              effects=[shadow(t, 6, 14)])
    d.icon(f, "play", 277, wy + 76, t["on_solid"], 2.0)
    glass(d, t, f, 340, wy, 156, wh, 30, "widget/weather")
    d.icon(f, "cloud", 358, wy + 18, t["fg"], 1.8)
    d.text(f, 356, wy + 50, "3°", 40, t["fg"], "Light", tracking=-1.5)
    d.text(f, 390, wy + 21, "Хмарно", 15, t["muted"], "Medium", width=90, align="right")
    d.text(f, 400, wy + 72, "+4°/−1°", 15, t["muted"], "Medium", width=80, align="right",
           tnum=True)
    glass(d, t, f, 508, wy, 156, wh, 30, "widget/timer")
    d.icon(f, "timer", 526, wy + 18, t["fg"], 1.8)
    d.text(f, 524, wy + 48, "12:40", 30, t["fg"], "Regular", tracking=-0.8, tnum=True)
    d.text(f, 570, wy + 21, "Паста", 15, t["muted"], "Medium", width=78, align="right")
    d.rect(f, 526, wy + 92, 120, 3, name="timer/track", fill=t["faint"], cornerRadius=2)
    d.rect(f, 526, wy + 92, 74, 3, name="timer/progress", fill=t["fg"], cornerRadius=2)
    glass(d, t, f, 676, wy, 84, wh, 30, "widget/face")
    eyes(d, t, f, 718, wy + 57, 14, 32, 16, glow=True, name="face/mini")


def home(d, t, x, y) -> None:
    home_content(d, t, screen(d, t, x, y, "Головний"))


def listening(d, t, x, y) -> None:
    f = screen(d, t, x, y, "Слухаю", (0.5, 22))
    status(d, t, f)
    face(d, t, f, 400, 160, "listen", 2.4)
    d.ellipse(f, 352, 274, 8, 8, name="listening/dot", fill=t["fg"],
              effects=[{"type": "dropShadow", "color": t["eye_glow"], "offset": [0, 0],
                        "radius": 10, "spread": 0}])
    eyebrow(d, t, f, 366, 268, "Слухаю")
    d.text(f, 60, 298, "Яка завтра погода у Львові?", 34, t["fg"], "Regular", width=680,
           align="center", tracking=-0.9)
    glass_button(d, t, f, 212, 384, 64, 64, "", "close")
    glass(d, t, f, 288, 384, 300, 64, 32, "voice/level")
    d.icon(f, "mic", 312, 404, t["fg"], 1.8)
    heights = [8, 14, 24, 34, 20, 40, 28, 18, 36, 24, 12, 30, 20, 10, 16, 8]
    for i, hh in enumerate(heights):
        d.rect(f, 356 + i * 13, 416 - hh / 2, 4, hh, name="voice/bar", fill=t["fg"],
               cornerRadius=2, opacity=round(0.45 + 0.55 * hh / 40, 2))


def thinking(d, t, x, y) -> None:
    f = screen(d, t, x, y, "Думаю", (0.5, 22))
    status(d, t, f)
    face(d, t, f, 400, 160, "think", 2.4, glow=False)
    eyebrow(d, t, f, 0, 268, "Думаю", width=W, align="center")
    d.text(f, 60, 298, "Яка завтра погода у Львові?", 34, t["muted"], "Regular", width=680,
           align="center", tracking=-0.9)
    glass(d, t, f, 220, 384, 360, 64, 32, "progress")
    d.text(f, 220, 396, "Шукаю прогноз для Львова", 17, t["fg"], "Medium", width=360,
           align="center")
    d.rect(f, 300, 428, 200, 3, name="progress/track", fill=t["faint"], cornerRadius=2)
    fg = t["fg"][:7]
    d.rect(f, 340, 428, 90, 3, name="progress/shimmer", cornerRadius=2,
           fills=[{"type": "linearGradient", "stops": [fg + "00", fg, fg + "00"],
                   "from": [0, 0.5], "to": [1, 0.5]}])


def answer(d, t, x, y) -> None:
    f = screen(d, t, x, y, "Відповідь", (0.28, 14))
    status(d, t, f)
    glass(d, t, f, 40, 44, 104, 60, 30, "face/capsule")
    eyes(d, t, f, 92, 74, 13, 22, 16, glow=True, name="face/speaking")
    d.text(f, 40, 132, "Завтра у Львові до +4°, хмарно. Увечері дощ — візьми парасолю.",
           27, t["fg"], "Regular", width=344, tracking=-0.6, line_height="132%")
    glass_button(d, t, f, 40, 380, 130, 48, "Погодинно", size=16)
    glass_button(d, t, f, 180, 380, 136, 48, "На тиждень", size=16)
    glass(d, t, f, 416, 44, 344, 400, 34, "card/weather")
    d.text(f, 440, 68, "Львів · завтра", 15, t["muted"], "Medium")
    d.text(f, 434, 92, "+4°", 104, t["fg"], "ExtraLight", tracking=-5)
    d.icon(f, "rain", 664, 108, t["fg"], 1.4, size=68)
    d.text(f, 440, 226, "Хмарно, дощ увечері", 17, t["fg"], "Medium")
    d.text(f, 440, 252, "Вітер 4 м/с · Вологість 81%", 15, t["muted"], "Medium")
    d.rect(f, 440, 290, 296, 1, name="divider", fill=t["faint"])
    hours = [("09", "cloud", "+1°"), ("12", "cloud", "+3°"), ("15", "cloud", "+4°"),
             ("18", "rain", "+2°"), ("21", "rain", "0°")]
    for i, (hh, ic, temp) in enumerate(hours):
        hx = 440 + i * 61
        d.text(f, hx, 308, hh, 15, t["muted"], "Medium", width=50, align="center", tnum=True)
        d.icon(f, ic, hx + 13, 340, t["fg"], 1.6)
        d.text(f, hx, 380, temp, 18, t["fg"], "Medium", width=50, align="center", tnum=True)


def controls(d, t, x, y) -> None:
    f = screen(d, t, x, y, "Керування", (0.55, 30))
    d.text(f, 40, 34, "Керування", 28, t["fg"], "SemiBold", tracking=-0.8)
    d.text(f, 600, 42, "14:32", 18, t["muted"], "Medium", width=160, align="right", tnum=True)
    tiles = [("wifi", "Wi-Fi", "Домашня", True), ("mute", "Без звуку", "Вимкнено", False),
             ("moon", "Нічний режим", "з 22:00", True), ("dnd", "Не турбувати", "Вимкнено", False)]
    tw, th, gap = 196, 160, 12
    for i, (ic, label, sub, on) in enumerate(tiles):
        tx, ty = 40 + (i % 2) * (tw + gap), 96 + (i // 2) * (th + gap)
        if on:
            d.rect(f, tx, ty, tw, th, name=f"tile/{ic}", fill=t["solid"], cornerRadius=30,
                   cornerSmoothing=0.6, effects=[shadow(t)])
        else:
            glass(d, t, f, tx, ty, tw, th, 30, f"tile/{ic}")
        fg = t["on_solid"] if on else t["fg"]
        sub_c = (t["on_solid"] + "99") if on else t["muted"]
        d.icon(f, ic, tx + 22, ty + 22, fg, 1.9)
        d.text(f, tx + 22, ty + 98, label, 19, fg, "SemiBold", tracking=-0.3)
        d.text(f, tx + 22, ty + 124, sub, 15, sub_c, "Medium")
    for i, (ic, pct) in enumerate([("sun", 0.7), ("volume", 0.45)]):
        sx = 460 + i * 156
        sl = glass_frame(d, t, f, sx, 96, 144, 332, 36, f"slider/{ic}")
        fill_h = round(332 * pct)
        d.rect(sl, 0, 332 - fill_h, 144, fill_h, name="slider/fill", fill=t["solid"])
        d.icon(sl, ic, 60, 284, t["on_solid"], 2.0)
        d.text(sl, 0, 24, f"{int(pct * 100)}%", 22, t["fg"], "Light", width=144,
               align="center", tnum=True)


# --- Time and media ---------------------------------------------------------

def alarm(d, t, x, y) -> None:
    """Urgency through scale and contrast, not colour: the one screen you must act on."""
    f = screen(d, t, x, y, "Будильник", (0.35, 18))
    glass(d, t, f, 300, 32, 200, 44, 22, "alarm/label", depth=False)
    d.icon(f, "alarm", 320, 42, t["fg"], 1.8)
    d.text(f, 352, 44, "Будильник", 16, t["fg"], "Medium")
    face(d, t, f, 400, 122, "happy", 1.3)
    d.text(f, 0, 140, "07:00", 150, t["fg"], "ExtraLight", width=W, align="center",
           tracking=-6, tnum=True)
    d.text(f, 0, 316, "Доброго ранку. Надворі +1°, хмарно.", 20, t["muted"], "Medium",
           width=W, align="center")
    glass(d, t, f, 40, 372, 460, 76, 38, "alarm/swipe")
    d.ellipse(f, 46, 378, 64, 64, name="alarm/knob", fill=t["solid"], effects=[shadow(t, 6, 16)])
    d.icon(f, "close", 66, 398, t["on_solid"], 2.2)
    d.text(f, 110, 398, "Проведи, щоб вимкнути", 19, t["muted"], "Medium", width=380,
           align="center")
    glass_button(d, t, f, 516, 372, 244, 76, "Ще 10 хвилин", size=19)


def timers(d, t, x, y) -> None:
    f = screen(d, t, x, y, "Таймери", (0.45, 24))
    d.text(f, 40, 34, "Таймери", 28, t["fg"], "SemiBold", tracking=-0.8)
    cx, cy, dia = 210, 270, 300
    d.ellipse(f, cx - dia / 2, cy - dia / 2, dia, dia, name="ring/track", fill=t["faint"],
              arcInner=0.93)
    d.ellipse(f, cx - dia / 2, cy - dia / 2, dia, dia, name="ring/progress", fill=t["fg"],
              arcStart=-90, arcSweep=round(360 * 0.62), arcInner=0.93)
    d.text(f, cx - 140, cy - 50, "12:40", 64, t["fg"], "Light", width=280, align="center",
           tracking=-2, tnum=True)
    d.text(f, cx - 140, cy + 28, "Паста", 19, t["muted"], "Medium", width=280, align="center")
    rows = [("Пральна машина", "38:10"), ("Чай", "02:55")]
    for i, (label, left) in enumerate(rows):
        ry = 96 + i * 88
        glass(d, t, f, 400, ry, 360, 76, 28, f"timer/{i}")
        d.icon(f, "timer", 424, ry + 26, t["fg"], 1.8)
        d.text(f, 462, ry + 27, label, 18, t["fg"], "Medium")
        d.text(f, 620, ry + 20, left, 28, t["fg"], "Light", width=120, align="right", tnum=True)
    d.ellipse(f, 400, 300, 84, 84, name="timer/pause", fill=t["solid"], effects=[shadow(t, 8, 20)])
    d.icon(f, "pause", 430, 330, t["on_solid"], 3.0)
    glass_button(d, t, f, 500, 310, 136, 64, "+1 хв", "plus", size=18)
    glass_button(d, t, f, 648, 310, 112, 64, "", "stop")


def music(d, t, x, y) -> None:
    f = screen(d, t, x, y, "Зараз грає", (0.42, 34))
    music_art(d, t, f, 40, 72, 300, 34)
    eyebrow(d, t, f, 380, 84, "Зараз грає")
    d.text(f, 380, 110, "Says", 44, t["fg"], "SemiBold", tracking=-1.4)
    d.text(f, 380, 166, "Nils Frahm · Spaces", 20, t["muted"], "Medium")
    d.rect(f, 380, 230, 380, 4, name="music/track", fill=t["faint"], cornerRadius=2)
    d.rect(f, 380, 230, 146, 4, name="music/progress", fill=t["fg"], cornerRadius=2)
    d.ellipse(f, 518, 224, 16, 16, name="music/thumb", fill=t["fg"], effects=[shadow(t, 2, 6)])
    d.text(f, 380, 246, "3:12", 15, t["muted"], "Medium", tnum=True)
    d.text(f, 660, 246, "8:19", 15, t["muted"], "Medium", width=100, align="right", tnum=True)
    glass_button(d, t, f, 420, 296, 72, 72, "", "prev")
    d.ellipse(f, 520, 288, 88, 88, name="music/pause", fill=t["solid"], effects=[shadow(t, 8, 22)])
    d.icon(f, "pause", 552, 320, t["on_solid"], 3.0)
    glass_button(d, t, f, 636, 296, 72, 72, "", "next")
    d.icon(f, "volume", 380, 410, t["muted"], 1.8)
    d.rect(f, 420, 420, 340, 4, name="volume/track", fill=t["faint"], cornerRadius=2)
    d.rect(f, 420, 420, 150, 4, name="volume/level", fill=t["fg"], cornerRadius=2)


def night(d, t, x, y) -> None:
    """Ambient clock: no glass, no blur, very low light. Night is always dark."""
    f = d.frame(x, y, W, H, f"{t['label']} · Нічний годинник", fill="#000000")
    dim = "#FFFFFF"
    d.text(f, 0, 120, "02:47", 176, dim + "5C", "ExtraLight", width=W, align="center",
           tracking=-7, tnum=True)
    d.text(f, 0, 330, "П'ятниця, 5 грудня", 18, dim + "38", "Medium", width=W, align="center")
    d.icon(f, "alarm", 352, 372, dim + "40", 1.6)
    d.text(f, 384, 374, "07:00", 17, dim + "40", "Medium", tnum=True)
    for side in (-1, 1):
        d.rect(f, 400 + side * 16 - 9, 440, 18, 4, name="face/sleep", fill=dim + "33",
               cornerRadius=2)


def day(d, t, x, y) -> None:
    f = screen(d, t, x, y, "Твій день", (0.3, 16))
    glass(d, t, f, 40, 40, 104, 60, 30, "face/capsule")
    face(d, t, f, 92, 72, "happy", 0.62)
    d.text(f, 40, 128, "Доброго ранку", 38, t["fg"], "SemiBold", tracking=-1.2)
    d.text(f, 40, 182, "Сьогодні три події, +4° і дощ увечері. Перша — за 20 хвилин.", 20,
           t["muted"], "Regular", width=340, line_height="135%")
    glass_button(d, t, f, 40, 380, 168, 48, "+4° хмарно", "cloud", size=16)
    glass_button(d, t, f, 218, 380, 168, 48, "Дощ о 18:00", "rain", size=16)
    glass(d, t, f, 416, 40, 344, 404, 34, "card/agenda")
    d.text(f, 440, 64, "Четвер, 4 грудня", 15, t["muted"], "Medium")
    d.rect(f, 459, 104, 2, 316, name="agenda/line", fill=t["faint"])
    events = [("09:30", "Стендап", "Онлайн", "next"), ("13:00", "Обід з Олею", "Кав'ярня на Ринку", ""),
              ("18:00", "Тренування", "Спортзал", ""), ("21:00", "Подзвонити мамі", "", "")]
    for i, (time, title, place, mark) in enumerate(events):
        ey = 100 + i * 82
        if mark == "next":
            d.ellipse(f, 452, ey + 6, 16, 16, name="agenda/next", fill=t["fg"],
                      effects=[{"type": "dropShadow", "color": t["eye_glow"], "offset": [0, 0],
                                "radius": 8, "spread": 0}])
        else:
            d.ellipse(f, 455, ey + 9, 10, 10, name="agenda/dot", fill=t["sky"][-1],
                      stroke=t["muted"], strokeWeight=2, strokeAlign="inside")
        d.text(f, 484, ey + 2, time, 15, t["muted"], "Medium", tnum=True)
        d.text(f, 540, ey, title, 19, t["fg"], "SemiBold", tracking=-0.3)
        if place:
            d.text(f, 540, ey + 28, place, 15, t["muted"], "Medium")
    d.rect(f, 644, 96, 96, 28, name="agenda/soon", fill=t["solid"], cornerRadius=14)
    d.text(f, 644, 101, "за 20 хв", 15, t["on_solid"], "SemiBold", width=96, align="center")


# --- System -----------------------------------------------------------------

def message(d, t, x, y) -> None:
    f = screen(d, t, x, y, "Повідомлення")
    home_content(d, t, f)
    scrim(d, t, f, 0.3, 10)
    glass(d, t, f, 40, 24, 720, 112, 32, "banner", blur=34)
    d.ellipse(f, 60, 46, 68, 68, name="avatar", fills=vgrad("#BDBDBB", "#5E5E60"))
    d.text(f, 60, 64, "О", 26, "#FFFFFF", "SemiBold", width=68, align="center")
    d.text(f, 148, 46, "Оля", 18, t["fg"], "SemiBold")
    d.text(f, 192, 48, "· Telegram · зараз", 15, t["muted"], "Medium")
    d.text(f, 148, 76, "Будеш на обіді о 13:00?", 21, t["fg"], "Regular", tracking=-0.3)
    solid_button(d, t, f, 576, 52, 164, 56, "Відповісти", "mic", size=17)


def apps(d, t, x, y) -> None:
    f = screen(d, t, x, y, "Застосунки", (0.5, 30))
    d.text(f, 40, 34, "Застосунки", 28, t["fg"], "SemiBold", tracking=-0.8)
    glass_button(d, t, f, 620, 28, 140, 48, "Магазин", "bag", size=16)
    items = [("alarm", "Будильник"), ("timer", "Таймер"), ("music", "Музика"),
             ("cloud", "Погода"), ("calendar", "Календар"), ("note", "Нотатки"),
             ("list", "Покупки"), ("convert", "Конвертер"), ("radio", "Радіо"),
             ("focus", "Фокус"), ("home", "Дім"), ("sliders", "Налаштування")]
    gap = (720 - 6 * 96) / 5
    for i, (ic, label) in enumerate(items):
        ax, ay = 40 + (i % 6) * (96 + gap), 104 + (i // 6) * 168
        glass(d, t, f, ax, ay, 96, 96, 28, f"app/{ic}")
        d.icon(f, ic, ax + 30, ay + 30, t["fg"], 1.7, size=36)
        d.text(f, ax - 20, ay + 108, label, 15, t["fg"], "Medium", width=136, align="center")
    for i in range(3):
        d.ellipse(f, 384 + i * 14, 446, 8, 8, name="page/dot", fill=t["fg"] if i == 0 else t["faint"])


def offline(d, t, x, y) -> None:
    f = screen(d, t, x, y, "Немає мережі", (0.5, 26))
    glass(d, t, f, 120, 40, 560, 400, 36, "card/offline")
    face(d, t, f, 400, 104, "squint", 1.0)
    d.text(f, 120, 146, "Немає інтернету", 28, t["fg"], "SemiBold", width=560, align="center",
           tracking=-0.8)
    d.text(f, 170, 190, "Поки зв'язку немає, я не відповідаю на запитання. Решта працює:",
           18, t["muted"], "Regular", width=460, align="center", line_height="135%")
    works = ["Годинник", "Будильники", "Таймери", "Музика з пам'яті"]
    widths = [112, 128, 104, 168]
    wx = 400 - (sum(widths) + 8 * 3) / 2
    for label, w in zip(works, widths):
        d.rect(f, wx, 268, w, 40, name=f"works/{label}", fill=t["fg"] + "14", cornerRadius=20)
        d.text(f, wx, 278, label, 15, t["fg"], "Medium", width=w, align="center")
        wx += w + 8
    solid_button(d, t, f, 176, 344, 210, 60, "Спробувати ще", size=17)
    glass_button(d, t, f, 398, 344, 226, 60, "Налаштувати Wi-Fi", "wifi", size=16)


def qr_modules(n=25, seed=5):
    rnd = random.Random(seed)
    grid = [[rnd.random() < 0.48 for _ in range(n)] for _ in range(n)]

    def finder(r0, c0):
        for r in range(-1, 8):
            for c in range(-1, 8):
                rr, cc = r0 + r, c0 + c
                if 0 <= rr < n and 0 <= cc < n:
                    ring = max(abs(r - 3), abs(c - 3))
                    grid[rr][cc] = ring in (0, 1, 3) if 0 <= r < 7 and 0 <= c < 7 else False
    for r0, c0 in ((0, 0), (0, n - 7), (n - 7, 0)):
        finder(r0, c0)
    return grid


def setup(d, t, x, y) -> None:
    f = screen(d, t, x, y, "Перше вмикання")
    face(d, t, f, 200, 150, "idle", 2.2, glow=True)
    d.text(f, 40, 270, "Привіт! Я Blink.", 34, t["fg"], "SemiBold", tracking=-1)
    d.text(f, 40, 318, "Відскануй код телефоном, щоб під'єднати мене до Wi-Fi.", 19,
           t["muted"], "Regular", width=360, line_height="135%")
    # Sentence case on purpose: in capitals "з" reads as the digit 3 ("КРОК 1 З 3").
    d.text(f, 40, 410, "Крок 1 з 3", 15, t["muted"], "SemiBold")
    for i in range(3):
        d.rect(f, 136 + i * 40, 418, 32, 4, name="step", fill=t["fg"] if i == 0 else t["faint"],
               cornerRadius=2)
    # QR codes need a white quiet zone in both modes, so this card is always paper-white.
    d.rect(f, 456, 64, 304, 352, name="card/qr", fill="#FFFFFF", cornerRadius=34,
           cornerSmoothing=0.6, effects=[shadow(t, 16, 40)])
    grid, m = qr_modules(), 9
    ox, oy = 496, 96
    for r, row in enumerate(grid):
        c = 0
        while c < len(row):
            if row[c]:
                start = c
                while c < len(row) and row[c]:
                    c += 1
                d.rect(f, ox + start * m, oy + r * m, (c - start) * m, m, name="qr", fill="#0B0B0C")
            else:
                c += 1
    d.text(f, 456, 340, "або відкрий blink.local", 16, "#0B0B0CA3", "Medium", width=304,
           align="center")


def face_states(d, t, x, y) -> None:
    f = d.frame(x, y, W, H, f"{t['label']} · Стани обличчя", fill=t["sky"][-1])
    d.rect(f, 0, 0, W, H, name="bg/sky", fills=vgrad(*t["sky"]))
    d.text(f, 40, 30, "Стани обличчя", 28, t["fg"], "SemiBold", tracking=-0.8)
    d.text(f, 40, 66, "Обличчя є на кожному екрані: це завжди видимий стан бота.", 15,
           t["muted"], "Medium")
    states = [("idle", "Чекає"), ("listen", "Слухає"), ("think", "Думає"), ("speak", "Говорить"),
              ("happy", "Радіє"), ("confused", "Не зрозумів"), ("squint", "Мікрофон вимкнено"),
              ("sleep", "Спить")]
    cw, ch, gap = 171, 166, 12
    for i, (state, label) in enumerate(states):
        cx, cy = 40 + (i % 4) * (cw + gap), 100 + (i // 4) * (ch + gap)
        glass(d, t, f, cx, cy, cw, ch, 28, f"state/{state}")
        face(d, t, f, cx + cw / 2, cy + 66, state, 0.85)
        if state == "squint":
            d.ellipse(f, cx + cw - 46, cy + 14, 32, 32, name="badge/mute", fill=t["solid"])
            d.icon(f, "mute", cx + cw - 42, cy + 18, t["on_solid"], 2.0)
        d.text(f, cx, cy + 124, label, 15, t["fg"], "Medium", width=cw, align="center")


# --- Artwork ----------------------------------------------------------------
# Album covers and video thumbnails are abstract monochrome pictures, so the
# prototypes need no licensed images and stay inside the colourless system.

ART_TONES = [("#E9E9E7", "#6A6A6C", "#151516"), ("#3A3A3C", "#121213", "#000000"),
             ("#D8D8D5", "#A3A3A0", "#4A4A4C"), ("#7A7A7C", "#2E2E30", "#0B0B0C"),
             ("#F4F4F2", "#C9C9C6", "#8A8A87")]


def art(d, t, f, x, y, w, h, r, seed, kind=None, depth=True) -> int:
    rnd = random.Random(seed)
    tone = ART_TONES[seed % len(ART_TONES)]
    kind = kind or ["sun", "ridges", "bands", "ring", "person", "dots"][seed % 6]
    a = d.frame(x, y, w, h, f"art/{kind}", parent=f, cornerRadius=r, cornerSmoothing=0.6,
                fills=[{"type": "linearGradient", "stops": list(tone),
                        "from": [rnd.random() * 0.4, 0], "to": [1, 1]}],
                effects=[shadow(t, max(3, h * 0.05), max(8, h * 0.14))] if depth else [])
    light = "#FFFFFF"
    if kind == "sun":
        dia = min(w, h) * 0.62
        d.ellipse(a, w * 0.22, h * 0.14, dia, dia, name="sun", fills=radial(light, 0.92))
    elif kind == "ridges":
        for i, (base, amp, alpha) in enumerate([(0.55, 0.12, 0.35), (0.72, 0.1, 0.6)]):
            pts = [(k * w / 10, h * base - h * amp * math.sin(k * 1.1 + seed + i)) for k in range(11)]
            path = f"M0 {h} " + " ".join(f"L{px:.1f} {py:.1f}" for px, py in pts) + f" L{w} {h} Z"
            d.create("vector.create", {"path": path, "x": 0, "y": 0, "parent": a, "name": "ridge",
                                       "props": {"fill": "#000000", "opacity": alpha}, "select": False})
        d.ellipse(a, w * 0.62, h * 0.12, min(w, h) * 0.2, min(w, h) * 0.2, name="moon",
                  fills=radial(light, 0.9))
    elif kind == "bands":
        for i in range(4):
            d.rect(a, -w * 0.2 + i * w * 0.3, -h * 0.3, w * 0.12, h * 1.8, name="band",
                   fill=light, opacity=0.08 + 0.08 * i, rotation=-24)
    elif kind == "ring":
        dia = min(w, h) * 0.7
        d.ellipse(a, (w - dia) / 2, (h - dia) / 2, dia, dia, name="ring", fill=light,
                  opacity=0.85, arcInner=0.82)
    elif kind == "person":
        hd = h * 0.3
        d.ellipse(a, w * 0.5 - hd / 2, h * 0.2, hd, hd, name="head", fill=light, opacity=0.75)
        d.rect(a, w * 0.5 - h * 0.32, h * 0.56, h * 0.64, h * 0.6, name="shoulders", fill=light,
               opacity=0.6, cornerRadius=h * 0.3)
    elif kind == "dots":
        step = max(w, h) / 9
        for gx in range(10):
            for gy in range(10):
                if (gx + gy + seed) % 3 == 0 and gx * step < w and gy * step < h:
                    s2 = step * (0.18 + 0.3 * ((gx * gy + seed) % 4) / 4)
                    d.ellipse(a, gx * step, gy * step, s2, s2, name="dot", fill=light, opacity=0.7)
    return a


def badge(d, f, x, y, label):
    """A dark pill on artwork (duration, live). Always dark: it sits on pictures."""
    w = 12 + len(label) * 8.6
    d.rect(f, x - w, y, w, 24, name="badge", fill="#000000B3", cornerRadius=8)
    d.text(f, x - w, y + 3, label, 15, "#FFFFFF", "Medium", width=w, align="center", tnum=True)


def title_bar(d, t, f, title, right=None):
    if t.get("flat"):
        d.text(f, 40, 30, title, 32, t["fg"], "Bold", tracking=-1.2)
    else:
        d.text(f, 40, 34, title, 28, t["fg"], "SemiBold", tracking=-0.8)
    if right:
        right()


def mini_player(d, t, f, y=404):
    glass(d, t, f, 40, y, 720, 60, 30, "mini-player", blur=30)
    art(d, t, f, 50, y + 8, 44, 44, 12, 0, "sun", depth=False)
    d.text(f, 108, y + 10, "Says", 17, t["fg"], "SemiBold")
    d.text(f, 108, y + 32, "Nils Frahm", 15, t["muted"], "Medium")
    d.rect(f, 300, y + 29, 300, 3, name="mini/track", fill=t["faint"], cornerRadius=2)
    d.rect(f, 300, y + 29, 116, 3, name="mini/progress", fill=t["fg"], cornerRadius=2)
    d.ellipse(f, 640, y + 8, 44, 44, name="mini/pause", fill=t["solid"])
    d.icon(f, "pause", 650, y + 18, t["on_solid"], 2.6)
    d.icon(f, "next", 708, y + 18, t["fg"], 1.8)


def search_pill(d, t, f, x, y, w, h, text, placeholder=False):
    glass(d, t, f, x, y, w, h, h / 2, "search", depth=False)
    d.icon(f, "search", x + 18, y + (h - 24) / 2, t["muted"], 1.8)
    d.text(f, x + 52, y + (h - 21) / 2, text, 17, t["muted"] if placeholder else t["fg"], "Medium")
    d.ellipse(f, x + w - h + 6, y + 6, h - 12, h - 12, name="search/mic", fill=t["solid"])
    d.icon(f, "mic", x + w - h / 2 - 12, y + (h - 24) / 2, t["on_solid"], 1.9)


def chips(d, t, f, x, y, labels, active=0, h=40):
    for i, label in enumerate(labels):
        w = 28 + len(label) * 9.2
        if i == active:
            d.rect(f, x, y, w, h, name=f"chip/{label}", fill=t["solid"], cornerRadius=h / 2)
            d.text(f, x, y + (h - 19) / 2, label, 15, t["on_solid"], "SemiBold", width=w,
                   align="center")
        else:
            glass(d, t, f, x, y, w, h, h / 2, f"chip/{label}", depth=False)
            d.text(f, x, y + (h - 19) / 2, label, 15, t["fg"], "Medium", width=w, align="center")
        x += w + 8


def switch(d, t, f, x, y, on=True):
    if on:
        d.rect(f, x, y, 60, 34, name="switch", fill=t["solid"], cornerRadius=17)
        d.ellipse(f, x + 29, y + 3, 28, 28, name="switch/knob", fill=t["on_solid"])
    else:
        d.rect(f, x, y, 60, 34, name="switch", fill=t["fg"] + "26", cornerRadius=17)
        d.ellipse(f, x + 3, y + 3, 28, 28, name="switch/knob", fill="#FFFFFF",
                  effects=[shadow(t, 2, 6)])


# --- Music client -----------------------------------------------------------

def music_home(d, t, x, y) -> None:
    f = screen(d, t, x, y, "Музика", (0.55, 34))
    title_bar(d, t, f, "Музика")
    glass_button(d, t, f, 560, 30, 152, 44, "YT Music", "music", size=15)
    glass_button(d, t, f, 716, 30, 44, 44, "", "search")
    eyebrow(d, t, f, 40, 90, "Продовжити")
    items = [("Spaces", "Nils Frahm"), ("Nightfall", "Без назви"), ("Тиша", "Мікс дня"),
             ("Focus", "Плейлист"), ("Колискові", "Плейлист")]
    for i, (name, sub) in enumerate(items):
        ax = 40 + i * 148
        art(d, t, f, ax, 116, 128, 128, 22, i * 7 + 1)
        d.text(f, ax, 254, name, 16, t["fg"], "SemiBold")
        d.text(f, ax, 276, sub, 15, t["muted"], "Medium")
    eyebrow(d, t, f, 40, 314, "Мікси для тебе")
    for i in range(5):
        art(d, t, f, 40 + i * 148, 340, 128, 128, 22, i * 5 + 3)
    mini_player(d, t, f)


def album(d, t, x, y) -> None:
    f = screen(d, t, x, y, "Альбом", (0.55, 34))
    glass_button(d, t, f, 40, 24, 44, 44, "", "back")
    art(d, t, f, 40, 84, 224, 224, 30, 0, "sun")
    d.text(f, 40, 322, "Spaces", 28, t["fg"], "SemiBold", tracking=-0.8)
    d.text(f, 40, 360, "Nils Frahm · 2013 · 9 треків", 15, t["muted"], "Medium")
    solid_button(d, t, f, 40, 396, 140, 56, "Слухати", "play", size=17)
    glass_button(d, t, f, 192, 396, 56, 56, "", "shuffle")
    tracks = [("An Aborted Beginning", "1:37"), ("Says", "8:19"), ("Hammers", "6:27"),
              ("For – Peter – Toilet Brushes", "4:41"), ("Improvisation for Coffee", "5:02"),
              ("Over There, It's Raining", "3:51"), ("Unter", "17:44")]
    for i, (name, dur) in enumerate(tracks):
        ry = 40 + i * 58
        current = i == 1
        if current:
            glass(d, t, f, 296, ry, 464, 54, 20, "track/current", depth=False)
            for b, hh in enumerate([10, 18, 13]):
                d.rect(f, 316 + b * 6, ry + 34 - hh, 3, hh, name="eq", fill=t["fg"], cornerRadius=1)
        else:
            d.text(f, 312, ry + 17, str(i + 1), 15, t["muted"], "Medium", width=24, align="center",
                   tnum=True)
            d.rect(f, 348, ry + 54, 412, 1, name="hairline", fill=t["fg"] + "14")
        d.text(f, 348, ry + 16, name, 17, t["fg"], "SemiBold" if current else "Regular")
        d.text(f, 660, ry + 17, dur, 15, t["muted"], "Medium", width=84, align="right", tnum=True)


def queue(d, t, x, y) -> None:
    f = screen(d, t, x, y, "Черга", (0.55, 34))
    title_bar(d, t, f, "Черга")
    glass_button(d, t, f, 488, 30, 140, 44, "Змішати", "shuffle", size=15)
    glass_button(d, t, f, 636, 30, 124, 44, "Повтор", "repeat", size=15)
    rows = [("Says", "Nils Frahm", "8:19"), ("Re", "Nils Frahm", "5:43"),
            ("Ambre", "Nils Frahm", "3:11"), ("Opening", "Без назви", "4:02"),
            ("Тиха вода", "Мікс дня", "6:30"), ("Сон", "Без назви", "2:58")]
    for i, (name, artist, dur) in enumerate(rows):
        ry = 96 + i * 62
        if i == 0:
            glass(d, t, f, 40, ry, 720, 56, 22, "queue/now", depth=False)
        art(d, t, f, 56 if i == 0 else 84, ry + 8, 40, 40, 10, i * 7 + 1, depth=False)
        tx = 112 if i == 0 else 140
        d.text(f, tx, ry + 8, name, 17, t["fg"], "SemiBold" if i == 0 else "Regular")
        d.text(f, tx, ry + 31, artist, 15, t["muted"], "Medium")
        if i == 0:
            d.text(f, 560, ry + 18, "Зараз", 15, t["muted"], "SemiBold", width=110, align="right")
        else:
            d.icon(f, "grip", 48, ry + 16, t["muted"], 3.0)
        d.text(f, 680, ry + 18, dur, 15, t["muted"], "Medium", width=64, align="right", tnum=True)


def lyrics(d, t, x, y) -> None:
    f = screen(d, t, x, y, "Текст пісні", (0.62, 40))
    art(d, t, f, 40, 28, 48, 48, 12, 1, "ridges", depth=False)
    d.text(f, 100, 30, "Нічний поїзд", 17, t["fg"], "SemiBold")
    d.text(f, 100, 52, "Без назви", 15, t["muted"], "Medium")
    glass_button(d, t, f, 716, 30, 44, 44, "", "close")
    lines = [("За вікном біжать вогні,", 0.32, 24, "Regular"),
             ("місто засинає в тумані,", 0.5, 26, "Regular"),
             ("а ми їдемо далі — туди,", 1.0, 36, "SemiBold"),
             ("де світанок чекає на нас,", 0.5, 26, "Regular"),
             ("де ніхто не спитає, хто ми.", 0.32, 24, "Regular")]
    ly = 112
    for text_, alpha, size, style in lines:
        color = t["fg"][:7] + f"{round(alpha * 255):02X}"
        d.text(f, 40, ly, text_, size, color, style, width=720, align="center", tracking=-0.5)
        ly += size * 1.75
    d.rect(f, 160, 420, 480, 3, name="lyrics/track", fill=t["faint"], cornerRadius=2)
    d.rect(f, 160, 420, 210, 3, name="lyrics/progress", fill=t["fg"], cornerRadius=2)
    d.text(f, 96, 412, "1:48", 15, t["muted"], "Medium", width=52, align="right", tnum=True)
    d.text(f, 652, 412, "3:56", 15, t["muted"], "Medium", tnum=True)


def music_search(d, t, x, y) -> None:
    f = screen(d, t, x, y, "Пошук музики", (0.55, 34))
    search_pill(d, t, f, 40, 28, 720, 60, "нільс фрам")
    chips(d, t, f, 40, 104, ["Усе", "Пісні", "Альбоми", "Виконавці", "Плейлисти"])
    glass(d, t, f, 40, 164, 300, 284, 32, "top-result")
    eyebrow(d, t, f, 64, 184, "Найкращий збіг")
    art(d, t, f, 64, 214, 112, 112, 56, 4, "person")
    d.text(f, 64, 340, "Nils Frahm", 26, t["fg"], "SemiBold", tracking=-0.6)
    d.text(f, 64, 374, "Виконавець · 2,1 млн слухачів", 15, t["muted"], "Medium")
    d.ellipse(f, 268, 228, 56, 56, name="top/play", fill=t["solid"], effects=[shadow(t, 6, 16)])
    d.icon(f, "play", 285, 244, t["on_solid"], 2.0)
    songs = [("Says", "Spaces", "8:19"), ("Familiar", "Felt", "3:38"),
             ("Re", "Screws", "5:43"), ("Ambre", "Wintermusik", "3:11")]
    eyebrow(d, t, f, 364, 170, "Пісні")
    for i, (name, alb, dur) in enumerate(songs):
        ry = 200 + i * 62
        art(d, t, f, 364, ry, 48, 48, 12, i * 2 + 1, depth=False)
        d.text(f, 428, ry + 4, name, 17, t["fg"], "SemiBold")
        d.text(f, 428, ry + 27, f"Пісня · {alb}", 15, t["muted"], "Medium")
        d.text(f, 680, ry + 14, dur, 15, t["muted"], "Medium", width=80, align="right", tnum=True)


# --- Video client (our own YouTube front end) -------------------------------
# Real Creative Commons videos fetched by fetch_video_assets.py: titles,
# channels, view counts, durations, thumbnails, avatars and banners are real.
# Search listings carry no likes, subscriber counts or reliable dates, so the
# screens leave those out instead of inventing them.

VDIR = HERE / "assets/video"
VDATA = json.loads((VDIR / "videos.json").read_text()) if (VDIR / "videos.json").exists() else None
V = {v["id"]: v for v in VDATA["videos"]} if VDATA else {}
CH = VDATA["channels"] if VDATA else {}
EMOJI = re.compile("[\U0001F000-\U0001FAFF☀-➿️]")


def vtitle(vid):
    return " ".join(EMOJI.sub("", V[vid]["title"]).split())


def count_uk(n):
    if n is None:
        return ""
    if n < 1000:
        return str(n)
    if n < 1_000_000:
        val = n / 1000
        return (f"{val:.1f}".rstrip("0").rstrip(".") if val < 10 else f"{val:.0f}").replace(".", ",") + " тис."
    val = n / 1_000_000
    return (f"{val:.1f}".rstrip("0").rstrip(".") if val < 10 else f"{val:.0f}").replace(".", ",") + " млн"


def views_uk(vid):
    n = V[vid]["views"]
    return f"{count_uk(n)} переглядів" if n else ""


def dur(vid):
    s_ = V[vid]["duration"] or 0
    h_, m_, sec = s_ // 3600, s_ % 3600 // 60, s_ % 60
    return f"{h_}:{m_:02d}:{sec:02d}" if h_ else f"{m_}:{sec:02d}"


def thumb(d, t, f, x, y, w, h, r, vid, depth=True, show_badge=True, progress=None) -> int:
    depth = depth and not t.get("flat")
    node = d.rect(f, x, y, w, h, name=f"thumb/{vid}", fill="#111111", cornerRadius=r,
                  cornerSmoothing=0.6, effects=[shadow(t, max(3, h * 0.05), max(8, h * 0.14))] if depth else [])
    d.image_fill(node, VDIR / f"img/thumb-{vid}.jpg")
    if show_badge:
        badge(d, f, x + w - 8, y + h - 32, dur(vid))
    if progress is not None:
        d.rect(f, x + r * 0.6, y + h - 4, (w - r * 1.2), 3, name="watched/track", fill="#FFFFFF59")
        d.rect(f, x + r * 0.6, y + h - 4, (w - r * 1.2) * progress, 3, name="watched", fill="#FFFFFF")
    return node


def avatar(d, f, x, y, size, cid) -> int:
    node = d.ellipse(f, x, y, size, size, name=f"avatar/{CH.get(cid, {}).get('name', cid)}", fill="#777777")
    if CH.get(cid, {}).get("avatar"):
        d.image_fill(node, VDIR / CH[cid]["avatar"])
    return node


def initial_avatar(d, f, x, y, size, letter, tone):
    d.ellipse(f, x, y, size, size, name="avatar/person", fills=vgrad(*tone))
    d.text(f, x, y + size * 0.22, letter, size * 0.42, "#FFFFFF", "SemiBold", width=size, align="center")


def vcard(d, t, f, x, y, w, vid, show_meta=True):
    h = round(w * 9 / 16)
    thumb(d, t, f, x, y, w, h, 16, vid)
    if show_meta:
        cid = V[vid]["channel_id"]
        avatar(d, f, x, y + h + 12, 36, cid)
        d.text(f, x + 48, y + h + 10, vtitle(vid), 17, t["fg"], "Bold", width=w - 48,
               line_height="125%", maxLines=2, tracking=-0.2)
        d.text(f, x + 48, y + h + 56, f"{V[vid]['channel']} · {count_uk(V[vid]['views'])}", 15,
               t["muted"], "Medium", width=w - 48, maxLines=1, textAutoResize="truncate")
    return h


WHITE_T = {"fg": "#FFFFFF", "muted": "#FFFFFFA8", "faint": "#FFFFFF4D",
           "glass": ["#FFFFFF26", "#FFFFFF0F"], "glass_stroke": "#FFFFFF30", "shadow": "#00000099",
           "solid": "#FFFFFF", "on_solid": "#000000"}
FEED = ["gwOrbr8KWDs", "t5-NlTpmOhw", "ROYk9_7Dyrk", "FUFWGhuHwh8", "ydyOKIzOp5I", "pEK4Xjxs2Bg"]
WATCH = "gwOrbr8KWDs"
PLAYING = "t5-NlTpmOhw"


def video_home(d, t, x, y) -> None:
    t = flat(t)
    f = screen(d, t, x, y, "Відео", (0.55, 34))
    title_bar(d, t, f, "Відео")
    search_pill(d, t, f, 360, 26, 340, 52, "Пошук або скажи вголос", placeholder=True)
    initial_avatar(d, f, 712, 28, 48, "Я", ("#9A9A98", "#4A4A4C"))
    chips(d, t, f, 40, 90, ["Усе", "Підписки", "Наука", "Природа", "Код", "Музика"], h=44)
    # Two big cards per row: on a 4" screen a bigger picture beats a denser grid.
    for i in range(2):
        vcard(d, t, f, 40 + i * 368, 152, 352, FEED[i])
        # The next row peeks in at the bottom edge, so the feed reads as scrollable.
        vcard(d, t, f, 40 + i * 368, 444, 352, FEED[i + 2], show_meta=False)


def video_search(d, t, x, y) -> None:
    t = flat(t)
    f = screen(d, t, x, y, "Пошук відео", (0.55, 34))
    search_pill(d, t, f, 40, 28, 720, 60, "прогулянка львовом")
    chips(d, t, f, 40, 104, ["Відео", "Канали", "Плейлисти", "Понад 20 хв", "4K"])
    for r, vid in enumerate(["ydyOKIzOp5I", "evLObxKOiEQ", "FdRN-LZIZrw"]):
        ry = 164 + r * 102
        thumb(d, t, f, 40, ry, 160, 90, 14, vid)
        d.text(f, 220, ry + 2, vtitle(vid), 17, t["fg"], "SemiBold", width=520, maxLines=1,
               textAutoResize="truncate")
        d.text(f, 220, ry + 28, views_uk(vid), 15, t["muted"], "Medium")
        avatar(d, f, 220, ry + 54, 24, V[vid]["channel_id"])
        d.text(f, 252, ry + 57, V[vid]["channel"], 15, t["muted"], "Medium")
        if r == 0:
            glass(d, t, f, 520, ry + 50, 240, 32, 16, "bot-note", depth=False)
            d.icon(f, "sparkle", 532, ry + 54, t["fg"], 1.6)
            d.text(f, 562, ry + 57, "Найдовша: 57 хв, 4K", 15, t["fg"], "Medium")


def overlay_icon(d, f, x, y, icon, size=48, weight=2.2):
    """A control drawn straight on video: a dark disc, no blur, white icon."""
    d.ellipse(f, x, y, size, size, name=f"overlay/{icon}", fill="#00000073")
    d.icon(f, icon, x + (size - 24) / 2, y + (size - 24) / 2, "#FFFFFF", weight)


def player_frame(d, f, vid, dim=0.0):
    node = d.rect(f, 0, 0, W, H, name="video/frame", fill="#000000")
    d.image_fill(node, VDIR / f"img/thumb-{vid}.jpg")
    d.rect(f, 0, 0, W, 130, name="scrim/top", fills=vgrad("#000000B3", "#00000000"))
    d.rect(f, 0, 250, W, 230, name="scrim/bottom", fills=vgrad("#00000000", "#000000D9"))
    if dim:
        d.rect(f, 0, 0, W, H, name="scrim/dim", fill=f"#000000{round(dim * 255):02X}")


def player_progress(d, f, played=0.38):
    total = 720
    d.rect(f, 40, 404, total, 4, name="progress/track", fill="#FFFFFF40", cornerRadius=2)
    d.rect(f, 40, 404, total * played, 4, name="progress/played", fill="#FFFFFF", cornerRadius=2)
    for s0, s1 in [(0.07, 0.11), (0.71, 0.75)]:
        d.rect(f, 40 + total * s0, 400, total * (s1 - s0), 12, name="sponsor/skipped",
               fill="#FFFFFF1F", stroke="#FFFFFF80", strokeWeight=1, strokeAlign="inside",
               cornerRadius=3, dashes=[2, 2])
    d.ellipse(f, 40 + total * played - 8, 398, 16, 16, name="progress/thumb", fill="#FFFFFF")


def video_player(d, t, x, y) -> None:
    """Video is always on black with white controls, in both modes."""
    f = d.frame(x, y, W, H, f"{t['label']} · Відеоплеєр", fill="#000000")
    player_frame(d, f, PLAYING)
    overlay_icon(d, f, 32, 24, "back")
    d.text(f, 96, 26, vtitle(PLAYING), 18, "#FFFFFF", "Bold", width=520, maxLines=1,
           textAutoResize="truncate")
    d.text(f, 96, 52, V[PLAYING]["channel"], 15, "#FFFFFFB3", "Medium")
    overlay_icon(d, f, 652, 24, "captions")
    overlay_icon(d, f, 712, 24, "sliders")
    overlay_icon(d, f, 264, 196, "rewind", 72, 2.6)
    d.ellipse(f, 356, 184, 96, 96, name="player/pause", fill="#FFFFFF")
    d.icon(f, "pause", 392, 220, "#000000", 3.2)
    overlay_icon(d, f, 464, 196, "forward", 72, 2.6)
    player_progress(d, f)
    total = V[PLAYING]["duration"]
    now = int(total * 0.38)
    d.text(f, 40, 424, f"{now // 60}:{now % 60:02d} / {dur(PLAYING)}", 15, "#FFFFFFD9", "Medium",
           tnum=True)
    d.rect(f, 536, 418, 224, 36, name="skipped", fill="#000000A6", cornerRadius=18)
    d.icon(f, "shield", 548, 424, "#FFFFFF", 1.6)
    d.text(f, 580, 426, "Пропущено 2 вставки", 15, "#FFFFFF", "Medium")


def video_settings(d, t, x, y) -> None:
    f = d.frame(x, y, W, H, f"{t['label']} · Налаштування відео", fill="#000000")
    player_frame(d, f, PLAYING, dim=0.35)
    player_progress(d, f)
    d.rect(f, 392, 32, 368, 352, name="sheet", fill="#1C1C1F", cornerRadius=28, cornerSmoothing=0.6,
           effects=[shadow(WHITE_T, 16, 40)])
    d.text(f, 416, 52, "Налаштування відео", 19, "#FFFFFF", "Bold")
    rows = [("Якість", "1080p", "chevron"), ("Швидкість", "1,0×", "chevron"),
            ("Субтитри", "Українська, автопереклад", "chevron"),
            ("Пропускати вставки", "SponsorBlock", "on"), ("Лише звук", "Екран гасне", "off")]
    for i, (label, sub, kind) in enumerate(rows):
        ry = 92 + i * 56
        d.text(f, 416, ry + 2, label, 17, "#FFFFFF", "Medium")
        d.text(f, 416, ry + 24, sub, 15, "#FFFFFFA8", "Medium")
        if kind == "chevron":
            d.icon(f, "chevron", 720, ry + 8, "#FFFFFFA8", 1.8)
        else:
            switch(d, WHITE_T, f, 690, ry + 4, kind == "on")
        if i < len(rows) - 1:
            d.rect(f, 416, ry + 50, 320, 1, name="hairline", fill="#FFFFFF1F")


def video_watch(d, t, x, y) -> None:
    t = flat(t)
    f = screen(d, t, x, y, "Про відео", (0.55, 34))
    thumb(d, t, f, 40, 32, 400, 225, 24, WATCH)
    d.ellipse(f, 204, 108, 72, 72, name="play", fill="#FFFFFFE6", effects=[shadow(t, 6, 18)])
    d.icon(f, "play", 229, 132, "#000000", 2.2)
    d.text(f, 40, 270, vtitle(WATCH), 18, t["fg"], "SemiBold", width=400, line_height="125%",
           maxLines=2, tracking=-0.3)
    cid = V[WATCH]["channel_id"]
    avatar(d, f, 40, 328, 40, cid)
    d.text(f, 92, 330, V[WATCH]["channel"], 16, t["fg"], "SemiBold")
    d.text(f, 92, 350, views_uk(WATCH), 15, t["muted"], "Medium")
    solid_button(d, t, f, 300, 330, 140, 40, "Підписатися", size=15)
    glass_button(d, t, f, 40, 392, 60, 52, "", "thumbsup")
    glass_button(d, t, f, 108, 392, 60, 52, "", "thumbsdown")
    glass_button(d, t, f, 176, 392, 172, 52, "Переказати", "sparkle", size=16)
    glass_button(d, t, f, 356, 392, 84, 52, "", "bookmark")
    eyebrow(d, t, f, 472, 34, "Далі")
    for r, vid in enumerate(["mxmxZI2Ltvs", "NHeOE4-3BZI", "pEK4Xjxs2Bg", "E7r0wUHrgjM"]):
        ry = 64 + r * 98
        thumb(d, t, f, 472, ry, 136, 77, 12, vid, depth=False)
        d.text(f, 620, ry, vtitle(vid), 15, t["fg"], "SemiBold", width=140, line_height="125%",
               maxLines=2)
        d.text(f, 620, ry + 44, V[vid]["channel"], 15, t["muted"], "Medium", width=140,
               maxLines=1, textAutoResize="truncate")


def video_comments(d, t, x, y) -> None:
    t = flat(t)
    f = screen(d, t, x, y, "Коментарі", (0.55, 34))
    thumb(d, t, f, 40, 32, 300, 169, 20, WATCH)
    d.text(f, 40, 214, vtitle(WATCH), 16, t["fg"], "SemiBold", width=300, line_height="125%",
           maxLines=2)
    d.text(f, 40, 262, f"{V[WATCH]['channel']} · {views_uk(WATCH)}", 15, t["muted"], "Medium",
           width=300, maxLines=1, textAutoResize="truncate")
    desc = V[WATCH]["description"].replace("\xa0", " ").split(" Contents")[0].rstrip(" .…") + "."
    glass(d, t, f, 40, 300, 300, 148, 24, "description", depth=False)
    d.text(f, 60, 316, desc, 15, t["muted"], "Regular", width=260, line_height="135%", maxLines=5)
    glass(d, t, f, 364, 24, 396, 432, 32, "sheet", blur=34)
    d.text(f, 388, 44, "Коментарі", 20, t["fg"], "SemiBold")
    chips(d, t, f, 560, 40, ["Популярні", "Нові"], h=34)
    sample = [("А", "Андрій", "Найзрозуміліше пояснення токамака, яке я бачив. Дякую!", "214", ("#B7B7B5", "#5A5A5C")),
              ("M", "Marta", "Can you do one on stellarators next?", "86", ("#8E8E90", "#2E2E30")),
              ("О", "Олег", "Переглянув усі частини поспіль, чекаю четверту.", "31", ("#CFCFCC", "#77777A"))]
    for i, (letter, name, text_, likes, tone) in enumerate(sample):
        ry = 94 + i * 98
        initial_avatar(d, f, 388, ry, 36, letter, tone)
        d.text(f, 436, ry, name, 15, t["fg"], "SemiBold")
        d.text(f, 436, ry + 22, text_, 16, t["fg"], "Regular", width=300, line_height="130%",
               maxLines=2)
        d.icon(f, "thumbsup", 436, ry + 66, t["muted"], 1.6)
        d.text(f, 466, ry + 68, likes, 15, t["muted"], "Medium", tnum=True)
        d.text(f, 520, ry + 68, "Відповісти", 15, t["muted"], "SemiBold")
    solid_button(d, t, f, 388, 392, 348, 48, "Прокоментувати голосом", "mic", size=16)


def video_channel(d, t, x, y) -> None:
    t = flat(t)
    f = screen(d, t, x, y, "Канал", (0.55, 34))
    cid = V[WATCH]["channel_id"]
    ban = d.rect(f, 0, 0, W, 132, name="banner", fill="#222222")
    if CH[cid].get("banner"):
        d.image_fill(ban, VDIR / CH[cid]["banner"])
    d.rect(f, 0, 60, W, 72, name="banner/fade", fills=vgrad(t["sky"][-1] + "00", t["sky"][-1] + "CC"))
    overlay_icon(d, f, 24, 20, "back", 44)
    a = avatar(d, f, 40, 96, 88, cid)
    del a
    d.text(f, 144, 140, CH[cid]["name"], 26, t["fg"], "SemiBold", tracking=-0.6)
    uploads = [v["id"] for v in VDATA["videos"] if v["channel_id"] == cid]
    d.text(f, 144, 176, f"{len(uploads)} відео з ліцензією CC", 15, t["muted"], "Medium")
    solid_button(d, t, f, 620, 146, 140, 48, "Підписатися", size=16)
    tabs = ["Відео", "Плейлисти", "Про канал"]
    tx = 40
    for i, tab in enumerate(tabs):
        w = 24 + len(tab) * 9.4
        d.text(f, tx, 216, tab, 16, t["fg"] if i == 0 else t["muted"], "SemiBold" if i == 0 else "Medium",
               width=w, align="center")
        if i == 0:
            d.rect(f, tx + 8, 244, w - 16, 3, name="tab/active", fill=t["fg"], cornerRadius=2)
        tx += w + 16
    d.rect(f, 40, 247, 720, 1, name="hairline", fill=t["fg"] + "1F")
    for i, vid in enumerate(uploads[:3]):
        vx = 40 + i * 248
        thumb(d, t, f, vx, 266, 224, 126, 16, vid)
        d.text(f, vx, 402, vtitle(vid), 15, t["fg"], "SemiBold", width=224, line_height="125%",
               maxLines=2)


def video_subs(d, t, x, y) -> None:
    t = flat(t)
    f = screen(d, t, x, y, "Підписки", (0.55, 34))
    title_bar(d, t, f, "Підписки")
    glass_button(d, t, f, 680, 30, 80, 44, "Усі", size=15)
    subs = ["Improbable Matter", "space to live", "Jon Gjengset", "Hardware.ai", "caltech",
            "POPtravel", "DEEP SPACE TV"]
    by_name = {e["name"]: cid for cid, e in CH.items()}
    for i, name in enumerate(subs):
        cid = by_name[name]
        ax = 40 + i * 104
        avatar(d, f, ax + 14, 90, 64, cid)
        if i in (0, 3, 5):
            d.ellipse(f, ax + 66, 92, 14, 14, name="new", fill=t["fg"], stroke=t["sky"][-1],
                      strokeWeight=3, strokeAlign="outside")
        d.text(f, ax - 4, 162, name, 15, t["fg"] if i in (0, 3, 5) else t["muted"], "Medium",
               width=100, align="center", maxLines=1, textAutoResize="truncate")
    eyebrow(d, t, f, 40, 204, "Нове сьогодні")
    for i, vid in enumerate(["NHeOE4-3BZI", "mh6T_SEDN3Q", "evLObxKOiEQ"]):
        vcard(d, t, f, 40 + i * 248, 232, 224, vid)


def video_shorts(d, t, x, y) -> None:
    """Shorts on a landscape screen: the clip in the middle, its own blur at the sides."""
    f = d.frame(x, y, W, H, f"{t['label']} · Shorts", fill="#000000")
    vid = "ftkazAeQWXU"
    bg = d.rect(f, -40, -40, W + 80, H + 80, name="shorts/blur", fill="#000000",
                effects=[{"type": "layerBlur", "radius": 40}])
    d.image_fill(bg, VDIR / f"img/thumb-{vid}.jpg")
    d.rect(f, 0, 0, W, H, name="shorts/dim", fill="#00000099")
    clip = d.rect(f, 266, 12, 256, 456, name="shorts/clip", fill="#000000", cornerRadius=24,
                  effects=[shadow(WHITE_T, 16, 40)])
    d.image_fill(clip, VDIR / f"img/thumb-{vid}.jpg")
    d.rect(f, 266, 268, 256, 200, name="shorts/fade", fills=vgrad("#00000000", "#000000E6"),
           cornerRadius=[0, 0, 24, 24])
    avatar(d, f, 282, 372, 32, V[vid]["channel_id"])
    d.text(f, 322, 378, V[vid]["channel"], 15, "#FFFFFF", "SemiBold")
    d.text(f, 282, 412, vtitle(vid), 15, "#FFFFFF", "Medium", width=224, line_height="125%",
           maxLines=2)
    eyebrow(d, WHITE_T, f, 40, 34, "Shorts")
    overlay_icon(d, f, 40, 172, "chevron_up", 64, 2.6)
    overlay_icon(d, f, 40, 248, "chevron_down", 64, 2.6)
    actions = [("thumbsup", "Подобається"), ("thumbsdown", "Не моє"), ("comment", "Коментарі"),
               ("share", "Поділитися")]
    for i, (ic, label) in enumerate(actions):
        ay = 120 + i * 84
        overlay_icon(d, f, 548, ay, ic, 56)
        d.text(f, 612, ay + 18, label, 15, "#FFFFFF", "Medium")


def video_library(d, t, x, y) -> None:
    t = flat(t)
    f = screen(d, t, x, y, "Бібліотека", (0.55, 34))
    title_bar(d, t, f, "Бібліотека")
    eyebrow(d, t, f, 40, 88, "Продовжити перегляд")
    for i, (vid, prog) in enumerate([("tCY7p6dVAGE", 0.42), ("E7r0wUHrgjM", 0.77),
                                      ("xpfGkudyhhE", 0.2), ("E-b1-2OJu-g", 0.6)]):
        vx = 40 + i * 184
        thumb(d, t, f, vx, 116, 168, 94, 14, vid, progress=prog)
        d.text(f, vx, 220, vtitle(vid), 15, t["fg"], "Medium", width=168, maxLines=1,
               textAutoResize="truncate")
    eyebrow(d, t, f, 40, 270, "Плейлисти")
    lists = [("Переглянути пізніше", "12 відео", "pEK4Xjxs2Bg"),
             ("Сподобалися", "230 відео", "t5-NlTpmOhw"),
             ("Для бота: на вечір", "8 відео", "L2B_g3Y505s")]
    for i, (name, n, vid) in enumerate(lists):
        lx = 40 + i * 248
        d.rect(f, lx + 16, 296, 192, 108, name="stack/back", fill=t["fg"] + "1F", cornerRadius=14)
        d.rect(f, lx + 8, 302, 208, 112, name="stack/mid", fill=t["fg"] + "33", cornerRadius=14)
        thumb(d, t, f, lx, 308, 224, 116, 14, vid, show_badge=False)
        d.text(f, lx, 432, name, 15, t["fg"], "SemiBold", width=144, maxLines=1,
               textAutoResize="truncate")
        d.text(f, lx + 144, 432, n, 15, t["muted"], "Medium", width=80, align="right")


def video_summary(d, t, x, y) -> None:
    t = flat(t)
    f = screen(d, t, x, y, "Переказ відео", (0.4, 24))
    glass(d, t, f, 40, 40, 104, 60, 30, "face/capsule")
    eyes(d, t, f, 92, 70, 13, 22, 16, glow=True, name="face/speaking")
    eyebrow(d, t, f, 160, 62, f"Коротко · {dur(WATCH)} → 40 с")
    # Sample copy kept to what the title and description state; the real summary
    # comes from the transcript at run time.
    d.text(f, 40, 126, "Третя частина циклу про термоядерний синтез — магнітний підхід. "
           "Як магнітне поле утримує гарячу плазму, і порівняння токамаків зі стелараторами.",
           19, t["fg"], "Regular", width=350, line_height="140%")
    glass_button(d, t, f, 40, 392, 186, 52, "Дивитися відео", "play", size=16)
    glass_button(d, t, f, 236, 392, 132, 52, "Коротше", None, size=16)
    glass(d, t, f, 416, 40, 344, 404, 34, "card/series")
    d.text(f, 440, 62, "Увесь цикл", 17, t["fg"], "SemiBold")
    series = ["2DzKXN1pcwY", "mxmxZI2Ltvs", "gwOrbr8KWDs", "ZHmHBMaS6Sw"]
    for i, vid in enumerate(series):
        ry = 100 + i * 82
        if vid == WATCH:
            d.rect(f, 428, ry - 8, 320, 76, name="series/now", fill=t["fg"] + "14", cornerRadius=18)
        thumb(d, t, f, 440, ry, 104, 58, 10, vid, depth=False, show_badge=False)
        d.text(f, 556, ry, vtitle(vid).split(" - ")[0], 15, t["fg"],
               "SemiBold" if vid == WATCH else "Medium", width=180, maxLines=1,
               textAutoResize="truncate")
        d.text(f, 556, ry + 22, vtitle(vid).split(" - ", 1)[-1], 15, t["muted"], "Medium",
               width=180, line_height="125%", maxLines=2)


# --- Apps -------------------------------------------------------------------

def store(d, t, x, y) -> None:
    f = screen(d, t, x, y, "Магазин", (0.55, 34))
    title_bar(d, t, f, "Магазин")
    search_pill(d, t, f, 440, 26, 320, 52, "Знайти застосунок", placeholder=True)
    glass(d, t, f, 40, 92, 720, 150, 32, "featured")
    glass(d, t, f, 64, 119, 96, 96, 28, "featured/icon", depth=False)
    d.icon(f, "focus", 94, 149, t["fg"], 1.7, size=36)
    eyebrow(d, t, f, 184, 118, "Вибір тижня")
    d.text(f, 184, 144, "Фокус", 26, t["fg"], "SemiBold", tracking=-0.6)
    d.text(f, 184, 180, "Таймер помодоро, який вимикає сповіщення і тихо стежить за часом.",
           15, t["muted"], "Medium", width=380, line_height="130%")
    solid_button(d, t, f, 600, 140, 136, 52, "Встановити", size=16)
    eyebrow(d, t, f, 40, 264, "Популярне")
    apps_ = [("list", "Список покупок", "Утиліти", "Відкрити"), ("convert", "Конвертер", "Утиліти", "Відкрити"),
             ("radio", "Радіо", "Музика", "Отримати"), ("calendar", "Календар", "Організація", "Отримати")]
    for i, (ic, name, cat, action) in enumerate(apps_):
        ax, ay = 40 + (i % 2) * 368, 294 + (i // 2) * 84
        glass(d, t, f, ax, ay, 64, 64, 18, f"app/{ic}", depth=False)
        d.icon(f, ic, ax + 20, ay + 20, t["fg"], 1.7)
        d.text(f, ax + 80, ay + 10, name, 17, t["fg"], "SemiBold")
        d.text(f, ax + 80, ay + 34, cat, 15, t["muted"], "Medium")
        glass_button(d, t, f, ax + 240, ay + 12, 112, 40, action, size=15)


def app_detail(d, t, x, y) -> None:
    f = screen(d, t, x, y, "Сторінка застосунку", (0.55, 34))
    glass_button(d, t, f, 40, 24, 44, 44, "", "back")
    glass(d, t, f, 40, 92, 104, 104, 30, "icon")
    d.icon(f, "list", 74, 126, t["fg"], 1.7, size=36)
    d.text(f, 164, 98, "Список покупок", 28, t["fg"], "SemiBold", tracking=-0.8)
    d.text(f, 164, 138, "Blink · Утиліти · 120 КБ", 15, t["muted"], "Medium")
    solid_button(d, t, f, 164, 164, 140, 48, "Встановити", size=16)
    d.text(f, 40, 228, "Список, який веде бот. Скажи «додай молоко» — і воно вже там. "
           "Відмічай куплене пальцем, список синхронізується з телефоном.", 17, t["muted"],
           "Regular", width=340, line_height="140%")
    eyebrow(d, t, f, 416, 40, "Знімки")
    for i in range(2):
        sx = 416 + i * 176
        glass(d, t, f, sx, 68, 164, 98, 14, f"shot/{i}", depth=False)
        for r in range(4):
            d.ellipse(f, sx + 14, 82 + r * 20, 10, 10, name="shot/check",
                      fill=t["fg"] if r < 2 - i else "#00000000", stroke=t["muted"], strokeWeight=1.5,
                      strokeAlign="inside")
            d.rect(f, sx + 32, 85 + r * 20, 70 + (r * 23 + i * 17) % 50, 4, name="shot/line",
                   fill=t["faint"], cornerRadius=2)
    eyebrow(d, t, f, 416, 196, "Що бачить застосунок")
    perms = [("mic", "Мікрофон", "Ні — команди йдуть через бота"), ("globe", "Інтернет", "Лише синхронізація з телефоном"),
             ("alarm", "Нагадування", "Так, коли ти попросиш")]
    for i, (ic, name, note) in enumerate(perms):
        ry = 228 + i * 72
        glass(d, t, f, 416, ry, 344, 62, 20, f"perm/{ic}", depth=False)
        d.icon(f, ic, 434, ry + 19, t["fg"], 1.7)
        d.text(f, 472, ry + 9, name, 16, t["fg"], "SemiBold")
        d.text(f, 472, ry + 32, note, 15, t["muted"], "Medium")


def shopping(d, t, x, y) -> None:
    f = screen(d, t, x, y, "Список покупок", (0.5, 30))
    title_bar(d, t, f, "Список покупок")
    d.text(f, 340, 44, "3 з 7 куплено", 15, t["muted"], "Medium")
    glass(d, t, f, 40, 92, 456, 356, 32, "list")
    items = [("Яйця", "10 шт", False), ("Сир", "", False), ("Яблука", "1 кг", False),
             ("Гречка", "", False), ("Молоко", "", True), ("Хліб", "", True), ("Кава", "", True)]
    for i, (name, qty, done) in enumerate(items):
        ry = 108 + i * 48
        if done:
            d.ellipse(f, 60, ry + 6, 28, 28, name="check/on", fill=t["solid"])
            d.icon(f, "check", 62, ry + 8, t["on_solid"], 2.4)
        else:
            d.ellipse(f, 60, ry + 6, 28, 28, name="check/off", fill="#00000000", stroke=t["muted"],
                      strokeWeight=2, strokeAlign="inside")
        d.text(f, 104, ry + 8, name, 19, t["muted"] if done else t["fg"], "Regular",
               textDecoration="strikethrough" if done else "none")
        if qty:
            d.text(f, 380, ry + 10, qty, 15, t["muted"], "Medium", width=96, align="right")
        if i < len(items) - 1:
            d.rect(f, 104, ry + 44, 372, 1, name="hairline", fill=t["fg"] + "14")
    glass(d, t, f, 512, 92, 248, 356, 32, "voice-add")
    face(d, t, f, 636, 170, "idle", 1.1, glow=True)
    d.text(f, 512, 236, "Скажи, що додати", 19, t["fg"], "SemiBold", width=248, align="center")
    d.text(f, 532, 266, "«Додай помідори і два кілограми картоплі»", 15, t["muted"], "Medium",
           width=208, align="center", line_height="135%")
    solid_button(d, t, f, 536, 368, 200, 56, "Додати голосом", "mic", size=16)


def converter(d, t, x, y) -> None:
    f = screen(d, t, x, y, "Конвертер", (0.5, 30))
    title_bar(d, t, f, "Конвертер")
    chips(d, t, f, 40, 88, ["Вага", "Довжина", "Обʼєм", "Температура"])
    for i, (value, unit, active) in enumerate([("250", "грам", True), ("8,82", "унції", False)]):
        cy = 148 + i * 156
        glass(d, t, f, 40, cy, 380, 140, 30, f"value/{i}")
        if active:
            d.rect(f, 40, cy, 380, 140, name="value/focus", fill="#00000000", stroke=t["fg"] + "80",
                   strokeWeight=1.5, strokeAlign="inside", cornerRadius=30)
        d.text(f, 64, cy + 24, unit, 16, t["muted"], "Medium")
        d.text(f, 62, cy + 50, value, 60, t["fg"], "Light", tracking=-2, tnum=True)
    d.ellipse(f, 344, 268, 56, 56, name="swap", fill=t["solid"], effects=[shadow(t, 6, 16)])
    d.icon(f, "convert", 360, 284, t["on_solid"], 2.0)
    keys = ["7", "8", "9", "4", "5", "6", "1", "2", "3", ",", "0", "⌫"]
    for i, k in enumerate(keys):
        kx, ky = 444 + (i % 3) * 108, 148 + (i // 3) * 76
        glass(d, t, f, kx, ky, 100, 68, 22, f"key/{k}", depth=False)
        if k == "⌫":
            d.icon(f, "backspace", kx + 38, ky + 22, t["fg"], 1.8)
        else:
            d.text(f, kx, ky + 18, k, 26, t["fg"], "Light", width=100, align="center")


# --- Settings ---------------------------------------------------------------

def settings(d, t, x, y) -> None:
    f = screen(d, t, x, y, "Налаштування", (0.55, 34))
    glass(d, t, f, 40, 32, 248, 416, 32, "nav")
    nav = [("wifi", "Wi-Fi"), ("volume", "Звук"), ("screen", "Екран"), ("mic", "Голос"),
           ("shield", "Приватність"), ("info", "Про пристрій")]
    for i, (ic, label) in enumerate(nav):
        ry = 48 + i * 62
        on = label == "Екран"
        if on:
            d.rect(f, 52, ry, 224, 54, name="nav/active", fill=t["solid"], cornerRadius=20)
        d.icon(f, ic, 72, ry + 15, t["on_solid"] if on else t["fg"], 1.8)
        d.text(f, 110, ry + 16, label, 17, t["on_solid"] if on else t["fg"],
               "SemiBold" if on else "Medium")
    d.text(f, 316, 34, "Екран", 28, t["fg"], "SemiBold", tracking=-0.8)
    eyebrow(d, t, f, 316, 88, "Тема")
    glass(d, t, f, 316, 116, 444, 52, 26, "segmented", depth=False)
    for i, label in enumerate(["Авто", "Світла", "Темна"]):
        sx = 320 + i * 146
        if i == 0:
            d.rect(f, sx, 120, 144, 44, name="segment/on", fill=t["solid"], cornerRadius=22)
        d.text(f, sx, 132, label, 16, t["on_solid"] if i == 0 else t["fg"],
               "SemiBold" if i == 0 else "Medium", width=144, align="center")
    d.text(f, 316, 178, "Світла вдень, темна після заходу сонця", 15, t["muted"], "Medium")
    rows = [("Автояскравість", "За датчиком світла", "switch_on"),
            ("Нічний годинник", "З 22:00 до 07:00", "switch_on"),
            ("Фон", "Гори", "chevron")]
    for i, (label, sub, kind) in enumerate(rows):
        ry = 220 + i * 76
        glass(d, t, f, 316, ry, 444, 66, 22, f"row/{label}", depth=False)
        d.text(f, 340, ry + 12, label, 17, t["fg"], "SemiBold")
        d.text(f, 340, ry + 36, sub, 15, t["muted"], "Medium")
        if kind == "switch_on":
            switch(d, t, f, 680, ry + 16, True)
        else:
            d.icon(f, "chevron", 720, ry + 21, t["muted"], 1.8)


# --- Layout -----------------------------------------------------------------

ROWS = [
    ("Основне", [(home, "Головний", "home"), (listening, "Слухаю", "listening"),
                 (thinking, "Думаю", "thinking"), (answer, "Відповідь", "answer"),
                 (controls, "Керування (свайп згори)", "controls")]),
    ("Час", [(alarm, "Будильник дзвонить", "alarm"), (timers, "Таймери", "timers"),
             (night, "Нічний годинник", "night-clock"), (day, "Твій день (ранок)", "day")]),
    ("Музика", [(music_home, "Головна музики", "music-home"), (music, "Зараз грає", "now-playing"),
                (album, "Альбом", "album"), (queue, "Черга", "queue"),
                (lyrics, "Текст пісні", "lyrics"), (music_search, "Пошук музики", "music-search")]),
    ("Відео: знайти", [(video_home, "Головна відео", "video-home"),
                       (video_search, "Пошук відео", "video-search"),
                       (video_subs, "Підписки", "video-subscriptions"),
                       (video_channel, "Канал", "video-channel"),
                       (video_shorts, "Shorts", "video-shorts"),
                       (video_library, "Бібліотека", "video-library")]),
    ("Відео: дивитися", [(video_player, "Плеєр", "video-player"),
                         (video_settings, "Налаштування відео", "video-settings"),
                         (video_watch, "Про відео", "video-watch"),
                         (video_comments, "Коментарі", "video-comments"),
                         (video_summary, "Переказ від бота", "video-summary")]),
    ("Застосунки", [(apps, "Усі застосунки (свайп знизу)", "apps"), (store, "Магазин", "store"),
                    (app_detail, "Сторінка застосунку", "app-detail"),
                    (shopping, "Список покупок", "shopping-list"), (converter, "Конвертер", "converter")]),
    ("Система", [(message, "Повідомлення", "message"), (offline, "Немає мережі", "offline"),
                 (setup, "Перше вмикання", "setup"), (settings, "Налаштування", "settings"),
                 (face_states, "Стани обличчя", "face-states")]),
]
MODE_GAP = 320
MODE_SLUGS = {"Темний": "dark", "Світлий": "light"}
# Frame names stay in the UI language for designers; exported files get English
# names (repository rule), numbered in reading order.
FRAME_NAMES = {}


def page_label(d, x, y, s, size, color, style):
    d.create("text.create", {"text": s, "x": x, "y": y, "props": {
        "fontFamily": FONT, "fontStyle": style, "fontSize": size, "fill": color}})


def build() -> Doc:
    d = Doc()
    block = len(ROWS) * (H + ROW_GAP) + MODE_GAP
    for m, key in enumerate(["dark", "light"]):
        t = THEMES[key]
        top = m * block
        page_label(d, 0, top - 150, f"{t['label']} режим", 56, "#0B0B0C", "SemiBold")
        n = 0
        for r, (row_title, screens) in enumerate(ROWS):
            y = top + r * (H + ROW_GAP)
            for c, (build_screen, title, slug) in enumerate(screens):
                x = c * (W + COL_GAP)
                n += 1
                page_label(d, x, y - 44, f"{row_title} · {title}", 22, "#55555A", "Medium")
                frame_id = d.next_id
                build_screen(d, t, x, y)
                name = d.steps[d.expected.index(frame_id)]["params"]["name"]
                FRAME_NAMES[name] = f"{MODE_SLUGS[t['label']]}-{n:02d}-{slug}"
    return d


def main() -> int:
    d = build()
    script = HERE / "build_prototypes.json"
    script.write_text(json.dumps(d.steps, ensure_ascii=False))
    run = subprocess.run([str(FIGCRAFT), "run", str(script), "--out", str(OUT_FILE)],
                         capture_output=True, text=True)
    results = [json.loads(ln) for ln in run.stdout.splitlines() if ln.startswith("{")]
    for i, res in enumerate(results):
        got = (res.get("result") or {}).get("id")
        if got is not None and got != d.expected[i]:
            print(f"id drift at step {i}: expected {d.expected[i]}, got {got}", file=sys.stderr)
            return 1
    if run.returncode or any(not r.get("ok") for r in results):
        print(run.stdout[-2000:], run.stderr[-2000:], file=sys.stderr)
        return 1
    script.unlink()
    subprocess.run([str(FIGCRAFT), "render", str(OUT_FILE), "--out", str(OUT_PNG),
                    "--scale", "0.4"], check=True, capture_output=True)
    shots = HERE / "screens"
    shots.mkdir(exist_ok=True)
    for old in shots.glob("*.webp"):
        old.unlink()
    subprocess.run([str(FIGCRAFT), "export", str(OUT_FILE), "--out", str(shots),
                    "--format", "webp"], check=True, capture_output=True)
    for shot in shots.glob("*.webp"):
        if shot.stem in FRAME_NAMES:
            shot.rename(shots / f"{FRAME_NAMES[shot.stem]}.webp")
    stray = [p.name for p in shots.glob("* · *.webp")]
    if stray:
        print(f"unnamed exports: {stray}", file=sys.stderr)
        return 1
    print(f"wrote {OUT_FILE.name}, {OUT_PNG.name} and {len(FRAME_NAMES)} screens ({len(d.steps)} steps)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
