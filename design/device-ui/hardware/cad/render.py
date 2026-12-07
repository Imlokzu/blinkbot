"""Pictures of the model.

There is no ray tracer in this environment (VTK cannot open a GL context from
the sandbox), so this file is a small software renderer: it tessellates the
brep, sorts nothing and rasterises triangles into a z-buffer with numpy, at 2x
resolution, and downsamples with PIL. It is not pretty like a CAD render but it
shows the parts honestly, and it can clip a half away for the cut-away.

    python render.py            # writes png/*.png
"""

from __future__ import annotations

import math
import os
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFont, ImageFilter

from OCP.BRep import BRep_Tool
from OCP.BRepMesh import BRepMesh_IncrementalMesh
from OCP.TopAbs import TopAbs_FACE, TopAbs_REVERSED
from OCP.TopExp import TopExp_Explorer
from OCP.TopoDS import TopoDS

import device as dev

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "png")

ALLOY = (0.84, 0.85, 0.87)
PRINT = (0.80, 0.80, 0.78)
DARK = (0.14, 0.14, 0.15)
GLASS = (0.05, 0.06, 0.08)


# ----------------------------------------------------------------------------
# tessellation
# ----------------------------------------------------------------------------


def tessellate(shape, tol=0.25, angular=0.4):
    """Triangle soup of a brep shape, in millimetres."""
    BRepMesh_IncrementalMesh(shape, tol, False, angular, False)
    verts, faces = [], []
    exp = TopExp_Explorer(shape, TopAbs_FACE)
    while exp.More():
        face = TopoDS.Face(exp.Current())
        tri = BRep_Tool.Triangulation_s(face, face.Location())
        if tri is not None:
            base = len(verts)
            n = tri.NbNodes()
            for i in range(1, n + 1):
                p = tri.Node(i).Transformed(face.Location().Transformation())
                verts.append((p.X(), p.Y(), p.Z()))
            reversed_face = face.Orientation() == TopAbs_REVERSED
            for i in range(1, tri.NbTriangles() + 1):
                t = tri.Triangle(i)
                order = (1, 3, 2) if reversed_face else (1, 2, 3)
                faces.append(tuple(base + t.Value(j) - 1 for j in order))
        exp.Next()
    return np.array(verts, dtype=np.float64), np.array(faces, dtype=np.int64)


class Mesh:
    def __init__(self, part, tol=0.25):
        v, f = tessellate(part.shape, tol)
        self.name = part.name
        self.verts = v
        self.faces = f
        self.colour = np.array(part.colour)
        self.kind = part.material
        if len(f):
            a = v[f[:, 0]]
            self.normals = np.cross(v[f[:, 1]] - a, v[f[:, 2]] - a)
            length = np.linalg.norm(self.normals, axis=1)
            length[length == 0] = 1.0
            self.normals /= length[:, None]
            self.centres = (v[f[:, 0]] + v[f[:, 1]] + v[f[:, 2]]) / 3.0
        else:
            self.normals = np.zeros((0, 3))
            self.centres = np.zeros((0, 3))


# ----------------------------------------------------------------------------
# camera and clipping
# ----------------------------------------------------------------------------


class Camera:
    def __init__(self, eye, target, up=(0.0, 0.0, 1.0), ortho=True, fov=28.0):
        self.eye = np.array(eye, dtype=float)
        forward = np.array(target, dtype=float) - self.eye
        forward /= np.linalg.norm(forward)
        right = np.cross(forward, np.array(up, dtype=float))
        right /= np.linalg.norm(right)
        up2 = np.cross(right, forward)
        self.basis = np.stack([right, up2, forward])
        self.ortho = ortho
        self.fov = math.radians(fov)

    def to_camera(self, pts):
        return (pts - self.eye) @ self.basis.T


def clip(verts, faces, plane_point, plane_normal, keep):
    """Keep the part of the mesh where (p - plane_point) . normal * keep >= 0.

    Each straddling triangle is cut into a polygon and re-triangulated, so the
    cut-away shows a clean section line instead of a jagged one.
    """
    d = (verts - np.array(plane_point)) @ np.array(plane_normal) * keep
    inside = d >= 0.0
    out_v = [verts]
    out_f = faces[inside[faces].all(axis=1)].tolist()
    nv = len(verts)
    extra = []
    for idx in np.nonzero(~inside[faces].all(axis=1))[0]:
        if not inside[faces[idx]].any():
            continue
        corner = faces[idx]
        poly = []
        for a, b in ((0, 1), (1, 2), (2, 0)):
            ia, ib = corner[a], corner[b]
            if inside[ia]:
                poly.append(verts[ia])
            if inside[ia] != inside[ib]:
                t = d[ia] / (d[ia] - d[ib])
                poly.append(verts[ia] + t * (verts[ib] - verts[ia]))
        if len(poly) < 3:
            continue
        start_i = nv + len(extra)
        extra.extend(poly)
        for i in range(1, len(poly) - 1):
            out_f.append([start_i, start_i + i, start_i + i + 1])
    if extra:
        out_v.append(np.array(extra))
    if not out_f:
        return np.zeros((0, 3)), np.zeros((0, 3), dtype=np.int64)
    return np.vstack(out_v), np.array(out_f, dtype=np.int64)


def make_mesh(name, verts, faces, colour, kind):
    m = Mesh.__new__(Mesh)
    m.name = name
    m.verts = verts
    m.faces = faces
    m.colour = np.array(colour)
    m.kind = kind
    a = verts[faces[:, 0]]
    m.normals = np.cross(verts[faces[:, 1]] - a, verts[faces[:, 2]] - a)
    length = np.linalg.norm(m.normals, axis=1)
    length[length == 0] = 1.0
    m.normals /= length[:, None]
    m.centres = (verts[faces[:, 0]] + verts[faces[:, 1]] + verts[faces[:, 2]]) / 3.0
    return m


# ----------------------------------------------------------------------------
# rasteriser
# ----------------------------------------------------------------------------


def render(meshes, cam, width=1600, height=1200, ss=2, bg_top=(0.97, 0.965, 0.955),
           bg_bottom=(0.88, 0.885, 0.885), margin=1.12, cull=True,
           shadow=True, screen_ui=None):
    W, H = width * ss, height * ss

    # --- project everything once to get the frame
    proj = []
    for m in meshes:
        if len(m.faces) == 0:
            continue
        pc = cam.to_camera(m.verts)
        proj.append((m, pc))
    all_uv = []
    for m, pc in proj:
        all_uv.append(pc[:, :2])
    if not all_uv:
        raise RuntimeError("nothing to draw")
    uv = np.vstack(all_uv)
    lo, hi = uv.min(axis=0), uv.max(axis=0)
    span = max(hi - lo) * margin
    scale = min(W, H) / span
    cx, cy = (lo + hi) / 2.0

    def project(pc):
        u = (pc[:, 0] - cx) * scale + W / 2.0
        v = -(pc[:, 1] - cy) * scale + H / 2.0
        return u, v

    # --- background
    grad = np.linspace(0.0, 1.0, H)[:, None]
    img = np.zeros((H, W, 3), dtype=np.float32)
    for c in range(3):
        img[:, :, c] = bg_top[c] * (1 - grad) + bg_bottom[c] * grad

    zbuf = np.full((H, W), np.inf, dtype=np.float32)

    light1 = np.array([-0.45, -0.75, 0.62])
    light1 /= np.linalg.norm(light1)
    light2 = np.array([0.65, 0.35, 0.28])
    light2 /= np.linalg.norm(light2)

    # --- contact shadow, drawn first on its own mask
    if shadow:
        mask = np.zeros((H, W), dtype=np.float32)
        light = np.array([-0.35, -0.5, 1.0])
        light /= np.linalg.norm(light)
        for m, pc in proj:
            flat = pc.copy()
            t = flat[:, 2] / light[2]
            flat[:, 0] -= light[0] * t
            flat[:, 1] -= light[1] * t
            tri = flat[m.faces][:, :, :2]
            u = (tri[..., 0] - cx) * scale + W / 2.0
            v = -(tri[..., 1] - cy) * scale + H / 2.0
            _fill_mask(mask, u, v, 0.34)
        mask = np.array(Image.fromarray((mask * 255).astype(np.uint8))
                        .filter(ImageFilter.GaussianBlur(18 * ss / 2)), dtype=np.float32) / 255.0
        for c in range(3):
            img[:, :, c] *= (1.0 - 0.55 * mask)

    # --- the parts
    for m, pc in proj:
        u, v = project(pc)
        depth = pc[:, 2]
        tri_u = u[m.faces]
        tri_v = v[m.faces]
        tri_z = depth[m.faces].mean(axis=1)

        # face normal in world space, and the view direction
        n = m.normals
        view = cam.eye[None, :] - m.centres
        view /= np.maximum(np.linalg.norm(view, axis=1)[:, None], 1e-9)
        facing = np.einsum("ij,ij->i", n, view)

        if cull:
            area = ((tri_u[:, 1] - tri_u[:, 0]) * (tri_v[:, 2] - tri_v[:, 0]) -
                    (tri_u[:, 2] - tri_u[:, 0]) * (tri_v[:, 1] - tri_v[:, 0]))
            keep = area < 0
        else:
            keep = np.ones(len(m.faces), dtype=bool)
        keep &= tri_z > -1e6

        lam1 = np.abs(n @ light1)
        lam2 = np.abs(n @ light2)
        shade = 0.30 + 0.72 * lam1 + 0.22 * lam2
        if m.kind == "glass":
            shade *= 0.55
        shade = _tone(m, shade)
        base_colour = np.broadcast_to(m.colour, (len(m.faces), 3)).copy()
        if m.name in {"fr7_l", "fr7_r"}:
            # Shade the actual front cone disk, not a painted circle overlay.
            cone_cx = dev.SPK_CENTRES[0 if m.name == "fr7_l" else 1]
            radial = np.hypot(m.centres[:, 0] - cone_cx, m.centres[:, 2] - dev.SPK_Z)
            cone = (np.isclose(m.centres[:, 1], -62.6) &
                    (radial < 28) & (np.abs(n[:, 1]) > 0.99))
            base_colour[cone] = (0.24, 0.25, 0.27)
        colour = np.clip(base_colour * shade[:, None], 0, 1)

        _raster(zbuf, img, tri_u[keep], tri_v[keep],
                depth[m.faces][keep], colour[keep])

    if screen_ui is not None:
        _paste_screen(img, cam, project, screen_ui)

    out = Image.fromarray((np.clip(img, 0, 1) * 255).astype(np.uint8))
    out = out.resize((width, height), Image.LANCZOS)
    return out


def _paste_screen(img, cam, project, ui_path):
    """Draw the device UI onto the glass, through the same camera, so the screen
    shows something instead of black."""
    if not os.path.exists(ui_path):
        return
    ui = np.asarray(Image.open(ui_path).convert("RGB"), dtype=np.float32) / 255.0
    y_glass = -dev.D / 2
    z0 = dev.SCREEN_Z - dev.SCREEN_ACTIVE_H / 2
    z1 = dev.SCREEN_Z + dev.SCREEN_ACTIVE_H / 2
    x0, x1 = -dev.SCREEN_ACTIVE_W / 2, dev.SCREEN_ACTIVE_W / 2
    world = np.array([[x0, y_glass, z0], [x1, y_glass, z0],
                      [x1, y_glass, z1], [x0, y_glass, z1]])
    u, v = project(cam.to_camera(world))
    _draw_quad(img, np.stack([u, v], axis=1), ui)


def _homography(quad):
    """H from the unit square (0,0) (1,0) (1,1) (0,1) to the four corners."""
    unit = np.array([[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]])
    A, b = [], []
    for (uu, vv), (X, Y) in zip(unit, quad):
        A.append([uu, vv, 1, 0, 0, 0, -uu * X, -vv * X]); b.append(X)
        A.append([0, 0, 0, uu, vv, 1, -uu * Y, -vv * Y]); b.append(Y)
    h = np.linalg.solve(np.array(A), np.array(b))
    return np.append(h, 1.0).reshape(3, 3)


def _draw_quad(img, quad, ui, shade=0.93):
    H = _homography(quad)
    try:
        Hi = np.linalg.inv(H)
    except np.linalg.LinAlgError:
        return
    h, w = img.shape[:2]
    x0 = max(int(np.floor(quad[:, 0].min())) - 1, 0)
    x1 = min(int(np.ceil(quad[:, 0].max())) + 1, w)
    y0 = max(int(np.floor(quad[:, 1].min())) - 1, 0)
    y1 = min(int(np.ceil(quad[:, 1].max())) + 1, h)
    if x1 <= x0 or y1 <= y0:
        return
    X, Y = np.meshgrid(np.arange(x0, x1) + 0.5, np.arange(y0, y1) + 0.5)
    p = np.stack([X, Y, np.ones_like(X)], axis=-1) @ Hi.T
    uu = p[..., 0] / p[..., 2]
    vv = p[..., 1] / p[..., 2]
    u0, v0 = quad[0]
    u1, v1 = quad[2]
    inside = (uu >= 0) & (uu <= 1) & (vv >= 0) & (vv <= 1)
    uh, uw = ui.shape[:2]
    px = np.clip((uu * uw).astype(int), 0, uw - 1)
    py = np.clip(((1.0 - vv) * uh).astype(int), 0, uh - 1)
    src = ui[py, px] * shade
    sub = img[y0:y1, x0:x1]
    sub[inside] = src[inside]


def _tone(m, shade):
    """Cloth reads matte: almost flat shading, so the wall facets do not show."""
    if m.kind == "fabric":
        return 0.88 + 0.12 * np.abs(shade - 0.88)
    return shade


def _raster(zbuf, img, u, v, ztri, colour):
    """Z-buffered triangle fill. ztri is one depth per corner, interpolated
    across the triangle, so big flat faces shade smoothly."""
    h, w = zbuf.shape
    for i in range(len(u)):
        x0 = max(int(np.floor(u[i].min())), 0)
        x1 = min(int(np.ceil(u[i].max())) + 1, w)
        y0 = max(int(np.floor(v[i].min())), 0)
        y1 = min(int(np.ceil(v[i].max())) + 1, h)
        if x1 <= x0 or y1 <= y0:
            continue
        X, Y = np.meshgrid(np.arange(x0, x1) + 0.5, np.arange(y0, y1) + 0.5)
        x1_, y1_ = u[i][0], v[i][0]
        x2_, y2_ = u[i][1], v[i][1]
        x3_, y3_ = u[i][2], v[i][2]
        den = (y2_ - y3_) * (x1_ - x3_) + (x3_ - x2_) * (y1_ - y3_)
        if abs(den) < 1e-9:
            continue
        a = ((y2_ - y3_) * (X - x3_) + (x3_ - x2_) * (Y - y3_)) / den
        b = ((y3_ - y1_) * (X - x3_) + (x1_ - x3_) * (Y - y3_)) / den
        c = 1.0 - a - b
        inside = (a >= -1e-6) & (b >= -1e-6) & (c >= -1e-6)
        if not inside.any():
            continue
        depth = a * ztri[i][0] + b * ztri[i][1] + c * ztri[i][2]
        sub_z = zbuf[y0:y1, x0:x1]
        closer = inside & (depth < sub_z)
        if not closer.any():
            continue
        sub_z[closer] = depth[closer]
        sub_c = img[y0:y1, x0:x1]
        sub_c[closer] = colour[i]


def _fill_mask(mask, u, v, alpha):
    """Soft contact shadow: fill the projected triangles of the mask."""
    h, w = mask.shape
    for i in range(len(u)):
        x0 = max(int(np.floor(u[i].min())), 0)
        x1 = min(int(np.ceil(u[i].max())) + 1, w)
        y0 = max(int(np.floor(v[i].min())), 0)
        y1 = min(int(np.ceil(v[i].max())) + 1, h)
        if x1 <= x0 or y1 <= y0:
            continue
        X, Y = np.meshgrid(np.arange(x0, x1) + 0.5, np.arange(y0, y1) + 0.5)
        x1_, y1_ = u[i][0], v[i][0]
        x2_, y2_ = u[i][1], v[i][1]
        x3_, y3_ = u[i][2], v[i][2]
        den = (y2_ - y3_) * (x1_ - x3_) + (x3_ - x2_) * (y1_ - y3_)
        if abs(den) < 1e-9:
            continue
        a = ((y2_ - y3_) * (X - x3_) + (x3_ - x2_) * (Y - y3_)) / den
        b = ((y3_ - y1_) * (X - x3_) + (x1_ - x3_) * (Y - y3_)) / den
        c = 1.0 - a - b
        inside = (a >= 0) & (b >= 0) & (c >= 0)
        sub = mask[y0:y1, x0:x1]
        sub[inside] = np.maximum(sub[inside], alpha)


# ----------------------------------------------------------------------------
# the pictures
# ----------------------------------------------------------------------------


def orbit(target, yaw, pitch, dist):
    y, p = math.radians(yaw), math.radians(pitch)
    return (target[0] + dist * math.sin(y) * math.cos(p),
            target[1] - dist * math.cos(y) * math.cos(p),
            target[2] + dist * math.sin(p))


def main():
    os.makedirs(OUT, exist_ok=True)
    parts = dev.make_parts()
    print("  tessellating ...", flush=True)
    meshes = [Mesh(p) for p in parts]
    print(f"  {len(meshes)} parts, "
          f"{sum(len(m.faces) for m in meshes)} triangles", flush=True)

    ui = os.path.join(os.path.dirname(__file__), "..", "img", "ui-ours-home.png")

    # 01 front
    cam = Camera((0, -1000, 88), (0, 0, 88), up=(0, 0, 1))
    render(meshes, cam, 1200, 1400, screen_ui=ui).save(os.path.join(OUT, "01-front.png"))
    print("  01-front", flush=True)

    # 02 three quarter
    cam = Camera(orbit((0, 0, 92), 33, 15, 980), (0, 0, 92))
    render(meshes, cam, 1600, 1300, screen_ui=ui).save(
        os.path.join(OUT, "02-three-quarter.png"))
    print("  02-three-quarter", flush=True)

    # 03 exploded
    exploded = [Mesh(p) for p in dev.explode(parts)]
    cam = Camera(orbit((0, 20, 230), 24, 10, 1900), (0, 20, 230))
    render(exploded, cam, 1300, 1750).save(os.path.join(OUT, "03-exploded.png"))
    print("  03-exploded", flush=True)

    # 04 cut-away: the shells are cut in half, everything inside stays whole,
    # so the picture shows where each part really sits
    cut = []
    shells = {"grille_frame", "speaker_box", "speaker_lids", "head_frame", "alu_side_shell",
              "alu_front_plate", "grille_cloth", "top_lid", "alu_top_plate"}
    for m in meshes:
        if m.name in shells:
            v, f = clip(m.verts, m.faces, (0, 0, 0), (1, 0, 0), -1.0)
            if len(f):
                cut.append(make_mesh(m.name, v, f, m.colour, m.kind))
        else:
            cut.append(m)
    cam = Camera((980, -520, 105), (0, 0, 100), up=(0, 0, 1))
    render(cut, cam, 1600, 1300, cull=False).save(os.path.join(OUT, "04-cutaway.png"))
    print("  04-cutaway", flush=True)

    # 05 back, with the services
    cam = Camera((0, 1000, 88), (0, 0, 88), up=(0, 0, 1))
    render(meshes, cam, 1200, 1400).save(os.path.join(OUT, "05-back.png"))
    print("  05-back", flush=True)

    # 06 top, with the controls
    cam = Camera((0, 0, 1000), (0, 0, 0), up=(0, 1, 0))
    render(meshes, cam, 1400, 1300).save(os.path.join(OUT, "06-top.png"))
    print("  06-top", flush=True)

    # Rear cutaway: keep real cable solids and all purchased parts. Removing
    # rear covers is an assembly view, not transparency hiding intersections.
    hidden = {"grille_cloth", "alu_side_shell", "alu_top_plate", "top_lid",
              "back_panel", "grille_frame"}
    wiring = [m for m in meshes if m.name not in hidden]
    cam = Camera(orbit((0, 5, 85), 145, 20, 980), (0, 5, 85))
    image = render(wiring, cam, 1400, 1400, cull=False, shadow=False)
    sheet = Image.new("RGB", (2150, 1400), (245, 245, 241))
    sheet.paste(image, (0, 0))
    draw = ImageDraw.Draw(sheet)
    font = ImageFont.load_default(size=22)
    title = ImageFont.load_default(size=30)
    draw.text((1410, 35), "RECOMMENDED / WIRING", fill=(30, 35, 40), font=title)
    for index, spec in enumerate(dev.cable_specs()):
        y = 110 + index * 66
        colour = tuple(round(c * 255) for c in spec.colour)
        draw.line((1410, y+12, 1460, y+12), fill=colour, width=10)
        draw.text((1475, y), spec.label, fill=(30,35,40), font=font)
        draw.text((1475, y+25), f"OD {spec.diameter:g} / bend R{spec.bend:g} mm",
                  fill=(90,95,100), font=font)
    draw.text((1410, 1290), "Three separate external supplies. No +5V paralleling.",
              fill=(30,35,40), font=font)
    sheet.save(os.path.join(OUT, "07-wiring.png"))
    print("  07-wiring", flush=True)

    # Fabric/front carrier removed to expose both distinct FR7 frames.
    stereo = [m for m in meshes if m.name not in {"grille_cloth", "grille_frame"}]
    cam = Camera((0, -1000, 84), (0, 0, 84))
    image = render(stereo, cam, 1400, 1400, cull=False, screen_ui=ui)
    draw = ImageDraw.Draw(image)
    draw.text((30, 30), "VISATON FR7 / 4 ohm x2 - separate sealed chambers",
              fill=(30,35,40), font=font)
    draw.text((30, 70), f"Case: {dev.W:g} x {dev.D:g} x {dev.H:g} mm / {dev.BOARD}",
              fill=(30,35,40), font=font)
    image.save(os.path.join(OUT, "08-stereo-front.png"))
    print("  08-stereo-front", flush=True)


if __name__ == "__main__":
    main()
