# Device UI: Motion & Interaction Spec

Motion and gesture specification for the 4" 800x480 monochrome touch display (`Raspberry Pi 4B` / V3D GLES 3.1 / Slint `linuxkms`, developed on macOS via `winit`). Companion to [DESIGN.md](DESIGN.md).

---

## 1. Principles

- **Calm, monochrome, purposeful.** Motion communicates state, spatial origin, and physical continuity—never decoration. Panels arrive from the edge that owns them; the face expresses bot state so status icons stay unnecessary.
- **Depth without colour.** Because the palette is strictly monochrome (except app icons), transitions rely on spatial travel, subtle scale (`0.94..1.0`), scrim dimming, and pre-blurred glass rather than colour flashes.
- **Character first.** Eye animations are reactive (audio RMS, TTS syllable envelope, gaze drift) and interruptible. State changes morph smoothly; they never hard-cut.

### What never moves

- **Atmospheric backdrop:** night sky, stars, horizon ridges, and fog are completely static per theme mode. No star twinkling, no idle cloud drift, no scroll parallax on the wallpaper.
- **Status bar:** top-right `87%`, Wi-Fi, and battery glyphs stay pinned across core screens.
- **Settings left rail:** stays frozen across all 8 settings sections while only the active pill and right pane update.
- **Night clock (screen 8):** zero motion except an instant minute-digit swap. Eye blinks, glow breathing, and idle timers stop.
- **Active reading surfaces:** Answer body text, lyrics lines while reading, and QR cards (`First start`, `Wi-Fi` phone pairing, `Accounts`) never pulse or float.

### Reduced-motion mode

Controlled globally via `Motion.reduced-motion` (persisted in Display settings, respects future accessibility toggle):

- Replaces spatial slides, app-launch icon zooms, and spring overshoots with `120 ms` `ease-out` opacity cross-fades (or instant swap on `Night clock`).
- Disables thinking gaze drift, speaking vertical bounce (eyes hold static `speak` geometry), alarm eye pulse, and eye smear-stretch.
- Preserves functional feedback: listening mic level bars, thinking progress pill glint, toggle state change, slider tracking, and minute ticks.

---

## 2. Motion Tokens & Slint Expression

### Duration & curve tokens

| Token | Duration | Cubic-bezier | Role |
|---|---:|---|---|
| `micro` | `90 ms` | `cubic-bezier(0.2, 0.0, 0.0, 1.0)` | Press-down scale (`0.96`), keypad flash, scrubber knob expand |
| `snappy` | `160 ms` | `cubic-bezier(0.2, 0.0, 0.0, 1.0)` | Switches, segmented pills, active list row pill, eye state morphs |
| `standard` | `240 ms` | `cubic-bezier(0.22, 1.0, 0.36, 1.0)` | Sheets, banners, scrim fade, listening/thinking/answer transitions |
| `deliberate` | `340 ms` | `cubic-bezier(0.16, 1.0, 0.3, 1.0)` | App launch zoom-from-icon, lyrics scroll advance, full-screen push |
| `blink` | `60 + 60 ms` | in `(0.4, 0, 1, 1)` / out `(0, 0, 0.2, 1)` | Random eye blink (`3.0–7.0 s` interval) |
| `drift` | `1800 ms` | `cubic-bezier(0.45, 0.0, 0.55, 1.0)` | Thinking gaze half-cycle (`ease-in-out`) |
| `glint` | `1400 ms` | `linear` | Thinking progress bar highlight sweep |

### Expressing tokens in Slint

In Slint 1.x, `easing` is only valid inside `animate` and `transitions` blocks (it cannot be stored as a `global` property type). Store durations and `reduced-motion` in `export global Motion`, and use the canonical `cubic-bezier(...)` tuples consistently:

```slint
export global Motion {
    in-out property <bool> reduced-motion: false;

    out property <duration> micro:      reduced-motion ? 0ms   : 90ms;
    out property <duration> snappy:     reduced-motion ? 90ms  : 160ms;
    out property <duration> standard:   reduced-motion ? 120ms : 240ms;
    out property <duration> deliberate: reduced-motion ? 120ms : 340ms;
    out property <duration> blink-half: reduced-motion ? 0ms   : 60ms;
}

// 1. Property animation pattern (sheets, pills, opacity)
export component Sheet inherits Rectangle {
    in property <bool> open: false;
    y: open ? 0px : (Motion.reduced-motion ? 0px : parent.height);
    opacity: open ? 1.0 : 0.0;
    visible: self.opacity > 0.01; // Skip overdraw when hidden

    animate y {
        duration: Motion.standard;
        easing: cubic-bezier(0.22, 1.0, 0.36, 1.0);
    }
    animate opacity {
        duration: Motion.standard;
        easing: cubic-bezier(0.2, 0.0, 0.0, 1.0);
    }
}

// 2. State machine transition pattern (eye state changes)
states [
    listening when root.mode == FaceMode.listening : {
        eye-w: 26px; eye-h: 60px; eye-gap: 26px; glow-alpha: 1.0;
    }
    thinking when root.mode == FaceMode.thinking : {
        eye-w: 20px; eye-h: 40px; eye-gap: 22px; offset-x: 8px; offset-y: -10px;
    }
]
transitions [
    in listening {
        animate eye-w, eye-h, eye-gap, glow-alpha {
            duration: Motion.snappy;
            easing: cubic-bezier(0.2, 0.0, 0.0, 1.0);
        }
    }
]
```

---

## 3. Gesture Physics

### Gesture zones & triggers

- **Controls drawer (`Home <-> Controls`):** swipe down from top edge (`y < 40 px`, or top status strip).
- **App drawer (`Home <-> All apps`):** swipe up from bottom edge (`y > 440 px`).
- **Back navigation:** swipe right from left edge (`x < 28 px`) on any subscreen.
- **Apps paging:** horizontal drag anywhere on the 6x2 icon grid across pages (`0..N-1`).
- **Alarm dismiss:** horizontal drag on the left chrome knob inside the swipe-to-stop pill (`dark-06-alarm`).

### Velocity tracking & rubber-banding

Track pointer samples in Rust inside `TouchArea`'s `pointer-event` / `moved` callbacks (do not rely on Slint `Flickable` for edge-drawer physics):

1. **Velocity ring buffer:** keep the last 5 `(pos_px, Instant)` samples; discard samples older than `80 ms`. On `pointer-up`, compute weighted `v = (p_last - p_first) / dt` (`px/s`). Clamp noise `< 40 px/s` to `0.0`.
2. **Rubber-banding at bounds:** when dragging past `[min, max]` by `d = overshoot.abs()`, apply hyperbolic compression:
   `offset = sign * (d * 0.55 * limit) / (limit + 0.55 * d)`
   Use `limit = 96.0 px` for vertical drawers/lists and `limit = 48.0 px` for horizontal app pages.
3. **Commit threshold:** snap to target if `traveled > 0.35 * span`, **or** (`traveled > 24.0 px` and `velocity_toward_target > 450.0 px/s`). Otherwise snap back.

### Why a Rust spring integrator (and no crates required)

Slint has **no built-in spring primitive**, and `cubic-bezier` animations cannot inherit non-zero release velocity (`v0 != 0`) or reverse cleanly mid-flight when a user catches a closing sheet.

- **Use Slint `animate`** for non-interactive triggers (button clicks, voice transitions, blinks, switches).
- **Use a ~50-line Rust semi-implicit Euler spring** driven by `slint::Timer` (`16_667 us` = 60 Hz) for all finger-released gestures.
- **Crates:** `keyframe` and `interpolation` exist for curve lookup tables, but **hand-written Rust code is recommended**: zero extra dependencies, direct `v0` injection, trivial mid-flight retargeting, and portable across `aarch64` and `wasm32`.

```rust
pub struct Spring1D {
    pub pos: f32,
    pub vel: f32,
    pub target: f32,
    pub omega: f32, // Natural freq rad/s: 26.0 (sheets), 28.0 (alarm knob)
    pub zeta: f32,  // Damping ratio: 1.0 critical (drawers), 0.78 slight bounce (knob)
}

impl Spring1D {
    /// Advances by dt (clamped to 33 ms). Returns true while still moving.
    pub fn step(&mut self, dt_s: f32) -> bool {
        let dt = dt_s.min(0.033);
        let disp = self.pos - self.target;
        let acc = -self.omega * self.omega * disp - 2.0 * self.zeta * self.omega * self.vel;
        self.vel += acc * dt;
        self.pos += self.vel * dt;
        if (self.pos - self.target).abs() < 0.5 && self.vel.abs() < 10.0 {
            self.pos = self.target;
            self.vel = 0.0;
            return false; // Caller stops slint::Timer -> 0% idle CPU
        }
        true
    }
}
```

On `pointer-up`, seed `spring.pos`, `spring.vel = release_v`, `spring.target`, and start the `60 Hz` `slint::Timer`. On `pointer-down` while active, call `timer.stop()` immediately so the finger catches the element with zero jump.

---

## 4. Screen Transitions & Micro-Interactions

### Face & eye animations (screen 36 & global)

Base pill geometry from `build_prototypes.py`: `idle` = `(w: 22, h: 48, gap: 22)` scaled by `s`.

- **Blink (`idle`, `listen`, `answer` capsule):** random interval `3.0–7.0 s`. `60 ms` close (`h -> 4 px`, `w -> +2 px` squash) then `60 ms` open. Suppressed during `asleep`, `happy`, and `Night clock`.
- **Idle -> Listening (2):** eyes grow `(22x48 -> 26x60, gap 22 -> 26)` in `160 ms` `snappy`; radial glow fades `0 -> 1` in `240 ms`. While live, `eye_h = lerp(44, 72, smooth_rms)` updated at `30–60 Hz` with asymmetric IIR smoothing (`alpha = 0.35` attack, `0.15` decay).
- **Listening -> Thinking (3):** eyes move to `(+8, -10)` and shrink `(20x40)` in `200 ms`, then drift along a subtle path `(dx +/- 6 px, dy +/- 3 px)` on a `1800 ms` `drift` cycle while the progress pill glint sweeps (`1400 ms` `glint`).
- **Thinking -> Speaking:** eyes center to `(24x34)` in `160 ms`; height bounces `28..44 px` (`y: +/- 4 px`) driven by TTS syllable energy (`alpha = 0.45` attack, `0.20` decay).
- **Speaking -> Answer (4):** face scales `1.0 -> 0.45` and translates to the top-left glass capsule in `240 ms` `standard`.
- **Happy / Confused / Mic muted / Asleep:** `happy` cross-fades (`160 ms`) to arched paths (and pulses `scale 1.0 <-> 1.06` at `600 ms` during alarm); `confused` animates asymmetric heights (`48 px` / `28 px`) in `200 ms`; `mic muted` shrinks to `18x18` circles while mute badge pops `scale 0.6 -> 1.0` (`160 ms`); `asleep` flattens to `26x6` dashes (`280 ms` `ease-in-out`).

### All 7 screen groups

- **Core loop (1–5):**
  - *Home (1):* minute digits swap with a subtle `140 ms` vertical clip slide (`+8 px -> 0`) on Home only. Long-press widget edit triggers `90 ms` `scale 0.97` detent.
  - *Listening (2), Thinking (3), Answer (4):* pre-blurred dark/light scrim fades `0 -> 1` in `240 ms`; level meter + cancel row slides up `y: +24 px -> 0` (`240 ms`). On Answer, left text fades in at `+60 ms`, right card slides `x: +20 px -> 0` (`240 ms`), follow-up chips stagger by `30 ms`.
  - *Controls (5):* finger-tracked vertical slide `y: -480 -> 0` over scrim (`opacity 0 -> 0.65`), `Spring1D(omega=26, zeta=1.0)` on release.
- **Time (6–9):**
  - *Alarm ringing (6):* `200 ms` full-screen takeover (`scale 0.94 -> 1.0` on clock). Swipe-to-stop knob tracks horizontally; requires `>= 82%` track travel to dismiss, else rebounds via `Spring1D(omega=28, zeta=0.78)`. Snooze button depresses `scale 0.96` (`90 ms`).
  - *Timers (7):* ring stroke arc advances continuously (`60 Hz` step); `+1 min` pulses ring `1.0 -> 1.03 -> 1.0` (`180 ms`); completed/deleted rows collapse height in `200 ms`.
  - *Night clock (8):* `800 ms` slow cross-fade to `#000000` after `3 min` idle or `22:00`; zero motion afterward.
  - *The day (9):* summary fades in (`240 ms`), timeline events stagger `35 ms` each (`y: +12 px -> 0`, cap at 5 items).
- **Music client (10–15):**
  - *Music home (10) -> Album (12) / Search (15):* horizontal push (`x: +800 -> 0`, outgoing `-240 px` at `0.3x` parallax, `240 ms` `standard`).
  - *Mini player -> Now playing (11):* `280 ms` `deliberate` upward expansion; mini cover rect interpolates to `320x320` hero cover while controls fade in after `100 ms`. Play/pause metal circle squashes `0.92` (`90 ms`) and swaps icon (`120 ms`).
  - *Queue (13):* drag-handle lift scales row `1.03` (`120 ms`); displaced rows slide `160 ms` `snappy`.
  - *Lyrics (14):* active line advancement smoothly scrolls `scroll-y` (`320 ms` `deliberate`), scaling active line `1.0 -> 1.12` and fading opacity `0.45 -> 1.0`.
- **Video client (16–26):**
  - *Feed (16), Search (17), Subscriptions (18), Channel (19), Library (21):* flat solid surfaces (no glass/blur) push horizontally (`220 ms` `standard`). Inertial vertical scroll with `96 px` edge rubber-band.
  - *Shorts (20):* up/down button tap slides clips vertically (`y: +/- 480 -> 0`, `220 ms` `standard`); blurred side fills swap with clip.
  - *Player (22):* flat white-on-translucent transport discs at the side edges and center; HUD fades in `180 ms`, auto-hides `240 ms` after `3 s` of playback inactivity, stays visible while paused or scrubbing. Side-third double-tap seeks `-10s/+10s` with an `800 ms` readable ripple. Timeline thickens while dragging and previews time before release. SponsorBlock chip slides in from right (`+24 px -> 0`, `200 ms`).
  - *Video settings (23) & Comments (25):* glass sheet slides from right (`x: +380 -> 0`, `240 ms` `standard`) over dimmed video (`scrim 0 -> 0.45`). Sub-pages inside settings cross-slide `180 ms`.
  - *Watch page (24) & Bot summary (26):* summary chapter pill glides `160 ms` `snappy` on jump.
- **Apps, System & Settings (27–36):**
  - *All apps (27):* finger-tracked upward slide `y: +480 -> 0` via `Spring1D`; horizontal 3-page swipe updates paging dot width/opacity (`160 ms`).
  - *App launch (27 -> 30/31/app):* **zoom from icon** (`340 ms` `deliberate`). Clip box expands from tapped icon bounds `(ix, iy, 76, 76, r=38)` to `(0, 0, 800, 480, r=0)`; icon fades out `0..110 ms`, app UI fades in `120..340 ms`. Reverse (`260 ms`) on back.
  - *Store (28) & App page (29):* install button morphs `"Get"` -> circular progress -> `"Open"` (`180 ms`).
  - *Shopping list (30):* check-off sweeps strikethrough (`160 ms`) and dims row to `0.45`.
  - *Converter (31):* keypad press `scale 0.94` (`80 ms`); swap icon rotates `180 deg` (`220 ms`) while value cards cross-swap vertically.
  - *Message banner (32):* drops from top (`y: -140 -> 20`, `240 ms` `standard`) over pre-blurred scrim; auto-dismisses at `8 s` or swipes up via `Spring1D`.
  - *Offline (33) & First start (34):* fade in `240 ms`; retry spins `1000 ms` linear loop while probing.
  - *Settings (35 / 36–43):* left rail never moves; active metal pill glides vertically (`y` in `180 ms` `snappy`) while right detail pane cross-fades + nudges `+10 px -> 0` (`160 ms`).

### Shared controls

- **Toggles:** thumb slides `160 ms` `snappy` (`x`); track opacity/metal fill cross-fades in parallel.
- **Sliders (Controls & Sound):** `0 ms` `1:1` tracking while pressed; tap-to-jump animates `140 ms` `snappy`.
- **Segmented control:** metal pill slides horizontally (`180 ms` `snappy`); label color swaps cleanly.
- **Lists (`56–64 px` rows):** press highlight `90 ms` (`micro`); active glass pill swaps in `160 ms`.

---

## 5. Motion Blur on Raspberry Pi 4 (800x480 @60 fps)

Slint has no live blur filter. Realistic options ranked by GPU cost on V3D (GLES 3.1, ~12–16 GB/s LPDDR4 bandwidth, `384k` pixels/frame):

| Technique | Pi 4 Cost / Frame | Verdict | Where to use |
|---|---|---|---|
| **a. Pre-rendered blur sprites cross-faded by velocity** | `~0.2 ms` GPU (single alpha quad), `< 200 KB` RAM | **Use** | Pre-blurred `400x240` scrims (upscaled 2x); optional `12 px` vertical blur PNG for fast eye blinks/bounces (`opacity = clamp(\|v\| / 900, 0, 0.65)`) |
| **b. Smear frames / velocity stretch** | `0 ms` extra GPU, zero texture cost | **Primary** | Bot eyes (`h += clamp(\|vy\| * 0.012, 0, 14)`, `w -= clamp(\|vy\| * 0.004, 0, 4)`), segmented pill mid-slide stretch, alarm knob recoil |
| **c. GL shader pass via `rendering_notifier`** | `~1.8–2.5 ms` GPU (FBO + 5-tap directional blur), `+3 MB` VRAM | **Phase 2 / Optional** | Full-screen `Home <-> Controls/Apps` swipe *only while actively moving*; skip at launch to avoid complicating `libmpv` GL sharing |
| **d. Multi-sample ghost trails (2–3 copies)** | `~0.3–1.2 ms` GPU, high overdraw | **Skip** | Causes ugly alpha banding on monochrome glass panels and text |

**Skip outright:** live multi-pass Gaussian blur on moving panels (misses `16.67 ms` budget alongside video) and directional blur on text (destroys readability at `0.5–1.5 m` desk distance).

---

## 6. Lottie / Vector Animation (`rlottie`)

Rendering Lottie via `rlottie` -> `SharedPixelBuffer::<Rgba8Pixel>` -> `slint::Image` runs rasterization on CPU (Cortex-A72) and uploads textures every frame:

- `64x64` badge/spinner @ 30 fps: `~0.5 ms` CPU, `16 KB/frame` upload (acceptable).
- `320x320` or `800x480` full-screen @ 60 fps: `4–12 ms` CPU + `90 MB/s` upload—too expensive alongside audio DSP and `libmpv`, and cannot respond dynamically to live RMS or finger catches.

**Recommendation:** **Use native Slint primitives + Rust `Spring1D`** for 100% of eyes, chrome, controls, and transitions. Restrict `rlottie` to rare, small (`<= 96x96 px`, capped `30 fps`) static illustrations if ever needed in onboarding or empty states.

---

## 7. Performance Budget & Measurement (Pi 4B)

- **Frame budget (`60 Hz` = `16.67 ms`):** cap UI work at `<= 10 ms` (`<= 4 ms` CPU Rust/Slint + `<= 6 ms` V3D GPU), leaving `>= 6 ms` headroom for `libmpv` 720p decode, wake-word DSP, and thermal stability.
- **Overdraw:** keep average pixel overdraw `<= 2.5x` (`1x` backdrop + `1x` scrim + `0.5x` widgets). Always bind `visible: opacity > 0.01` (or off-screen bounds checks) on closed drawers, banners, and sheets so Slint skips painting hidden trees.
- **Texture & image budget:**
  - Pre-bake `800x480` backdrops, `400x240` pre-blurred scrim/glass maps (bilinearly upscaled at zero cost), `liquid_metal.py` PNGs (`assets/metal/`), and `assets/app-icons/` at exact `1x` logical pixels.
  - Keep total resident UI texture memory `< 32 MB` VRAM. Bake glass drop shadows into static 9-slice/frame PNGs rather than using live Slint `drop-shadow-*` properties on moving elements.
- **How to measure:**
  - Launch on Pi `linuxkms` with `SLINT_DEBUG_PERFORMANCE=refresh_full_speed,console` to stress-test sustained 60 fps and log frame times to stderr, and `SLINT_DEBUG_PERFORMANCE=overlay` during interactive swipe testing.
  - Verify idle redraws drop to `0 Hz` with default `refresh_lazy,console` when no animation or blink is firing.

---

## 8. Acceptance Checks

1. **Sustained 60 fps:** `p95 frame time <= 14 ms` (`0` dropped frames during Listening/Speaking eye modulation and Video HUD fade; `<= 1` dropped frame during full-screen drawer swipe on Pi 4B).
2. **True zero-idle:** CPU `< 2%` when static; `Night clock` produces zero redraws between minute ticks; `Spring1D` `slint::Timer` stops within `500 ms` of release.
3. **1-frame touch latency:** first visual displacement occurs within `16.6 ms` of `pointer-move`; grabbing a closing drawer mid-flight reverses smoothly without teleporting.
4. **Alarm safety:** tapping or dragging `< 80%` on the alarm swipe-to-stop pill never dismisses the alarm; knob springs back cleanly.
5. **Video concurrency:** opening/closing `Video settings` (`240 ms` slide) over active 720p `libmpv` playback drops `<= 1` UI/video frame.
6. **Reduced motion:** enabling `Motion.reduced-motion` removes all slides, zooms, springs, and gaze drift while keeping mic meters, progress glint, and switches functional.
