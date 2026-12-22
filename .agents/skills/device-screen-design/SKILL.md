---
name: device-screen-design
description: Design a screen for the bot's 5-inch 1280x720 device (player, weather, clock, timer, podcast, radio, any "now showing" surface) in the approved ambient style - one hero, colour taken from the content, bare Apple-clean controls, real touch targets - and build it as editable FigCraft frames. Use when asked to design, redesign or mock up a device screen, make "a screen like the player/weather", or add a UX sheet with touch targets.
---

# Device screen design

> **Use `blink-ui` first** for system, everyday, error, settings, app and level screens. It
> is newer and wins on any conflict: no glass, light on few screens. This skill still
> covers players, video and podcasts.

The device is a kitchen/desk speaker with a 5" landscape screen, seen from 1-2 m,
touched with a thumb. It is an **ambient instrument**, not a shrunken tablet. Most
of the time nobody touches it, so the default state of every screen is a calm
picture; controls appear only after a touch.

## References - look before you draw

`refs/` next to this file holds 640x360 shots. **Before writing any code, open
`refs/_good-sheet.jpg`, `refs/_glass-sheet.jpg` and `refs/_bad-sheet.jpg`** (all
refs on three labelled sheets), and look at them again before you call the work done. Open a single
`refs/*.jpg` only when you need detail: dozens of images in one context can make
the model stop mid-task. The `good-*` set is what the owner approved; the
`bad-*` set is what he rejected.
If your screen looks closer to a `bad-*` than to a `good-*`, start it over.

| File | What to take from it |
|---|---|
| `good-01-ambient-magenta`, `good-02-ambient-sunset` | Recipe A: cover left, gradient clock, title + artist, hairline. Background = the cover blurred. Nothing else. |
| `good-03-ambient-cover-is-screen` | Variant: the picture is the whole screen, one huge number, two small words. |
| `good-04-light-columns` | Variant: light columns in the cover colour, giant title running off both edges. |
| `good-05-controls-magenta`, `good-06-controls-sunset-paused` | Recipe B: same screen, clock smaller, short soft slider under the text column, three bare glyphs. Compare with 01/02: the *only* difference is the controls. |
| `good-08-ux-targets` | The UX sheet: green hit areas, white icon boxes, px + mm. |
| `good-09-lyrics-page`, `good-10-swiping-to-lyrics` | Recipe C: second page = big typography, mini header, page dots; the swipe in between. |
| `good-11-weather-light-rain`, `good-12-weather-clear-evening` | One giant number dissolving into the photo, one word under it. |
| `glass-01..04` (`_glass-sheet.jpg`) | **Our glass material**: frosted panels over the content - controls over the clock, a message banner, the Up next column beside the video, the bot's summary panel. Take the material only (see "Our glass" below); the nav rail and status bar in these old frames are rejected. |
| `bad-01-old-now-playing` | Rejected: nav rail, status bar, pill buttons, circles behind controls, volume row, small labels. |
| `bad-02-old-video-home` | Rejected: tab pills, header search, wordmark, 6 small cards with tiny grey meta. "Generic streaming app". |
| `bad-03-old-video-comments`, `bad-04-old-video-settings` | Rejected: grey panels, chevron rows, dividers, small type. |
| `bad-05-v3-watching-same-as-controls` | Rejected: the "watching" frame is identical to the "controls" frame. Watching must have no controls at all. |
| `bad-06-v3-up-next-text-on-busy-still`, `bad-07-v3-comments-text-on-busy-still` | Rejected: text laid straight on a sharp, busy video still; unreadable. |

## Screen facts

| | |
|---|---|
| Canvas | 1280 x 720 px, landscape, no system chrome |
| Density | ~294 ppi, **1 mm = 11.6 px** |
| Viewing | 1-2 m away, glanced at, rarely studied |
| Font | **Onest** (installed). Big numbers weight 500 (Medium), titles 600-700, secondary 500 |

## The owner's rules (learned the hard way)

1. **One hero per screen.** One big thing (a number, a cover, a clock), one or two
   words of support. If you do not know where to look, the screen failed.
2. **Nothing the user did not ask for.** No sidebar / nav rail, no status bar, no
   city name ("I know where I live"), no "feels like / gusts", no "swipe up" hints,
   no labels explaining the UI. Secondary data lives on a second page.
3. **Big and majestic beats small and precise.** The hero image may bleed off the
   screen edges. A cloud too small to overflow the frame looks cheap.
4. **Colour comes from the content** (album cover, sky photo), never decoration.
   Gradients stay within one hue family; blue->purple "AI glow" is banned.
   **The base is black.** Apps (catalogues, lists, sheets, video, podcasts) sit on
   near-black `#000`-`#0B0B0D`, like Apple TV / Apple Music / Apple Podcasts in
   dark mode. Content colour appears only as a low glow behind its own artwork
   (<= 25% brightness, fading to black), never as a brown/maroon wash over the
   whole screen. Secondary text is neutral grey (white 55-60%), not tinted.
   Owner on a full set washed in one brown: "make the colour kinda black, our
   Apple stylish stuff". Only the ambient Now-playing/weather screens may let the
   cover/sky colour fill the screen, and still dark.
4a. **Apple-like polish**: large bold page titles (40-48 px, weight 700, tight
   tracking), generous whitespace, artwork with real corner radius and a soft
   shadow, list rows without dividers or with hairlines at 8%, one accent at most.
5. **Big numbers dissolve into the picture**: vertical gradient fill - top = the
   colour that is actually behind the number (e.g. `#FF9C00` over a sunset), middle
   white at ~70% alpha, bottom fades to transparent. **Only tint when that colour
   really sits behind the glyphs**; over a mismatched background (blue sky, dark
   storm) use plain white -> transparent. Medium weight, so the gradient reads.
6. **Clean like Apple.** Controls are bare filled glyphs: no circles, no plates, no
   glass pills behind buttons. Rounded corners on triangles (stroke in the fill
   colour, round join).
7. **Bars are short and soft**, never full-screen-width: a progress/scrub bar sits
   under the text column it belongs to, 6 px tall, no thumb knob, played part
   bright, remaining part dim and fading out toward its end.

## Layout recipes

### A. Ambient (no touch) - the default state
- Background: the cover/photo itself, scaled huge, `layerBlur` ~160, opacity ~0.75,
  over a dark base of the same hue, plus a light dim and a soft vignette.
- Hero left: cover 460 x 460 at (88, 130), corner radius 44, soft drop shadow.
- Right column from x = 616: clock 230 px (gradient rule), title 62 px/600 white,
  artist 62 px/500 at 50% alpha.
- A 3 px hairline of progress at the bottom (y = 690). Zero buttons.
- Variants that stay within the rule: cover centred with light columns of the
  cover colour behind it and a giant one-line title that runs off both edges; or
  the photo as the whole screen with a huge centred number.

### B. With controls (after a tap, hides again after a few seconds)
- Same as A, clock shrinks to 120 px; title/artist 52 px.
- Slider at y = 446 under the text column, 520 px wide (see rule 7); elapsed and
  remaining time 18 px at 50% alpha under its ends.
- Transport row at y = 528, centred under the slider: previous, play/pause, next.
  Glyphs ~50 x 32 (skip) and ~42 x 52 (pause), white, 130 px apart.
- One small secondary action may sit at the end of the row (e.g. lyrics bubble
  32 x 30 at 70% alpha). Never more than one.

### C. Second page (lyrics, details, forecast)
- Swipe left/right to switch; two page dots centred at the bottom (y = 682):
  active = 22 x 8 pill, inactive = 8 x 8 dot at 35% alpha; mid-swipe the pill
  stretches across both dots.
- Mini header top-left: 64 px cover + title + artist small. The toggle that opened
  the page sits top-right, filled when active.
- Content is typographic: current item large and bold (64 px), neighbours 40 px,
  dimmer and increasingly blurred the further they are from the current one.

### D. Content apps (YouTube, video, podcasts catalogue)

Minimalism is for what is *playing*. A catalogue the user browses must feel full,
or it reads as "nothing here". Owner verdict on a bare YouTube mockup: "it's like
it's nothing".
- **Home**: hero (continue watching, big still, progress hairline on the still)
  plus 1-2 horizontal rows of real thumbnails (16:9, radius 20, duration badge
  bottom-right, channel avatar + title + "channel · 1.2M views · 3 days" under it).
  Rows: Continue watching, Subscriptions, Recommended. Row 2 may run off the right
  edge to hint scrolling. Every video has its own still, never the same image twice.
- **Fill the 1280x720 canvas.** Content spans the full width (48-64 px margins),
  nothing huddles in the top-left corner. Home: hero still about 740x416 on the
  left with its title/meta and a big play beside or under it, a second column or
  the first row filling the right; thumbnails >= 280 px wide; a row runs off the
  right edge. Owner on a corner-huddled Home: "empty". If more than a third of
  the frame is plain backdrop on a catalogue screen, it is unfinished.
- Channels and people always have a face: avatar = a cropped picture, never a
  plain coloured circle.
- **Watching overlay** (after a tap): bottom scrim (black 0 -> 70% over the lower
  40%), not a side panel. Title 34 px, then channel avatar 40 px + name + subscriber
  count, views · date. Slider full overlay width minus 64 px margins is allowed
  here (video is the hero), still soft and thin. Transport centred on screen,
  big (skip glyphs with legible "10" at >= 20 px). One row of small actions at the
  right of the title line: like (with count), captions, more (speed / quality /
  save live behind "more").
- **Second pages** while watching: Up next (thumbnails + titles) and Comments
  (avatar, name, time, text, likes) - two dots, swipe between.
- **Search**: voice-first: big listening state, then results as a thumbnail list.
- **Shorts**: vertical 9:16 video centred, blurred copy of it filling the sides,
  title + channel + like/comment counts on the right.
- Scrubbing on video shows a thumbnail preview frame above the finger with the
  time under it.
- **Watching (no touch) is its own state**: the video full-bleed and nothing else
  but a 3 px progress hairline at the bottom. No title, no glyphs, no scrim. If
  your "watching" and "controls" frames look alike, one of them is wrong.

- **The full video set** (do all of them unless told otherwise): Home, Watching
  (no touch), Controls, Scrubbing, Watch page (video smaller + Up next glass
  column), Up next, Comments, **Summary** (the bot's own short summary of the
  video with timestamps - our feature, not YouTube's), Playback options,
  Subscriptions (row of big channel avatars, a dot = new upload, today's new
  videos), Channel (banner fading into the page, avatar, name, videos), Library
  (continue watching with progress lines, playlists as stacks, one the bot keeps),
  Voice search listening, Search results, Shorts, UX sheet.

- **The full podcast set** - a podcast app is a catalogue plus a player, never
  "just a player". Do all of them unless told otherwise: Home (continue-listening
  hero: big cover on its own blurred cover backdrop, progress hairline; rows of
  square covers: New episodes from your shows, Your shows, Recommended), Show page
  (cover backdrop blurred, big cover, show name, author, follow, episode list on
  glass: date, title, duration, played / half-played state), Episode page
  (description, chapters list, big play), Now playing (no touch), Controls,
  Scrubbing, Chapters, **Transcript** (live line highlighted like the lyrics page),
  **Summary** (the bot's short summary with timestamps - our feature), Queue,
  Speed and sleep timer (glass sheet), Library / Downloads, Voice search listening,
  Search results, UX sheet.

Every app - video, podcast, music, anything - uses **our glass** and **our icons**
below. A frame without a single `kit.G` surface or `kit.I` glyph is not finished.

### Our glass

The device's surfaces are **frosted glass over the content**, not grey cards and
not bare text on a sharp picture. In FigCraft: `kit.G(x, y, w, h, r=34,
tint='#FFFFFF1A', blur=48, edge='#FFFFFF2E', children=[...])` - a frame with
`backgroundBlur` 48, a 10% white tint and a hairline rim. For a full-screen
frost (options, second pages over video) put a frame over the still with
`fill='#00000080'` and `effects=[{'type': 'backgroundBlur', 'radius': 40-50}]`.
Radii: 30 for small tiles, 34-36 for cards and sheets. See `_glass-sheet.jpg`.

### Our icons

Use the device's own icon set, not ad-hoc shapes: `kit.I(name, x, y, size,
color)` draws a stroke glyph from `/Volumes/Builds/tmp/fc/icons.json` (24-unit
grid, round caps). Names: wifi, battery, mic, cloud, rain, timer, moon, volume,
mute, sun, dnd, close, play, pause, music, prev, next, alarm, wifi_off, note,
list, radio, focus, home, bag, convert, calendar, sliders, plus, stop, search,
shuffle, repeat, grip, back, chevron, rewind, forward, captions, check,
backspace, bookmark, sparkle, shield, globe, info, screen, thumbsup, thumbsdown,
comment, share, chevron_up, chevron_down. Size >= 28 px on screen, white at
85-100%. The only exceptions are the big transport glyphs (rule 6: filled, round
joins) and skip-with-number glyphs, drawn as vectors.

### Text over pictures (applies to every screen)

- Never put text on a sharp, detailed still. Behind any text block the picture is
  either **blurred (layerBlur >= 60) and dimmed to <= 45% brightness**, or covered
  by a scrim that fades from black 0% to >= 70% under the text. Second pages over
  video (Up next, Comments, options) use the blurred, dimmed still for the whole
  screen, like the lyrics page in `good-09`.
- Text must stay readable from 1.5 m: white >= 85% alpha for titles, >= 60% for
  meta, and no text over the bright part of an image.
- **Titles are one line.** Measure the width before placing (Onest width at 100 px
  x size / 100); if it does not fit, shorten the invented title or end it with
  "..." - never let it wrap into the meta line or the next card.
- All thumbnails in one row look like one feed: similar exposure and warmth. No
  near-black or off-palette outlier.

## When this skill is silent: do NOT fall back to the generic app template

Models finish the recipe and then autopilot into the standard "dark streaming app"
look. The owner calls that the vibe-code pattern and rejects it. For anything not
covered above, **extend a pattern that already exists here** (ambient, controls,
second page + dots, typographic list, giant number) instead of inventing chrome.

Banned, even when it feels "normal for this kind of app":
- Eyebrow kickers in small tracked caps above titles ("PRINT DIARY / 04",
  "VOICE SEARCH", "THE FIRST PULL / PLAYBACK"). The title alone is enough.
- An app wordmark/logo, a tab bar or nav pills ("Home · Shorts"), a search icon
  in a header bar. Navigation is swipe, voice and the page dots.
- Settings-style lists: icon + label + value + chevron rows with hairline dividers.
  An options sheet is a typographic list like lyrics: big words, the current value
  bright, the rest dim; no icons, no chevrons, no dividers.
- Close "X" buttons. Pages close by swiping down or back; sheets by tapping outside.
- Small grey metadata stacks. **Type floor: titles >= 34 px, body >= 24 px, meta
  >= 20 px, nothing below 18 px** except UX-sheet annotations.
- More than ~5 items visible on a browse screen. Fewer, bigger: one hero + a row
  of 3-4 large thumbnails; the row may run off the edge.
- Generic flat grey panels (#1A1A1A cards) and one accent colour sprinkled on
  everything. Surfaces are the content (blurred still / cover colour); accent only
  when it means something (recording, live, error).
- Clichés: "Listening..." with a waveform icon, spinners, skeleton boxes as decor,
  numbered captions, "01 / 12" counters.
- Voice/listening states reuse the device's own listening look: a large calm
  glow in the content colour and the transcript in big type, not a waveform glyph.

Self-check before finishing: put your screen next to the ambient player in your
head. If yours has more small things, labels or lines than that, remove them.

## UX rules (touch)

- **Touch target >= 96 px tall (8.3 mm)**, wider than tall; Apple's 44 pt is ~7 mm
  (81 px) here, so 96 px is the floor. The glyph is much smaller than its target:
  e.g. skip glyph 50 x 32 inside a 128 x 96 target.
- Slider: the whole 72 px tall strip is draggable, not the 6 px line.
- **Scrubbing**: while held, the bar grows 6 -> 14 px in 150 ms (ease-out), the
  played part gets a soft white glow, time labels grow to 22 px and full white so
  the value under the thumb is readable. The finger may drift +-36 px vertically
  and keep scrubbing.
- Tap on an ambient screen = transient feedback (big pause glyph over the cover,
  fades in 0.6 s) + controls appear. Voice does everything else.
- Every set of screens ships a **UX sheet**: a copy of the screen, dimmed ~20%,
  with each hit area outlined in green `#5EE39A` (fill at ~12%), a thin white box
  around the drawn icon, and the size in px and mm next to each target.

## Motion

- Precipitation, particles and fast movement carry **motion blur** (bake it into
  the image layer: FigCraft has no motion-blur effect).
- Page swipe: content moves with horizontal motion blur proportional to speed;
  the outgoing page dims to ~55%.
- Light columns pulse to the beat; long titles scroll left, never wrap.

## Building it in FigCraft

FigCraft is driven over MCP with a small Python kit:

```
/Volumes/Builds/tmp/fc/fcmcp.py   MCP client: FC().tool(name, args), FC().rpc(...)
/Volumes/Builds/tmp/fc/kit.py     T (text), R (rect), E (ellipse), BOX (frame), GRAD (gradient rect),
                                  IMG (image placeholder, file in gen/), I (Lucide icon), SCREEN, Doc
/Volumes/Builds/tmp/fc/gen/*_sq.jpg   square covers you may use
/Volumes/Builds/tmp/fc/venv/bin/python  the interpreter to use
```

- Set `kit.FONT = 'Onest'` before building nodes.
- **Work headless** so you never touch the owner's open window: run with
  `FC_HEADLESS=<your output dir>`; open or create your own `.figcraft` file there
  (`Doc().f.tool('open_file', {'path': ...})` for an existing file, or
  `run_command file.new`), then `Doc().page(name)`, `Doc().build(node, x, y)`,
  `Doc().save()`.
- Effects go in `props`: `effects: [{'type': 'layerBlur', 'radius': 160}]`,
  `[{'type': 'dropShadow', 'color': '#00000073', 'offset': [0, 28], 'radius': 70}]`.
  Gradient text: remove `fill` and set `props['fills'] = [{'type': 'linearGradient',
  'from': [0.5, 0], 'to': [0.5, 1], 'stops': [{'position': .., 'color': '#RRGGBBAA'}]}]`.
- Vector glyphs: `{'type': 'vector', 'path': 'M0 0 L40 24 L0 48 Z', 'x':.., 'y':..,
  'props': {'fill': '#FFF', 'stroke': '#FFF', 'strokeWeight': 5, 'strokeJoin': 'round'}}`.
- Lay frames out on a grid (x step 1400, y step 840) and name every frame and
  layer in plain English.

## Review loop (do not skip)

1. Build, then screenshot each frame (`Doc().shot([id], path, scale=0.5)`) and
   combine them into one labelled contact sheet.
2. **Open the contact sheet with your image viewer and look at it**; open single
   shots only for frames you need to inspect closely. Writing the PNG is not
   looking at it. A report that says "I did not visually verify" means
   the work is not finished.
3. For each frame write one line in your report: what the hero is, and the result
   of each check - one hero? anything from the banned list? text over a sharp
   still? any title wrapping, overlapping or clipped? any text under 18 px?
   controls centred under the slider? tint only where the colour sits behind?
   targets >= 96 px?
4. Compare frames that should differ (watching vs controls, idle vs scrubbing):
   if two screenshots are byte-identical or look the same, fix it.
5. Put your contact sheet next to `refs/good-*` and ask: would it sit in that set
   without standing out? If not, fix it.
6. Fix and rebuild until every check passes. Keep old versions beside the new
   ones. Report what you changed and why.
