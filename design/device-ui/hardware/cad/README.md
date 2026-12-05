# 3D model: the desk device ("small BORK")

A 140 × 130 × 170 mm speaker with a 5" screen: a fabric mesh body at the
bottom, a brushed aluminium head that the mesh flows into with a rounded metal
shoulder, and the screen filling almost its whole front. Drawn from
`../img/concept4-front.jpg`, `../img/concept4-room.jpg` and `../3-concept.png`.

Everything in here is millimetres, in one origin: the centre of the bottom face,
X to the right, Y to the back, Z up. The device stands on Z = 0, its front face
is Y = −65, its back Y = +65.

```
 Z 170  +--------------------------+  top of the aluminium
        |        metal head        |  screen 121 x 77, flush with the face
 Z  80  +--------------------------+  shoulder: metal lip over the fabric
        |    fabric mesh body      |  grille cloth over the printed frame
 Z   0  +--------------------------+
```

## Files

```
device.py                 parametric model, every size at the top of the file
render.py                 the pictures (small software renderer, numpy + PIL)
step/device-assembly.step  the whole assembly, each part under its own name
step/<part>.step          one STEP per printed and metal part
stl/<part>.stl            the printed parts, for the slicer
dxf/alu_front_plate.dxf   1.5 mm alu, no bend
dxf/alu_side_shell.dxf    1.5 mm alu, two bends (dashed lines = bend zones)
dxf/alu_top_plate.dxf     1.5 mm alu, no bend
dxf/alu_control_plate.dxf 1.5 mm alu disc
png/01-front.png          front
png/02-three-quarter.png   three-quarter
png/03-exploded.png        exploded
png/04-cutaway.png         side cut-away with every part inside
png/05-back.png            back, with the services
png/06-top.png             top, with the controls
```

Regenerate everything with

```bash
/Volumes/Builds/claude-bot/cad-venv/bin/python device.py     # STEP, STL, DXF
/Volumes/Builds/claude-bot/cad-venv/bin/python render.py      # PNG
```

`python device.py --no-export` only builds and runs the checks.

### About the toolchain

The brief asks for build123d or CadQuery. Neither could be installed on this
machine: the shell has no network (the permission prompt for `pip` went
unanswered), so the model is written against **OCP**, the Open CASCADE Python
binding that build123d and CadQuery both wrap. The kernel is the same (real brep,
real STEP, real STL), only the API is lower level: boxes, booleans, fillets,
prisms and a DXF writer of my own. Porting a part function to build123d later is
mechanical — `box()` is `Box`, `cyl_y()` is `Cylinder(..., rotation=...)`,
`cut()` and `fuse()` are `-` and `+`.

The pictures are not a ray trace either: VTK cannot open a GL context from this
sandbox, so `render.py` rasterises the tessellated brep into a z-buffer with
numpy and downsamples with PIL. It is honest about the geometry, not pretty.

## The parts that go inside

| Part | Size used | Where |
|---|---|---|
| Orange Pi 5, 8 GB (RK3588S) | 100 × 62 mm, upright | right behind the screen, HDMI lead 10 mm |
| 52Pi heatsink + fan | 62 × 45 × 23 mm | on the back of the board |
| 5" HDMI touch LCD, 800×480 | 121 × 77 mm, 13 mm deep with the board | fills the head front |
| Seeed ReSpeaker Lite | 86 × 35 × 9.4 mm | under the top lid, mics up |
| Dayton Audio DMA58-4 | Ø 55.9 frame, Ø 49.8 cutout, 31.8 deep | front wall of the sealed box |
| Dayton DMA58-PR | same frame | back wall of the sealed box |
| MAX98357A class D | 25 × 20 mm | on a pad outside the sealed box |
| USB-C 5 V / 4 A | panel mount, 9.4 × 3.6 | back, lowest left |

### Top controls (chosen details)

- **Encoder:** Alps EC11-type, 12.5 mm body, 15 mm shaft, 6.35 mm D-shaft,
  20 detents, push switch. Turn = volume, press = play/pause. Its body hangs
  under the top lid in a printed pocket, the metal knob (Ø 38 × 4.4) sits in
  the top plate's well and is held by a grub screw through a flat on the shaft.
- **Buttons:** two 6 × 6 mm tactile switches on the PCB under the lid, with
  Ø 13 × 3.5 anodised caps in the lid's holes — **mic mute** (left, with the
  red light ring) and **action / talk** (right).
- **Light ring:** a Ø 42 light pipe ring around the knob foot, on the top
  plate, driven from the Orange Pi — mute state and volume position read from
  above, like the BORK's light disc.
- **Microphones:** the two ReSpeaker ports come up through Ø 2.4 holes in the
  lid and the top plate at X ± 33, 74 mm from the front, well away from the
  speaker and the fan.

### Rear services (chosen details)

Five panel-mount cut-outs, low on the back of the head, centre Z = 111:

| Service | Cut-out | Adapter inside |
|---|---|---|
| USB-C power in | 9.4 × 3.6 snap-in | panel-mount USB-C, 10.5 × 8 body |
| USB-A ×2 | 13.4 × 6.0 snap-in | panel-mount USB-A |
| Gigabit Ethernet | 24 × 19 D-shape | Neutrik NE8FDX-P6 style |
| 3.5 mm audio out | Ø 6.2 | M8 threaded bush + jack |

They are wired to the Orange Pi with short leads inside the back of the head;
the Ethernet sits 95 mm from the board's RJ45, so a 150 mm lead is enough. The
board's own USB-C power port is 60 mm from the panel adapter.

Between them, the **exhaust grille** (9 slots, Z 126–156) sits right behind the
30 mm fan, and **14 intake slots** are low on the back (Z 82–96) so cool air
comes in under the board and leaves through the heatsink. The head frame also
has three slots on each side, low, so the intake does not have to go through
the fan only.

## The speaker box, and the alignment

The box is inside the fabric body, opening downwards onto the body floor, so it
prints in one piece with no internal support:

```
inner 121 x 74 x 66 mm = 0.59 L gross
                       about 0.55 L net after the DMA58-4 basket and wadding
```

Dayton specifies 0.57 L (0.02 ft³) sealed for the DMA58-4, F3 ≈ 310 Hz, so this
is the sealed alignment. Fitted **with** the DMA58-PR in the back wall the box
works as a passive-radiator design — more low end for the same volume, at the
cost of a little sensitivity. Choose one:

- PR fitted: use `stl/speaker_box.stl` as it is; it has both openings.
- PR not fitted: print the supplied blank (a disc of the same 55.9 frame) into
  the back opening and the box is sealed at 0.55 L net.

The box is sealed from the computer bay by its own walls and glued to the floor
with a 2 mm foam gasket (a 1.5 mm groove around its bottom edge).

## Heat path

The RK3588S gets warm. The route is: 52Pi heatsink → 1.5 mm thermal pad →
aluminium L (`alu_thermal_bridge`) → the top plate → the whole metal head.
The top plate has six slots over the control well so its underside sees moving
air, and the head has the exhaust grille behind the fan. The fan pulls air from
the intake slots low on the back.

## Bill of materials

### Printed (PETG or ASA — the SoC gets warm, PLA will creep)

| Part | Size (mm) | Note |
|---|---|---|
| `grille_frame` | 140 × 130 × 80 | body shell, 0.8 mm under the finished body for the cloth |
| `speaker_box` | 126 × 79 × 68 | sealed box, 2.5 walls, opens downwards |
| `head_frame` | 137 × 125.6 × 88.5 | tub for screen, board, heatsink and mics |
| `top_lid` | 137 × 125.6 × 4 | control well, encoder and switch pockets |
| `back_panel` | 116 × 81 × 2.5 | five services, vent and intake |
| `screen_clamp` | 126 × 78 × 3 | presses the display to the window |

### Metal

| Part | Sheet | Note |
|---|---|---|
| `alu_front_plate` | 1.5 mm | 140 × 88.5 bezel with the 121.1 × 77.1 window |
| `alu_side_shell` | 1.5 mm | cut 384 × 88.5, bent twice: left side, back, right side |
| `alu_top_plate` | 1.5 mm | 140 × 130 with the well, mic ports, fan slots |
| `alu_control_plate` | 1.5 mm | Ø 75.6 disc at the bottom of the well |
| `alu_thermal_bridge` | 1.5 mm | L from the heatsink to the left wing of the top |

All 5052 or 5754, brushed, laser cut, then bent with **K = 0.44** (air bending,
1.5 mm). The side shell's inner bend radius is 10.5 mm; the DXF marks the bend
zones and gives the developed length of 384.1 mm.

### Bought

| Item | Qty | Note |
|---|---|---|
| Orange Pi 5 8 GB | 1 | 100 × 62, M2.5 mounting |
| 52Pi heatsink + fan for it | 1 | |
| 5" HDMI capacitive touch LCD 800×480 | 1 | Waveshare-style, driver on the back |
| Seeed ReSpeaker Lite | 1 | 2 mics, XU316, USB or I2S |
| Dayton Audio DMA58-4 | 1 | 2" full range, 4 Ω |
| Dayton Audio DMA58-PR | 1 | optional, same frame |
| MAX98357A I2S amp | 1 | or a 2 × 3 W board |
| Alps EC11 encoder | 1 | 6.35 D-shaft, push |
| Knob, Ø 38 brushed | 1 | with a 6.35 D bore and a grub screw |
| 12/13 mm anodised caps | 2 | on 6 × 6 tactile switches |
| Light pipe ring, Ø 42 | 1 | mute and volume |
| Panel-mount adapters | 5 | USB-C, 2 × USB-A, RJ45, 3.5 mm |
| Silicone feet Ø 20 × 2 | 4 | recessed, so the device sits on Z = 0 |
| Thermal pads 1.5 mm | 2 | heatsink–bracket, bracket–top |
| Foam gasket 2 mm | 1 | around the speaker box |
| 3M VHB tape | 1 | cloth and screen, 1 mm |

### Fasteners

- **M3 × 16 socket head** — 8: top plate corners and front plate corners.
- **M3 × 10 socket head** — 16: clamp, back panel, side shell, body-to-head.
- **M3 × 8** — 12: panel adapters and the display driver board.
- **M2.5 × 6** — 4: Orange Pi standoffs.
- **M3 heat-set inserts 4.2 × 8** — 26: 4 in the head columns, 4 in the body
  deck, 8 for the front plate and the clamp, 4 for the back panel, 4 for the
  side shell, 2 for the back panel's own screws (measure while assembling).
- **M2.5 heat-set inserts** — 4, in the head frame for the board standoffs.

## Print settings

| | |
|---|---|
| Material | PETG or ASA, matte black for the body, dark grey for the head |
| Nozzle / layer | 0.4 mm / 0.2 mm |
| Perimeters | 4, top and bottom 4 layers |
| Infill | 25 % gyroid (speaker box 40 % for a dead wall) |
| Supports | none — every part prints as modelled: the body frame and the head frame are open, the box opens downwards |
| Orientation | as modelled, Z up; the head frame's back bosses are the only overhang, print them with a 2 mm chamfer or a small support block |
| Joints | heat-set inserts pressed at 240 °C, 20 s |

## Assembly order

1. Press the M2.5 inserts into the four head-frame standoffs; screw the
   Orange Pi down (M2.5 × 6) with its heatsink and fan on the back.
2. Press the M3 inserts into the head columns (4) and the body deck (4).
3. Fit the **thermal bridge** to the heatsink with its 1.5 mm pad; slide the
   head frame onto the body and screw it down (4 × M3 × 10) — the bridge passes
   through the top-lid slot.
4. Push the five panel adapters into the back panel from inside, then the panel
   into the head frame (4 × M3 × 10). Wire the leads to the board before
   closing: USB-C power, 2 × USB-A, Ethernet, jack.
5. Glue the **screen clamp** ring onto the head frame, drop the display in from
   the front, press it to the frame with 4 × M3 × 10, connect the HDMI and
   touch leads, then stick the **aluminium front plate** on over it with 1 mm
   VHB tape (the clamp's screws stay hidden behind the metal).
6. Glue the grille cloth over the **grille frame**, pull it round the inside
   of the top deck and cut it 1 mm below the shoulder; the aluminium lip of the
   head covers the edge. Fit the **driver** into the front wall of the box from
   inside with 4 × M3 self-tapping screws into the printed bosses, the
   **passive radiator** (or the blank) in the back wall, the **amp** on its pad
   outside the box, and glue the box to the body floor on its foam gasket.
7. Press the ReSpeaker onto its four standoffs under the top lid; thread the two
   mics into the lid's holes.
8. Fit the encoder and the two switches into the top-lid pockets, screw the
   **control plate** on, then the **top lid** into the head (4 × M3 × 10),
   the **light ring** and the **knob** last (grub screw through the shaft flat).
9. Stick the **aluminium top plate** on with the three M3 × 16 that go down
   into the head-frame columns; the other corner screws hold the front plate.
10. Fit the four feet into their recesses — the device now stands on Z = 0.

## What still has to be measured on the real parts

| Part | What to check | Where it bites |
|---|---|---|
| DMA58-4 | the four mounting holes: the model uses 35 mm pitch, the Dayton drawing may give a different one | the box's baffle rings |
| DMA58-PR | its depth (18 mm here) and the frame | the box's back wall |
| 5" LCD | the driver-board size and the glass/bezel offset | the head frame and the clamp |
| Orange Pi 5 | the USB-C, HDMI, Ethernet and jack positions on the board | where the leads route, and the board's height over the fan |
| ReSpeaker Lite | the two mic port positions (33 mm apart here) | the lid and top plate holes |
| EC11 | shaft length and the flat | the knob's bore |
| Panel adapters | their own flange sizes | the back panel cut-outs |

All of these are parameters at the top of `device.py`: change the number, run the
file, and the STEP, STL and DXF come out again.

## Safety

Nothing in this device is mains. The only power is 5 V over USB-C, from a
double-insulated supply; the loudest thing inside is a 3 W amplifier. Do not
route mains into the head.
