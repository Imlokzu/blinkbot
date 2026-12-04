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
        self.next_id = 2

    def create(self, command: str, params: dict) -> int:
        params.setdefault("select", False)
        self.steps.append({"command": command, "params": params})
        node_id = self.next_id
        self.next_id += 1
        return node_id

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
            props["textAutoResize"] = "height"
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


def glass(d, t, parent, x, y, w, h, r, name, blur=26, depth=True) -> int:
    """A frosted panel: blurred backdrop, a lighter top edge, a hairline rim, a soft drop."""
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
    f = screen(d, t, x, y, "Музика", (0.42, 34))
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


ROWS = [
    ("Основне", [home, listening, thinking, answer, controls]),
    ("Час і медіа", [alarm, timers, music, night, day]),
    ("Система", [message, apps, offline, setup, face_states]),
]
SCREEN_TITLES = {
    home: "Головний", listening: "Слухаю", thinking: "Думаю", answer: "Відповідь",
    controls: "Керування (свайп згори)", alarm: "Будильник дзвонить", timers: "Таймери",
    music: "Музика", night: "Нічний годинник", day: "Твій день (ранок)",
    message: "Повідомлення", apps: "Застосунки (свайп знизу)", offline: "Немає мережі",
    setup: "Перше вмикання", face_states: "Стани обличчя",
}
MODE_GAP = 320
# Exported screen files get English names (repository rule); frame names stay
# in the UI language because they are what a designer sees in FigCraft.
MODE_SLUGS = {"Темний": "dark", "Світлий": "light"}
SCREEN_SLUGS = {
    "Головний": "01-home", "Слухаю": "02-listening", "Думаю": "03-thinking",
    "Відповідь": "04-answer", "Керування": "05-controls", "Будильник": "06-alarm",
    "Таймери": "07-timers", "Музика": "08-music", "Нічний годинник": "09-night-clock",
    "Твій день": "10-day", "Повідомлення": "11-message", "Застосунки": "12-apps",
    "Немає мережі": "13-offline", "Перше вмикання": "14-setup", "Стани обличчя": "15-face-states",
}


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
        for r, (row_title, screens) in enumerate(ROWS):
            y = top + r * (H + ROW_GAP)
            for c, build_screen in enumerate(screens):
                x = c * (W + COL_GAP)
                page_label(d, x, y - 44, f"{row_title} · {SCREEN_TITLES[build_screen]}", 22,
                           "#55555A", "Medium")
                build_screen(d, t, x, y)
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
        if got is not None and got != 2 + i:
            print(f"id drift at step {i}: expected {2 + i}, got {got}", file=sys.stderr)
            return 1
    if run.returncode or any(not r.get("ok") for r in results):
        print(run.stdout[-2000:], run.stderr[-2000:], file=sys.stderr)
        return 1
    script.unlink()
    subprocess.run([str(FIGCRAFT), "render", str(OUT_FILE), "--out", str(OUT_PNG),
                    "--scale", "0.5"], check=True, capture_output=True)
    shots = HERE / "screens"
    shots.mkdir(exist_ok=True)
    for old in shots.glob("*.webp"):
        old.unlink()
    subprocess.run([str(FIGCRAFT), "export", str(OUT_FILE), "--out", str(shots),
                    "--format", "webp"], check=True, capture_output=True)
    for shot in shots.glob("* · *.webp"):
        mode, name = shot.stem.split(" · ", 1)
        shot.rename(shots / f"{MODE_SLUGS[mode]}-{SCREEN_SLUGS[name]}.webp")
    print(f"wrote {OUT_FILE.name}, {OUT_PNG.name} and screens/ ({len(d.steps)} steps)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
