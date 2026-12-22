---
name: blink-ui
description: Design and render screens for Blink, the 5-inch 1280x720 speaker, in the approved System 4 look - pure black, one idea per screen, Blink's eyes as the character, a fluted wall of light for levels, big numbers, plain typographic lists. Includes ready parts, a FigCraft renderer that checks touch targets, contrast and overlaps, and the volume button motion. Use for any new or changed device screen (system, everyday, errors, settings, apps, level overlays) and for device motion prototypes. For a music, video or podcast player also read device-screen-design.
---

# Blink UI

Blink is a small speaker with a 5" landscape screen, read from 1-2 m and touched
with a thumb. A screen answers one question at a glance.

## Do this

1. If you can view images, look at `refs/light.jpg`, `refs/faces.jpg`, `refs/numbers.jpg`, `refs/lists.jpg`.
   They are approved screens. New ones must sit among them without standing out.
2. For each screen write one line before any code: **what does the person need to
   know, and what is the one big thing that says it?** Then pick a pattern below.
3. Build with `scripts/blink.py`. Start from `scripts/example.py`.
4. Run it, fix every `FIX` line, then **open `sheet.png` and look**. Repeat until the
   review list at the end passes. The checks catch geometry. They cannot see ugly.

```bash
export TMPDIR=/Volumes/Builds/tmp PYTHONPATH="<this skill>/scripts"
/Volumes/Builds/tmp/fc/venv/bin/python my_screens.py   # needs numpy, pillow, svgelements
```

Write output to a **new** folder on `/Volumes/Builds`. A changed design is a new
version beside the old one, never on top of it. The renderer runs FigCraft
headless, so the owner's open window is never touched.

## Pick a pattern

| The screen is about | Pattern | Parts |
|---|---|---|
| one level: volume, brightness, storage | wall of light fills the screen, number beside it | `wall`, `C` |
| two or more levels at once | thick plain sliders, no light | `slider` |
| something Blink says, feels or failed at | large eyes, one sentence, one action | `eyes`, `C`, `pill` |
| a number or a time | giant number, one or two words of support | `numeral` |
| time running out | ring, bar or marks whose length is the exact fraction | `ring`, `R` |
| choices or settings | big words, value under or beside them | `item`, `T` |
| a picture, a person, the sky | the picture is the screen, black shade under text | `pic`, `shade` |

These are proven answers, not the only ones. A better idea of your own wins, as long as it
passes the stranger test below. Do not invent chrome.

## Look

- **Pure black** `#000000`. No cards, grey panels, glass, dividers, chevrons, status bar,
  nav rail, wordmark, hints or small tracked caps.
- **One hero.** It takes half the screen or more. Everything else is quiet.
- **Onest.** Page heading 46/700 at (64, 48). Sentences 74-124/600. Numbers 137-440/500.
  Secondary 34-50/500 in `SOFT`. Nothing under 18. Margins 64 px.
- **Two or three text sizes per screen**, far apart in size.
- **One white pill** for the main action. Other actions are bare words.
- **Colour means something**: amber = sound, warmth, time left. Coral = microphone off.
  Ice blue = night, rain, cold. White = everything else. Stay in one hue per screen.
  Blue-to-purple is banned.
- Blink talks in first person, short and calm: "I didn't catch that." Never "Error".
  Say what still works or what to do next.

### Light

Light is a rare event: **at most one screen in five**. It belongs to start-up,
listening, the level wall, the clock being chosen and good night. Never two lit
screens in a row, never a glow behind a button, a card or a title.

The wall has **no line and no visible edge** where the level ends. Ribs fade one
after another into the dark. The light gathers near the level instead of filling the
screen, so 100% stays calm. Numbers on it are always white. Do not switch
their ink halfway, since that draws the edge again.

### Eyes

`eyes(cx, cy, state, u)`: idle, listening (taller), thinking (offset), speaking (short),
happy (arcs), confused (unequal), muted (dots), asleep (lines). The pose carries the
message. Bend it for a new situation: half-full eyes for an update, one dark eye for a
service that does not answer, lowered warm lids for heat. No mouth, brows, body, glow.

### Pictures

Only when the picture **is** the content: a contact, a photo, a cover, a generated
image, the weather, the sky at the alarm hour. Never as decoration. Never draw or
generate a stand-in for a real cover or book. If you have no picture, use type.

### Ideas: be free here

The parts in `blink.py` are a start, not a fence. Draw your own things, crop them, make them
huge, let them run off the screen, put the text in an unusual place, use a colour that
belongs to the subject, bend Blink's eyes into a new pose or give them something to look at.
A surprising screen that is understood at once beats a safe one.

1. Write **three different ideas** for the screen, one line each. Throw away the first one if
   it is only a big number or centred text. That is the fallback, not the idea.
2. Ask what the thing looks like, moves like or feels like **in the room**: a bell swings, a
   drum turns, stale air hangs low and heavy, a window lets something in, a battery runs dry.
3. **Stranger test.** Cover the text. What would a stranger call each shape? If the answer is
   another thing (arcs over a dot are Wi-Fi) or "a decoration", redraw or remove it.
   Every element must have a job you can say in five words.
4. The shape and the sentence say the same thing. The shape changes when the state changes.

Craft that stays fixed:

- One subject per screen. Detail is welcome when it makes the subject clearer.
- Light melts into black on every side. Use `light()` or `floor()`. No visible box, no hard cut.
- A path is drawn from 0, 0 and moved once by `x, y`.
- Text, drawing and buttons do not touch. Leave at least 32 px between them.
- Things that belong together line up: one left edge, or all centred. `pill` and `btn` take
  their centre, so left edge = `cx - w / 2`. Buttons stay close to the text they answer.
- Amounts are true: 12% looks like 12%.
- The most important sentence is never the palest one. Write CO₂, not CO2, and ’ not '.

## What the owner rejected

Photos on every screen. Glow on every screen. Generated book pictures. Flat orange
bar charts and a sun disc as a gauge. White text alone on black with no idea behind
it. The wall of light in quick controls. A bright line at the end of the level. Digits
that crossfade or run through every number in between.

## Touch

Name hit areas `Touch • ...` or `Swipe • ...`, at least 96x96 px (1 mm = 11.6 px), not
overlapping. The parts already do it. At most four per screen, except keyboards and
swatches. A track grows while held, its label and fill edge stay still.

## Motion

`motion/src.html` is the approved volume button moment. `python3 mk.py` inside a **copy** of
`motion/` writes `volume.html` (play it) and `test.html` (a grid of frames to inspect).
Reuse its method:

- One press answers at once, within a frame. Prepare textures and digits beforehand,
  so a press draws and uploads nothing.
- One critically damped spring per quantity, integrated in fixed 1/240 s steps. A new
  press moves the target, it never restarts the animation.
- Only the changed digit rolls, once, straight to its new value.
- Many quick presses make **one** soft wave, not a stack of them. Lag is caught up by a
  stiffer spring. Holding glides continuously.
- The overlay grows out of the clock from the button's side and goes back after 1.7 s.
- At zero the number gives way to Blink's eyes, which close.
- Support reduced motion. Judge stills yourself, let the owner judge the feel.

## Review before you report

- Cover the text: does the shape alone still say what happened, and could it be mistaken for
  something else?
- Squint at the sheet: is there one bright thing per screen?
- Are the screens different from each other, or one template with new words?
- Do numbers, times and fractions agree across screens (60 of 64 GB = 94% of the track)?
- Is anything there that nobody asked for? Remove it.
- Is every `FIX` gone, and did you open `sheet.png` after the last change?

**Text-only model?** Most models can view images, so assume you can unless you were told
otherwise. If you are sure you cannot, do not open any picture: some providers fail the whole
session on an image. Learn the look from `scripts/example.py` and from the functions in
`design/device-ui/system-4/build.py`, work out positions and widths with `width()`, get every
check to `ok`, then ask whoever gave you the task to look at `sheet.png`. Say so in the
report. Never claim you looked.

## Files

The full approved set is `design/device-ui/system-4/` (`overview.webp`, `STYLE.md`, and
`build.py` with the code of all 73 screens: copy an idea from there). The repository is public:
keep portraits, unlicensed pictures and `.figcraft` files out of git.
In product code every visible string is a localisation key.
