"""Real OCP packaging model for the BOM-v2 recommended desk device.

Millimetres; X right, Y rear, Z up. Bought parts are documented conservative
keepout solids, except the display imported from the manufacturer's STEP.
Run through the shared Mac lock; see README.md for dimensions and build gates.
"""
from __future__ import annotations

import itertools
import json
import math
import os
from dataclasses import dataclass
from functools import lru_cache
from pathlib import Path
import sys

import numpy as np
from OCP.BRep import BRep_Builder
from OCP.BRepAlgoAPI import BRepAlgoAPI_Common, BRepAlgoAPI_Cut, BRepAlgoAPI_Fuse
from OCP.BRepBndLib import BRepBndLib
from OCP.BRepBuilderAPI import (BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace,
                               BRepBuilderAPI_MakeWire, BRepBuilderAPI_MakeVertex, BRepBuilderAPI_Transform)
from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.BRepExtrema import BRepExtrema_DistShapeShape
from OCP.BRepGProp import BRepGProp
from OCP.BRepMesh import BRepMesh_IncrementalMesh
from OCP.BRepOffsetAPI import BRepOffsetAPI_MakePipe
from OCP.BRepPrimAPI import BRepPrimAPI_MakeBox, BRepPrimAPI_MakeCylinder
from OCP.GC import GC_MakeArcOfCircle
from OCP.GProp import GProp_GProps
from OCP.Bnd import Bnd_Box
from OCP.STEPControl import STEPControl_Reader, STEPControl_Writer, STEPControl_AsIs
from OCP.StlAPI import StlAPI_Writer
from OCP.TopoDS import TopoDS_Compound
from OCP.collections import List_TopoDS_Shape
from OCP.gp import gp_Ax2, gp_Circ, gp_Dir, gp_Pnt, gp_Trsf, gp_Vec

OUT = Path(__file__).resolve().parent
BOARD = os.environ.get("BOARD", "pi4b")
if BOARD not in ("pi4b", "opi5"):
    raise ValueError("BOARD must be pi4b or opi5")
# +14 width: two 66 mm FR7 frames, individual walls and grille clearance.
# +20 depth: full USB plug bodies, bend space, and a rear radio/antenna bay.
W, D, H_BODY, H = 154.0, 150.0, 80.0, 170.0
ALU_T, WALL, FABRIC_T = 1.5, 2.5, 0.8
SCREEN_W, SCREEN_H, SCREEN_PANEL_T = 126.9, 70.7, 5.15
SCREEN_ACTIVE_W, SCREEN_ACTIVE_H, SCREEN_Z = 110.4, 62.1, 125.0
SCREEN_REFERENCE = OUT / "reference/waveshare-28919.stp"
# Original STEP XYZ -> device (Y, -Z-72, X+125); measured in the kernel.
SCREEN_HDMI = (-49.113, -70.0, 131.0)
SCREEN_USB = (-40.41, -70.0, 105.0)
BOARD_W, BOARD_H = (85.0, 56.0) if BOARD == "pi4b" else (100.0, 62.0)
BOARD_Y, BOARD_Z, BOARD_T = (-34.0 if BOARD=="pi4b" else -18.5), 88.0, 1.6
BOARD_SHIFT = BOARD_Y + 34.0
HUB_X = 0.0 if BOARD=="pi4b" else -7.0
HDMI_ROUTE_Y = -5.0 if BOARD=="pi4b" else 26.0
DAC_Y = 10.0 if BOARD=="pi4b" else 34.0
MIC_ROUTE_Z = 145.0 if BOARD=="pi4b" else 147.0
SCREEN_ROUTE_Z = 105.0 if BOARD=="pi4b" else 106.0
BOARD_HOLES = ([(x - 42.5, z + BOARD_Z) for x in (3.5, 61.5) for z in (3.5, 52.5)]
               if BOARD == "pi4b" else [(x, z) for x in (-46.5, 46.5) for z in (91.5, 146.5)])
# MEASURE: Orange Pi hole pitch/connector positions and cooler selected by owner.
SPK_FRAME, SPK_CUTOUT, SPK_DEPTH = 66.0, 61.0, 28.0
SPK_CENTRES, SPK_Z = (-35.625, 35.625), 40.0
SPK_PITCH = 74.0 / math.sqrt(2)  # official FR7 drawing: holes on diameter 74
BOX_X, BOX_Y0, BOX_Y1, BOX_Z0, BOX_Z1 = 70.0, -59.0, 16.0, 6.2, 74.0
BAFFLE_T, DIVIDER_T = 4.0, 2.5
AMP_W, AMP_H, AMP_T = 28.1, 24.0, 10.4
AMP_X, AMP_Y, AMP_Z = 55.0, 23.0, 35.0
RF_W, RF_H, RF_T = 85.0, 63.0, 20.0
RF_Y, RF_Z = 42.0, 8.0
MIC_W, MIC_D, MIC_T, MIC_Z, MIC_Y = 86.0, 35.0, 9.4, 154.0, 23.0
MIC_X = 33.0  # MEASURE: mic port centres; no drawing establishes this pitch.
# MEASURE: RP-SMA positions, radome and hinge; conservative external keepout.
ANTENNA_X, ANTENNA_Y, ANTENNA_Z = (-30.0, 30.0), 86.0, 20.0
ANTENNA_H, ANTENNA_R = 140.0, 5.0
WELL_CY, WELL_D, KNOB_D, BTN_X = -28.0, 76.0, 38.0, 29.0
CABLE_CLEARANCE = 0.7
PRINT = (0.72, 0.73, 0.72)
METAL = (0.84, 0.85, 0.87)
DARK = (0.13, 0.14, 0.16)
GREEN = (0.20, 0.45, 0.30)


def box(x0, x1, y0, y1, z0, z1):
    return BRepPrimAPI_MakeBox(gp_Pnt(min(x0, x1), min(y0, y1), min(z0, z1)),
                               abs(x1-x0), abs(y1-y0), abs(z1-z0)).Shape()


def cyl(cx, cy, z0, z1, r):
    return BRepPrimAPI_MakeCylinder(gp_Ax2(gp_Pnt(cx, cy, z0), gp_Dir(0, 0, 1)), r, z1-z0).Shape()


def cyl_y(cx, y0, y1, cz, r):
    return BRepPrimAPI_MakeCylinder(gp_Ax2(gp_Pnt(cx, y0, cz), gp_Dir(0, 1, 0)), r, y1-y0).Shape()


def compound(shapes):
    result, builder = TopoDS_Compound(), BRep_Builder()
    builder.MakeCompound(result)
    for shape in shapes:
        builder.Add(result, shape)
    return result


def boolean(cls, shape, tools):
    if not tools:
        return shape
    args, operands = List_TopoDS_Shape(), List_TopoDS_Shape()
    args.Append(shape)
    for tool in tools:
        operands.Append(tool)
    op = cls()
    op.SetArguments(args)
    op.SetTools(operands)
    op.SetNonDestructive(True)
    op.Build()
    if not op.IsDone():
        raise RuntimeError(f"{cls.__name__} failed")
    return op.Shape()


def cut(shape, *tools):
    return boolean(BRepAlgoAPI_Cut, shape, tools)


def fuse(*shapes):
    return boolean(BRepAlgoAPI_Fuse, shapes[0], shapes[1:])


def common(a, b):
    return boolean(BRepAlgoAPI_Common, a, [b])


def bbox(shape):
    bounds = Bnd_Box()
    BRepBndLib.AddOptimal_s(shape, bounds, False, False)
    lo, hi = bounds.CornerMin(), bounds.CornerMax()
    return (lo.X(), lo.Y(), lo.Z(), hi.X(), hi.Y(), hi.Z())


def volume(shape):
    props = GProp_GProps()
    BRepGProp.VolumeProperties_s(shape, props)
    return abs(props.Mass())


def distance(a, b):
    op = BRepExtrema_DistShapeShape(a, b)
    op.Perform()
    if not op.IsDone():
        raise RuntimeError("distance check failed")
    return op.Value()


def rounded_rect(x0, y0, x1, y1, r, seg=12):
    return [(cx+r*math.cos(math.radians(a+90*i/seg)),
             cy+r*math.sin(math.radians(a+90*i/seg)))
            for cx, cy, a in ((x1-r,y1-r,0),(x0+r,y1-r,90),
                              (x0+r,y0+r,180),(x1-r,y0+r,270))
            for i in range(seg+1)]


def rbox(x0, x1, y0, y1, z0, z1, r):
    # Exact union of rectangles and cylinders, not faceted display geometry.
    return fuse(box(x0+r,x1-r,y0,y1,z0,z1), box(x0,x1,y0+r,y1-r,z0,z1),
                *[cyl(x,y,z0,z1,r) for x in (x0+r,x1-r) for y in (y0+r,y1-r)])


@dataclass
class Part:
    name: str
    shape: object
    material: str = "printed"
    colour: tuple = PRINT
    note: str = ""
    stl: bool = False

    def moved(self, dx=0, dy=0, dz=0):
        trsf = gp_Trsf()
        trsf.SetTranslation(gp_Vec(dx, dy, dz))
        return Part(self.name, BRepBuilderAPI_Transform(self.shape,trsf,True).Shape(),
                    self.material,self.colour,self.note,self.stl)


@dataclass(frozen=True)
class Cable:
    name: str
    points: tuple
    diameter: float
    bend: float
    colour: tuple
    label: str

    def length(self):
        pts = [np.asarray(p,dtype=float) for p in self.points]
        length = sum(np.linalg.norm(b-a) for a,b in zip(pts,pts[1:]))
        for a,b,c in zip(pts,pts[1:],pts[2:]):
            u,v = (b-a)/np.linalg.norm(b-a),(c-b)/np.linalg.norm(c-b)
            angle = math.acos(float(np.clip(np.dot(u,v),-1,1)))
            length += self.bend*(angle-2*math.tan(angle/2))
        return round(float(length),2)


def swept_route(points, diameter, bend):
    """Circular sweep with tangent circular bends, never a sharp polyline."""
    if bend <= diameter/2:
        raise ValueError("bend radius must exceed swept tube radius, including channel clearance")
    pts = [np.asarray(p, dtype=float) for p in points]
    wire = BRepBuilderAPI_MakeWire()
    start = pts[0]
    for i in range(1, len(pts)-1):
        a, b, c = pts[i-1:i+2]
        u, v = (b-a)/np.linalg.norm(b-a), (c-b)/np.linalg.norm(c-b)
        angle = math.acos(float(np.clip(np.dot(u,v),-1,1)))
        if angle < 1e-6:
            continue
        if abs(angle-math.pi) < 1e-6:
            raise ValueError("route cannot reverse on itself")
        trim = bend*math.tan(angle/2)
        entry, exit = b-u*trim, b+v*trim
        if np.dot(entry-start,u) < -1e-5 or np.linalg.norm(c-b) < trim:
            raise ValueError(f"bend {bend} does not fit {points} at {i}")
        if np.linalg.norm(entry-start) > 1e-5:
            wire.Add(BRepBuilderAPI_MakeEdge(gp_Pnt(*start),gp_Pnt(*entry)).Edge())
        bisector = (v-u)/np.linalg.norm(v-u)
        centre = b + bisector*bend/math.sin((math.pi-angle)/2)
        radial = (entry-centre)+(exit-centre)
        mid = centre + radial/np.linalg.norm(radial)*bend
        arc = GC_MakeArcOfCircle(gp_Pnt(*entry),gp_Pnt(*mid),gp_Pnt(*exit)).Value()
        wire.Add(BRepBuilderAPI_MakeEdge(arc).Edge())
        start = exit
    if np.linalg.norm(pts[-1]-start) > 1e-5:
        wire.Add(BRepBuilderAPI_MakeEdge(gp_Pnt(*start),gp_Pnt(*pts[-1])).Edge())
    axis = gp_Dir(*(pts[1]-pts[0]))
    ring = BRepBuilderAPI_MakeWire(BRepBuilderAPI_MakeEdge(
        gp_Circ(gp_Ax2(gp_Pnt(*pts[0]),axis),diameter/2)).Edge()).Wire()
    pipe = BRepOffsetAPI_MakePipe(wire.Wire(),BRepBuilderAPI_MakeFace(ring).Face())
    pipe.Build()
    if not pipe.IsDone():
        raise RuntimeError("cable sweep failed")
    return pipe.Shape()


@lru_cache(maxsize=1)
def cable_specs():
    # MEASURE: all connector/elbow envelopes and cable minimum bend radii.
    # Paths are installed lengths, NOT a claim that 500 mm stock leads vanish.
    # Long stock leads must be replaced with measured short data-capable leads.
    return (
        Cable("hdmi", ((-62,-61.5,131),(-62,HDMI_ROUTE_Y,131),(-62,HDMI_ROUTE_Y,86),
                        (-20,HDMI_ROUTE_Y,86),(-20,-20+BOARD_SHIFT,86)),4.5,10,(0.92,0.50,0.10),"HDMI: SBC to LCD"),
        Cable("screen_usb", ((-48,-61,105),(-48,-50,105),(-56,-50,SCREEN_ROUTE_Z),(-56,60,SCREEN_ROUTE_Z),
                              (-56,60,94),(-28+HUB_X,60,94),(-28+HUB_X,55,94)),3.5,4,(0.12,0.60,0.95),"USB: hub to screen"),
        Cable("respeaker_usb", ((HUB_X,55,94),(HUB_X,61,94),(12+HUB_X,61,94),(12+HUB_X,61,MIC_ROUTE_Z),
                                 (48,61,MIC_ROUTE_Z),(48,6,MIC_ROUTE_Z),(20,6,MIC_ROUTE_Z),(20,16,MIC_ROUTE_Z)),3.5,4,(0.10,0.75,0.67),"USB: hub to ReSpeaker XMOS"),
        Cable("radio_usb", ((28+HUB_X,55,94),(28+HUB_X,65,94),(57,65,94),(57,54,94),
                             (57,54,25),(42.5,54,25)),5.0,5,(0.55,0.35,0.90),"USB3: hub to ALFA"),
        Cable("dac_usb", (((-57.5,10,94),(-67,10,94),(-67,10,125),(-50,10,125)) if BOARD=="pi4b" else
                          ((-64.5,10,94),(-71,10,94),(-71,10,125),(-71,34,125),(-50,34,125))),
              3.5,5,(0.75,0.35,0.75),"USB: hub to stereo DAC"),
        Cable("hub_upstream", ((BOARD_W/2+10,-25+BOARD_SHIFT,100),(BOARD_W/2+10,-25+BOARD_SHIFT,133),
                                (BOARD_W/2+10,26,133),(55.5+HUB_X,26,115),
                                (55.5+HUB_X,10,115),(55.5+HUB_X,10,105)),5.0,5,(0.20,0.40,0.90),"USB3: SBC to MEGA4 upstream"),
        Cable("audio", (((-5,10,125),(65,10,125),(65,30,125),(65,30,59)) if BOARD=="pi4b" else
                        ((-5,34,125),(59,34,125),(59,47,125),(59,47,70),(59,30,70),(59,30,59))),
              3.0,3,(0.90,0.72,0.12),"TRS: USB DAC to MAX98306 L/R/GND"),
        Cable("speaker_l", ((43,33.4,42),(43,37,42),(26,37,42),(26,28,42),
                             (-35.625,28,42),(-35.625,-35,42)),3.6,3,(0.95,0.22,0.23),"L+/L-: isolated twisted speaker pair"),
        Cable("speaker_r", ((65,33.4,37),(65,38,37),(65,38,28),
                             (35.625,38,28),(35.625,-35,28)),3.6,3,(0.25,0.70,0.25),"R+/R-: isolated twisted speaker pair"),
        Cable("amp_in", ((58,63,16),(58,36,16),(67,36,16),(67,39,16)),2.0,2,(0.95,0.25,0.12),"5V amp inlet to 2A fuse"),
        Cable("amp_switch", ((69,43,23),(69,43,31),(69,59,31),(47,59,31),
                              (47,61,31)),2.0,2,(0.95,0.35,0.12),"2A fuse to amp-only switch"),
        Cable("amp_vdd", ((59,65,35),(72,65,35),(72,30,35),(69.05,30,35)),2.0,2,(0.95,0.20,0.10),"Switched 5V to MAX98306 VDD"),
        Cable("amp_return", ((58,63,20),(58,59,20),(58,59,26),(74.6,59,26),
                              (74.6,30,26),(74.6,30,42),(69.05,30,42)),2.0,2,(0.20,0.23,0.26),"Separate amp DC return, no speaker negative"),
        Cable("pi_power", ((-25,70,112),(-25,54,112),(-48,54,112),(-48,54,80.5),
                            (-48,-10+BOARD_SHIFT,80.5),(-34.8,-10+BOARD_SHIFT,80.5),
                            (-34.8,-20+BOARD_SHIFT,80.5)),4.0,5,(0.85,0.15,0.20),"PSU 1: SBC USB-C, no hub backfeed"),
        Cable("hub_power", (((0,70,112),(0,47,112),(-48,47,112),(-48,47,100.8),
                              (-48,-24,100.8),(-32,-24,100.8),(-32,-16,100.8)) if BOARD=="pi4b" else
                             ((0,70,112),(0,47,112),(-68,47,112),(-68,47,100.8),
                              (-68,20,100.8),(-39,20,100.8),(-39,-10,100.8))),
              4.0,4,(0.95,0.45,0.45),"PSU 2: MEGA4 USB-C only"),
        Cable("antenna_l", ((-30,62,20),(-30,81,20)),2.0,5,(0.25,0.30,0.35),"RP-SMA L: external antenna"),
        Cable("antenna_r", ((30,62,20),(30,81,20)),2.0,5,(0.40,0.45,0.50),"RP-SMA R: external antenna"),
        Cable("fan", (((7,-16,133),(13,-16,133),(13,-8,133),(-40,-8,133),
                        (-40,-8,142),(-40,-30,142)) if BOARD=="pi4b" else
                       ((7,6.2,133),(7,12,133),(-40,12,133),(-40,12,142),(-40,-14.5,142))),
              1.6,2,(0.50,0.60,0.10),"Cooling fan motor/control lead"),
    )


CABLE_TERMINALS = {
    "hdmi": ("lcd_hdmi_elbow","sbc_hdmi_elbow"),
    "screen_usb": ("lcd_usb_elbow","hub_downstream_plug_0"),
    "respeaker_usb": ("hub_downstream_plug_1","xmos_usb_elbow"),
    "radio_usb": ("hub_downstream_plug_2","alfa_awus036axml"),
    "dac_usb": ("hub_side_plug","usb_dac"),
    "hub_upstream": ("sbc_usb3_plug","hub_upstream_elbow"),
    "audio": ("usb_dac","max98306"),
    "speaker_l": ("max98306","fr7_l"), "speaker_r": ("max98306","fr7_r"),
    "amp_in": ("amp_dc_jack","fuse_2a_covered"),
    "amp_switch": ("fuse_2a_covered","amp_rocker"),
    "amp_vdd": ("amp_rocker","max98306"), "amp_return": ("amp_dc_jack","max98306"),
    "pi_power": (None,"sbc_power_elbow"), "hub_power": (None,"hub_power_elbow"),
    "antenna_l": ("alfa_awus036axml","antenna_l"),
    "antenna_r": ("alfa_awus036axml","antenna_r"),
    "fan": ("fan_shim" if BOARD=="pi4b" else "opi5_cooler","gpio_fan_terminal"),
}


@lru_cache(maxsize=1)
def cables():
    return tuple(Part("cable_"+c.name,swept_route(c.points,c.diameter,c.bend),
                      "cable",c.colour,c.label) for c in cable_specs())


@lru_cache(maxsize=1)
def cable_tools():
    return tuple(swept_route(c.points,c.diameter+2*CABLE_CLEARANCE,c.bend) for c in cable_specs())


def speaker_box():
    shells = []
    for x0,x1 in ((-BOX_X,-DIVIDER_T/2),(DIVIDER_T/2,BOX_X)):
        shell = cut(box(x0,x1,BOX_Y0,BOX_Y1,BOX_Z0,BOX_Z1-WALL),
                    box(x0+WALL,x1-WALL,BOX_Y0+BAFFLE_T,BOX_Y1-WALL,
                        BOX_Z0+WALL,BOX_Z1))
        centre = (x0+x1)/2
        holes = [cyl_y(centre,BOX_Y0-1,BOX_Y0+BAFFLE_T+1,SPK_Z,SPK_CUTOUT/2+0.3)]
        holes += [cyl_y(centre+sx*SPK_PITCH/2,BOX_Y0-1,BOX_Y0+BAFFLE_T+1,
                        SPK_Z+sz*SPK_PITCH/2,2.2) for sx in (-1,1) for sz in (-1,1)]
        shells.append(cut(shell,*holes))
    # Separate rear feedthrough per chamber; seal around wire with neutral-cure
    # silicone. Never join chamber airspaces through a common cable tunnel.
    return cut(compound(shells), *[cable_tools()[i] for i in (7,8)])


def speaker_lids():
    return compound([box(x0,x1,BOX_Y0,BOX_Y1,BOX_Z1-WALL,BOX_Z1)
                     for x0,x1 in ((-BOX_X,-DIVIDER_T/2),(DIVIDER_T/2,BOX_X))])


def grille_frame():
    hw, hd = W/2-FABRIC_T, D/2-FABRIC_T
    outer = rbox(-hw,hw,-hd,hd,0,H_BODY,15.2)
    shell = cut(outer,rbox(-hw+WALL,hw-WALL,-hd+WALL,hd-WALL,5.8,H_BODY+1,12.7))
    shell = cut(shell,box(-71,71,-80,-55,6.1,74.1),
                box(-60,60,50,80,7,73),box(-80,80,-45,45,12,68))
    # An explicit rear service plate supports three power/RF strain reliefs.
    rear = common(box(-70,70,70,72.5,6,74),outer)
    pads = [common(box(sx*65-9,sx*65+9,sy*55-6,sy*55+6,74,80),outer)
            for sx,sy in itertools.product((-1,1),repeat=2)]
    shell = fuse(shell,*pads)
    holes = [cyl_y(x,69,74,20,3.0) for x in ANTENNA_X]
    holes += [cyl_y(58,69,74,18,4.3),box(45,59,69,74,23,42)]
    holes += [cyl(sx*65,sy*55,73,81,2.1) for sx,sy in itertools.product((-1,1),repeat=2)]
    return cut(fuse(shell,rear),*holes,*cable_tools())


def head_frame():
    shell = cut(rbox(-75,75,-73.3,72.5,80,164.3,10),
                rbox(-72.5,72.5,-70.8,74,82.5,165,7.5),
                box(-64.25,64.25,-80,-63,88.85,161.15))
    # Mounting crossrails and real bored board/hub standoffs; located outside
    # purchased keepouts, not an amp-sized anonymous pad.
    rails = [box(-44,44,-43,-38,84,87),box(-44,44,33,38,84,87)]
    supports = []
    for sx,sy in itertools.product((-1,1),repeat=2):
        column = cut(cyl(sx*69,sy*50,82.5,164.5,4),cyl(sx*69,sy*50,156.5,165,2.1))
        supports.append(column)
    for sx in (-1,1):
        for z in (88,161):
            supports.append(cut(cyl_y(sx*70,-73.3,-63,z,3.5),cyl_y(sx*70,-74,-65,z,2.1)))
        for z in (102,158):
            x0,x1 = sorted((sx*55,sx*73))
            supports.append(cut(box(x0,x1,64,70,z-4,z+4),cyl_y(sx*59,63,71,z,2.1)))
    shell = cut(shell,*[cyl(sx*65,sy*55,79,84,1.7) for sx,sy in itertools.product((-1,1),repeat=2)])
    for x,z in BOARD_HOLES:
        supports.append(cut(cyl_y(x,-41,BOARD_Y-0.2,z,3),cyl_y(x,-42,BOARD_Y+1,z,1.4)))
        rails.append(box(x-3,x+3,-44,-41,82.5,z+3))
    for x in (-39,19):
        for y in (-12.5,36.5):
            supports.append(cut(cyl(x+HUB_X,y,82.5,88.8,3),cyl(x+HUB_X,y,81,90,1.4)))
    frame = common(fuse(shell,*rails,*supports),rbox(-75,75,-73.3,72.5,80,164.5,10))
    return cut(frame,*cable_tools(),
               box(-40.5,-29.1,-33.1+BOARD_SHIFT,-19.3+BOARD_SHIFT,77.8,88.7))


def screen_clamp():
    # Retention at the panel edges; the complete controller/connectors remain
    # outside this ring's empty centre.
    ring = cut(box(-65,65,-68.5,-66.0,87.5,162.5),
               box(-61,61,-69,-65,91.2,158.8))
    return cut(ring,*cable_tools(),box(-67.7,-48.4,-69.2,-60.8,123.3,138.7))


def top_lid():
    lid = rbox(-75,75,-73.3,72.5,164.5,168.3,10)
    holes = [cyl(0,WELL_CY,164,169,WELL_D/2+0.2)]
    holes += [cyl(sx*MIC_X,40.5,164,169,1.3) for sx in (-1,1)]
    holes += [cyl(sx*69,sy*50,164,169,1.7) for sx,sy in itertools.product((-1,1),repeat=2)]
    lid = cut(lid,*holes,*cable_tools())
    saddles = []
    for sx in (-1,1):
        for y in (27,50):
            x0,x1 = sorted((sx*44,sx*47))
            s0,s1 = sorted((sx*42,sx*47))
            saddles += [box(x0,x1,y,y+4,151.5,164.5),box(s0,s1,y,y+4,151.5,154)]
    return cut(fuse(lid,*saddles),*cable_tools())


def control_carrier():
    pocket = cut(box(-9,9,WELL_CY-9,WELL_CY+9,147,164),
                 box(-6.5,6.5,WELL_CY-6.5,WELL_CY+6.5,146,165))
    return pocket


def back_panel():
    panel = box(-69,69,70,72.5,83,163.8)
    holes = [box(x-6,x+6,69,74,108,116) for x in (-25,0)]
    holes += [cyl_y(sx*59,69,74,z,1.7) for sx in (-1,1) for z in (102,158)]
    # Cable strain relief slots, no imaginary unused RJ45/panel USB sockets.
    holes += [box(x,x+4,69,74,125,151) for x in range(-36,37,9)]
    holes += [box(x,x+4,69,74,86,99) for x in range(-45,46,9)]
    return cut(panel,*holes,*cable_tools())


def carrier():
    plate = box(39,72,16,18.5,30,63)
    # MEASURE: MAX98306 has no documented mounting pattern. Standoffs carry a
    # clamping saddle; do not drill assumed holes through the amp PCB.
    supports = [cyl_y(x,18.5,22.8,z,2.3) for x in (43,67) for z in (32,61)]
    clips = [box(39,40.7,18.5,26,34,60),box(69.3,71.3,18.5,26,34,60),
             box(40.7,69.3,22.8,26,34,35),box(40.7,69.3,22.8,26,59,60)]
    return cut(fuse(plate,*supports,*clips),*cable_tools())


def service_tray():
    # Cut a purchased 40x60 perfboard to 24x40; insulated standoffs/cover protect
    # fuse solder pins. The radio is retained by edge rails, not hidden screws.
    tray = box(46,71,33,66,6.2,9)
    tray = fuse(tray,*[cyl(x,y,9,12,2.8) for x in (48,68) for y in (36,62)])
    return cut(tray,*cable_tools())


def cable_clips():
    # Dedicated split combs. Channel bores use actual swept envelopes plus
    # 0.7 mm radial clearance, and mount into head/body floor rails.
    combs = [box(-67,-49,45,49,82.5,119),box(43,65,58,62,82.5,147),
             box(20,39,19,22,7,45)]
    return cut(compound(combs),*cable_tools(),cyl(-69,50,82,150,4.2))


def radio_cradle():
    return compound([box(x0,x1,40,64,6.2,8) for x0,x1 in ((-45,-41),(41,45))]+
                    [box(-45,-43,40,64,8,16),box(43,45,40,64,8,16)])


def display():
    reader = STEPControl_Reader()
    if reader.ReadFile(str(SCREEN_REFERENCE)) != 1:
        raise RuntimeError("manufacturer display STEP could not be read")
    reader.TransferRoots()
    trsf = gp_Trsf()
    trsf.SetValues(0,1,0,0, 0,0,-1,-72, 1,0,0,SCREEN_Z)
    return BRepBuilderAPI_Transform(reader.OneShape(),trsf,True).Shape()


def bought_parts():
    parts = [Part("lcd_module",display(),"glass",(0.10,0.12,0.15),"Waveshare 28919: source STEP, 720x1280 portrait, landscape mount")]
    pcb = box(-BOARD_W/2,BOARD_W/2,BOARD_Y,BOARD_Y+BOARD_T,BOARD_Z,BOARD_Z+BOARD_H)
    pcb = cut(pcb,*[cyl_y(x,BOARD_Y-1,BOARD_Y+3,z,1.4) for x,z in BOARD_HOLES])
    parts.append(Part(BOARD,pcb,"bought",GREEN,"SBC PCB with measured mounting bores; connectors are conservative keepouts"))
    # The envelope contains components and connector bodies, but stays clear
    # of the separate fan. MEASURE: port offsets and full Orange Pi cooler.
    ports = [box(BOARD_W/2-14,BOARD_W/2,BOARD_Y+1.7,BOARD_Y+17,94,111),
             box(BOARD_W/2-21,BOARD_W/2,BOARD_Y+1.7,BOARD_Y+17,117,139)]
    parts.append(Part("sbc_connectors",compound(ports),"bought",METAL))
    if BOARD == "pi4b":
        fan = box(-38,7,-22,-11,103.5,143.6)
        parts.append(Part("fan_shim",fan,"bought",DARK,"43.6x40.1 drawing +11 deep; MEASURE header height"))
    else:
        parts.append(Part("opi5_cooler",box(-34,28,-16.8,6.2,99,144),"bought",METAL,"MEASURE selected 62x45x23 cooler"))
    hub = box(-42.5+HUB_X,42.5+HUB_X,-16,40,89,98)
    parts.append(Part("mega4",hub,"bought",GREEN,"85x56x9 manufacturer envelope"))
    parts.append(Part("mega4_upstream_plug",box(42.5+HUB_X,49.5+HUB_X,3,17,90,97),"bought",METAL,"7 mm upstream projection"))
    parts.append(Part("gpio_fan_terminal",box(-41,-39,BOARD_Y+1.6,BOARD_Y+4,141,143),"bought",DARK,"MEASURE GPIO lead terminal"))
    parts.append(Part("respeaker_lite",box(-43,43,MIC_Y,MIC_Y+35,MIC_Z,MIC_Z+MIC_T),"bought",(0.25,0.31,0.45)))
    parts.append(Part("xmos_usb_elbow",box(14,26,16,23,143,154),"bought",DARK,"MEASURE ReSpeaker XMOS elbow"))
    # Full plug envelopes reserve insertion/moulding space, not just cable OD.
    for index,x in enumerate((-28,0,28)):
        parts.append(Part(f"hub_downstream_plug_{index}",box(x-6.8+HUB_X,x+6.8+HUB_X,40,55,91,97),"bought",DARK,"MEASURE USB-A moulding 15x13.6x6"))
    parts.append(Part("hub_side_plug",box(-57.5+HUB_X,-42.5+HUB_X,3.2,16.8,91,97),"bought",DARK,"MEASURE side USB-A moulding"))
    parts.append(Part("hub_upstream_elbow",box(49.5+HUB_X,61.5+HUB_X,3,17,90,105),"bought",DARK,"MEASURE right-angle USB3 female extension"))
    parts.append(Part("hub_power_elbow",box(-37+HUB_X,-27+HUB_X,-16,-10,98,103),"bought",DARK,"MEASURE low-profile hub USB-C power elbow"))
    parts += [
        Part("lcd_hdmi_elbow",box(-67,-49.113,-68.5,-61.5,124,138),"bought",DARK,"MEASURE full-size HDMI 90-degree plug"),
        Part("lcd_usb_elbow",box(-52,-40.41,-68,-61,101,109),"bought",DARK,"MEASURE screen USB-C elbow"),
        Part("sbc_hdmi_elbow",box(-24,-16,BOARD_Y+1.6,BOARD_Y+14,83,88),"bought",DARK,"MEASURE HDMI0 elbow; Pi centre X=-20 from official drawing"),
        Part("sbc_power_elbow",box(-39.8,-29.8,BOARD_Y+1.6,BOARD_Y+14,78.5,88),"bought",DARK,"MEASURE USB-C elbow; Pi centre X=-34.8 from official drawing"),
        Part("sbc_usb3_plug",box(BOARD_W/2,BOARD_W/2+15,BOARD_Y+2.2,BOARD_Y+15.8,94,100),"bought",DARK,"MEASURE USB3 plug; Pi USB3 centre Z=97 from drawing"),
    ]
    # Compress the BOM's 3 mm closed-cell gasket to a 2 mm design thickness.
    for name,cx in zip(("l","r"),SPK_CENTRES):
        gasket = cut(box(cx-33,cx+33,-61,-59,7,73),cyl_y(cx,-62,-58,SPK_Z,30.8))
        parts.append(Part("speaker_gasket_"+name,gasket,"bought",(0.32,0.34,0.33)))
        frame = cut(box(cx-33,cx+33,-63,-61,7,73),cyl_y(cx,-64,-60,SPK_Z,28))
        basket = cyl_y(cx,-61,-36,SPK_Z,30.4)
        basket = cut(basket,cyl_y(cx,-62,-40.8,SPK_Z,28))
        magnet = cyl_y(cx,-40.8,-35,SPK_Z,20)
        cone = cyl_y(cx,-62.6,-61.2,SPK_Z,28)
        parts.append(Part("fr7_"+name,fuse(frame,basket,magnet,cone),"bought",DARK,"VISATON FR7 / 4 ohm: 66 square, 28 deep, 61 cutout"))
    parts.extend([
        Part("max98306",box(AMP_X-AMP_W/2,AMP_X+AMP_W/2,AMP_Y,AMP_Y+AMP_T,AMP_Z,AMP_Z+AMP_H),"bought",GREEN),
        Part("alfa_awus036axml",box(-42.5,42.5,RF_Y,RF_Y+20,RF_Z,RF_Z+63),"bought",DARK),
        Part("usb_dac",box(-50,-5,DAC_Y-9,DAC_Y+9,119,131),"bought",DARK,"MEASURE LogiLink UA0072: reserved 45x18x12 envelope"),
        Part("amp_dc_jack",cyl_y(58,63,70,18,4),"bought",DARK,"MEASURE jack body/thread"),
        Part("amp_rocker",box(45,59,61,70,23,42),"bought",DARK,"MEASURE DC-rated switch cutout and body"),
        Part("fuse_perfboard",cut(box(44,71,34,66,12,13.6),box(43,45.7,39.3,64.7,11,15)),"bought",GREEN,"Notched BOM perfboard; copper wire, not pad chains, carries amp current"),
        Part("fuse_2a_covered",box(62,72,39,64,14,23),"bought",(0.80,0.72,0.50),"MEASURE 5x20 covered holder envelope 25x10x9"),
    ])
    for sx in ANTENNA_X:
        parts.append(Part("antenna_"+("l" if sx<0 else "r"),
                          cyl(sx,ANTENNA_Y,ANTENNA_Z,ANTENNA_Z+ANTENNA_H,ANTENNA_R),
                          "bought",DARK,"MEASURE supplied antenna/hinge; wholly outside aluminium"))
    parts.extend([
        Part("rotary_encoder",box(-6.25,6.25,WELL_CY-6.25,WELL_CY+6.25,148,163),"bought",METAL),
        Part("knob",cyl(0,WELL_CY,165.5,169.9,KNOB_D/2),"metal",METAL),
        Part("led_ring",cut(cyl(0,WELL_CY,165.5,165.9,21.4),cyl(0,WELL_CY,165.4,166,20.4)),"bought",(0.85,0.30,0.26)),
    ])
    for sx in (-1,1):
        parts.append(Part("button_mic_mute" if sx<0 else "button_talk",cyl(sx*BTN_X,WELL_CY,165.5,169.9,6.5),"metal",DARK))
    for x,y in itertools.product((-52,52),(-44,44)):
        parts.append(Part(f"foot_{x}_{y}",cyl(x,y,-2.5,0,5),"bought",DARK))
    return parts


def make_parts():
    front = cut(box(-W/2,W/2,-D/2,-D/2+ALU_T,80,168.5),
                box(-63.5,63.5,-76,-72,89.6,160.4),
                *[cyl_y(sx*70,-76,-72,z,1.7) for sx in (-1,1) for z in (88,161)])
    side = cut(rbox(-W/2,W/2,-D/2,D/2,80,168.5,12),
               rbox(-75.5,75.5,-76,73.5,79,170,10.5),
               box(-76,76,-80,-72.8,79,170),box(-63.2,63.2,69,80,82.8,164))
    top = cut(rbox(-W/2,W/2,-D/2,D/2,168.5,H,12),
              cyl(0,WELL_CY,168,171,WELL_D/2),
              *[cyl(sx*MIC_X,40.5,168,171,1.3) for sx in (-1,1)],
              *[cyl(sx*69,sy*50,168,171,1.7) for sx,sy in itertools.product((-1,1),repeat=2)])
    control = cut(cyl(0,WELL_CY,164,165.5,WELL_D/2-0.2),
                  box(-6.5,6.5,WELL_CY-6.5,WELL_CY+6.5,163,166),
                  *[cyl(sx*BTN_X,WELL_CY,163,166,6.6) for sx in (-1,1)])
    cloth = cut(rbox(-W/2,W/2,-D/2,D/2,0,79.5,16),
                rbox(-76.25,76.25,-74.25,74.25,-1,81,15.25),*cable_tools())
    printed = [("grille_frame",grille_frame()),("speaker_box",speaker_box()),
               ("speaker_lids",speaker_lids()),
               ("head_frame",head_frame()),("top_lid",top_lid()),("back_panel",back_panel()),
               ("control_carrier",control_carrier()),
               ("screen_clamp",screen_clamp()),("amp_carrier",carrier()),
               ("service_tray",service_tray()),("cable_clips",cable_clips()),("radio_cradle",radio_cradle())]
    parts = [Part(n,s,"printed",PRINT,stl=True) for n,s in printed]
    parts += [Part(n,s,"metal",METAL) for n,s in (("alu_front_plate",front),
              ("alu_side_shell",side),("alu_top_plate",top),("alu_control_plate",control))]
    parts += [Part("grille_cloth",cloth,"fabric",(0.70,0.69,0.66))]
    parts += bought_parts()
    parts += list(cables())
    return parts


def explode(parts, factor=1.0):
    result = []
    for p in parts:
        if p.material == "cable":
            continue
        z = bbox(p.shape)[2]
        dz = 0 if z<6 else (40 if z<80 else (180 if z<147 else 300))
        if p.name == "speaker_lids":
            dz = 100
        dy = -100 if p.name in ("alu_front_plate","lcd_module","screen_clamp") else 0
        result.append(p.moved(dy=dy*factor,dz=dz*factor))
    return result


def report(parts):
    """Fail closed on invalid solids, kernel errors and ANY positive overlap."""
    bad, intersections = 0, []
    boxes = [bbox(p.shape) for p in parts]
    by_name = {p.name:p for p in parts}
    for spec in cable_specs():
        for point,terminal in zip((spec.points[0],spec.points[-1]),CABLE_TERMINALS[spec.name]):
            if terminal is None:
                continue  # External PSU leads end at the rear strain relief.
            vertex = BRepBuilderAPI_MakeVertex(gp_Pnt(*point)).Vertex()
            gap = distance(vertex,by_name[terminal].shape)
            if gap > 1e-4:
                print(f"DISCONNECTED {spec.name} to {terminal}: {gap:.4f} mm",flush=True)
                bad += 1
    for p in parts:
        if not BRepCheck_Analyzer(p.shape).IsValid() or volume(p.shape)<1e-5:
            print("INVALID",p.name,flush=True)
            bad += 1
    # The source STEP contains component detail; its internal mating faces are
    # one purchased assembly. No pair of separate physical parts is exempt.
    for i,j in itertools.combinations(range(len(parts)),2):
        a,b = boxes[i],boxes[j]
        if any(a[k]>b[k+3]+0.001 or b[k]>a[k+3]+0.001 for k in range(3)):
            continue
        v = volume(common(parts[i].shape,parts[j].shape))
        if v>0.01:
            bad += 1
            intersections.append({"a":parts[i].name,"b":parts[j].name,"mm3":round(v,4)})
            print(f"INTERSECTION {parts[i].name} x {parts[j].name}: {v:.4f} mm3",flush=True)
    # Cable-to-obstacle and cable-to-cable distances: no blanket endpoint
    # exemptions. Endpoints touch faces, never penetrate another part.
    cable_indices = [i for i,p in enumerate(parts) if p.material=="cable"]
    near = []
    for i in cable_indices:
        for j,p in enumerate(parts):
            if j==i or (p.material=="cable" and j<i):
                continue
            a,b = boxes[i],boxes[j]
            lower = math.sqrt(sum(max(a[k]-b[k+3],b[k]-a[k+3],0)**2 for k in range(3)))
            if lower>CABLE_CLEARANCE:
                continue
            d = distance(parts[i].shape,p.shape)
            terminals = CABLE_TERMINALS[parts[i].name.removeprefix("cable_")]
            mating = p.name in terminals
            if d<CABLE_CLEARANCE-1e-4 and not (d<1e-4 and mating):
                near.append({"a":parts[i].name,"b":p.name,"mm":round(d,4)})
                print(f"LOW CLEARANCE {parts[i].name} x {p.name}: {d:.4f} mm",flush=True)
                bad += 1
    envelope = [min(b[k] for b in boxes) for k in range(3)]+[max(b[k+3] for b in boxes) for k in range(3)]
    selected = [("lcd_module",BOARD),("fr7_l","fr7_r"),("alfa_awus036axml","speaker_box"),
                ("alfa_awus036axml","max98306"),("antenna_l","alu_side_shell"),
                ("respeaker_lite","alu_top_plate"),("mega4","fan_shim" if BOARD=="pi4b" else "opi5_cooler")]
    fit = {a+" / "+b:round(distance(by_name[a].shape,by_name[b].shape),4) for a,b in selected}
    result = {"board":BOARD,"case_mm":[W,D,H],"assembly_bounds_mm":envelope,
              "parts":len(parts),"intersections":intersections,"low_cable_clearances":near,"fit_clearances_mm":fit,
              "radial_channel_clearance_mm":CABLE_CLEARANCE,"errors":bad,
              "cables":[{"name":c.name,"diameter_mm":c.diameter,"bend_radius_mm":c.bend,
                         "installed_length_mm":c.length(),"points_mm":c.points} for c in cable_specs()]}
    print(json.dumps({k:v for k,v in result.items() if k!="cables"},indent=2),flush=True)
    (OUT/f"clearances-{BOARD}.json").write_text(json.dumps(result,indent=2)+"\n")
    return bad


def export_step(parts, path):
    from OCP.STEPCAFControl import STEPCAFControl_Writer
    from OCP.TCollection import TCollection_ExtendedString
    from OCP.TDataStd import TDataStd_Name
    from OCP.TDocStd import TDocStd_Document
    from OCP.XCAFDoc import XCAFDoc_DocumentTool
    doc = TDocStd_Document(TCollection_ExtendedString("device"))
    shapes = XCAFDoc_DocumentTool.ShapeTool_s(doc.Main())
    for p in parts:
        label = shapes.AddShape(p.shape,False)
        TDataStd_Name.Set_s(label,TCollection_ExtendedString(p.name))
    shapes.UpdateAssemblies()
    writer = STEPCAFControl_Writer()
    writer.SetNameMode(True)
    writer.Transfer(doc,STEPControl_AsIs)
    if writer.Write(str(path)) != 1:
        raise RuntimeError("STEP assembly export failed")


def export_step_single(shape, path):
    writer = STEPControl_Writer()
    writer.Transfer(shape,STEPControl_AsIs)
    if writer.Write(str(path)) != 1:
        raise RuntimeError("STEP export failed")


def export_stl(part,path):
    BRepMesh_IncrementalMesh(part.shape,0.12,False,0.35,False)
    writer = StlAPI_Writer()
    writer.ASCIIMode = False
    if not writer.Write(part.shape,str(path)):
        raise RuntimeError("STL export failed")


def poly(points):
    return list(zip(points,points[1:]+points[:1]))


def circle(x,y,r,seg=64):
    return [(x+r*math.cos(2*math.pi*i/seg),y+r*math.sin(2*math.pi*i/seg)) for i in range(seg)]


def dxf_write(path, contours, bends=()):
    rows=["0","SECTION","2","HEADER","9","$INSUNITS","70","4","0","ENDSEC",
          "0","SECTION","2","ENTITIES"]
    for layer,lines in (("CUT",[line for pts in contours for line in poly(pts)]),("BEND",bends)):
        for (x,y),(u,v) in lines:
            rows += ["0","LINE","8",layer,"10",f"{x:.4f}","20",f"{y:.4f}","30","0",
                     "11",f"{u:.4f}","21",f"{v:.4f}","31","0"]
    path.write_text("\n".join(rows+["0","ENDSEC","0","EOF"])+"\n")


def export_dxf_files(outdir):
    # Cut contours agree with the BREP. No overlapping pilot/counterbore rings
    # in laser data; the control well uses its actual rectangular encoder hole.
    dxf_write(outdir/"alu_front_plate.dxf",[
        [(-W/2,80),(W/2,80),(W/2,168.5),(-W/2,168.5)],
        [(-63.5,89.6),(63.5,89.6),(63.5,160.4),(-63.5,160.4)],
        *[circle(sx*70,z,1.7) for sx in (-1,1) for z in (88,161)]])
    dxf_write(outdir/"alu_top_plate.dxf",[
        rounded_rect(-W/2,-D/2,W/2,D/2,12),circle(0,WELL_CY,WELL_D/2),
        *[circle(sx*MIC_X,40.5,1.3) for sx in (-1,1)],
        *[circle(sx*69,sy*50,1.7) for sx,sy in itertools.product((-1,1),repeat=2)]])
    dxf_write(outdir/"alu_control_plate.dxf",[
        circle(0,WELL_CY,WELL_D/2-0.2),
        [(-6.5,WELL_CY-6.5),(6.5,WELL_CY-6.5),(6.5,WELL_CY+6.5),(-6.5,WELL_CY+6.5)],
        *[circle(sx*BTN_X,WELL_CY,6.6) for sx in (-1,1)]])
    # Two 90-degree bends; developed neutral radius 10.5 + K*1.5.
    ba=math.pi/2*(10.5+0.44*1.5)
    side_len=D-ALU_T-12
    back_len=W-24
    total=2*side_len+back_len+2*ba
    mid=side_len+ba+back_len/2
    dxf_write(outdir/"alu_side_shell.dxf",[
        [(0,0),(total,0),(total,88.5),(0,88.5)],
        [(mid-63.2,2.8),(mid+63.2,2.8),(mid+63.2,84),(mid-63.2,84)]],
        [((x,0),(x,88.5)) for x in (side_len,side_len+ba,side_len+ba+back_len,side_len+2*ba+back_len)])


def main(argv):
    parts=make_parts()
    print(f"Built {len(parts)} real BREP parts ({BOARD})",flush=True)
    bad=report(parts)
    if bad:
        return 1  # Never refresh manufacturing files from a colliding model.
    if "--no-export" not in argv:
        for folder in ("step","stl","dxf","png"):
            (OUT/folder).mkdir(exist_ok=True)
        export_step(parts,OUT/"step/device-assembly.step")
        for p in parts:
            if p.material in ("printed","metal","fabric"):
                export_step_single(p.shape,OUT/f"step/{p.name}.step")
            if p.stl:
                export_stl(p,OUT/f"stl/{p.name}.stl")
        export_dxf_files(OUT/"dxf")
        print("STEP/STL/DXF export complete",flush=True)
    return 0


if __name__=="__main__":
    sys.exit(main(sys.argv[1:]))
