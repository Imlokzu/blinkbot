# Motion pass: transitions, micro-animations, frame budget

Status: plan + implementation record, 2026-12-05. Source of truth for the
tokens is `design/device-ui/MOTION.md` and `ui/motion.slint`; this file says
where each token is used, and records what was measured.

One motion language for the whole device:

- **Space** says where a thing came from. Pushed screens come from the right
  and leave to the right; the screen underneath drifts left at 0.3x and dims.
  Sheets come from the edge that owns them (rail: right; banner: top).
- **Time** comes from five tokens only: `micro` 90 ms (press), `snappy`
  160 ms (toggles, pills, small state), `standard` 240 ms (enter, sheets,
  scrims), `deliberate` 340 ms (launch zoom, big morphs) and the finger
  springs (`Spring1D(26, 1.0)` in Rust) for anything released by a finger.
- **Curves**: `ease-snappy` for presses/toggles/opacity, `ease-standard` for
  travel, `ease-deliberate` for launch/zoom. No linear except progress
  sweeps and spinners.
- **Never moves**: backdrop, status bar, settings left rail, night clock,
  reading surfaces (answer text, lyrics while reading, QR cards).
- **Reduced motion** (`--reduced-motion`, `Motion.reduced-motion`): slides,
  zooms, rises, staggers and springs become 120 ms fades; decorative loops
  (drift, pulse, bounce, smear) stop; functional feedback (meters, progress,
  toggles, sliders) stays.

## 1. Shell

| What | Motion | Token | Where |
|---|---|---|---|
| Home <-> Face pager | finger 1:1, rubber band 48 px, spring on release; frost scrim opacity = progress; eye smear from velocity | `Spring1D(26,1)` | `src/nav.rs`, `app-window.slint` |
| Push a screen from Home/Face | sheet x 800 -> 0 (spring); page underneath drifts to -240 px (0.3x) and dims to 35 % black; soft 32 px edge shadow (gradient, not a blur) | spring | `app-window.slint` |
| Back to Home (button, edge swipe) | reverse of the above; edge swipe is finger-tracked and catchable | spring | `nav.rs` |
| Screen -> screen (rail shortcut, `Navigator.go`) | new screen pushes in from the right over the old one (0.3x parallax, dim); a back stack remembers the old one | spring | `nav.rs` `swap`, `router.slint` |
| Back to the previous screen (button, edge swipe) | top screen leaves to the right, previous one slides back from the parallax; edge swipe tracks the finger and can be cancelled | spring | `nav.rs` `Drag::Pop` |
| Content of the entering screen | 2-5 `Reveal` groups rise 12 px and fade in, staggered 35 ms (header first) | `standard` | every screen |
| Status bar | fades out as a screen is pushed, back in on Home (it never slides) | `snappy` | `app-window.slint` |
| Rail open/close | finger 1:1 from the right edge, settles with `standard`; scrim 0 -> 30 %; button groups stagger in (fade + 10 px slide from the right, 25 ms apart) | `standard` | `widgets/rail/rail.slint` |
| Rail buttons | press scale 0.94 (`micro`); toggles fill with chrome (`snappy`); row icon cross-fades on state change | `micro`/`snappy` | rail |

## 2. Screens

Every pushed screen gets (a) its enter choreography with `Reveal`
(`ui/motion.slint`) bound to `Shell.on-screen(Route.<route>)`, (b) press
feedback on every tappable thing (90 ms scale 0.96 or highlight, through the
screen's existing flash timer - screens have no TouchAreas), and (c) the
screen-specific motion below. Durations not listed use the tokens above.

| Screen | Enter | Micro-animations |
|---|---|---|
| Home | (base page, no enter) | minute digits slide `+8 px -> 0` in 140 ms; widgets press 0.97; now-playing progress follows the music state |
| Face / listening / thinking / answer | frost by pager progress | eye morphs `snappy`; glow fades `standard`; level pill live; answer card slides `x +20 -> 0`, chips stagger 30 ms; glow is a fixed-size layer (no per-frame blur) |
| Controls | header, then tiles row by row | sliders tap-to-jump 140 ms, 0 ms while dragging; toggles `snappy` |
| Alarm | clock scale 0.94 -> 1 in 200 ms, eyes pulse 1.0 <-> 1.06 / 600 ms | snooze press 0.96; knob springs back |
| Timers | ring + digits, then actions | `+1 min` pulses ring 1.0 -> 1.03 -> 1.0 / 180 ms; rows collapse 200 ms |
| Night clock | 800 ms slow fade from black | none (zero motion by spec) |
| The day | summary fades in, timeline items stagger 35 ms (cap 5) | - |
| Weather | (stub) header + body | - |
| Music 10-15 | owned by the music worker; the shell gives them `Reveal`, `Navigator.go/back` and the swap push | - |
| Video feed / search / subs / channel / library | header, chips, then grid | chip pill slides `snappy`; card press 0.97; feed scroll `standard` |
| Video shorts | clip strip | up/down slides `standard` |
| Video player | HUD fades in 180 ms, hides after 3.5 s | skip ripple 180 ms; SponsorBlock chip slides in from the right |
| Video settings / comments | sheet slides from the right `x +380 -> 0` over a 45 % scrim | sub-pages cross-slide 180 ms; rows press |
| Video watch / summary | header, player, list | chapter pill glides `snappy` |
| All apps | grid fades in by row | page dots `snappy`; launch zoom from icon `deliberate` |
| Store / App page | header, hero, list | install button Get -> progress -> Open 180 ms |
| Shopping list | list stagger | check-off strike sweep 160 ms, row dims to 0.45; new row slides in |
| Converter | cards, then keypad | key press 0.94 / 80 ms; swap rotates 180 deg / 220 ms; values cross-swap |
| Message banner | drops from the top `y -140 -> 20` over the scrim | auto-dismiss fade |
| Offline / First start | fade in 240 ms | retry spinner while probing |
| Settings (8 sections) | right pane only; the left rail never moves | active pill glides `snappy`; pane cross-fades + nudges `+10 px -> 0` |

## 3. Performance rules (why some things look the way they do)

1. **No live blur on anything that changes size or colour.** Slint caches a
   drop shadow by its geometry and colour (16 entries,
   `i-slint-core/graphics/boxshadowcache.rs`); a shadow whose element
   animates is re-blurred every frame. Moving at a fixed size is fine.
2. **Hide what is covered.** When a pushed screen fully covers the pager,
   Home, Face and the window backdrop are not drawn (the sheet brings its
   own backdrop). Off-screen layers use `visible: false`, not opacity 0.
3. **No full-screen shadows.** The sheet's 800x480 30 px drop shadow became
   a 32 px gradient strip.
4. **Group opacity costs a layer.** `Reveal` groups are layered only while
   they fade (<= 415 ms per screen); keep them few.
5. **Springs are stepped at 8 ms** and stop as soon as they settle, so idle
   is zero frames; the mic-level timer only runs while the face listens or
   speaks.

## 4. Shell API other screens use

- `Reveal` (`ui/motion.slint`): `Reveal { x; y; width; height; shown:
  Shell.on-screen(Route.<r>); order: N; }` - children are placed inside it.
  `rise` (default 12 px) and `slide-x` set the travel.
- `Shell.on-screen(r)` (`ui/shell.slint`): true while `r` is on the canvas,
  top or underneath during a swap. Use it instead of `root.visible` for
  enter state; it turns false only after the screen has left.
- `Navigator.go(route)` / `Navigator.back()` (`ui/shell.slint`): any screen
  can push another screen over itself (with the swap transition and a back
  stack) or go back to the previous one. The router's `back()` callback now
  also pops the stack first, so a screen opened from another screen returns
  there, and Home only when the stack is empty. The edge swipe does the
  same, finger-tracked.
- `Shell.under`, `Shell.swap-x`: swap state, written by Rust.

## 5. Measurements

**How.** `device-shell --bench` (src/bench.rs) drives the real window
through the shell's motion (pager, push/back, screen -> screen swap, rail
open/close; each looped every 0.55 s for 4.2 s) and holds every pushed screen
still for 3.2 s. It forces a full repaint every frame (the software renderer
otherwise repaints only dirty regions, which makes still screens look free;
the Pi's GL renderer always repaints everything). Frame time = 1000 / the fps
Slint reports, first report of each scenario dropped.
`scripts/bench_frames.py` makes the table.

```bash
cargo build --release --features slint/renderer-software
SLINT_BACKEND=winit-software SLINT_DEBUG_PERFORMANCE=refresh_full_speed,console \
  target/release/device-shell --bench 2> after.log
python3 scripts/bench_frames.py after.log --compare before.log
```

**Machine.** Apple-silicon Mac, software renderer (CPU only) as a stand-in
for a weak GPU. Absolute numbers are not Pi numbers; the ratios are what to
read. Before = HEAD before this pass (same bench code), after = this pass;
the music worker's in-progress files were in both builds.

| scenario | before fps | before ms | after fps | after ms | change |
|---|---:|---:|---:|---:|---:|
| still:home | 75 | 13.33 | 80 | 12.50 | -6% |
| motion:pager home<->face | 64 | 15.75 | 64 | 15.71 | -0% |
| motion:push music | 55 | 18.29 | 61 | 16.30 | -11% |
| motion:push video_home | 60 | 16.67 | 76 | 13.22 | -21% |
| motion:push timers | 57 | 17.54 | 64 | 15.54 | -11% |
| motion:push apps | 59 | 16.85 | 71 | 14.08 | -16% |
| motion:swap music<->timers | 41 | 24.59 | 53 | 18.99 | -23% |
| motion:rail open/close | 64 | 15.56 | 72 | 13.95 | -10% |
| still:music | 33 | 30.30 | 52 | 19.42 | -36% |
| still:timers | 39 | 25.64 | 60 | 16.67 | -35% |
| still:weather | 42 | 24.10 | 71 | 14.08 | -42% |
| still:alarm | 40 | 25.00 | 63 | 15.79 | -37% |
| still:controls | 30 | 32.97 | 44 | 22.99 | -30% |
| still:day | 37 | 27.03 | 58 | 17.24 | -36% |
| still:night_clock | 50 | 20.20 | 96 | 10.47 | -48% |
| still:now_playing | 40 | 25.32 | 61 | 16.39 | -35% |
| still:album | 41 | 24.39 | 64 | 15.62 | -36% |
| still:queue | 45 | 22.22 | 71 | 14.15 | -36% |
| still:lyrics | 45 | 22.22 | 74 | 13.61 | -39% |
| still:music_search | 38 | 26.67 | 58 | 17.09 | -36% |
| still:video_home | 49 | 20.41 | 84 | 11.83 | -42% |
| still:video_search | 50 | 20.00 | 94 | 10.70 | -47% |
| still:video_subscriptions | 49 | 20.41 | 85 | 11.81 | -42% |
| still:video_channel | 48 | 20.83 | 80 | 12.58 | -40% |
| still:video_shorts | 40 | 24.69 | 62 | 16.26 | -34% |
| still:video_library | 48 | 20.69 | 83 | 12.05 | -42% |
| still:video_player | 45 | 22.22 | 74 | 13.42 | -40% |
| still:video_settings | 40 | 25.00 | 57 | 17.54 | -30% |
| still:video_watch | 48 | 20.83 | 66 | 15.27 | -27% |
| still:video_comments | 48 | 20.83 | 82 | 12.12 | -42% |
| still:video_summary | 48 | 20.69 | 88 | 11.36 | -45% |
| still:apps | 45 | 22.22 | 72 | 13.99 | -37% |
| still:store | 40 | 25.00 | 60 | 16.57 | -34% |
| still:app_detail | 44 | 22.99 | 67 | 14.93 | -35% |
| still:shopping_list | 35 | 28.57 | 50 | 20.00 | -30% |
| still:converter | 38 | 26.32 | 56 | 17.70 | -33% |
| still:message | 43 | 23.44 | 65 | 15.38 | -34% |
| still:offline | 38 | 26.32 | 56 | 17.86 | -32% |
| still:setup | 42 | 23.81 | 66 | 15.15 | -36% |
| still:settings_wifi | 39 | 25.64 | 59 | 16.95 | -34% |
| still:settings_sound | 39 | 25.64 | 56 | 17.70 | -31% |
| still:settings_display | 40 | 25.00 | 60 | 16.67 | -33% |
| still:settings_voice | 39 | 25.64 | 58 | 17.14 | -33% |
| still:settings_privacy | 39 | 25.64 | 58 | 17.09 | -33% |
| still:settings_accounts | 39 | 25.64 | 57 | 17.54 | -32% |
| still:settings_video | 39 | 25.64 | 58 | 17.24 | -33% |
| still:settings_about | 38 | 26.32 | 58 | 17.39 | -34% |

**What moved the numbers.**

- Still pushed screens -27..-48 %: Home, the Face page, the frost plate and
  the window backdrop are no longer drawn under a sheet that covers them;
  the sheet's own black fill went (its backdrop image is opaque).
- Push -11..-21 %, swap -23 %: the 800x480 30 px drop shadow of the sheet is
  now a 32 px gradient strip; the swap draws one extra backdrop only while
  it runs.
- Rail -10 %: the panel exists all the time but is not drawn while closed,
  its button chrome cross-fades instead of re-creating gradients.
- Listening face: the eye halo no longer re-blurs every frame (size snapped
  to 4 px, constant colour); not visible in this table because the face
  page in the bench is idle-listening only for the pager scenario.
- Idle: the mic-level timer no longer wakes the CPU 10x/s on Home; springs
  stop as soon as they settle (unchanged), stepped at 8 ms instead of 16 ms
  so the last value written before a frame is never more than 8 ms old.

**Still expensive, left for later.** Controls (23 ms here) and Shopping
list (20 ms): many `GlassPanel`s, each drawing the full 800x480 plate inside
a rounded clip plus a 36 px shadow. A pre-cut glass texture per panel (or
`cache-rendering-hint` on static panels) is the next step. The Home <-> Face
pager (15.7 ms) draws both pages, the frost plate and four glass widgets.
Measure on the Pi 4B (`--features pi`, `SLINT_DEBUG_PERFORMANCE=refresh_full_speed,console`)
before going further.

## 6. Status after this pass (2026-12-05)

Done:

- Shell: sheet parallax + dim + gradient edge, covered layers hidden,
  status bar fade, reduced motion actually reaches `Motion` (before, the
  `--reduced-motion` flag set a window property nothing read), screen ->
  screen push with a back stack and a finger-tracked pop, `Navigator`
  global, 8 ms spring step, level timer only while listening/speaking.
- Rail: six shortcuts (Settings, Controls, Wi-Fi toggle, Night clock,
  Timers, Apps) with captions; Quiet = Do not disturb and Mic are now real
  (shared with Controls / Settings); groups stagger in; chrome cross-fades.
  The static "recent apps" block (hardcoded, never real) gave its place to
  the shortcuts.
- Home: now-playing card reads `MusicState` (title, artist, progress) and
  ticks at 1 Hz while visible; clock digits slide on change.
- Face: halo without per-frame re-blur.
- Alarm, Timers, Controls, Night clock (also: real time and date now): §2
  rows implemented. Day already had its stagger.
- Video (11 screens + widgets) and Apps/Store/App page/Shopping
  list/Converter/Offline/Setup: enter `Reveal`s, press feedback and the §2
  rows, done by two Gemini workers to this plan and reviewed here
  (before/after screenshot diff at rest: unchanged except intended changes;
  the comments scrim and a darker settings scrim were reverted).

Not done / left for later:

- Settings sections: kept as they were (pane cross-fade + pill glide
  existed); no enter `Reveal` on the left rail by design.
- Weather is still a stub screen.
- Music screens 10-15 belong to the music worker; they can now use
  `Reveal`, `Shell.on-screen` and `Navigator.go/back`.
- Long-press widget edit detent, finger-driven alarm knob and vertical
  drawers (Controls / Apps from the edges): need gesture work in
  `gesture.rs`.
- Pi 4B measurements.
