# Clock faces

Twelve stable persisted slots share `ui/clock.slint` across Home, editor previews,
ambient and the night clock. No picker index is reordered.

| Slot | Face | Design | Variant |
| --- | --- | --- | --- |
| 0 | Emblem | Transparent outline numerals over an original softly glowing molten loop | — |
| 1 | Quiet AOD | Calm fixed-cell Inter numerals | — |
| 2 | Monument | 300px-tall condensed Anton, inline, with a reserved compact widget row | Date above / below |
| 3 | Segment | Width-filling seven-segment display, 8% unlit segments, soft colon | Ghost on / off |
| 4 | Italic Sweep | Inter Black Italic numerals with one long thin hand and small cap above the digits | Seconds / minutes hand |
| 5 | Transit | Five precisely clipped matte bands | — |
| 6 | Overlap | Nested hour/minute pairs with transparent crossing knockouts | — |
| 7 | Station | Light numerals with a quiet separator | — |
| 8 | Outline Duo | Solid hours, real contour minutes | — |
| 9 | Dots Grid | 5×7 matrix with its own date/weather underline | — |
| 10 | Flip | Four glass cards with a central seam | — |
| 11 | Swiss | Railway dial | — |

## Per-face options

The Clock editor has eight 56px colour targets: **White, Warm white, Metal,
Ice blue, Amber, Mint, Coral, From wallpaper**. Each face remembers its colour
independently. The selected colour is also named in text. White and warm white
become charcoal/warm dark ink in light mode; all coloured choices have darker
light-mode equivalents rather than unreadable pastel ink. Material accents use
one neutral metal gradient, never rainbow or blue-to-purple gradients.

From wallpaper uses a single sampled dominant hue for each bundled photograph,
contrast-mapped for the current mode. Procedural scenes use their dominant hue.
Uploaded wallpaper is sampled once at load using the existing image palette
extractor, then mapped to dark/light clock ink. Nothing is sampled per frame.

Segment defaults to ghost segments on; Italic Sweep to a seconds hand; Monument
to the date above. Variant controls are only shown on those three faces. Done
saves every slot; Cancel restores colours, variants, face, wallpapers and widgets.

`launcher.json` version **4** adds `clock_colors` and `clock_variants`, each a
12-entry integer array in stable slot order. Versions 1–3 retain the same face
slot and receive neutral colours/default variants. Version 4 preserves valid
partial arrays and clamps individual invalid entries, without discarding the
other faces' settings. No change to wallpaper migration or widget layout keys.

## Geometry and motion

Home reserves clock, metadata and widget areas separately. Emblem, Segment and
Italic Sweep use a 650px-wide hero stage and one small real date/weather line
underneath. Segment's 625px display spans about 90% of the 696px free width.
Overlap and Dots keep the existing 520×212 reservation at y=104; neither can
collide with the date or the y=336 widget row. Monument has a 660×312 stage,
300px visible ink and full-width, 72px-high compact widgets at y=382. Compact
widgets keep real data, 15px minimum labels and the music play/pause action;
they are not scaled-down screenshots. Ambient/night and carousel previews fit
Monument's taller stage independently.

In the editor, faces with an external date start below that line; Overlap and
Swiss use a smaller preview scale to leave the colour row unobstructed.
Italic Sweep's hand and contrast edge remain inside a 95px tip radius, clear
of the internal date line throughout the full revolution.

Italic Sweep unwraps its phase across minute/hour boundaries, so 59→0 never
rotates backwards. Reduced motion keeps the hand visible with instantaneous
second ticks, without interpolation; ambient/night suppress the hand. Segment's
colon eases between full and quarter opacity over 450ms; reduced-motion and
sleeping surfaces hold it steady. Minute effects on other faces retain their
finite timers and immediate reduced-motion/night behavior. The molten mark and
its glow are static pre-baked textures, not runtime blur or animated lighting.

## Asset generation and font provenance

From the repository root:

```sh
/usr/bin/python3 device-shell/scripts/gen_clock_faces.py
```

Requires Pillow and NumPy. Regenerates independent 2× PNG masks and
`ui/clock-art.slint`, without modifying general `ClockGlyphs` metrics. The emblem
is an original asymmetric molten loop, not a letter, brand, logo or crossed
emblem. Reference screenshots are not shipped as product assets.

- **Anton Regular**, SIL OFL: [Google Fonts source](https://github.com/google/fonts/tree/main/ofl/anton).
  Bundled unchanged at `ui/fonts/Anton-Regular.ttf`; license `Anton-OFL.txt`.
  Monument deliberately fits its condensed silhouette to tall lock-screen cells.
- **Inter Black Italic**, SIL OFL: [Google Fonts Inter source](https://github.com/google/fonts/tree/main/ofl/inter).
  `Inter-Italic[opsz,wght].ttf`, retrieved 2026-12-06, bundled unchanged as
  `ui/fonts/Inter-Italic.ttf`. The generator instantiates optical size 32 / weight
  900; this is a real italic cut, not synthetic shear. Inter's existing OFL is
  at `ui/assets/fonts/OFL.txt`.
- **Inter SemiBold**, existing bundled OFL font at
  `ui/assets/fonts/Inter-SemiBold.ttf`, supplies outline, solid, banded and
  overlapping silhouettes. Outline masks include counter contours and have
  transparent interiors. Overlap separation is transparent so tinting does not
  fill its negative space.

## Verification

Release tests cover v1–v4 migration, non-default per-face round trips, malformed
and partial option arrays, and real pointer interactions for independent colour
choices and Cancel rollback. Runtime drive captures belong under
`.context/clocks/v2/`: dark/light Home with widgets, editor with the colour row,
three colour choices per face, variant states, and contact sheets. Screenshots
cannot verify Raspberry Pi frame times, physical backlight, or panel legibility
at viewing distance.
