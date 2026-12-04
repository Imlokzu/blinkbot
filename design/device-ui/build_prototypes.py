"""Build the device UI prototypes as a FigCraft file.

UI for the bot's 4" touch screen (800x480) in a dark and a light mode.
Depth comes from an atmospheric monochrome backdrop (night sky with ridges,
or morning fog), frosted glass widgets over it, a thin oversized clock and a
glowing face. Colour is reserved for the elements: one hue per function.

Screens per mode: home, listening, answer, controls.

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
        "scrim": "#000000", "eye": ["#FFFFFF", "#DADADA"], "eye_glow": "#FF6A3DB3",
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
        "scrim": "#F2F2F0", "eye": ["#2A2A2C", "#000000"], "eye_glow": "#E6532F66",
    },
}


# Colour lives in the elements, never in the backdrop: each function keeps one
# hue, and every gradient stays inside that hue (light -> base -> deep).
# Orange is the Blink brand colour and belongs to the bot and its voice.
ACCENTS = {
    "brand": ["#FF8A5C", "#E6532F", "#B83A1D"],
    "weather": ["#6FB3FF", "#2F86F0", "#1B5FC2"],
    "timer": ["#FFCB66", "#F2A12E", "#C97A12"],
    "wifi": ["#5FDC8D", "#26B85E", "#178A44"],
    "night": ["#8B8BF2", "#5B5BD6", "#3F3FAE"],
}


def accent_fill(key, diagonal=True):
    light, base, deep = ACCENTS[key]
    return [{"type": "linearGradient", "stops": [light, base, deep],
             "from": [0, 0] if diagonal else [0.5, 0], "to": [1, 1] if diagonal else [0.5, 1]}]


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


def chip(d, parent, x, y, key, icon, size=36, weight=2.0) -> None:
    """A rounded accent square with a white icon: the widget's colour signature."""
    d.rect(parent, x, y, size, size, name=f"chip/{key}", fills=accent_fill(key),
           cornerRadius=size * 0.3, cornerSmoothing=0.6,
           effects=[{"type": "dropShadow", "color": ACCENTS[key][2] + "66", "offset": [0, 4],
                     "radius": 12, "spread": 0}])
    d.icon(parent, icon, x + (size - 24) / 2, y + (size - 24) / 2, "#FFFFFF", weight)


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


# --- Screens ----------------------------------------------------------------

def home(d, t, x, y) -> None:
    f = d.frame(x, y, W, H, f"{t['label']} · Головний", fill=t["sky"][-1])
    backdrop(d, t, f)
    status(d, t, f)
    d.text(f, 40, 21, "Львів", 15, t["muted"], "Medium")
    d.text(f, 0, 70, "Четвер, 4 грудня", 19, t["muted"], "Medium", width=W, align="center")
    d.text(f, 0, 82, "14:32", 168, t["fg"], "ExtraLight", width=W, align="center",
           tracking=-6, tnum=True, effects=[{"type": "dropShadow", "color": t["shadow"],
                                             "offset": [0, 8], "radius": 30, "spread": 0}])

    wy, wh = 330, 114
    # Now playing
    glass(d, t, f, 40, wy, 288, wh, 30, "widget/music")
    d.rect(f, 56, wy + 17, 80, 80, name="music/art", cornerRadius=18, cornerSmoothing=0.6,
           fills=accent_fill("brand"),
           effects=[shadow(t, 6, 16)])
    d.ellipse(f, 76, wy + 30, 40, 40, name="music/art-sun", fills=radial("#FFFFFF", 0.95))
    d.text(f, 152, wy + 26, "Says", 20, t["fg"], "SemiBold", tracking=-0.3)
    d.text(f, 152, wy + 52, "Nils Frahm", 15, t["muted"], "Medium")
    d.rect(f, 152, wy + 86, 96, 3, name="music/track", fill=t["faint"], cornerRadius=2)
    d.rect(f, 152, wy + 86, 58, 3, name="music/progress", fills=accent_fill("brand", False),
           cornerRadius=2)
    d.ellipse(f, 264, wy + 64, 48, 48, name="music/play", fill=t["solid"], effects=[shadow(t, 6, 14)])
    d.icon(f, "play", 277, wy + 76, t["on_solid"], 2.0)
    # Weather
    glass(d, t, f, 340, wy, 156, wh, 30, "widget/weather")
    chip(d, f, 354, wy + 14, "weather", "cloud")
    d.text(f, 356, wy + 50, "3°", 40, t["fg"], "Light", tracking=-1.5)
    d.text(f, 412, wy + 22, "Хмарно", 14, t["muted"], "Medium", width=68, align="right")
    d.text(f, 412, wy + 64, "+4° / −1°", 13, t["muted"], "Medium", width=68, align="right")
    # Timer
    glass(d, t, f, 508, wy, 156, wh, 30, "widget/timer")
    chip(d, f, 522, wy + 14, "timer", "timer")
    d.text(f, 524, wy + 52, "12:40", 28, t["fg"], "Regular", tracking=-0.8, tnum=True)
    d.text(f, 600, wy + 22, "Паста", 14, t["muted"], "Medium", width=48, align="right")
    d.rect(f, 526, wy + 92, 120, 3, name="timer/track", fill=t["faint"], cornerRadius=2)
    d.rect(f, 526, wy + 92, 74, 3, name="timer/progress", fills=accent_fill("timer", False),
           cornerRadius=2)
    # The bot itself: tap to talk.
    glass(d, t, f, 676, wy, 84, wh, 30, "widget/face")
    eyes(d, t, f, 718, wy + 57, 14, 32, 16, glow=True, name="face/mini")


def listening(d, t, x, y) -> None:
    f = d.frame(x, y, W, H, f"{t['label']} · Слухаю", fill=t["sky"][-1])
    backdrop(d, t, f)
    scrim(d, t, f, 0.5, 22)
    status(d, t, f)
    eyes(d, t, f, 400, 160, 62, 136, 74)
    d.ellipse(f, 352, 274, 8, 8, name="listening/dot", fill=ACCENTS["brand"][1],
              effects=[{"type": "dropShadow", "color": t["eye_glow"], "offset": [0, 0],
                        "radius": 10, "spread": 0}])
    d.text(f, 366, 268, "Слухаю", 15, t["muted"], "SemiBold", tracking=1.6, upper=True)
    d.text(f, 60, 298, "Яка завтра погода у Львові?", 34, t["fg"], "Regular", width=680,
           align="center", tracking=-0.9)
    glass(d, t, f, 212, 384, 64, 64, 32, "cancel")
    d.icon(f, "close", 232, 404, t["fg"], 1.8)
    glass(d, t, f, 288, 384, 300, 64, 32, "voice/level")
    chip(d, f, 300, 396, "brand", "mic", size=40)
    heights = [8, 14, 24, 34, 20, 40, 28, 18, 36, 24, 12, 30, 20, 10, 16, 8]
    for i, hh in enumerate(heights):
        d.rect(f, 356 + i * 13, 416 - hh / 2, 4, hh, name="voice/bar",
               fills=accent_fill("brand", False), cornerRadius=2,
               opacity=round(0.55 + 0.45 * hh / 40, 2))


def answer(d, t, x, y) -> None:
    f = d.frame(x, y, W, H, f"{t['label']} · Відповідь", fill=t["sky"][-1])
    backdrop(d, t, f)
    scrim(d, t, f, 0.28, 14)
    status(d, t, f)
    glass(d, t, f, 40, 44, 104, 60, 30, "face/capsule")
    eyes(d, t, f, 92, 74, 13, 22, 16, glow=True, name="face/speaking")
    d.text(f, 40, 132, "Завтра у Львові до +4°, хмарно. Увечері дощ — візьми парасолю.",
           27, t["fg"], "Regular", width=344, tracking=-0.6, line_height="132%")
    for i, label in enumerate(["Погодинно", "На тиждень"]):
        cx = 40 + i * 132
        glass(d, t, f, cx, 380, 122 if i == 0 else 128, 48, 24, f"chip/{i}", depth=False)
        d.text(f, cx, 394, label, 16, t["fg"], "Medium", width=122 if i == 0 else 128,
               align="center")
    # Weather card
    glass(d, t, f, 416, 44, 344, 400, 34, "card/weather")
    d.text(f, 440, 68, "Львів · завтра", 15, t["muted"], "Medium")
    d.text(f, 434, 92, "+4°", 104, t["fg"], "ExtraLight", tracking=-5)
    d.icon(f, "rain", 664, 108, ACCENTS["weather"][1], 1.6, size=68)
    d.text(f, 440, 226, "Хмарно, дощ увечері", 17, t["fg"], "Medium")
    d.text(f, 440, 252, "Вітер 4 м/с · Вологість 81%", 14, t["muted"], "Medium")
    d.rect(f, 440, 290, 296, 1, name="divider", fill=t["faint"])
    hours = [("09", "cloud", "+1°"), ("12", "cloud", "+3°"), ("15", "cloud", "+4°"),
             ("18", "rain", "+2°"), ("21", "rain", "0°")]
    for i, (hh, ic, temp) in enumerate(hours):
        hx = 440 + i * 61
        d.text(f, hx, 310, hh, 14, t["muted"], "Medium", width=50, align="center", tnum=True)
        d.icon(f, ic, hx + 13, 340, ACCENTS["weather"][1] if ic == "rain" else t["fg"], 1.6)
        d.text(f, hx, 380, temp, 18, t["fg"], "Medium", width=50, align="center", tnum=True)


def controls(d, t, x, y) -> None:
    f = d.frame(x, y, W, H, f"{t['label']} · Керування", fill=t["sky"][-1])
    backdrop(d, t, f)
    scrim(d, t, f, 0.55, 30)
    d.text(f, 40, 34, "Керування", 28, t["fg"], "SemiBold", tracking=-0.8)
    d.text(f, 600, 42, "14:32", 18, t["muted"], "Medium", width=160, align="right", tnum=True)
    tiles = [("wifi", "Wi-Fi", "Домашня", "wifi"), ("mute", "Без звуку", "Вимкнено", None),
             ("moon", "Нічний режим", "з 22:00", "night"),
             ("dnd", "Не турбувати", "Вимкнено", None)]
    tw, th, gap = 196, 160, 12
    for i, (ic, label, sub, hue) in enumerate(tiles):
        on = hue is not None
        tx, ty = 40 + (i % 2) * (tw + gap), 96 + (i // 2) * (th + gap)
        if on:
            d.rect(f, tx, ty, tw, th, name=f"tile/{ic}", fills=accent_fill(hue), cornerRadius=30,
                   cornerSmoothing=0.6,
                   effects=[{"type": "dropShadow", "color": ACCENTS[hue][2] + "80",
                             "offset": [0, 14], "radius": 32, "spread": 0}])
        else:
            glass(d, t, f, tx, ty, tw, th, 30, f"tile/{ic}")
        fg = "#FFFFFF" if on else t["fg"]
        sub_c = "#FFFFFFB3" if on else t["muted"]
        d.icon(f, ic, tx + 22, ty + 22, fg, 1.9)
        d.text(f, tx + 22, ty + 98, label, 19, fg, "SemiBold", tracking=-0.3)
        d.text(f, tx + 22, ty + 124, sub, 15, sub_c, "Medium")
    for i, (ic, pct, hue) in enumerate([("sun", 0.7, "timer"), ("volume", 0.45, "brand")]):
        sx = 460 + i * 156
        s = glass_frame(d, t, f, sx, 96, 144, 332, 36, f"slider/{ic}")
        fill_h = round(332 * pct)
        d.rect(s, 0, 332 - fill_h, 144, fill_h, name="slider/fill", fills=accent_fill(hue, False))
        d.icon(s, ic, 60, 284, "#FFFFFF", 2.0)
        top_c = "#FFFFFF" if pct > 0.92 else t["fg"]
        d.text(s, 0, 24, f"{int(pct * 100)}%", 22, top_c, "Light", width=144, align="center",
               tnum=True)


SCREENS = [home, listening, answer, controls]


def build() -> Doc:
    d = Doc()
    for row, key in enumerate(["dark", "light"]):
        t = THEMES[key]
        y = row * (H + ROW_GAP)
        for col, screen in enumerate(SCREENS):
            screen(d, t, col * (W + COL_GAP), y)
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
    subprocess.run([str(FIGCRAFT), "render", str(OUT_FILE), "--out", str(OUT_PNG)], check=True)
    print(f"wrote {OUT_FILE.name} and {OUT_PNG.name} ({len(d.steps)} steps)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
