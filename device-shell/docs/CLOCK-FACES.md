# Clock face assets and font sources

Twelve stable slots are defined in `ui/clock.slint`; launcher persistence version 3 maps every legacy slot to its in-place replacement. No index is reordered. Home, carousel previews, ambient and night clock use the same component.

| Slot | Face | Previous face |
| --- | --- | --- |
| 0 | Glass Edge Metal | Metal |
| 1 | Quiet AOD / Ledger | Thin |
| 2 | Monument | Bold |
| 3 | Segmented | unchanged |
| 4 | Big Numeral Analog | Analog |
| 5 | Transit | Italic |
| 6 | Overlap | Stacked |
| 7 | Station | unchanged |
| 8 | Outline Duo | Duo |
| 9 | Dots Grid | Dots |
| 10 | Flip | unchanged |
| 11 | Swiss | unchanged |

`/usr/bin/python3 scripts/gen_clock_faces.py` regenerates the independent 2x PNG masks and `ui/clock-art.slint`. Requires Pillow and NumPy. It does not touch the original `ClockGlyphs` metrics or general UI assets. Reference photographs/screenshots are not included.

- **Anton Regular**: Google Fonts, https://github.com/google/fonts/tree/main/ofl/anton ; font https://raw.githubusercontent.com/google/fonts/main/ofl/anton/Anton-Regular.ttf ; retrieved 2026-12-06. Bundled unchanged at `ui/fonts/Anton-Regular.ttf`, with its SIL Open Font License in `ui/fonts/Anton-OFL.txt`. Monument uses this genuinely condensed heavy font instead of synthetically widening Inter's weight. Visible ink is capped at 176px and 104px per 116px cell, preserving Anton's aspect ratio.
- **Inter SemiBold**: existing bundled `ui/assets/fonts/Inter-SemiBold.ttf`, existing `OFL.txt`. Source for outline, solid, strip, overlap and metal sprites. The bundled font's wider figures are fitted horizontally inside fixed cells rather than cropped. Outline is an actual 3px contour, including counter contours, with transparent interiors.

All assets are original text renders. Metal is one static opaque gradient with 2px directional edges and a dark silhouette in light mode. There is no runtime refraction, blur, shine or font morph. Transit divides the actual 120px Inter cap region into five 21.6px bands and four 3px gaps. Its finite 30ms timer stops after 150ms. Dots crossfade in place for 100ms; outline and Monument use 140ms minute transitions, overlap 160ms. Night/ambient and reduced-motion use immediate updates, with no seconds hand. Night keeps its existing dimming/sunrise behavior; screenshots cannot verify physical backlight or 80cm panel legibility.

The Home frame is centered horizontally at y=104 (520x212); the editor keeps its existing scaled frame. This 22px shift clears the date even for Overlap's full-height ink. Overlap uses cached 176x108 pairs at (172,0)/(172,98), fixed digit centers 45/123, with a 3px cut only at crossings instead of a perimeter outline. Its cache contains every valid 24-hour pair and every minute pair in both themes; counters stay open at 00:00, 23:59, 08:08, 11:11, 22:22 and 20:00.

Dots' underline contains only the real localized calendar date; the external date is omitted for that face so it is never duplicated. It does not introduce a fabricated weather/sensor value. Faces with an external date use 22px / +1px tracking; Dots uses 20px below its grid. The unchanged Segmented face retains its own underline.
