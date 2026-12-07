# BOM-v2 hardware CAD

Real Open CASCADE BREP model of the **recommended** selection in
`/Volumes/Builds/claude-bot/shell/research/bom/BOM-v2.md` and `bom-v2.json`.
This is a packaging prototype, not a fabrication release or a validated acoustic,
thermal, RF or electrical design. Dimensions below distinguish supplier data
from **MEASURE** keepouts. No mains enters the enclosure.

## Envelope and changes

- Modelled case: **154 × 150 × 170 mm** (W × D × H), formerly 140 × 130 × 170.
  Width grows **14 mm** for two 66 mm FR7 frames, two independent sealed boxes,
  baffle margins and cloth/carrier clearance. Depth grows **20 mm** for the
  MEGA4 downstream plug/bend region and the separate rear radio/service bay.
  Head/body heights remain 90/80 mm. Feet add 2.5 mm below the case datum.
  Installed bounds including the reserved rear antennas and feet are
  **154 × 166 × 172.5 mm**; the antenna hinge/radome envelope remains MEASURE.
- `BOARD=pi4b` is the default; `BOARD=opi5` selects the original Orange Pi 5,
  not 5B/5 Plus. The alternative needs its own mounting/port/cooler measurements,
  full-size HDMI and 5 V / 4 A supply. A parameter switch is not a claim of
  connector-compatible boards.
  The Orange Pi layout moves the board **15.5 mm rearward**, the MEGA4 **7 mm
  left**, and reserves a 62 × 45 × 23 cooler at X=−34…28 / Y=−16.8…6.2 /
  Z=99…144. The DAC moves rearward to Y=25…43; HDMI runs at Y=26 and the
  mic USB route at Z=147. This clears the encoder and hub without shrinking parts.
- Two **VISATON FR7 / 4 Ω**, true stereo MAX98306 and USB stereo DAC replace
  the obsolete single Dayton driver / mono MAX98357A arrangement. Each FR7
  has its own sealed chamber; independent wire feedthroughs must be sealed.
- **No DMA58-PR openings or radiators.** The rear bay is allocated to ALFA,
  power protection and wiring. BOM radiators are optional and have no validated
  FR7 alignment; do not cut the chambers to fit them.
- ALFA's full 85 × 63 × 20 mm envelope sits upright in the plastic base.
  Both antenna keepouts are **outside** the aluminium head, behind the case.
  The antenna keepouts deliberately increase overall installed depth.
- MEGA4 is present, with four downstream devices (screen, ReSpeaker, ALFA,
  DAC), upstream link, dedicated USB-C supply and its projecting upstream plug.
  The BOM's Pi-specific U adapter is **not assumed to fit this separated mount**:
  use a measured USB3 A-male/A-female extension. This is an added integration
  cable, not an ordinary A-to-A cable and not a second upstream host.
- Every listed cable is a real circular swept solid with tangent circular bends.
  Printed channels use the same path, enlarged **0.7 mm radially**. Cable combs,
  amp carrier, protected service tray and radio cradle are printable parts.
  Cable plug bodies are separate keepout solids, including 90-degree screen
  HDMI/USB, SBC HDMI/power, USB3 upstream, four hub outputs and hub power.
  Pi connector centres follow the official drawing: USB-C X=−34.8, HDMI0
  X=−20.0 and USB3 Z=97 in this mounting. Orange Pi offsets remain MEASURE.
- Removed obsolete panel USB/RJ45/audio extension sockets and disconnected
  thermal bridge: they were not the recommended BOM and their leads/thermal
  contact were not real. Cooling uses Fan SHIM with actual inlet/exhaust slots,
  not a tall heatsink placed under a non-heatsink-compatible Fan SHIM.
- Preserved the stopped attempt's display reference, but replaced its incomplete
  SBC rename and stale Dayton/mono assembly. The unrelated dashboard edit is
  outside this task and is left untouched.

## Parts, dimensions and sources

Dimensions are mm. Bought-part simplified solids are **packaging keepouts**, not
fabricated vendor internals. Display is the supplier STEP rather than a slab.

| Part / quantity | Dimension used | Source / confidence |
|---|---|---|
| Waveshare 28919, 5-inch native 720×1280, landscape / 1 | STEP mechanical face 126.9 × 70.7; active 110.4 × 62.1; source total depth 11.6 | [Exact display manual](https://spotpear.com/wiki/Raspberry-Pi-5-inch-LCD-720x1280-Capacitive-TouchScreen-Display.html), [manufacturer 3D archive](https://files.waveshare.com/wiki/5inch%20720x1280%20LCD/5inch-720x1280-lcd_3D_Drawing.zip); `reference/waveshare-28919.stp`. Manual touch area 128 × 68.7 differs from mechanical STEP: **MEASURE supplied revision** before cutting bezel. |
| VISATON FR7 / 4 Ω / **2** | 66 × 66 frame; 28 deep; Ø61 cutout; Ø40 magnet; Ø4 holes on Ø74 circle (52.326 pitch) | [Manufacturer FR7 page](https://www.visaton.de/en/products/drivers/fullrange-systems/fr-7-4-ohm), [2021-08-09 mechanical drawing](https://www.visaton.de/sites/default/files/2021-08/fr7_tz_210809_0.GIF). Model gives cutout +0.6 diameter; gasket + assembly check required. |
| Adafruit MAX98306 987 / 1 | 28.1 × 24 × 10.4 | [Adafruit dimensions](https://www.adafruit.com/product/987). **MEASURE** PCB edge/terminal access; saddle on standoffs avoids inventing board mounting holes. |
| ALFA AWUS036AXML / 1 | 85 × 63 × 20 | [ALFA manufacturer](https://www.alfa.com.tw/products/awus036axml). **MEASURE** USB-C orientation, RP-SMA locations and connector overhangs. |
| ALFA external antenna / 2 | Reserved Ø10 × 140 vertical radome, rear Y=86; hinge at Z=20 | Manufacturer confirms two detachable RP-SMA / 5 dBi antennas, but not these dimensions. **MEASURE** full radome/hinge/sweep. These are conservative design keepouts, not sourced dimensions. |
| UUGear MEGA4 / 1 | 85 × 56 × 9; upstream plug +7 | [Manufacturer](https://www.uugear.com/product/mega4-4-port-usb-3-ppps-hub-for-raspberry-pi-4b/), [manual](https://www.uugear.com/doc/MEGA4_UserManual.pdf). Three USB-A outputs on long edge, one on side. **MEASURE** individual connector offsets and plug mouldings. |
| Raspberry Pi 4B / 1 | PCB 85 × 56 × 1.6; mounting pitch 58 × 49 | [Official mechanical drawing](https://datasheets.raspberrypi.com/rpi4/raspberry-pi-4-mechanical-drawing.pdf). Conservative separate USB/Ethernet connector keepouts. **MEASURE** cable exit/elbow directions. |
| Original Orange Pi 5 / alternative | PCB 100 × 62 × 1.6; cooler reserve 62 × 45 × 23 | [Original board](http://www.orangepi.org/html/hardWare/computerAndMicrocontrollers/details/Orange-Pi-5.html). **MEASURE** hole pattern, connectors and chosen cooler; not the Pi 4 Fan SHIM. |
| ReSpeaker Lite 107990273 / 1 | 86 × 35; reserve 9.4 tall | [Seeed manual](https://wiki.seeedstudio.com/reSpeaker_usb_v3/). 86 × 35 documented; **MEASURE** installed component height, two mic apertures and XMOS USB-C elbow. No XIAO kit and no speaker output used. |
| Pimoroni Fan SHIM / 1 (Pi only) | Reserve 45 × 40.1 × 11; drawing 43.6 × 40.1; 30 fan | [Manufacturer](https://shop.pimoroni.com/products/fan-shim), [drawing](https://cdn.shopify.com/s/files/1/0174/1800/files/fan-shim-drawing.png?v=1684929449). Product text rounds footprint to 45 × 39. **MEASURE** actual GPIO height and motor lead. Temperature on/off, not four-wire PWM. |
| LogiLink USB stereo DAC / 1 | Reserve 45 × 18 × 12 | [BOM selected vendor](https://www.berrybase.de/en/logilink-usb-soundkarte-virtual-7.1-surround-3-5-mm-klinke-usb-2.0-typ-a-plug-and-play-schwarz). **MEASURE** actual UA0072 shell and TRS plug; source does not establish this envelope. |
| Covered 5×20 fuse holder + 2 A fuse / 1 | Reserve 25 × 10 × 9 | [BOM selected holder](https://www.berrybase.de/proffuse-sicherungshalter-5x20mm-pcb-kompatibel-6a-0.25kv-schwarz). **MEASURE** body, solder pins and cover removal. |
| Perfboard / 1 cut piece | 27 × 32 × 1.6, notched 1.7 × 25.4 on left edge, cut from BOM 40 × 60 | [BOM selected perfboard](https://www.berrybase.de/lochrasterplatine-doppelseitig-4x6cm-10-stueck). Notch clears radio cradle by 0.7. **MEASURE** copper insulation and cut-edge clearance. |
| 5.5×2.1 panel DC jack / 1 | Reserved Ø8 body × 7; Ø8.6 cutout | [BOM selected jack](https://www.berrybase.de/dc-einbaubuchse-fuer-hohlstecker-5-5x2-1mm-loetanschluss). **MEASURE** exact thread, flange, polarity and terminals. |
| Amp-only two-pole rocker / 1 | Reserve 14 × 9 × 19, opening 14 × 19 | [BOM selected switch](https://www.berrybase.de/wippschalter-2-polig-schwarz-rot-on-off). **MEASURE** cutout/body/terminal depth; verify ≥2 A **DC** rating. |
| EC11 + controls | Body reserve 12.5 square × 15; knob Ø38; caps Ø13 | Existing industrial-design parameters, **MEASURE** actual encoder, shaft, switch PCB and caps. |
| Rubber feet / 4 | Ø10 × 2.5 exposed | BOM feet are 4.5 high; mount/recess must be measured. |

## Wiring and power separation

```text
External official Pi PSU 1 -> strain relief -> Pi USB-C
External official Pi PSU 2 -> strain relief -> MEGA4 USB-C only
Pi USB3 -> measured USB3 extension -> MEGA4 upstream male plug
MEGA4 #1 -> LCD USB-C (5 V + touch data)
MEGA4 #2 -> ReSpeaker XMOS USB-C (5 V + UAC capture)
MEGA4 #3 -> ALFA USB-C (5 V + USB3)
MEGA4 #4 -> LogiLink USB DAC -> shielded TRS -> MAX98306 analogue L/R/GND
Pi HDMI0 micro-HDMI -> screen full-size HDMI

External regulated 5 V / 2.4 A amp PSU -> panel barrel jack
  +5 V -> covered 2 A fuse near inlet -> amp-only DC rocker -> MAX98306 VDD
  return -------------------------------------------------> MAX98306 GND
MAX98306 L+/L- -> LEFT FR7 only
MAX98306 R+/R- -> RIGHT FR7 only
ALFA RP-SMA L/R -> separate rear penetrations -> both external antennas
Fan SHIM motor/control connection -> Pi GPIO/SHIM, not amp or hub rail
```

**Three external supplies, no +5 V paralleling and no GPIO backfeed.** Signal
GND is shared by the analogue link as required. BTL speaker negatives are not
GND and are never joined. Power/speaker runs use 0.50 mm² copper, insulated
terminals, polarity markings and independent twisted speaker pairs. The cable
solids represent pair/jacket envelopes, not individual copper strands.

The cable schedule is `cable_specs()` and is exported with the clearance report.
Bend radii are **design allowances, all MEASURE against actual cable data**, not
supplier-approved minimum radii. These sweeps give **installed route lengths**.
The BOM's 0.5 m stock HDMI/USB/TRS cables are **not all packed as surplus coils**:
this packaging requires measured short flexible HDMI/data leads and cut-to-length
amp/audio wiring (stock TRS can be cut at amp). Do not force stock surplus into
the fan or microphone bay. Do not cut USB/HDMI leads to shorten them; procure
correct finished leads after port/elbow measurement. A rigid HDMI adapter stack
is not acceptable. No supply's captive lead is cut; secure excess externally.
The amplifier return is a separate swept lead bypassing the positive fuse
and switch path; it is not a speaker output negative.

Installed centreline schedule, excluding connector bodies and extra assembly
service length. OD and bend values are design reserves, **not vendor ratings**.
Power branch entries below are separate insulated wires; speaker entries are
twisted-pair envelopes. Choose finished HDMI/USB cables only after measuring
plug insertion length and elbow handedness.

| Cable | Pi 4 route / mm | Orange Pi route / mm | OD / mm | Bend R / mm |
|---|---:|---:|---:|---:|
| HDMI | 145.62 | 192.12 | 4.5 | 10 |
| Screen USB | 164.42 | 158.48 | 3.5 | 4 |
| ReSpeaker USB | 187.70 | 196.70 | 3.5 | 4 |
| ALFA USB3 | 124.92 | 131.92 | 5 | 5 |
| DAC USB | 53.21 | 76.06 | 3.5 | 5 |
| Hub upstream USB3 | 119.66 | 107.28 | 5 | 5 |
| DAC analogue L/R/GND | 153.42 | 154.85 | 3 | 3 |
| Speaker L pair | 149.07 | 149.07 | 3.6 | 3 |
| Speaker R pair | 112.11 | 112.11 | 3.6 | 3 |
| Amp inlet +5 V → fuse | 37.28 | 37.28 | 2 | 2 |
| Fuse → switch | 45.42 | 45.42 | 2 | 2 |
| Switch → VDD | 49.23 | 49.23 | 2 | 2 |
| Separate amp return | 72.86 | 72.86 | 2 | 2 |
| SBC power | 146.97 | 131.47 | 4 | 5 |
| Hub power | 168.62 | 179.62 | 4 | 4 |
| Antenna leads, each | 19 | 19 | 2 | 5 (straight route) |
| Fan harness | 94.57 | 85.72 | 1.6 | 2 |

## Acoustics, cooling and assembly gates

Two closed printed shells sit inside the grille. The front baffles have 4 mm
walls, other walls 2.5 mm; the centre has a 2.5 mm air gap between independent
walls. Gasket the driver flange to the baffle and seal each rear wire bore with
neutral-cure silicone. Do not use a shared open wire duct between chambers.
Each chamber's gross inner airspace is **63.75 × 68.5 × 62.8 mm = 0.274 L**,
before driver/wire displacement. This is not a tuned bass or validated FR7 response.
FR7 has high published Qts (2.39): expect limited bass and establish response on
hardware. Passive radiators are not an automatic cure.

Pi Fan SHIM has no tall heatsink underneath. Low rear intake and upper exhaust
slots connect to the electronics volume. Verify temperatures under sustained
closed-case load, actual airflow direction, fan spin clearance and acoustic
coupling to microphones. Mic apertures need compliant sealed sleeves to the
lid, not blocked cloth or bare fan vibration. No unproven CPU-to-metal thermal
bridge is counted as cooling.

PETG/ASA for printed carriers and chambers; 4 perimeters, 0.2 mm layers and
closed-cell driver gaskets. Separate sealed chambers in `speaker_box.stl` are
separate printable solids. Screen retention, mounting saddles and service-panel
access must be checked with actual hardware before printing final parts.
Print the chambers open at the top and `speaker_lids.stl` as two flat plates;
bond each lid continuously around its own rim after wiring. The assembled
roof stays at Z=74, so volume/envelope do not change and no trapped roof
supports are required. Driver gasket solids reserve the BOM's 3 mm foam
compressed to **2 mm**; verify actual compression and seal on hardware.

Assembly fasteners are modelled as bores/insert pockets: body-to-head at
X ±65 / Y ±55, top/lid at X ±69 / Y ±50, front bezel at X ±70 / Z 88,161,
and rear panel at X ±59 / Z 102,158. Use M3 clearance Ø3.4 and insert bores
Ø4.2; select insert lengths and screw grip on the actual print. Do not drive
screws into display glass. Mounting columns/pads and mic edge saddles are part
of the printed geometry. The aluminium side blank develops to approximately
**438.1 × 88.5 mm**, versus 384.1 × 88.5 previously; top is 154 × 150.

**MEASURE gates before manufacture:** screen glass/STEP revision discrepancy;
HDMI and USB connector bodies, elbow handedness and insertion travel; all cable
OD/minimum radius; speaker flange thickness/excursion/gasket compression; SBC
port/mounting geometry; hub connector offsets; DAC shell; radio RP-SMA/USB-C;
antenna radomes/hinges; mic pitch/height/XMOS port; Fan SHIM installed height;
amp terminals and solder access; DC jack and switch cutouts/DC ratings; fuse
cover service clearance; encoder and switch PCB. The simplified bought keepouts
cannot certify any of these measurements.

## Files and regeneration

- `device.py`: OCP model, recommended hardware and explicit cable sweeps.
- `render.py`: CPU z-buffer renderer of tessellated BREP; no fabricated imagery.
- `reference/waveshare-28919.stp`: retained supplier display reference.
- `step/device-assembly.step`: named assembly including bought parts and cables.
- `step/*.step`, `stl/*.stl`: metal/printed parts, plus cloth STEP.
- `dxf/*.dxf`: 1.5 mm aluminium front, top, control plate, developed side shell.
  Dimensions mm; side-shell K=0.44 / inner bend R10.5, both bend-zone edges
  shown. Shop must validate bend tooling/springback and corner join method.
- `clearances-pi4b.json`, `clearances-opi5.json`: actual kernel check results;
  no unverified report should be interpreted as a passed design.
- `png/01-front.png`, `02-three-quarter.png`, `03-exploded.png`,
  `04-cutaway.png`, `05-back.png`, `06-top.png`: regenerated standard views.
- `png/07-wiring.png`: rear cutaway, coloured swept cables and labelled legend.
- `png/08-stereo-front.png`: cloth/carrier removed, both FR7 drivers visible.

```bash
uv venv /Volumes/Builds/claude-bot/cad-venv --python 3.12
uv pip install --python /Volumes/Builds/claude-bot/cad-venv/bin/python cadquery-ocp numpy pillow
cd design/device-ui/hardware/cad
lockf -k /Volumes/Builds/claude-bot/shell/.mac-build.lock \
  /Volumes/Builds/claude-bot/cad-venv/bin/python device.py
lockf -k /Volumes/Builds/claude-bot/shell/.mac-build.lock \
  env BOARD=opi5 /Volumes/Builds/claude-bot/cad-venv/bin/python device.py --no-export
lockf -k /Volumes/Builds/claude-bot/shell/.mac-build.lock \
  /Volumes/Builds/claude-bot/cad-venv/bin/python render.py
```

OCP installed successfully here (`cadquery-ocp 8.0.1.1.0`, Python 3.12).
The retained display STEP matches the member in the freshly downloaded official
archive byte-for-byte (11,361,540 bytes; SHA-256
`d22807f439ab0ec195b4de6df6e30470e000cddeab30f5bc5212e74db46b7b19`).
Kernel-measured source bounds are X ±35.35, Y ±63.45, Z −8.6…3.0.
Never delete the shared Mac lock. Do not operate the owner's device-shell window.
No commit/push for this worktree task.

### Clearance method

Every shape must pass `BRepCheck_Analyzer` and have positive volume. Every pair
of separate physical parts is checked by actual BREP common volume after an
AABB broadphase; **>0.01 mm³ is a failure**, not ignored at the old 20 mm³
threshold. Kernel errors propagate rather than becoming fake zero overlaps.
Cable-to-cable and cable-to-obstacle distances below the requested 0.7 mm are
also failures, apart from zero-distance mating faces at endpoints. Channels are
cut using the same sweep with 0.7 mm radial expansion. Assembly bounds include
external antennas and feet. Exports stop if any validity/collision check fails.
Every internal cable endpoint must also touch its named bought terminal face.
Only declared terminal pairs may have zero clearance; a cable touching another
cable or an unrelated obstacle is a failure. Expanded channel sweeps must have
bend radius greater than tube radius, preventing self-intersecting bores.

The check proves the **modelled envelopes only**; it does not prove unknown
supplier dimensions, connector insertion/service access, acoustics or safety.

### Observed kernel verification

Both board variants completed the model checks with **77 valid BREP parts,
zero intersections above 0.01 mm³, zero cable-clearance failures, and connected
declared cable endpoints**. The exported assembly and standard images use Pi 4B;
the Orange Pi report comes from `BOARD=opi5 ... device.py --no-export`.

| Kernel minimum distance / mm | Pi 4B | Orange Pi 5 |
|---|---:|---:|
| Display / SBC | 29.4 | 44.9 |
| Left / right FR7 | 5.25 | 5.25 |
| ALFA / speaker chambers | 26.0 | 26.0 |
| ALFA / amplifier | 8.6 | 8.6 |
| External antenna / aluminium side shell | 6.0 | 6.0 |
| ReSpeaker / metal top | 5.1 | 5.1 |
| MEGA4 / cooling keepout | 5.5 | 1.0 |

The Orange Pi cooler/hub gap is only **1.0 mm** in the ideal model; confirm
real parts and assembly tolerances before selecting this alternative. The
0.7 mm radial cable allowance is a geometric routing reserve, not a guarantee
of cable installation or connector service access.

All eight PNGs were regenerated successfully from **77 parts / 128,041 mesh
triangles** and visually inspected. The renderer respects reversed BREP face
winding; the stereo view shades actual FR7 cone faces separately from frames.
The finished front is closed, the UI aligns with the glass, and the wiring view
includes all 18 coloured cable entries. Delivered exports: **21 STEP, 12 STL,
4 DXF and 8 PNG files**, plus both clearance JSON reports.

