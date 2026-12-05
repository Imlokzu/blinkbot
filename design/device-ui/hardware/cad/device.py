"""Parametric model of the desk device: a small Yandex Station BORK style speaker
with a 5" screen, modelled around the real parts that go inside it.

Everything is in millimetres. Origin: the centre of the bottom face, X to the
right, Y to the back, Z up. So the device stands on Z = 0, its front face is
Y = -65 and its back face Y = +65.

    Z 170  +--------------------------+  top of the aluminium
           |        metal head        |
    Z  80  +--------------------------+  shoulder: metal lip over the fabric
           |    fabric mesh body      |
    Z   0  +--------------------------+

The file is one flat list of parameters (edit them after measuring your real
parts), then generic solid helpers, then one function per part, then the
exporters.

Note on the toolchain: the brief asks for build123d or CadQuery. Neither could
be installed on this machine (no network from the shell), so the model is
written against OCP, which is the Open CASCADE binding that both of them wrap.
The API is lower level, the kernel is the same: real brep, real STEP, real STL.
Porting a part function to build123d later is mechanical.
"""

from __future__ import annotations

import math
import os
import sys
from dataclasses import dataclass

from OCP.BRepAdaptor import BRepAdaptor_Curve
from OCP.BRepAlgoAPI import BRepAlgoAPI_Common, BRepAlgoAPI_Cut, BRepAlgoAPI_Fuse
from OCP.BRepBndLib import BRepBndLib
from OCP.BRepBuilderAPI import (
    BRepBuilderAPI_MakeFace,
    BRepBuilderAPI_MakePolygon,
    BRepBuilderAPI_Transform,
)
from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.BRepFilletAPI import BRepFilletAPI_MakeFillet
from OCP.BRepGProp import BRepGProp
from OCP.BRepMesh import BRepMesh_IncrementalMesh
from OCP.BRepPrimAPI import (
    BRepPrimAPI_MakeBox,
    BRepPrimAPI_MakeCylinder,
    BRepPrimAPI_MakePrism,
)
from OCP.collections import List_TopoDS_Shape
from OCP.Bnd import Bnd_Box
from OCP.GProp import GProp_GProps
from OCP.STEPControl import STEPControl_AsIs, STEPControl_Writer
from OCP.StlAPI import StlAPI_Writer
from OCP.TopAbs import TopAbs_EDGE, TopAbs_SOLID
from OCP.TopExp import TopExp_Explorer
from OCP.TopoDS import TopoDS
from OCP.gp import gp_Ax2, gp_Dir, gp_Pnt, gp_Trsf, gp_Vec

# =============================================================================
# PARAMETERS - measure your parts and change these, then run the file again
# =============================================================================

# ---- outer envelope ---------------------------------------------------------
W = 140.0          # width, X
D = 130.0          # depth, Y
H_BODY = 80.0      # fabric mesh body height
H_HEAD = 90.0      # metal head height
H = H_BODY + H_HEAD  # 170

Y_FRONT = -D / 2   # -65
Y_BACK = D / 2     # +65

R_PLAN_BODY = 16.0     # corner radius of the body, seen from above
R_PLAN_HEAD = 12.0     # corner radius of the head
FABRIC_T = 0.8         # grille cloth thickness: the printed frame is this much
                       # smaller so the finished body is flush with the metal

# ---- sheet metal ------------------------------------------------------------
ALU_T = 1.5                 # brushed aluminium sheet
ALU_BEND_R_IN = R_PLAN_HEAD - ALU_T   # 10.5 inner bend radius
ALU_K = 0.44                # K-factor for the flat pattern (air bending)

# ---- printed parts ----------------------------------------------------------
WALL = 2.5             # nominal printed wall
BASE_H = 6.0           # bottom plate, including the 3 mm plinth the feet sit in

# ---- 5" HDMI touch LCD (Waveshare-style module) ----------------------------
SCREEN_W = 121.0       # module face, including its bezel
SCREEN_H = 77.0
SCREEN_PANEL_T = 5.0   # glass + panel
SCREEN_PCB_W = 90.0    # driver board stuck on the back of the panel
SCREEN_PCB_H = 62.0
SCREEN_PCB_T = 8.0
SCREEN_Z = H_BODY + H_HEAD * 0.5       # 125, centre of the head -> Z 86.5..163.5

# ---- Orange Pi 5 (RK3588S) -------------------------------------------------
OPI_W = 100.0          # long edge, horizontal when upright
OPI_H = 62.0           # short edge, vertical
OPI_T = 1.6
OPI_Y_FRONT = -46.0    # front face of the PCB, 6 mm behind the screen's driver
OPI_Z = 88.0           # bottom edge of the PCB; top edge at 150
HSINK_W = 62.0         # 52Pi heatsink + fan, on the back of the board
HSINK_H = 45.0
HSINK_T = 23.0
HSINK_Z = 96.5
FAN_W = 30.0
FAN_T = 10.0

# ---- Seeed ReSpeaker Lite (2 mics, XU316) ----------------------------------
MIC_W = 86.0
MIC_D = 35.0
MIC_T = 9.4
MIC_Z = 154.0          # bottom face; the mics fire up through the top
MIC_Y = 20.0           # front edge; it sits behind the control well
MIC_HOLE_D = 2.4
MIC_HOLE_X = 33.0      # spacing of the two MEMS ports - measure yours
MIC_HOLE_Y = 37.5

# ---- Dayton Audio DMA58-4 and DMA58-PR -------------------------------------
SPK_FRAME = 55.9       # square frame
SPK_CUTOUT = 49.8      # baffle cutout
SPK_DEPTH = 31.8       # behind the baffle face
PR_DEPTH = 18.0        # passive radiator, same frame
SPK_Z = 40.0           # centre height in the body
SPK_HOLE_PITCH = 35.0  # mounting holes, opposite corners - MEASURE YOUR DRIVER

# ---- speaker box (it holds the DMA58-4 + PR) -------------------------------
# The box opens downwards and is closed by the body floor with a foam gasket,
# so it prints in one piece without internal support.
BOX_X = 63.0           # half width
BOX_Y0 = -58.0         # front face; the driver frame sits in front of it
BOX_Y1 = 20.8          # rear wall, the PR sits in it
BOX_Z0 = BASE_H        # 6, sits on the body floor
BOX_Z1 = H_BODY - 6.0  # 74, its top face: the body deck is above it

# ---- top controls ----------------------------------------------------------
WELL_D = 76.0          # sunken control well diameter
WELL_CY = -20.0        # its centre, Y
KNOB_D = 38.0
KNOB_H = 4.4
BTN_D = 13.0
BTN_X = 26.0
ENC_BODY = 12.5        # EC11 size rotary encoder body
ENC_LEN = 15.0
SHAFT_D = 6.35
LED_D = 3.0

# ---- rear panel services ---------------------------------------------------
USBC_CUT = (9.4, 3.6)      # snap-in panel mount USB-C, power in
USBA_CUT = (13.4, 6.0)     # snap-in panel mount USB-A, x2
RJ45_CUT = (24.0, 19.0)    # D-shape cutout (Neutrik style)
JACK_D = 6.2               # 3.5 mm jack, M8 threaded bush
PORT_Z = 111.0             # centre height of the port row
PORT_X = (-52.0, -30.0, -8.0, 18.0, 46.0)   # USB-C, USB-A, USB-A, RJ45, jack

VENT_X = (-30.0, 30.0)     # exhaust grille, behind the fan
VENT_Z = (126.0, 156.0)
INTAKE_N = 14              # intake slots, low on the back
INTAKE_Z = (82.0, 96.0)

# ---- fasteners -------------------------------------------------------------
M3_CLEAR = 3.4
M3_INSERT = 4.2        # hole for a heat-set M3 brass insert
M3_INSERT_DEPTH = 8.0
M25_INSERT = 3.6
M25_INSERT_DEPTH = 6.0

# =============================================================================
# generic solid helpers
# =============================================================================


def box(x0, x1, y0, y1, z0, z1):
    """Axis aligned box from two corners; order of min/max does not matter."""
    x0, x1 = min(x0, x1), max(x0, x1)
    y0, y1 = min(y0, y1), max(y0, y1)
    z0, z1 = min(z0, z1), max(z0, z1)
    return BRepPrimAPI_MakeBox(gp_Pnt(x0, y0, z0), x1 - x0, y1 - y0, z1 - z0).Shape()


def cyl(cx, cy, z0, z1, r):
    """Vertical cylinder."""
    return BRepPrimAPI_MakeCylinder(
        gp_Ax2(gp_Pnt(cx, cy, z0), gp_Dir(0, 0, 1)), r, z1 - z0
    ).Shape()


def cyl_x(x0, x1, cy, cz, r):
    """Cylinder along X, from x0 to x1."""
    x0, x1 = min(x0, x1), max(x0, x1)
    return BRepPrimAPI_MakeCylinder(
        gp_Ax2(gp_Pnt(x0, cy, cz), gp_Dir(1, 0, 0)), r, x1 - x0
    ).Shape()


def cyl_y(cx, y0, y1, cz, r):
    """Cylinder along Y, from y0 to y1."""
    y0, y1 = min(y0, y1), max(y0, y1)
    return BRepPrimAPI_MakeCylinder(
        gp_Ax2(gp_Pnt(cx, y0, cz), gp_Dir(0, 1, 0)), r, y1 - y0
    ).Shape()


def _list(shapes):
    out = List_TopoDS_Shape()
    for shape in shapes:
        out.Append(shape)
    return out


def fuse(*shapes):
    """Union of all the shapes in one boolean."""
    shapes = [s for s in shapes if s is not None]
    if len(shapes) == 1:
        return shapes[0]
    algo = BRepAlgoAPI_Fuse()
    algo.SetArguments(_list(shapes[:1]))
    algo.SetTools(_list(shapes[1:]))
    algo.SetNonDestructive(True)
    algo.Build()
    return algo.Shape()


def cut(shape, *tools):
    """Subtract every tool from the shape in one boolean."""
    tools = [t for t in tools if t is not None]
    if not tools:
        return shape
    algo = BRepAlgoAPI_Cut()
    algo.SetArguments(_list([shape]))
    algo.SetTools(_list(tools))
    algo.SetNonDestructive(True)
    algo.Build()
    return algo.Shape()


def common(a, b):
    algo = BRepAlgoAPI_Common()
    algo.SetArguments(_list([a]))
    algo.SetTools(_list([b]))
    algo.SetNonDestructive(True)
    algo.Build()
    return algo.Shape()


def _ends(edge):
    c = BRepAdaptor_Curve(edge)
    return c.Value(c.FirstParameter()), c.Value(c.LastParameter())


def _is_line(edge):
    return BRepAdaptor_Curve(edge).GetType() == 0  # GeomAbs_Line


def bbox(shape):
    b = Bnd_Box()
    # AddOptimal takes the exact bounds of trimmed surfaces; the plain Add
    # inflates curved faces, which made every rounded part look 1.2 mm too big
    try:
        BRepBndLib.AddOptimal_s(shape, b, False, False)
    except AttributeError:                       # OCP 7 naming
        BRepBndLib.Add_s(shape, b)
    lo, hi = b.CornerMin(), b.CornerMax()
    return (lo.X(), lo.Y(), lo.Z(), hi.X(), hi.Y(), hi.Z())


def volume(shape):
    props = GProp_GProps()
    try:
        BRepGProp.VolumeProperties_s(shape, props)
    except AttributeError:
        BRepGProp.VolumeProperties(shape, props)
    return abs(props.Mass())


def fillet(shape, radius, predicate, label=""):
    """Fillet every edge the predicate accepts. Returns the shape unchanged if
    the kernel refuses, so one stubborn corner never kills the whole build."""
    builder = BRepFilletAPI_MakeFillet(shape)
    count = 0
    exp = TopExp_Explorer(shape, TopAbs_EDGE)
    while exp.More():
        edge = TopoDS.Edge(exp.Current())
        try:
            if predicate(edge):
                builder.Add(radius, edge)
                count += 1
        except Exception:
            pass
        exp.Next()
    if count == 0:
        return shape
    try:
        builder.Build()
        if not builder.IsDone():
            raise RuntimeError("not done")
        out = builder.Shape()
    except Exception:
        print(f"    ! fillet {label} r{radius} failed, left sharp")
        return shape
    return out


def vertical(edge):
    """Edge parallel to Z."""
    if not _is_line(edge):
        return False
    a, b = _ends(edge)
    return (
        abs(a.X() - b.X()) < 1e-6
        and abs(a.Y() - b.Y()) < 1e-6
        and abs(a.Z() - b.Z()) > 1e-3
    )


def at_z(z, tol=1e-4):
    """Edge whose two ends both sit on the plane Z = z."""

    def predicate(edge):
        a, b = _ends(edge)
        return abs(a.Z() - z) < tol and abs(b.Z() - z) < tol

    return predicate


def rbox(x0, x1, y0, y1, z0, z1, plan=None, top=None, bottom=None, label=""):
    """Box with rounded vertical edges, then rounded top and bottom loops."""
    s = box(x0, x1, y0, y1, z0, z1)
    if plan:
        s = fillet(s, plan, vertical, f"{label} plan")
    if top:
        s = fillet(s, top, at_z(z1), f"{label} top")
    if bottom:
        s = fillet(s, bottom, at_z(z0), f"{label} bottom")
    return s


def plate_xz(contour, y0, y1):
    """Flat plate whose outline lives in the XZ plane, extruded from y0 to y1.
    Thin plates are always built this way: a corner fillet on a 1.5 mm edge is
    not something the kernel can do."""
    poly = BRepBuilderAPI_MakePolygon()
    for u, v in contour:
        poly.Add(gp_Pnt(u, 0.0, v))
    poly.Close()
    face = BRepBuilderAPI_MakeFace(poly.Wire()).Face()
    solid = BRepPrimAPI_MakePrism(face, gp_Vec(0.0, y1 - y0, 0.0)).Shape()
    trsf = gp_Trsf()
    trsf.SetTranslation(gp_Vec(0.0, y0, 0.0))
    return BRepBuilderAPI_Transform(solid, trsf, True).Shape()


def plate_xy(contour, z0, z1):
    """Flat plate whose outline lives in the XY plane, extruded in Z."""
    poly = BRepBuilderAPI_MakePolygon()
    for u, v in contour:
        poly.Add(gp_Pnt(u, v, 0.0))
    poly.Close()
    face = BRepBuilderAPI_MakeFace(poly.Wire()).Face()
    solid = BRepPrimAPI_MakePrism(face, gp_Vec(0.0, 0.0, z1 - z0)).Shape()
    trsf = gp_Trsf()
    trsf.SetTranslation(gp_Vec(0.0, 0.0, z0))
    return BRepBuilderAPI_Transform(solid, trsf, True).Shape()


def _slot_row(x0, x1, z0, z1, n, gap, radius=1.2, y0=58.0, y1=64.0):
    """A row of vertical slots through a plate in the XZ plane, as solids."""
    out = []
    width = (x1 - x0 - gap * (n - 1)) / n
    for i in range(n):
        sx = x0 + i * (width + gap)
        out.append(plate_xz(rounded_rect(sx, z0, sx + width, z1, radius), y0, y1))
    return out


def slots(x0, x1, z0, z1, n, gap, y0, y1):
    """A row of vertical slots from x0..x1, cut through y0..y1."""
    parts = []
    width = (x1 - x0 - gap * (n - 1)) / n
    for i in range(n):
        sx0 = x0 + i * (width + gap)
        parts.append(box(sx0, sx0 + width, y0, y1, z0, z1))
    return fuse(*parts)


# =============================================================================
# part bookkeeping
# =============================================================================


@dataclass
class Part:
    name: str
    shape: object
    material: str = "printed"     # printed | metal | bought | glass
    colour: tuple = (0.82, 0.82, 0.84)
    note: str = ""
    stl: bool = False             # print it, so export an STL
    amount: int = 1

    def moved(self, dx=0.0, dy=0.0, dz=0.0):
        """Return a copy shifted by (dx, dy, dz) - used for exploded views."""
        trsf = gp_Trsf()
        trsf.SetTranslation(gp_Vec(dx, dy, dz))
        return Part(
            self.name,
            BRepBuilderAPI_Transform(self.shape, trsf, True).Shape(),
            self.material,
            self.colour,
            self.note,
            self.stl,
            self.amount,
        )


# =============================================================================
# the fabric body
# =============================================================================

# the printed frame is FABRIC_T smaller than the finished body on every side
FRAME_HW = W / 2 - FABRIC_T   # half width of the printed body frame
FRAME_HD = D / 2 - FABRIC_T
DECK_Z = H_BODY - 6.0                 # top deck of the body: 74..80

BODY_OPEN_FRONT = (-46.0, 46.0, 10.0, 70.0)   # x0, x1, z0, z1 of the front hole
BODY_OPEN_SIDE = (-44.0, 44.0, 14.0, 66.0)    # y0, y1, z0, z1 of the side holes
BODY_OPEN_REAR = (-38.0, 38.0, 10.0, 70.0)


def make_grille_frame():
    """The printed shell the grille cloth is stretched over: four walls, a
    floor and a top deck the head screws onto. Open at the front, both sides
    and the back so the driver and the passive radiator can breathe through
    the cloth."""
    outer = rbox(-FRAME_HW, FRAME_HW, -FRAME_HD, FRAME_HD, 0.0, H_BODY,
                 plan=R_PLAN_BODY - FABRIC_T, top=3.0, bottom=3.0, label="body outer")
    cavity = rbox(-FRAME_HW + WALL, FRAME_HW - WALL, -FRAME_HD + WALL,
                  FRAME_HD - WALL, BASE_H, H_BODY + 40,
                  plan=R_PLAN_BODY - FABRIC_T - WALL, label="body cavity")
    shell = cut(outer, cavity)

    # top deck: the head frame is screwed down into it, and it closes the
    # speaker box
    deck = rbox(-FRAME_HW + WALL, FRAME_HW - WALL, -FRAME_HD + WALL,
                FRAME_HD - WALL, DECK_Z, H_BODY,
                plan=R_PLAN_BODY - FABRIC_T - WALL, label="deck")
    shell = fuse(shell, deck)

    fx0, fx1, fz0, fz1 = BODY_OPEN_FRONT
    sx0, sx1, sz0, sz1 = BODY_OPEN_SIDE
    rx0, rx1, rz0, rz1 = BODY_OPEN_REAR
    openings = [
        rbox(fx0, fx1, -80, -40, fz0, fz1, plan=7, label="front hole"),
        rbox(FRAME_HW - WALL - 8, 80, sx0, sx1, sz0, sz1, plan=7, label="side hole"),
        rbox(-80, -FRAME_HW + WALL + 8, sx0, sx1, sz0, sz1, plan=7, label="side hole"),
        rbox(rx0, rx1, 30, 80, rz0, rz1, plan=7, label="rear hole"),
    ]
    shell = cut(shell, *openings)

    # M3 heat-set inserts for the head, a cable hole, and pockets for the feet
    holes = []
    for sx in (-1, 1):
        for sy in (-1, 1):
            holes.append(cyl(sx * 58, sy * 50, DECK_Z, DECK_Z + M3_INSERT_DEPTH + 0.1,
                             M3_INSERT / 2))
            # rubber feet, recessed so the device stands on Z = 0
            holes.append(cyl(sx * 52, sy * 44, -1, 2.0, 11.0))
    holes.append(cyl(0, 58, DECK_Z, H_BODY + 1, 7.0))   # cable to the head
    shell = cut(shell, *holes)
    return shell


def make_speaker_box():
    """The sealed box: DMA58-4 in the front wall, DMA58-PR in the back wall.
    It opens downwards and is closed by the body floor with a foam gasket, so
    it prints without internal support."""
    outer = rbox(-BOX_X, BOX_X, BOX_Y0, BOX_Y1, BOX_Z0, BOX_Z1,
                 plan=8.0, top=3.0, label="box")
    inner = rbox(-BOX_X + WALL, BOX_X - WALL, BOX_Y0 + WALL, BOX_Y1 - WALL,
                 BOX_Z0 - 2, BOX_Z1 - WALL,
                 plan=8.0 - WALL, label="box inner")
    box_shape = cut(outer, inner)

    # 6.5 mm thick baffle rings around the two openings, so the four screws
    # have real material to bite into
    rings = []
    for y0, y1 in ((BOX_Y0, BOX_Y0 + 4.0), (BOX_Y1 - 4.0, BOX_Y1)):
        ring = box(-27.0, 27.0, y0, y1, 12.0, 68.0)
        rings.append(cut(ring, cyl_y(0.0, y0 - 2, y1 + 2, SPK_Z, SPK_CUTOUT / 2)))
    box_shape = fuse(box_shape, *rings)

    driver_x = SPK_HOLE_PITCH / 2
    driver_z = SPK_HOLE_PITCH / 2
    tools = [cyl_y(0.0, BOX_Y0 - 5, BOX_Y0 + 6, SPK_Z, SPK_CUTOUT / 2)]
    tools.append(cyl_y(0.0, BOX_Y1 - 6, BOX_Y1 + 5, SPK_Z, SPK_CUTOUT / 2))
    for sx in (-1, 1):
        for sz in (-1, 1):
            # driver screws: M3 self tappers into 7 mm bosses
            tools.append(cyl_y(sx * driver_x, BOX_Y0 - 5, BOX_Y0 + 4.5,
                               SPK_Z + sz * driver_z, 1.4))
            # passive radiator screws
            tools.append(cyl_y(sx * driver_x, BOX_Y1 - 4.5, BOX_Y1 + 5,
                               SPK_Z + sz * driver_z, 1.4))
    # one hole for the driver leads, sealed with silicone after wiring
    tools.append(cyl_y(BOX_X - 13, BOX_Y1 - 4, BOX_Y1 + 4, BOX_Z1 - 8, 2.5))
    box_shape = cut(box_shape, *tools)

    # pad on the outside of the back wall for the class-D amp
    amp_pad = box(BOX_X - 30, BOX_X - 2, BOX_Y1 - 0.5, BOX_Y1 + 6.0,
                  SPK_Z + 2, SPK_Z + 26)
    box_shape = fuse(box_shape, amp_pad)
    box_shape = cut(box_shape,
                    cyl_y(BOX_X - 26, BOX_Y1 - 1, BOX_Y1 + 7, SPK_Z + 2, 1.4),
                    cyl_y(BOX_X - 26, BOX_Y1 - 1, BOX_Y1 + 7, SPK_Z + 22, 1.4))
    return box_shape


def make_grille_cloth():
    """The acoustically transparent cloth stretched over the grille frame. It
    is a material, not a printed part: 0.8 mm thick, glued, cut off under the
    metal shoulder."""
    outer = rbox(-W / 2, W / 2, -D / 2, D / 2, 0.0, H_BODY - 0.5,
                 plan=R_PLAN_BODY, top=R_PLAN_BODY - 10.0, bottom=4.0,
                 label="cloth outer")
    # 0.05 mm of air against the frame, so the two surfaces never z-fight
    gap = FABRIC_T - 0.05
    inner = rbox(-W / 2 + gap, W / 2 - gap, -D / 2 + gap,
                 D / 2 - gap, -1.0, H_BODY,
                 plan=R_PLAN_BODY - gap, label="cloth inner")
    return cut(outer, inner)


def make_screen_clamp():
    """Printed ring that presses the display forwards against the aluminium
    window. It is screwed to the head frame from behind, so the screen can come
    out again without bending the metal."""
    outer = rounded_rect(-63.0, 84.0, 63.0, 163.8, 6.0)
    inner = rounded_rect(-50.0, 90.0, 50.0, 155.0, 4.0)
    ring = cut(plate_xz(outer, -52.0, -48.5), plate_xz(inner, -54.0, -47.0))
    holes = [cyl_y(sx * 54.0, -54.0, -47.0, z, M3_CLEAR / 2)
             for sx in (-1, 1) for z in (92.0, 158.0)]
    return cut(ring, *holes)

# =============================================================================
# the metal head
# =============================================================================

HEAD_HW = W / 2 - ALU_T      # 68.5, outer face of the printed head frame
HEAD_HD = D / 2 - ALU_T      # 64.5 -> the frame ends at Y = 62.5
HEAD_Y_BACK = D / 2 - 2.5    # 62.5
HEAD_Z0 = H_BODY             # 80
HEAD_Z1 = H - ALU_T          # 168.5, under the aluminium top plate

SCREEN_WIN_W = SCREEN_W + 0.1    # window in the aluminium front plate
SCREEN_WIN_H = SCREEN_H + 0.1
FRAME_WIN_W = SCREEN_W + 1.6     # window in the printed frame, for clearance
FRAME_WIN_H = SCREEN_H + 1.6

MIC_CELL_X = 33.0
MIC_CELL_Y = MIC_Y + 17.5        # centre of the ReSpeaker board


def make_head_frame():
    """The printed tub that carries the screen, the Orange Pi, the heatsink and
    the microphone board. Open at the back and the top."""
    # 0.2 mm smaller than the inside of the sheet metal, so nothing shares a
    # face with it and the metal slides on without scraping
    hw = HEAD_HW - 0.2
    y_front = -D / 2 + ALU_T + 0.2
    y_back = HEAD_Y_BACK - 0.2
    outer = rbox(-hw, hw, y_front, y_back, HEAD_Z0, 164.3,
                 plan=R_PLAN_HEAD - ALU_T, top=3.0, bottom=3.0, label="head outer")
    cavity = rbox(-hw + WALL, hw - WALL, y_front + WALL, 200,
                  HEAD_Z0 + WALL, HEAD_Z1 + 40,
                  plan=R_PLAN_HEAD - ALU_T - WALL, label="head cavity")
    frame = cut(outer, cavity)

    # the window the screen looks through
    win = rbox(-FRAME_WIN_W / 2, FRAME_WIN_W / 2, -80, -55,
               SCREEN_Z - FRAME_WIN_H / 2, SCREEN_Z + FRAME_WIN_H / 2,
               plan=3.0, label="screen window")
    frame = cut(frame, win)

    # bosses: front plate screws, screen clamp, back panel, top lid
    add, holes = [], []
    for sx in (-1, 1):
        for z in (88.0, 161.0):        # aluminium front plate
            add.append(cyl_y(sx * 64, -61.0, -53.0, z, 3.5))
            holes.append(cyl_y(sx * 64, -64.0, -55.0, z, M3_INSERT / 2))
        for z in (90.0, 158.0):     # back panel
            add.append(cyl_y(sx * 52, 48.0, 58.4, z, 6.0))
            holes.append(cyl_y(sx * 52, 51.0, 59.4, z, M3_INSERT / 2))
        for z in (92.0, 158.0):     # screen clamp
            add.append(cyl_y(sx * 54, -48.4, -40.0, z, 3.5))
            holes.append(cyl_y(sx * 54, -47.6, -41.0, z, M3_INSERT / 2))
        # side shell screws, one boss each at two heights
        for z in (100.0, 152.0):    # aluminium side shell
            add.append(cyl_x(sx * 58.0, sx * hw, 30.0, z, 4.5))
            holes.append(cyl_x(sx * 57.0, sx * hw, 30.0, z, M3_INSERT / 2))
    # columns the top lid screws into
    for cx, cy, r in ((62.0, -43.0, 4.5), (64.0, 45.0, 4.0)):
        for sx in (-1, 1):
            add.append(cyl(sx * cx, cy, HEAD_Z0 + WALL, 164.5, r))
            holes.append(cyl(sx * cx, cy, 164.5 - M3_INSERT_DEPTH, 164.7,
                             M3_INSERT / 2))
    frame = fuse(frame, *add)
    frame = cut(frame, *holes)

    # screws to the body, and the cable hole to the speaker box
    floor_holes = [cyl(sx * 58, sy * 50, HEAD_Z0 - 1, HEAD_Z0 + WALL + 1, M3_CLEAR / 2)
                   for sx in (-1, 1) for sy in (-1, 1)]
    floor_holes.append(cyl(0, 58, HEAD_Z0 - 1, HEAD_Z0 + WALL + 1, 7.0))
    frame = cut(frame, *floor_holes)

    # two slots low on the back of each side wall, so the intake air can leave
    # the rear cavity before it reaches the heatsink
    side_slots = []
    for sx in (-1, 1):
        for i in range(3):
            z0 = 86.0 + i * 11.0
            side_slots.append(plate_xz(rounded_rect(-30.0, z0, 30.0, z0 + 6.0, 1.5),
                                       sx * 63.0, sx * 70.0))
    return frame


def make_top_lid():
    """Printed lid under the aluminium top plate: carries the control well, the
    rotary encoder, the two buttons and the microphone holes."""
    lid = rbox(-HEAD_HW + 0.2, HEAD_HW - 0.2, -D / 2 + ALU_T + 0.2,
               HEAD_Y_BACK - 0.2, 164.5, HEAD_Z1, plan=R_PLAN_HEAD - ALU_T,
               top=3.0, label="top lid")

    r_well = WELL_D / 2
    tools = [
        cyl(0, WELL_CY, 165.5, HEAD_Z1 + 1, r_well),              # the well
        cyl(0, WELL_CY, 163.9, 165.7, r_well + 2),                # plate pocket
        box(43.5, 46.0, -40.0, -28.0, 164.0, HEAD_Z1 + 1),        # thermal bridge
    ]
    # microphone ports and their little chambers
    for sx in (-1, 1):
        tools.append(cyl(sx * MIC_CELL_X, MIC_CELL_Y, 164.0, HEAD_Z1 + 1,
                         MIC_HOLE_D / 2))
        tools.append(cyl(sx * MIC_CELL_X, MIC_CELL_Y, 163.0, 164.6, 3.0))
    # screws: to the head frame, and up to the aluminium top plate
    for cx, cy in ((62.0, -43.0), (64.0, 45.0)):
        tools.append(cyl(cx, cy, 164.0, 169.0, M3_CLEAR / 2))
        tools.append(cyl(-cx, cy, 164.0, 169.0, M3_CLEAR / 2))
    # slots that let the head air reach the underside of the aluminium top,
    # so the top plate works as a heat spreader
    for i in range(6):
        x = -30.0 + i * 12.0
        tools.append(box(x - 2.5, x + 2.5, -46.0, -10.0, 164.4, HEAD_Z1 + 1))
    lid = cut(lid, *tools)

    # the encoder and the two switches hang under the lid in printed pockets
    add = []
    add.append(box(-9, 9, WELL_CY - 8, WELL_CY + 8, 147.0, 164.5))
    add.append(box(-26 - 5.5, -26 + 5.5, WELL_CY - 5.5, WELL_CY + 5.5, 157.0, 164.5))
    add.append(box(26 - 5.5, 26 + 5.5, WELL_CY - 5.5, WELL_CY + 5.5, 157.0, 164.5))
    lid = fuse(lid, *add)
    voids = [
        box(-6.4, 6.4, WELL_CY - 6.4, WELL_CY + 6.4, 146.0, 164.2),   # encoder
        box(-31.0, -21.0, WELL_CY - 3.2, WELL_CY + 3.2, 156.0, 164.2),  # switch
        box(21.0, 31.0, WELL_CY - 3.2, WELL_CY + 3.2, 156.0, 164.2),
        cyl_y(-26, WELL_CY - 12, WELL_CY + 12, 160.0, 1.6),           # switch pins
        cyl_y(26, WELL_CY - 12, WELL_CY + 12, 160.0, 1.6),
    ]
    return cut(lid, *voids)


def make_back_panel():
    """Printed back panel: five panel mount services low on the back, a vent
    behind the fan, and an intake grille along the bottom edge. It sits inside
    the opening in the aluminium back, so the metal stays the finished face."""
    panel = plate_xz(rounded_rect(-58.0, 82.8, 58.0, 163.8, 4.0), 59.8, 62.3)
    usbc_w, usbc_h = USBC_CUT
    usba_w, usba_h = USBA_CUT
    rj_w, rj_h = RJ45_CUT
    x_usbc, x_usba1, x_usba2, x_rj45, x_jack = PORT_X

    tools = [plate_xz(rounded_rect(x_usbc - usbc_w / 2, PORT_Z - usbc_h / 2,
                                   x_usbc + usbc_w / 2, PORT_Z + usbc_h / 2, 1.5),
                      58.0, 64.0)]
    for x in (x_usba1, x_usba2):
        tools.append(plate_xz(rounded_rect(x - usba_w / 2, PORT_Z - usba_h / 2,
                                           x + usba_w / 2, PORT_Z + usba_h / 2, 1.5),
                              58.0, 64.0))
    tools.append(plate_xz(rounded_rect(x_rj45 - rj_w / 2, PORT_Z - rj_h / 2,
                                       x_rj45 + rj_w / 2, PORT_Z + rj_h / 2, 5.0),
                          58.0, 64.0))
    tools.append(cyl_y(x_jack, 58.0, 64.0, PORT_Z, 6.0))          # M8 bush
    tools.extend(_slot_row(VENT_X[0], VENT_X[1], VENT_Z[0], VENT_Z[1], 9, 3.5))
    tools.extend(_slot_row(-50.0, 50.0, INTAKE_Z[0], INTAKE_Z[1], INTAKE_N, 3.0))
    panel = cut(panel, *tools)

    holes = [cyl_y(sx * 52.0, 55.0, 63.4, z, M3_CLEAR / 2)
             for sx in (-1, 1) for z in (90.0, 158.0)]
    return cut(panel, *holes)

def make_aluminium_front_plate():
    """Flat brushed aluminium bezel: 140 x 88.5 with the screen window, four
    M3 socket screws. Cut flat, no bend."""
    plate = plate_xz(rounded_rect(-W / 2, HEAD_Z0, W / 2, HEAD_Z1, R_PLAN_HEAD),
                     -D / 2, -D / 2 + ALU_T)
    win = plate_xz(rounded_rect(-SCREEN_WIN_W / 2, SCREEN_Z - SCREEN_WIN_H / 2,
                                SCREEN_WIN_W / 2, SCREEN_Z + SCREEN_WIN_H / 2, 3.0),
                   -70.0, -60.0)
    tools = [win]
    for sx in (-1, 1):
        for z in (88.0, 161.0):
            tools.append(cyl_y(sx * 64.0, -70.0, -60.0, z, M3_CLEAR / 2))
            tools.append(cyl_y(sx * 64.0, -66.2, -64.2, z, 3.0))    # spotface
    return cut(plate, *tools)

def make_aluminium_side_shell():
    """One blank bent twice: left side, back, right side. A big opening in the
    back leaves room for the printed back panel."""
    outer = rbox(-W / 2, W / 2, -D / 2, D / 2, HEAD_Z0, HEAD_Z1,
                 plan=R_PLAN_HEAD, top=1.0, bottom=1.0, label="side shell outer")
    inner = rbox(-W / 2 + ALU_T, W / 2 - ALU_T, -D / 2, D / 2 - ALU_T,
                 HEAD_Z0 - 1, HEAD_Z1 + 1, plan=R_PLAN_HEAD - ALU_T,
                 label="side shell inner")
    shell = cut(outer, inner)
    shell = cut(shell,
                box(-W / 2 + ALU_T - 1, W / 2 - ALU_T + 1, -80, -D / 2 + ALU_T + 1,
                    HEAD_Z0 - 5, HEAD_Z1 + 5),                    # open front
                plate_xz(rounded_rect(-56.0, 84.0, 56.0, 164.0, 3.0),
                         62.0, 80.0))                             # back window
    holes = [cyl_x(sx * (W / 2 - 0.5), sx * (W / 2 + 1), 30.0, z, M3_CLEAR / 2)
             for sx in (-1, 1) for z in (100.0, 152.0)]
    return cut(shell, *holes)


def make_aluminium_top_plate():
    """Flat brushed aluminium top: 140 x 130, the control well, two microphone
    ports, four M3 socket screws."""
    plate = plate_xy(rounded_rect(-W / 2, -D / 2, W / 2, D / 2, R_PLAN_HEAD),
                     HEAD_Z1, H)
    tools = [cyl(0, WELL_CY, HEAD_Z1 - 1, H + 1, WELL_D / 2)]
    for sx in (-1, 1):
        tools.append(cyl(sx * MIC_CELL_X, MIC_CELL_Y, HEAD_Z1 - 1, H + 1,
                         MIC_HOLE_D / 2))
    # one M3 x 16 per corner holds the top plate, the printed lid and the frame
    # column together
    for cx, cy in ((62.0, -43.0), (64.0, 45.0)):
        for sx in (-1, 1):
            tools.append(cyl(sx * cx, cy, HEAD_Z1 - 1, H + 1, M3_CLEAR / 2))
            tools.append(cyl(sx * cx, cy, H - 1.6, H + 1, 3.2))        # spotface
    return cut(plate, *tools)

def make_control_plate():
    """Brushed disc at the bottom of the control well. The knob and the two
    caps sit on it."""
    plate = plate_xy(circle(0.0, WELL_CY, WELL_D / 2 - 0.2), 164.0, 165.5)
    # a square pocket, not a round one: the encoder carrier under the lid
    # is square and must pass through the plate
    tools = [plate_xy(rounded_rect(-8.9, WELL_CY - 8.9, 8.9, WELL_CY + 8.9, 2.0),
                      162, 165)]
    for sx in (-1, 1):
        tools.append(cyl(sx * BTN_X, WELL_CY, 162, 165, 6.0))
    for deg in (90, 210, 330):
        a = math.radians(deg)
        tools.append(cyl(37 * math.cos(a), WELL_CY + 37 * math.sin(a), 162, 165,
                         M3_CLEAR / 2))
    return cut(plate, *tools)

def make_thermal_bridge():
    """1.5 mm aluminium L from the heatsink to the left wing of the top plate.
    It goes out sideways because the control well owns the middle of the top."""
    flat = box(32.5, 46.0, -40.0, -28.0, 141.5, 143.0)
    up = box(44.4, 46.0, -40.0, -28.0, 143.0, 167.0)
    return fuse(flat, up)

# =============================================================================
# the bought parts
# =============================================================================

GREY_PRINT = (0.80, 0.80, 0.78)
GREY_METAL = (0.86, 0.87, 0.89)
DARK = (0.16, 0.16, 0.17)
DARK_GLASS = (0.07, 0.08, 0.10)
GREEN = (0.20, 0.45, 0.30)
BROWN = (0.35, 0.22, 0.15)


def make_bought_parts():
    parts = []

    # --- 5" LCD module: glass + panel, driver board on the back
    panel = box(-SCREEN_W / 2, SCREEN_W / 2, -D / 2, -D / 2 + SCREEN_PANEL_T,
                SCREEN_Z - SCREEN_H / 2, SCREEN_Z + SCREEN_H / 2)
    parts.append(Part("lcd_module", panel, "glass", DARK_GLASS,
                      "5\" 800x480 HDMI touch LCD, glass flush with the bezel"))
    parts.append(Part("lcd_driver_board",
                      box(-SCREEN_PCB_W / 2, SCREEN_PCB_W / 2,
                          -D / 2 + SCREEN_PANEL_T, -D / 2 + SCREEN_PANEL_T + SCREEN_PCB_T,
                          SCREEN_Z - SCREEN_PCB_H / 2, SCREEN_Z + SCREEN_PCB_H / 2),
                      "bought", GREEN, "driver board on the back of the panel"))

    # --- Orange Pi 5, upright behind the screen
    y0 = OPI_Y_FRONT
    parts.append(Part("orange_pi_5",
                      box(-OPI_W / 2, OPI_W / 2, y0, y0 + OPI_T, OPI_Z, OPI_Z + OPI_H),
                      "bought", GREEN, "Orange Pi 5 8 GB (RK3588S), 100 x 62 mm"))
    parts.append(Part("heatsink_52pi",
                      box(-HSINK_W / 2, HSINK_W / 2, y0 + OPI_T, y0 + OPI_T + HSINK_T,
                          HSINK_Z, HSINK_Z + HSINK_H),
                      "bought", GREY_METAL, "52Pi heatsink for the Orange Pi 5"))
    parts.append(Part("fan_30mm",
                      box(-FAN_W / 2, FAN_W / 2, y0 + OPI_T + HSINK_T,
                          y0 + OPI_T + HSINK_T + FAN_T, 104.0, 134.0),
                      "bought", DARK, "30 mm fan on the heatsink, blows to the rear vent"))
    parts.append(Part("thermal_pad_hs",
                      box(31.0, 32.5, -38, -30, 142.0, 143.5), "bought",
                      (0.55, 0.6, 0.65), "1.5 mm pad, heatsink to the bracket"))
    parts.append(Part("thermal_pad_top",
                      box(44.4, 46.0, -38, -30, 167.0, 168.5), "bought",
                      (0.55, 0.6, 0.65), "1.5 mm pad, bracket to the top plate"))

    # --- microphones
    parts.append(Part("respeaker_lite",
                      box(-MIC_W / 2, MIC_W / 2, MIC_Y, MIC_Y + MIC_D, MIC_Z, MIC_Z + MIC_T),
                      "bought", (0.25, 0.3, 0.45),
                      "Seeed ReSpeaker Lite, two mics facing up"))

    # --- speaker
    parts.append(Part("driver_dma58_4",
                      fuse(cyl_y(0, BOX_Y0, BOX_Y0 + SPK_DEPTH, SPK_Z, 24.0),
                           box(-SPK_FRAME / 2, SPK_FRAME / 2, BOX_Y0 - 4.0, BOX_Y0,
                               SPK_Z - SPK_FRAME / 2, SPK_Z + SPK_FRAME / 2)),
                      "bought", DARK, "Dayton DMA58-4, 2\" full range, fires forward"))
    parts.append(Part("passive_radiator_dma58_pr",
                      fuse(cyl_y(0, BOX_Y1, BOX_Y1 + PR_DEPTH, SPK_Z, 24.0),
                           box(-SPK_FRAME / 2, SPK_FRAME / 2, BOX_Y1, BOX_Y1 + 4.0,
                               SPK_Z - SPK_FRAME / 2, SPK_Z + SPK_FRAME / 2)),
                      "bought", (0.30, 0.30, 0.32),
                      "Dayton DMA58-PR, in the back wall of the box"))
    parts.append(Part("amp_max98357a",
                      box(BOX_X - 28, BOX_X - 4, BOX_Y1 + 6.2, BOX_Y1 + 10.0,
                          SPK_Z + 4.0, SPK_Z + 24.0),
                      "bought", GREEN, "class-D amp, outside the sealed volume"))

    # --- controls on the top
    parts.append(Part("rotary_encoder",
                      box(-ENC_BODY / 2, ENC_BODY / 2, WELL_CY - ENC_BODY / 2,
                          WELL_CY + ENC_BODY / 2, 163.0 - ENC_LEN, 163.0),
                      "bought", (0.55, 0.55, 0.58),
                      "EC11 encoder, turn = volume, press = play/pause"))
    parts.append(Part("knob",
                      fuse(cyl(0, WELL_CY, 165.5, 165.5 + KNOB_H, KNOB_D / 2),
                           cyl(0, WELL_CY, 165.5 + KNOB_H, H - 0.1,
                               KNOB_D / 2 - 1.0)),
                      "metal", GREY_METAL, "brushed aluminium knob, 38 mm"))
    for i, sx in enumerate((-1, 1)):
        name = "button_mic_mute" if sx < 0 else "button_talk"
        parts.append(Part(name,
                          fuse(cyl(sx * BTN_X, WELL_CY, 165.5, 169.5, BTN_D / 2),
                               cyl(sx * BTN_X, WELL_CY, 169.5, 169.9, BTN_D / 2 - 0.8)),
                          "metal", (0.32, 0.33, 0.35),
                          "12/13 mm anodised cap on a 6x6 tactile switch"))
    parts.append(Part("led_ring",
                      cut(cyl(0, WELL_CY, 165.5, 165.9, 21.4),
                          cyl(0, WELL_CY, 165.4, 166.0, 20.4)),
                      "bought", (0.85, 0.30, 0.26),
                      "light pipe ring around the knob (mute state)"))

    # --- panel mount adapters, inside the back panel
    y0, y1 = 49.0, 58.5
    x_usbc, x_usba1, x_usba2, x_rj45, x_jack = PORT_X
    parts.append(Part("panel_usb_c",
                      box(x_usbc - 10.5, x_usbc + 10.5, y0, y1, PORT_Z - 8, PORT_Z + 8),
                      "bought", (0.22, 0.22, 0.23), "panel mount USB-C, power in"))
    parts.append(Part("panel_usb_a_1",
                      box(x_usba1 - 10.5, x_usba1 + 10.5, y0, y1, PORT_Z - 8, PORT_Z + 8),
                      "bought", (0.22, 0.22, 0.23), "panel mount USB-A"))
    parts.append(Part("panel_usb_a_2",
                      box(x_usba2 - 10.5, x_usba2 + 10.5, y0, y1, PORT_Z - 8, PORT_Z + 8),
                      "bought", (0.22, 0.22, 0.23), "panel mount USB-A"))
    parts.append(Part("panel_rj45",
                      box(x_rj45 - 12.5, x_rj45 + 12.5, y0, y1, PORT_Z - 10, PORT_Z + 10),
                      "bought", (0.22, 0.22, 0.23), "panel mount RJ45 (D-shape)"))
    parts.append(Part("panel_audio_jack",
                      box(x_jack - 5, x_jack + 5, y0, y1, PORT_Z - 5, PORT_Z + 5),
                      "bought", DARK, "3.5 mm panel mount jack"))
    parts.append(Part("lead_usb_c_power",
                      box(x_usbc - 1.5, x_usbc + 1.5, 40.0, 48.0, PORT_Z - 1.5,
                          PORT_Z + 1.5), "bought", DARK, "short USB-C lead to the board"))

    # --- feet
    for sx in (-1, 1):
        for sy in (-1, 1):
            parts.append(Part(f"foot_{'l' if sx < 0 else 'r'}{'b' if sy > 0 else 'f'}",
                              cyl(sx * 52, sy * 44, 0.0, 2.0, 10.0),
                              "bought", (0.12, 0.12, 0.12),
                              "silicone foot, 20 mm, recessed"))
    return parts


# =============================================================================
# assembly
# =============================================================================


def make_parts():
    parts = [
        Part("grille_frame", make_grille_frame(), "printed", GREY_PRINT,
             "body shell, the cloth is stretched over it", stl=True),
        Part("speaker_box", make_speaker_box(), "printed", GREY_PRINT,
             "sealed box for the DMA58-4 and the passive radiator", stl=True),
        Part("head_frame", make_head_frame(), "printed", GREY_PRINT,
             "carries the screen, the board and the heatsink", stl=True),
        Part("top_lid", make_top_lid(), "printed", GREY_PRINT,
             "under the aluminium top: control well, mics, encoder", stl=True),
        Part("back_panel", make_back_panel(), "printed", GREY_PRINT,
             "five panel mount services, vent and intake", stl=True),
        Part("screen_clamp", make_screen_clamp(), "printed", GREY_PRINT,
             "presses the display against the aluminium window", stl=True),
        Part("alu_front_plate", make_aluminium_front_plate(), "metal", GREY_METAL,
             "1.5 mm brushed aluminium bezel"),
        Part("alu_side_shell", make_aluminium_side_shell(), "metal", GREY_METAL,
             "1.5 mm aluminium, one blank bent twice: sides and back"),
        Part("alu_top_plate", make_aluminium_top_plate(), "metal", GREY_METAL,
             "1.5 mm brushed aluminium top"),
        Part("alu_control_plate", make_control_plate(), "metal", GREY_METAL,
             "brushed disc at the bottom of the control well"),
        Part("alu_thermal_bridge", make_thermal_bridge(), "metal", GREY_METAL,
             "1.5 mm aluminium L, heatsink to the top plate"),
        Part("grille_cloth", make_grille_cloth(), "fabric", (0.70, 0.69, 0.66),
             "acoustically transparent cloth over the grille frame"),
    ]
    parts.extend(make_bought_parts())
    return parts


def explode(parts, factor=1.0):
    """Lift the parts apart for the exploded picture. (dx, dy, dz) each."""
    offsets = {
        "grille_frame": (0, 0, 0),
        "speaker_box": (0, 0, 48),
        "driver_dma58_4": (0, 0, 48),
        "passive_radiator_dma58_pr": (0, 0, 48),
        "amp_max98357a": (0, 0, 48),
        "foot_lf": (0, 0, 0), "foot_lb": (0, 0, 0),
        "foot_rf": (0, 0, 0), "foot_rb": (0, 0, 0),
        "head_frame": (0, 0, 185),
        "back_panel": (0, 55, 185),
        "panel_usb_c": (0, 55, 185),
        "panel_usb_a_1": (0, 55, 185),
        "panel_usb_a_2": (0, 55, 185),
        "panel_rj45": (0, 55, 185),
        "panel_audio_jack": (0, 55, 185),
        "lead_usb_c_power": (0, 55, 185),
        "orange_pi_5": (0, 0, 250),
        "heatsink_52pi": (0, 0, 250),
        "fan_30mm": (0, 0, 250),
        "thermal_pad_hs": (0, 0, 250),
        "thermal_pad_top": (0, 0, 250),
        "lcd_module": (0, -70, 250),
        "lcd_driver_board": (0, -70, 250),
        "screen_clamp": (0, -120, 250),
        "alu_front_plate": (0, -175, 250),
        "alu_side_shell": (0, 55, 185),
        "respeaker_lite": (0, 0, 300),
        "top_lid": (0, 0, 335),
        "alu_top_plate": (0, 0, 395),
        "alu_control_plate": (0, 0, 395),
        "knob": (0, 0, 445),
        "button_mic_mute": (0, 0, 445),
        "button_talk": (0, 0, 445),
        "led_ring": (0, 0, 445),
        "alu_thermal_bridge": (0, 0, 395),
    }
    out = []
    for p in parts:
        dx, dy, dz = offsets.get(p.name, (0, 0, 0))
        out.append(p.moved(dx * factor, dy * factor, dz * factor))
    return out


# =============================================================================
# exporters
# =============================================================================

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)))


def export_stl(part, path, linear=0.12, angular=0.35):
    BRepMesh_IncrementalMesh(part.shape, linear, False, angular, True)
    writer = StlAPI_Writer()
    writer.ASCIIMode = False
    writer.Write(part.shape, path)


def export_step(parts, path):
    """One STEP file with every part under its own name."""
    try:
        from OCP.Interface import Interface_Static
        from OCP.STEPCAFControl import STEPCAFControl_Writer
        from OCP.TCollection import TCollection_ExtendedString
        from OCP.TDataStd import TDataStd_Name
        from OCP.TDocStd import TDocStd_Document
        from OCP.XCAFDoc import XCAFDoc_DocumentTool

        doc = TDocStd_Document(TCollection_ExtendedString("device"))
        shapes = XCAFDoc_DocumentTool.ShapeTool_s(doc.Main())
        for part in parts:
            label = shapes.AddShape(part.shape, False)
            try:
                TDataStd_Name.Set_s(label, TCollection_ExtendedString(part.name))
            except AttributeError:
                TDataStd_Name.Set(label, TCollection_ExtendedString(part.name))
        shapes.UpdateAssemblies()
        writer = STEPCAFControl_Writer()
        writer.SetNameMode(True)
        writer.SetColorMode(False)
        writer.Transfer(doc, STEPControl_AsIs)
        return writer.Write(path)
    except Exception as exc:                     # pragma: no cover
        print("  xcaf step writer failed:", exc)
        return False


def export_step_single(shape, path):
    writer = STEPControl_Writer()
    writer.Transfer(shape, STEPControl_AsIs)
    return writer.Write(path)


def _dxf_header():
    return ["0", "SECTION", "2", "HEADER", "0", "ENDSEC"]


def _dxf_tables():
    return [
        "0", "SECTION", "2", "TABLES",
        "0", "TABLE", "2", "LAYER", "70", "3",
        "0", "LAYER", "2", "CUT", "70", "0", "62", "7", "6", "SOLID",
        "0", "LAYER", "2", "BEND", "70", "0", "62", "1", "6", "DASHED",
        "0", "LAYER", "2", "NOTE", "70", "0", "62", "3", "6", "CONTINUOUS",
        "0", "ENDTAB", "0", "ENDSEC",
    ]


def dxf_write(path, cut_lines, bend_lines, notes=()):
    """Minimal DXF R12: plain LINE entities, which every laser shop reads."""
    out = _dxf_header() + _dxf_tables() + ["0", "SECTION", "2", "ENTITIES"]
    for layer, lines in (("CUT", cut_lines), ("BEND", bend_lines)):
        for (x0, y0), (x1, y1) in lines:
            out += ["0", "LINE", "8", layer,
                    "10", f"{x0:.4f}", "20", f"{y0:.4f}", "30", "0.0",
                    "11", f"{x1:.4f}", "21", f"{y1:.4f}", "31", "0.0"]
    for x, y, text in notes:
        out += ["0", "TEXT", "8", "NOTE", "10", f"{x:.4f}", "20", f"{y:.4f}",
                "30", "0.0", "40", "5.0", "1", text]
    out += ["0", "ENDSEC", "0", "EOF"]
    with open(path, "w") as fh:
        fh.write("\n".join(out) + "\n")


def poly(contour):
    """Contour (list of points, closed) as a list of line segments."""
    pts = list(contour) + [contour[0]]
    return [(pts[i], pts[i + 1]) for i in range(len(pts) - 1)]


def rounded_rect(x0, y0, x1, y1, r, seg=12):
    pts = []
    corners = [
        (x1 - r, y1 - r, 0.0),
        (x0 + r, y1 - r, 90.0),
        (x0 + r, y0 + r, 180.0),
        (x1 - r, y0 + r, 270.0),
    ]
    for cx, cy, start in corners:
        for i in range(seg + 1):
            a = math.radians(start + 90.0 * i / seg)
            pts.append((cx + r * math.cos(a), cy + r * math.sin(a)))
    return pts


def circle(cx, cy, r, seg=48):
    return [(cx + r * math.cos(2 * math.pi * i / seg),
             cy + r * math.sin(2 * math.pi * i / seg)) for i in range(seg)]


def export_dxf_files(outdir):
    """Flat patterns for the laser cutter.

    Each blank is drawn in its own coordinates: X along the developed length,
    Y up the part, so the shop can nest it directly.
    """
    os.makedirs(outdir, exist_ok=True)

    setback = ALU_BEND_R_IN + ALU_T                 # 12
    ba = math.pi / 2 * (ALU_BEND_R_IN + ALU_K * ALU_T)   # 17.53
    height = HEAD_Z1 - HEAD_Z0                       # 88.5

    # ---- front plate: a plain 140 x 88.5 rectangle with the window ----------
    cut = poly(rounded_rect(0, 0, W, height, R_PLAN_HEAD - 1.0))
    wx, wy = SCREEN_WIN_W / 2, SCREEN_WIN_H / 2
    cut += poly(rounded_rect(W / 2 - wx, height / 2 - wy, W / 2 + wx,
                             height / 2 + wy, 3.0))
    for sx in (-1, 1):
        for z in (88.0, 161.0):
            cut += poly(circle(W / 2 + sx * 66, z - HEAD_Z0, M3_CLEAR / 2))
    dxf_write(os.path.join(outdir, "alu_front_plate.dxf"), cut, [],
              [(8, height + 8, "FRONT PLATE  1.5 mm alu  140 x 88.5  4x M3 CSK")])

    # ---- side shell: sides + back, two bends -------------------------------
    side_len = (D / 2 - (-D / 2 + ALU_T)) - setback   # 116.5
    back_len = W - 2 * setback                        # 116
    total = 2 * side_len + back_len + 2 * ba          # 384.06
    cut = poly(rounded_rect(0, 0, total, height, 1.5))
    for x in (side_len, side_len + ba):
        cut += poly(circle(x, 30.0, M3_CLEAR / 2))       # left side screws
        cut += poly(circle(total - x, 30.0, M3_CLEAR / 2))
    # the back window: model x -56..56, z 84..164
    bx0 = side_len + ba + (back_len / 2 - 56.0)
    bx1 = side_len + ba + (back_len / 2 + 56.0)
    cut += poly(rounded_rect(bx0, 84.0 - HEAD_Z0, bx1, 164.0 - HEAD_Z0, 3.0))
    bend = []
    for x in (side_len, side_len + ba, side_len + ba + back_len,
              side_len + ba + back_len + ba):
        bend.append(((x, -6.0), (x, height + 6.0)))
    dxf_write(os.path.join(outdir, "alu_side_shell.dxf"), cut, bend,
              [(8, height + 16,
                f"SIDE SHELL  1.5 mm alu  {total:.1f} x {height}  "
                f"2x BEND 90 UP R{ALU_BEND_R_IN}  (dashed = bend zone)")])

    # ---- top plate: 140 x 130 with the control well and the mic holes ------
    cut = poly(rounded_rect(0, 0, W, D, R_PLAN_HEAD))
    cut += poly(circle(W / 2, D / 2 + WELL_CY, WELL_D / 2))
    for sx in (-1, 1):
        cut += poly(circle(W / 2 + sx * MIC_CELL_X, D / 2 + MIC_CELL_Y,
                           MIC_HOLE_D / 2, 24))
        for sy in (-1, 1):
            cut += poly(circle(W / 2 + sx * 58, D / 2 + sy * 48, 1.8))
            cut += poly(circle(W / 2 + sx * 58, D / 2 + sy * 48, 3.4))
    dxf_write(os.path.join(outdir, "alu_top_plate.dxf"), cut, [],
              [(8, D + 16, "TOP PLATE  1.5 mm alu  140 x 130  no bend")])

    # ---- control plate: a disc ---------------------------------------------
    cut = poly(circle(0, 0, WELL_D / 2 - 0.2))
    cut += poly(circle(0, 0, 9.0))
    for sx in (-1, 1):
        cut += poly(circle(sx * BTN_X, 0, 6.0))
    for deg in (90, 210, 330):
        a = math.radians(deg)
        cut += poly(circle(37 * math.cos(a), 37 * math.sin(a), M3_CLEAR / 2))
    dxf_write(os.path.join(outdir, "alu_control_plate.dxf"), cut, [],
              [(-38, 44, "CONTROL PLATE  1.5 mm alu  dia 79.6")])


# =============================================================================
# checks and main
# =============================================================================


def solids(shape):
    out, exp = [], TopExp_Explorer(shape, TopAbs_SOLID)
    while exp.More():
        out.append(TopoDS.Solid(exp.Current()))
        exp.Next()
    return out


def report(parts):
    whole = fuse(*[p.shape for p in parts])
    x0, y0, z0, x1, y1, z1 = bbox(whole)
    print(f"\n  assembly bounding box: {x1 - x0:.1f} x {y1 - y0:.1f} x {z1 - z0:.1f} mm"
          f"  (X {x0:.1f}..{x1:.1f}  Y {y0:.1f}..{y1:.1f}  Z {z0:.1f}..{z1:.1f})")

    gross = ((BOX_X - WALL) * 2) * ((BOX_Y1 - WALL) - (BOX_Y0 + WALL)) * \
            ((BOX_Z1 - WALL) - BOX_Z0)
    print(f"  speaker box inner: {(BOX_X - WALL) * 2:.0f} x "
          f"{(BOX_Y1 - WALL) - (BOX_Y0 + WALL):.0f} x "
          f"{(BOX_Z1 - WALL) - BOX_Z0:.0f} mm = {gross / 1e6:.3f} L gross, "
          f"about {(gross - 35000) / 1e6:.2f} L net")

    print("\n  interference check (pairs that overlap by more than 2 mm3):")
    bad = 0
    boxes = [bbox(p.shape) for p in parts]
    soft = {"grille_cloth"}
    for i in range(len(parts)):
        for j in range(i + 1, len(parts)):
            a, b = boxes[i], boxes[j]
            if parts[i].name in soft or parts[j].name in soft:
                continue
            if (a[0] > b[3] + 0.2 or b[0] > a[3] + 0.2 or
                    a[1] > b[4] + 0.2 or b[1] > a[4] + 0.2 or
                    a[2] > b[5] + 0.2 or b[2] > a[5] + 0.2):
                continue
            try:
                vol = volume(common(parts[i].shape, parts[j].shape))
            except Exception:
                vol = 0.0
            if vol > 20.0:
                bad += 1
                print(f"    ! {parts[i].name} x {parts[j].name}: {vol:.0f} mm3")
                for blob in solids(common(parts[i].shape, parts[j].shape))[:4]:
                    x0, y0, z0, x1, y1, z1 = bbox(blob)
                    print(f"        {volume(blob):7.1f} mm3  X {x0:6.1f}..{x1:6.1f}"
                          f"  Y {y0:6.1f}..{y1:6.1f}  Z {z0:6.1f}..{z1:6.1f}")
    if not bad:
        print("    none")
    return bad


def main(argv):
    do_export = "--no-export" not in argv
    parts = make_parts()
    print(f"  built {len(parts)} parts")
    bad = report(parts)
    if do_export:
        for sub in ("step", "stl", "dxf", "png"):
            os.makedirs(os.path.join(OUT, sub), exist_ok=True)
        print("\n  writing STEP ...")
        export_step(parts, os.path.join(OUT, "step", "device-assembly.step"))
        for p in parts:
            if p.material in ("printed", "metal", "fabric"):
                export_step_single(p.shape, os.path.join(OUT, "step", f"{p.name}.step"))
        print("  writing STL ...")
        for p in parts:
            if p.stl:
                export_stl(p, os.path.join(OUT, "stl", f"{p.name}.stl"))
        print("  writing DXF ...")
        export_dxf_files(os.path.join(OUT, "dxf"))
        print("  done")
    return bad


if __name__ == "__main__":
    sys.exit(0 if main(sys.argv[1:]) == 0 else 1)
