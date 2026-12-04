# Step 4 — `device-shell`: Slint skeleton on the Mac, same code for the Pi 4B

**Status:** implementation plan. Nothing in the repo has been changed; this document is the
only output. Read it with `design/device-ui/DESIGN.md` (§ *Engineering notes for Slint*,
§ *Motion*, § *Navigation*) and `/Volumes/Builds/claude-bot/device-ui-HANDOFF.md` (§ *Next
steps* item 4) open.

**Scope of this step:** Home screen, the face ("listening") screen, swipe gestures between
them, and a proven pre-blurred glass technique. Light mode ships wired but untuned. Video,
music, apps, settings, voice and the real liquid-metal eyes are **out of scope** and must not
be started here.

---

## 0. Definition of done

The step is done when all of these are true (details and exact commands in §12):

1. `cd device-shell && cargo run` opens an 800×480 window on the Mac showing the Home screen
   with correct geometry (±3 px against `screens/dark-01-home.webp`), a live clock and the
   face in its idle state.
2. A horizontal drag moves the pager 1:1 with the pointer; releasing past the commit
   threshold lands on the face screen with a 220 ms ease-out settle; a tap on the face widget
   does the same thing.
3. **The glass proof:** the four Home widgets, and the face screen's full-screen frost, are
   drawn from pre-blurred images generated at build time. Nothing is blurred per frame. The
   blur stays anchored to the backdrop while a panel *moves* (proved by a mid-drag capture).
4. `cargo test` passes (gesture state machine, clock formatting, asset-manifest verification).
5. `cargo build --release --no-default-features --features pi` produces a binary with the
   `linuxkms` backend linked in, and the same `main.rs` with no `#[cfg]` in the UI code path.
6. `CARGO_TARGET_DIR` is on `/Volumes/Builds` and nothing large lands on the internal disk.

---

## 1. Ground truth this plan is built on (verified during planning)

| Fact | Value | How verified |
|---|---|---|
| Slint release | **1.19.1**, published 2026-11-24 | `crates.io/api/v1/crates/slint` |
| `slint-build` | **1.19.1**, published 2026-11-24 | `crates.io/api/v1/crates/slint-build` |
| Slint MSRV / edition | `rust-version = "1.95"`, `edition = "2024"` | crate metadata |
| Local Rust | `rustc 1.98.1` (Homebrew), `cargo 1.98.1` | `rustc --version` |
| Backend features that exist in 1.19.1 | `backend-winit`, `backend-linuxkms`, `backend-linuxkms-libseat`, `backend-linuxkms-libinput`, `backend-linuxkms-noseat`, `backend-linuxkms-libdlmclient`, `renderer-femtovg`, `renderer-software`, `image-default-formats` | the crate's feature map on crates.io |
| Slint `default` feature set | `std`, `backend-default`, `renderer-femtovg`, `renderer-software`, `accessibility`, `compat-1-2`, `system-tray` | same |
| Slint licence | `GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0` | same |
| Docker | 29.4.1 | `docker --version` |
| Disk | `/` 26 GiB free, `/Volumes/Builds` **289 GiB free**, APFS | `df -h` |
| Python imaging | Pillow 11.3.0, numpy 2.0.2, `magick` (ImageMagick) | import / `which` |
| Inter fonts on the Mac | `~/Library/Fonts/Inter-{Thin,ExtraLight,Light,Regular,Medium,SemiBold,Bold}.ttf` | `ls` |
| Existing Rust in repo | only `Virtual Bot/ytm-helper/` (standalone crate, `edition 2021`, `opt-level = "z"`, `lto`, `strip`, `panic = "abort"`) | file read |
| No Cargo workspace in `design/` | `device-shell/` is the first Rust there | `find -name Cargo.toml` |
| Metal assets are **2× renders** | `chrome-r-24x53-r12.png` is **48×106 px**; `chrome-r-48x96-r24.png` is 96×192; `clock-chrome-Regular-1432-168.png` is **830×406 px** | `magick identify` |

Two consequences of that last row, both load-bearing:

* **Every metal asset must be given an explicit `width`/`height` at half its pixel size.**
  Slint's default `image-fit: fill` will otherwise render it at 2×. There are no `@2x`
  companions, so no automatic selection happens.
* The clock asset for `14:32` at 168 px is **415×203 logical px** including its bevel padding.
  That is the box the text clock must reproduce (§5.6).

Repo conventions that apply (from `AGENTS.md`, read it before committing):

* English only in code, comments, commit messages and docs.
* Conventional Commits, ≤72 char subject; **never** `git add -A`; stage only what changed.
* Commit through a private index (HANDOFF "Gotchas"): `GIT_INDEX_FILE=/tmp/x git read-tree HEAD`
  then `git add <paths>` then commit — the working tree is shared with other sessions.
* `git push` is currently blocked (HANDOFF "Blocked" #2, 403 from the relay). Commit locally
  and leave the push for the owner.

---

## 2. Crate location and `Cargo.toml`

New top-level folder **`device-shell/`** in the repo (sibling of `design/` and `Virtual Bot/`),
a single binary crate, not a workspace. `device-shell/` is not a subfolder of `design/`
because it is product code, not design output, and it will grow the app runner (step 7).

### `device-shell/Cargo.toml`

```toml
[package]
name = "device-shell"
version = "0.1.0"
edition = "2024"
rust-version = "1.95"
license = "GPL-3.0-or-later"
description = "Slint shell for the bot's 4\" 800x480 touch panel (Mac winit / Pi linuxkms)"
publish = false

[[bin]]
name = "device-shell"
path = "src/main.rs"

[build-dependencies]
slint-build = "=1.19.1"

[dependencies]
# Exact pin: Slint's own crates do not follow semver across minors for the
# internal backend crates, and the .slint language gains syntax between minors.
slint = { version = "=1.19.1", default-features = false }

# The only non-Slint dependency. Local time zone (Europe/Kyiv) comes from
# /etc/localtime via chrono's `clock` feature; hand-rolling civil-date maths
# plus TZ handling is more code and more ways to be wrong. Pinned by Cargo.lock.
chrono = { version = "0.4", default-features = false, features = ["clock", "std"] }

[features]
# `cargo run` on the Mac:  cargo run                    (default = mac)
# Pi target:               cargo build --release --no-default-features --features pi
default = ["mac"]
mac = [
    "slint/std",
    "slint/backend-winit",
    "slint/renderer-femtovg",
    "slint/image-default-formats",
]
pi = [
    "slint/std",
    "slint/backend-linuxkms",
    "slint/backend-linuxkms-libseat",   # seatd, per DESIGN §Platform
    "slint/backend-linuxkms-libinput",  # touch panel
    "slint/renderer-femtovg",           # GL on VideoCore VI
    "slint/image-default-formats",      # PNG decoding for the plates
]

[profile.dev.package."*"]
# Unoptimised femtovg is unusably slow even on an M-series Mac.
opt-level = 2

[profile.release]
opt-level = 2      # femtovg path setup is CPU-bound on a Cortex-A72
lto = "thin"
codegen-units = 1
strip = true
panic = "abort"
```

Notes on the feature flags, because this is where a wrong guess costs an hour:

* `default-features = false` then re-adding `std` is deliberate. Slint's default set drags in
  `system-tray` and `accessibility`, both meaningless on a KMS shell, and `backend-default`
  which would try Qt/winit first.
* `compat-1-2` is **not** enabled. It is Slint's compatibility shim for older syntax, and it
  is *not* what wires `libseat`/`libinput` into the KMS backend when you already list those
  features explicitly. If a `.slint` file fails to compile complaining about removed syntax,
  add `"slint/compat-1-2"` to both features and note why in the commit.
* Both `mac` and `pi` may be enabled at once without harm; Slint picks a backend from what is
  present, and `SLINT_BACKEND` overrides it (§10).
* Do **not** enable `unstable-libinput-09` unless `backend-linuxkms-libinput` fails to
  compile against Arch's libinput. Arch ARM will ship libinput ≥ 1.28 by now; the unstable
  feature exists for pins to 0.9.

### `device-shell/build.rs`

```rust
fn main() {
    println!("cargo:rerun-if-changed=ui");
    slint_build::compile("ui/app-window.slint").expect("Slint UI did not compile");
}
```

`cargo:rerun-if-changed=ui` is enough to catch edits to every `.slint` and every PNG under
`ui/` (the whole folder is re-scanned on change), and stops the build script from re-running
on every unrelated file touch.

### `device-shell/.cargo/config.toml`

```toml
# Build artefacts live on the external SSD; the internal disk was full on
# 2026-12-04 and a Slint release build is ~1.5 GB. See device-ui-HANDOFF.md.
# On a different machine delete this file or override with CARGO_TARGET_DIR.
[build]
target-dir = "/Volumes/Builds/device-shell/target"

# Cross-compiling from the Mac is NOT the plan (DESIGN §Builds: build in an
# arm64 container). Left here, commented, so nobody reinvents it half-way.
# [target.aarch64-unknown-linux-gnu]
# linker = "aarch64-linux-gnu-gcc"
```

One-off alternative that always works, in case the file is ever wrong:
`CARGO_TARGET_DIR=/Volumes/Builds/device-shell/target cargo run`.

Add to the root `.gitignore` (one line, in the "Rust build output" block next to
`Virtual Bot/ytm-helper/target/`):

```gitignore
# Slint shell build output (redirected to /Volumes/Builds; kept here as a guard)
device-shell/target/
```

`Cargo.lock` **is committed** — this is a binary crate and the device must build reproducibly.

---

## 3. File tree

```
device-shell/
├── .cargo/config.toml          # target-dir on /Volumes/Builds
├── Cargo.toml
├── Cargo.lock                  # committed
├── README.md                   # run on Mac, build for Pi, regenerate assets
├── build.rs
├── src/
│   ├── main.rs                 # CLI, backend selection, wiring, run loop
│   ├── options.rs              # hand-rolled arg parsing (no clap)
│   ├── app.rs                  # AppState: page, face state, level, clock — pure, no Slint
│   ├── gesture.rs              # swipe/tap recogniser + unit tests
│   ├── clock.rs                # local time -> strings, uk/en, weekday/month names + tests
│   ├── i18n.rs                 # string keys -> (uk, en); provisional copy
│   ├── assets.rs               # glass manifest verify (sha256), startup log
│   └── bench.rs                # --bench-swipe: timed pager cycles, p50/p95 frame delta
├── ui/
│   ├── app-window.slint        # Window root, design canvas, pager, shared backdrop
│   ├── theme.slint             # global Theme: design size, radii, type scale, colours
│   ├── backdrop.slint          # BackdropLayer: sharp scene image + optional dim
│   ├── glass.slint             # GlassPanel + FrostPlate  (the pre-blur trick)
│   ├── face.slint              # FaceState enum, Eye, Face
│   ├── screens/
│   │   ├── home.slint
│   │   └── face-screen.slint
│   ├── widgets/
│   │   ├── status-bar.slint
│   │   ├── now-playing.slint
│   │   ├── weather.slint
│   │   ├── timer.slint
│   │   └── face-widget.slint
│   └── assets/
│       ├── backdrop-dark-800x480.png      # generated, committed
│       ├── backdrop-light-800x480.png     # generated, committed
│       ├── glass-dark-800x480.png         # generated, committed  <- the plate
│       ├── glass-light-800x480.png        # generated, committed
│       ├── frost-dark-800x480.png         # generated, committed  <- listening screen
│       ├── frost-light-800x480.png
│       ├── glass-manifest.json            # generator version, params, sha256 per file
│       └── metal/                         # copied 1:1 from design/device-ui/assets/metal
│           ├── chrome-e-48x48-r0.png      # play button (96x96 px = 48x48 logical)
│           ├── chrome-r-24x53-r12.png     # home face eyes (48x106 px = 24x53 logical)
│           └── chrome-e-22x22-r0.png      # small glyphs (cancel, mic)
└── scripts/
    ├── run-mac.sh              # cargo run with the right env
    ├── shot.sh                 # screenshot the dev window (macOS screencapture -l)
    └── build-pi.sh             # aarch64 container build (step 5, stub now)
```

Generator scripts stay in the **design** folder, next to the pipeline that already exists
(`build_prototypes.py`, `liquid_metal.py`):

```
design/device-ui/
├── gen_backdrop.py     # NEW: backdrop-dark/light-800x480.png  (+ --from <png> to import)
└── gen_glass.py        # NEW: plates + frosts + manifest, and --check
```

They write into `device-shell/ui/assets/`. Rationale: the design pipeline owns image
generation and is already Python; the shell only embeds committed output and never needs
Python to build. This keeps the Pi build (and any CI) free of Pillow.

---

## 4. Rust side

### 4.1 `main.rs` — shape

```rust
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let t0 = std::time::Instant::now();
    let opt = options::Options::parse(std::env::args().skip(1))?;

    let ui = AppWindow::new()?;                    // from slint::include_modules!()
    app::wire(&ui, &opt)?;                         // state, callbacks, timers
    assets::log_manifest();                        // one line: plate hashes
    eprintln!("device-shell: component up in {:?}", t0.elapsed());

    ui.run()?;                                     // blocks
    Ok(())
}
```

No `#[cfg]` anywhere in `main.rs`, `app.rs`, the `.slint` files or `assets` — the backend is
chosen entirely by which Cargo feature is on plus `SLINT_BACKEND` at runtime. That is the
whole point of this step: one code path, two hosts.

### 4.2 `app.rs` — the state machine, kept out of Slint

```rust
pub struct AppState {
    pub page: Page,            // Home | Face
    pub face: FaceState,       // Idle | Listening | Thinking | Speaking | Happy | Confused | Muted | Asleep
    pub level: f32,            // 0..1, mic level (synthetic in step 4)
    pub dragging: bool,
    pub page_x: f32,           // 0.0 = Home, -800.0 = Face
    pub last_input: Instant,
}

pub fn wire(ui: &AppWindow, opt: &Options) -> Result<(), PlatformError>;
```

`wire` does exactly six things, and the implementer should not add a seventh without
changing this plan:

1. Push `opt.lang`/`opt.mode` into the `Theme` and `Strings` globals, and the initial clock.
2. `ui.on_gesture(move |kind, x, y| ...)` — forward into `gesture::Recognizer`, apply the
   result to `AppState`, write `page-x`, `dragging` and `face-state` back to Slint.
3. `ui.on_face_tapped(...)` — the face widget's own `clicked`, goes to Face and sets
   `face = Listening`.
4. A `slint::Timer` at **1000 ms**, phase-aligned to the next whole second: re-render the
   clock (and re-check light/dark when `--mode auto`).
5. A `slint::Timer` at **100 ms** driving the synthetic level (step 4 stands in for the mic:
   `level = 0.45 + 0.35 * sin(t*2π*0.7) * sin(t*2π*0.13)`, clamped, plus a slow random walk)
   and the idle-drift used by `thinking`. 10 Hz is enough and costs nothing; `animate` in
   `.slint` smooths it.
6. An idle timer: 30 s with no gesture and `page != Home` → return Home (DESIGN §Navigation).
   Restarted on every gesture sample.

Blink is **not** a timer in `app.rs`: a `slint::Timer` of 3000 + rand(0..4000) ms sets
`eye-open = 0.06`, and a single-shot 120 ms later sets `eye-open = 1.0`. Two property writes
per blink, no polling, and the 120 ms motion lives in the `.slint` `animate`.

Random: no `rand` crate. Use a `SmallRng`-free `xorshift64` seeded from
`SystemTime::now().subsec_nanos()` — eight lines in `app.rs`, one unit test that it cycles.

### 4.3 `gesture.rs` — the recogniser (write this first, it has the tests)

```rust
pub const TAP_SLOP: f32 = 8.0;        // px moved before it is a drag, not a tap
pub const TAP_MAX_MS: u64 = 600;
pub const AXIS_LOCK: f32 = 1.30;      // |dx| > 1.3|dy| => horizontal
pub const COMMIT_DIST: f32 = 200.0;   // 25% of the 800 px page
pub const COMMIT_VEL: f32 = 250.0;    // px/s
pub const FLING_MIN_DIST: f32 = 64.0; // a fast flick may be short
pub const EDGE_W: f32 = 800.0;        // page width

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ev { Down(f32, f32, u64), Move(f32, f32, u64), Up(f32, f32, u64), Cancel }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Out {
    None,
    Tap { x: f32, y: f32 },
    Drag { page_x: f32 },              // live, already rubber-banded
    Settle { page: i32, page_x: f32 }, // commit/revert target; .slint animates to it
}

pub struct Recognizer {
    down: Option<(f32, f32, u64)>,     // first finger only
    locked: Option<Axis>,              // Horizontal | Vertical
    last: (f32, f32, u64),
    start_page: i32,
}

impl Recognizer {
    pub fn new(page: i32) -> Self;
    pub fn feed(&mut self, ev: Ev) -> Out;
}
```

Behaviour, exactly:

* **Multi-touch:** the first `Down` wins; a second `Down` while one is held returns
  `Out::None`. `Up`/`Cancel` of the first finger ends the gesture.
* **Axis lock** happens once, on the first `Move` that exceeds `TAP_SLOP` (8 px). Before lock,
  every move returns `Out::None` so a tap still works.
* **Vertical lock does nothing in step 4** — it must swallow the gesture (return `None` until
  `Up`, which returns `None` too). Swipe-down-for-controls and swipe-up-for-apps are steps
  beyond this one; do not stub them with a visible effect.
* **Rubber band** at the ends, applied inside `feed` so `Out::Drag.page_x` is already correct:

  ```rust
  fn band(raw: f32) -> f32 {
      let min = -(EDGE_W * 1.0);          // page 1
      if raw > 0.0            { raw * 0.25 }
      else if raw < min       { min + (raw - min) * 0.25 }
      else                    { raw }
  }
  ```
  (Resistance 0.25; the page never travels more than 200 px past either end.)
* **Commit rule** on `Up`:
  `moved = page_x - start_page*-800`; commit iff `|moved| ≥ COMMIT_DIST` **or**
  (`|vx| ≥ COMMIT_VEL` **and** `|moved| ≥ FLING_MIN_DIST`); the target page is
  `start_page + sign(moved)`, clamped to `0..=1`. Otherwise revert to `start_page`.
* **Velocity** = displacement over the last ≤100 ms of samples (keep the last sample older
  than 100 ms back; if none, use total displacement over total duration).
* `Settle` always carries an explicit `page_x` so `app.rs` never recomputes the layout.

Tests in the same file (`#[cfg(test)]`), table-driven, at least these 14 cases:
tap; tap after 9 px wobble (→ drag/revert, not tap); slow 120 px drag (→ revert);
slow 210 px drag (→ commit); fast 70 px flick (→ commit); fast 40 px flick (→ revert);
drag right from page 0 (→ revert, page_x clamped ≥ -200); drag left from page 1 (→ revert);
drag 500 px right from page 1 (→ commit to 0); vertical drag (→ no output at all);
second finger down (→ ignored); `Cancel` mid-drag (→ revert); diagonal 45° (→ vertical, no move);
`Up` with no `Down` (→ `None`, must not panic).

### 4.4 `clock.rs`

`chrono::Local::now()` → `Clock { hh, mm, date_line }`. Two locales from `i18n.rs`:
uk `"Четвер, 4 грудня"`, en `"Thursday, 4 December"`. Month and weekday names are **the
only** place localisation-by-table is allowed; they are hand-written arrays of 12 and 7, in
`i18n.rs`, marked provisional (DESIGN: prototype Ukrainian is sample copy).
`--lang uk|en`, default `uk`. Unit tests: 2026-12-04 → `"Четвер, 4 грудня"` / `"Thursday, 4
December"`; midnight formatting is zero-padded `"00:07"`; 24-hour only (no AM/PM anywhere).

### 4.5 `assets.rs`

Reads `include_str!("../ui/assets/glass-manifest.json")`, compares each listed `sha256`
against `include_bytes!` of the file itself, logs `plate ok (glass-dark aa11f0…)` or screams
and exits 1 with `--verify-assets`. **The sha256 must be of the raw PNG bytes, computed by the
generator**, so a hand-edit of an asset is caught. Implement a 40-line SHA-256 in
`assets.rs`? No — do not hand-roll a hash. Instead: the manifest stores **`crc32`** (a 15-line
table-free implementation is fine and this is not a security boundary) plus `width`,
`height`, `bytes` and `mtime-free` size. If a real hash is wanted, add
`sha2 = "0.10"` and accept one more dependency; the plan's recommendation is CRC-32 + size,
because the failure being caught is "someone edited a PNG and forgot to regenerate the plate",
not tampering.

---

## 5. `.slint` component structure

Names below are the API contract between files; the implementer may add private helpers but
must not rename or re-scope these.

### 5.1 `theme.slint`

```slint
export global Theme {
    out property <length> design-w: 800px;
    out property <length> design-h: 480px;

    out property <length> margin: 40px;      // DESIGN §Grid
    out property <length> gap: 12px;
    out property <length> r-widget: 30px;
    out property <length> r-card: 34px;
    out property <length> r-sheet: 36px;

    // dark mode, tuned against screens/dark-01-home.webp
    out property <color> fg-primary:   #f2f2f2;
    out property <color> fg-secondary: rgba(255,255,255,0.55);
    out property <color> fg-tertiary:  rgba(255,255,255,0.35);
    out property <color> glass-veil:   rgba(255,255,255,0.04);
    out property <color> glass-rim:    rgba(255,255,255,0.18);

    // type scale (DESIGN §Visual system)
    out property <length> fs-eyebrow: 15px;
    out property <length> fs-body: 20px;
    out property <length> fs-title: 24px;
    out property <length> fs-hero: 36px;
    out property <length> fs-clock: 168px;

    in-out property <bool> dark: true;   // set from Rust; light values are a v2 pass
}
```

`in-out` on `dark` so Rust can drive it from `--mode`; when `dark == false` the same globals
switch to the light values from DESIGN (a second `out property` pair selected with a ternary).
Light mode is *functional but untuned* in this step — say so in the README so nobody
"fixes" it by copying dark numbers.

Fonts: `font-family: "Inter"` everywhere. Do not embed; see §9.3.

### 5.2 `glass.slint` — the pre-blurred glass (read §8 before touching this file)

```slint
import { Theme } from "theme.slint";

// A glass panel. Renders the window-anchored pre-blurred backdrop clipped to
// its own rounded shape. Opaque: anything drawn *behind* it is hidden, which
// is why it is cheap and why nothing readable may sit behind glass.
export component GlassPanel inherits Rectangle {
    in property <image> plate;                       // 800x480 pre-blurred backdrop
    in property <length> radius: Theme.r-widget;
    in property <bool> show-rim: true;

    clip: true;
    border-radius: root.radius;
    drop-shadow-color: rgba(0, 0, 0, 0.35);
    drop-shadow-blur: 18px;
    drop-shadow-offset-y: 6px;

    // The trick. Anchoring to absolute-position means the panel needs no
    // bookkeeping from its parent: it stays correct while it or any ancestor
    // moves, because the offset is recomputed from the same layout pass.
    Image {
        x: -root.absolute-position.x;
        y: -root.absolute-position.y;
        width: Theme.design-w;
        height: Theme.design-h;
        source: root.plate;
        image-fit: fill;
    }

    Rectangle { background: Theme.glass-veil; }

    if root.show-rim: Rectangle {
        height: 1px;
        background: Theme.glass-rim;
    }

    @children
}
```

Two hard constraints that make the binding above safe (write them as comments in the file):

1. **The panel's size must not depend on its children.** Only `width`/`height` set by the
   caller (or a fixed layout). A panel whose height came from `preferred-height` of a
   `plate`-driven child could cycle through `absolute-position`.
2. **`plate` is always the same image for the whole window**, never a per-panel crop. One
   texture, one binding, no atlas to keep in sync.

And the full-screen variant used by the listening screen:

```slint
// Full-window frost. Same trick, no rounding, no shadow: the whole canvas is
// one panel, so it is the cheapest possible proof that the technique works.
export component FrostPlate inherits Rectangle {
    in property <image> plate;
    Image {
        x: -root.absolute-position.x;
        y: -root.absolute-position.y;
        width: Theme.design-w;
        height: Theme.design-h;
        source: root.plate;
        image-fit: fill;
    }
}
```

### 5.3 `backdrop.slint`

```slint
export component BackdropLayer inherits Image {
    in property <bool> dark: true;
    source: dark ? @image-url("assets/backdrop-dark-800x480.png")
                 : @image-url("assets/backdrop-light-800x480.png");
    image-fit: fill;
    width: Theme.design-w;
    height: Theme.design-h;
}
```

`@image-url` paths are relative to the `.slint` file that contains them — `ui/backdrop.slint`
→ `ui/assets/…` ✓. (`.slint` files in `ui/screens/` would need `../assets/…`; that is the
reason the asset folders sit directly under `ui/`.)

### 5.4 `face.slint`

```slint
export enum FaceState { idle, listening, thinking, speaking, happy, confused, muted, asleep }

export component Eye inherits Rectangle {
    in property <length> eye-w: 24px;
    in property <length> eye-h: 53px;
    in property <length> open: 1.0;      // 0..1 multiplier, animated by parent
    in property <bool> glow: false;
    in property <length> r-top: self.eye-w / 2;      // happy = 2px, asleep handled by parent
    in property <length> r-bottom: self.eye-w / 2;

    width: self.eye-w;
    height: self.eye-h * min(self.open, 1.0);
    border-radius: self.r-top self.r-top self.r-bottom self.r-bottom;
    // Placeholder for the liquid-metal renders: a two-stop vertical gradient
    // reads as brushed metal at 233 ppi and needs no asset. Replace with
    // @image-url once design supplies chrome-r-{24x53,72x130} (see §9.4).
    background: @linear-gradient(160deg, #fdfdfd 0%, #cfd2d6 42%, #8d9298 62%, #eef0f2 100%);
    drop-shadow-color: self.glow ? rgba(255,255,255,0.42) : transparent;
    drop-shadow-blur: self.glow ? 26px : 0px;
}

export component Face {
    in property <FaceState> state: FaceState.idle;
    in property <float> level: 0.0;
    in property <float> eye-open: 1.0;   // blink, driven from Rust
    in property <length> eye-w: 24px;
    in property <length> eye-h: 53px;
    in property <length> gap: 16px;
    in property <length> drift: 0px;     // thinking: horizontal drift from Rust
}
```

State → appearance table (implement as one `states` block of bindings, so the mapping is
readable in one place):

| state | eye-h multiplier | glow | eye-w | extra |
|---|---|---|---|---|
| idle | `eye-h * eye-open` | no | 24 | — |
| listening | `eye-h * (0.55 + 0.45 * level)` | yes | ×1.6 | eyes 72×130 in the face screen (see §5.6) |
| thinking | `eye-h * (0.9 + 0.1*sin)` + `drift` | no | 24 | slow horizontal drift, 6 px |
| speaking | `eye-h * (0.8 + 0.2*level)` | no | 24 | bounce at ~3 Hz |
| happy | `eye-h * 0.45`, `r-top: 2px` | no | 24 | arc instead of pill |
| confused | left `0.55`, right `1.0`, `r-bottom: 24px` | no | 24 | asymmetric |
| muted | `eye-h * eye-open` + 2 px dark badge top-right | no | 24 | badge = muted mic glyph |
| asleep | `2px` tall, `r-top: 1px` | no | 24 | two dashes + two `z` glyphs |

`--face-states` renders all eight side by side in an 800×480 debug layout that mirrors
`screens/dark-35-face-states.webp` for a direct comparison. That comparison is an acceptance
check, not a nicety: the reference screen is the spec for the eye shapes.

### 5.5 `screens/home.slint`

```
export component HomeScreen inherits Rectangle {
    in property <image> plate;
    in property <image> plate-dark;      // both modes, so --mode auto can switch live
    in property <string> clock-text;  in property <string> date-text;
    in property <string> location;    in property <int> battery;  in property <bool> wifi;
    in property <string> now-title;  in property <string> now-artist;
    in property <float> now-progress;
    in property <string> weather-temp; in property <string> weather-line;
    in property <string> timer-label;  in property <string> timer-text;
    in property <FaceState> face-state;
    callback face-tapped();
}
```

Layer order inside: `BackdropLayer` → `status-bar` → date → clock → four widgets. **Nothing
may be inserted between the backdrop and the widgets** — see §8.3.

Layout is absolute (`x:`, `y:` from the table in §6), not a layout chain: the prototype is
pixel-designed, and a `for`-layout would drift.

### 5.6 `screens/face-screen.slint`

```
export component FaceScreen inherits Rectangle {
    in property <image> frost;           // frost-<mode>-800x480.png
    in property <FaceState> face-state;
    in property <float> level;
    in property <string> transcript;
    callback cancel();
}
```

Layer order: `BackdropLayer` (so the page is opaque even if the frost asset is missing) →
`FrostPlate` → glow halo → `Face` (72×130 eyes) → eyebrow `● СЛУХАЮ` → transcript → bottom
row (cancel disc 64×64 + level pill 300×64).

The 15-bar meter from the prototype: x start 368, pitch 13, bar width 2, centred on the pill's
vertical centre, max height 34, each bar height `34 * clamp(level * wave[i], 0.08, 1)` where
`wave` is the fixed 15-value array `[0.25,0.55,0.9,0.6,0.35,0.8,1.0,0.7,0.45,0.85,0.6,0.3,
0.75,0.5,0.35]` (read off the prototype). This is a stub for real audio; mark it `// TODO:
level from the mic` and do not build a fake audio pipeline around it.

### 5.7 `ui/app-window.slint` — root, canvas, pager

```slint
import { Theme } from "theme.slint";
// ...
export component AppWindow inherits Window {
    in property <length> page-x: 0px;
    in property <bool> dragging: false;
    in property <bool> dark: Theme.dark;

    // 0 ms while dragging so the page tracks the finger exactly; 220 ms to settle.
    animate page-x { duration: root.dragging ? 0ms : 220ms; easing: ease-out; }

    title: "device-shell";
    background: black;

    canvas := Rectangle {
        width: Theme.design-w;
        height: Theme.design-h;
        x: (root.width - self.width) / 2;     // 1:1 canvas, black bars if the
        y: (root.height - self.height) / 2;   // KMS mode is not 800x480 (§10)
        clip: true;

        // One backdrop for the whole canvas: the scene must not slide with the
        // pages, only the content does. Also keeps the plates valid during a drag.
        BackdropLayer { dark: root.dark; }

        home := HomeScreen {
            x: root.page-x;
            width: Theme.design-w;
            height: Theme.design-h;
            clip: true;
            plate: root.dark ? @image-url("assets/glass-dark-800x480.png")
                             : @image-url("assets/glass-light-800x480.png");
        }
        face-page := FaceScreen {
            x: root.page-x + Theme.design-w;
            width: Theme.design-w;
            height: Theme.design-h;
            clip: true;
            frost: root.dark ? @image-url("assets/frost-dark-800x480.png")
                             : @image-url("assets/frost-light-800x480.png");
        }

        // Full-canvas gesture surface, above both pages.
        TouchArea {
            width: 100%; height: 100%;
            pressed  => { root.gesture(0, self.mouse-x, self.mouse-y); }
            moved    => { root.gesture(1, self.mouse-x, self.mouse-y); }
            released => { root.gesture(2, self.mouse-x, self.mouse-y); }
        }
    }

    callback gesture(kind: int, x: length, y: length);
}
```

Why this pager is correct for the glass trick: each page is a `clip: true` rectangle that
translates, and every plate inside it is offset by `-absolute-position`. So at any point of
the drag, a panel at screen x=754 shows the plate at 754 — the blur stays welded to the scene
while the panel travels. That is the property the acceptance check in §12/A5 measures.

`_{page, dragging, page-x}` are set from Rust; the `.slint` side never writes them. Adding a
timer or an animation in `.slint` that moves the page would split the source of truth — don't.

The cancel button and the face widget call back to Rust (`cancel()`, `face-tapped()`), which
sets state; the `.slint` side does not change pages by itself.

---

## 6. Geometry, measured from the prototype

`dark-01-home.webp` is 800×480. These numbers come from edge-detection on that file
(mean-luminance step profiles), not from eyeballing; ±1 px is the rim. Values marked *derived*
follow from the DESIGN grid (40 margin, 12 gap) and should be checked against the reference in
the first run.

**Home — widget row** (top edge y=329, bottom edge y=442, height **114**):

| widget | x | y | w | h |
|---|---|---|---|---|
| now playing | 40 | 329 | **287** | 114 |
| weather | 339 | 329 | **156** | 114 |
| timer | 507 | 329 | **156** | 114 |
| face | 675 | 329 | **84** | 114 |

Check: `40 + 287 + 12 + 156 + 12 + 156 + 12 + 84 = 759` → right edge 758, right margin 41. The
1 px discrepancy is the rim; treat 40 as the margin on both sides.
Gaps are exactly 12 px, which confirms the grid.

**Home — now playing internals** (*derived* from the composite, tune):

| element | x | y | w | h | note |
|---|---|---|---|---|---|
| cover | 56 | 353 | 48 | 48 | left inset 16 from the panel edge |
| title "Says" | 116 | 358 | — | 24 | 20 px SemiBold, `fg-primary` |
| artist "Nils Frahm" | 116 | 383 | — | 20 | 15 px Regular, `fg-secondary` |
| progress track | 152 | 415 | 96 | 2 | `rgba(255,255,255,0.25)` |
| progress fill | 152 | 415 | 96·p | 2 | `rgba(255,255,255,0.85)` |
| play disc | 255 | 383 | 48 | 48 | `chrome-e-48x48-r0.png` (96×96 px file) |

The measured progress line sits at y=415..417 across x≈152..248; the left inset from the
panel (40) is 112, which is why the track starts at the title's column plus 36 — keep it
aligned to the title, not to the cover.

**Home — weather / timer / face** (*derived*):

| element | x | y | note |
|---|---|---|---|
| weather icon | 359 | 353 | 24×24 |
| "Хмарно" | 391 | 355 | 15 px, `fg-secondary` |
| "3°" | 359 | 381 | 40 px Light |
| "+4°/-1°" | 471 | 391 | 15 px, right-aligned to 471 |
| timer "Паста" | 527 | 355 | 15 px, `fg-secondary` |
| timer "12:40" | 527 | 379 | 40 px Light, tabular |
| timer line | 527 | 421 | 96×2, `rgba(255,255,255,0.25)` |
| face eyes | 695, 733 | 359 | 24×53 each, gap 16, `chrome-r-24x53-r12.png` |

**Home — header:**

| element | position | note |
|---|---|---|
| "Львів" | x 40, baseline ≈ y 34 | 15 px, `fg-secondary` |
| status cluster (87% ▪ wifi ▪ battery) | right edge 760, same baseline | 15 px; glyphs 16×16, gaps 8 |
| date line | centred on x 400, y 68, height 24 | 20 px Regular, `fg-secondary` |
| clock box | **415×203 logical**, centred on (400, 197) | see below |

**The clock.** `clock-chrome-Regular-1432-168.png` is 830×406 px = 415×203 logical, rendered
from Inter Regular at 168 px with bevel padding. So in the shell the clock box is 415×203 and
the live text clock must be:

```slint
Text {
    text: root.clock-text;                 // "14:32"
    font-family: "Inter";
    font-size: Theme.fs-clock;             // 168px
    font-weight: 400;
    letter-spacing: -1px;
    horizontal-alignment: center;
    vertical-alignment: center;
    width: 415px; height: 203px;
}
```

Acceptance (A4) compares this box with the metal PNG's alpha bounding box — if they differ by
more than 3 px, the font is wrong (wrong weight, missing fontconfig, or fallback font) and
that must be fixed before any further pixel work.

**Face screen** (measured):

| element | x | y | w | h | note |
|---|---|---|---|---|---|
| eye left / right | centred at **340** and **460** | centre **155** | **72** | **130** | gap 48; glow extends ~20 px past |
| eyebrow group | centred on 400 | centre ≈ 268 | — | 20 | dot 8 px + 8 gap, 15 px SemiBold, tracking 1 |
| transcript | centred on 400 | centre ≈ 321 | max 660 | 2 lines | 36 px Medium, `fg-primary` |
| cancel disc | **211** | **384** | **64** | **64** | `chrome-e-64x64-r0.png` (128×128 px file) |
| level pill | **288** | **384** | **300** | **64** | glass-veil over frost, r 32 |
| meter bars | **368** | centre 416 | 2 each | ≤34 | pitch **13**, 15 bars |

Check: `211 + 64 + 12 + 300 = 587`, and the group is centred on 399 ✓.
Eye geometry: bright cores measured 66 px wide at y=100 and 85 px at y=120 including glow;
vertical extent including glow 84..234 at x=330. A 72×130 core with a 26 px glow reproduces
that. The eye *centre* spacing of 120 px is measured exactly (bright runs at y=100:
307–372 and 427–492).

**Night clock** (for later, measured now while the instrument is open): 176 px metal asset is
924×426 px = 462×213 logical; ink occupies y 182..387 at x=400 on `dark-08-night-clock.webp`.

---

## 7. Pre-blurred glass: how it is produced, and how it stays correct

### 7.1 Why the technique works at all

Slint has no `backdrop-filter`. A glass panel is therefore an **opaque composite**: the
pre-blurred backdrop, clipped to the panel's rounded shape, plus a white veil and a rim line.
Because the composite is opaque, whatever is drawn *behind* the panel is not blurred — it is
hidden. That is the whole trick, and it costs one textured quad per panel per frame with zero
extra work as content moves.

This has a consequence that must be enforced socially and structurally, because no compiler
will catch it (see §7.4): **glass may only be layered over the static backdrop.** Anything a
user must read or watch through a panel cannot be behind it.

### 7.2 Generation (build-time, committed output)

`design/device-ui/gen_backdrop.py` and `gen_glass.py`, Pillow 11, no network.

```python
# gen_glass.py — the blur itself
def blur(src: Image.Image, w: int, h: int, radius_px: float = 18.0) -> Image.Image:
    """Approximate a radius_px gaussian on an 800x480 image cheaply:
    quarter it, blur in the small space, scale back up. The upsample is what
    hides 8-bit banding in a dark scene, and it is ~16x cheaper than blurring
    at full resolution."""
    k = 4
    small = src.resize((w // k, h // k), Image.BOX)
    small = small.filter(ImageFilter.GaussianBlur(radius_px / k))
    return small.resize((w, h), Image.BICUBIC)
```

Pipeline, four outputs, all `800×480` RGB PNG:

| output | recipe |
|---|---|
| `backdrop-<mode>-800x480.png` | the sharp scene (generated, or imported with `--from`) |
| `glass-<mode>-800x480.png` | `blur(backdrop, 18)` then blended 4% toward white |
| `frost-<mode>-800x480.png` | `blur(backdrop, 32)`, blended 8% toward white, vignette 6% at the edges, plus a 120 px radial glow at (400,155) at 10% white |

`glass-<mode>` is the plate used by every `GlassPanel`. `frost-<mode>` is the listening
screen's full-window layer. Both are *pure functions of the backdrop and the parameters
below* — that is the invariant that keeps them correct (§7.4).

Backdrop generation (`gen_backdrop.py`) for step 4, all values fixed and seeded so runs are
byte-identical: vertical gradient `#0b0d12 → #050608`; horizon glow 60% white at y=230,
radius 260; 110 stars, `random.Random(20261204)`, radius 0.5–1.5, alpha 40–200; three ridge
polygons `#171a20`, `#101318`, `#0a0c10`, control points hand-written to echo the prototype,
each blurred 2 px. `--from <png>` copies and rescales an existing image instead, which is the
escape hatch once the owner exports the real backdrop from FigCraft.

`glass-manifest.json`:

```json
{
  "generator": "gen_glass.py",
  "version": 1,
  "params": { "plate_blur": 18, "frost_blur": 32, "downsample": 4,
              "veil": 0.04, "frost_veil": 0.08, "vignette": 0.06 },
  "files": {
    "glass-dark-800x480.png": { "w": 800, "h": 480, "bytes": 214113, "crc32": "1d3f9a20" },
    "glass-light-800x480.png": { "w": 800, "h": 480, "bytes": 198774, "crc32": "9a1b04ce" }
  },
  "source_crc32": { "backdrop-dark-800x480.png": "77c0e3a1", "backdrop-light-800x480.png": "e51f8b02" }
}
```

`gen_glass.py --check` regenerates into a temp dir and compares the manifest; exit 1 on any
difference, printing which file drifted and what the new CRCs are. That is the whole
freshness mechanism.

### 7.3 Keeping it correct when the backdrop changes

The invariant is **plate = f(backdrop, params)** and it is enforced in three places:

1. **`gen_glass.py --check`** fails when the committed plate does not match the committed
   backdrop. Run it by hand before committing design changes, and optionally add it to
   `.pre-commit-config.yaml` later (a `local` hook next to gitleaks/trufflehog; not part of
   this step, because the hook list is shared config).
2. **`assets.rs` at startup** (debug builds always, release builds with `--verify-assets`)
   checks that every embedded plate matches the manifest's CRC and byte size. A plate that
   was hand-edited or half-copied fails loudly instead of rendering a subtly wrong blur.
3. **The manifest carries `source_crc32`**, so `--check` can also tell "the backdrop changed,
   the plate did not" from "the plate was tampered with".

The failure mode this catches is the realistic one: someone edits `gen_backdrop.py` (or drops
in the owner's real export), regenerates the backdrop, forgets the plate, and the glass shows
a blur of the *old* scene. With `--check` that is a non-zero exit, and at runtime it is a
visible mismatch that the CRC guard reports by name.

### 7.4 Keeping it correct when *live* content is behind a panel

This is the case the technique cannot handle, so the rule is structural rather than
technical. Three tiers, and every glass usage must be declared as one of them:

| tier | situation | material |
|---|---|---|
| **A** | panel over the static backdrop | `GlassPanel` with the plate. Correct by construction, 0 per-frame cost. |
| **B** | panel over *static* content (a poster frame, a dimmed video still, an album cover) | a plate generated **for that screen**: `blur(backdrop + that content)`, committed as `glass-<screen>-<mode>.png` |
| **C** | panel over *live* content (scrolling covers, playing video, a live transcript) | **not allowed.** Use a solid "frost" material (opaque, `rgba` fill from the palette, no see-through), or move the panel out of the content, or dim the content and place the panel above it. Runtime blur is off the table on a Pi 4 until measured — see §14. |

Enforcement inside the shell: `GlassPanel` takes the plate as a *parameter*, so a panel can
only ever show the plate it was handed. There is no code path by which a panel could sample
whatever is behind it — the compositor never sees it. What remains is editorial: the layer
order in each screen file is written down in this plan (§5.5, §5.6) and a review of a new
screen must answer "which tier is this panel, and what is behind it?" in the commit body.

The one live thing that *is* allowed to sit over glass is the eyes and text — they are drawn
**on top**, which is the normal case (Home's face widget, the listening screen's transcript).

---

## 8. Asset pipeline and fonts

### 8.1 Copy step

`gen_glass.py` also copies the handful of metal files the shell embeds, so
`device-shell/ui/assets/metal/` is always reproducible from `design/device-ui/assets/metal/`:

```
chrome-e-48x48-r0.png     (play disc, 96x96 px = 48x48)
chrome-e-64x64-r0.png     (cancel disc, 128x128 px = 64x64)
chrome-e-22x22-r0.png     (status glyphs, 44x44 px = 22x22)
chrome-r-24x53-r12.png    (home face eyes, 48x106 px = 24x53)
```

Generated + copied output **is committed** (precedent: the repo already un-ignores
`design/device-ui/screens/*.webp` as "generated design output worth keeping"). The Pi build
must not need Python, and a reviewer must be able to see what the blur looks like in a diff.

### 8.2 Do not modify `design/device-ui/liquid_metal.py`

HANDOFF: the liquid-metal and app-icon parts of the design belong to another session. Step 4
therefore does **not** ask for new metal renders; it uses the existing ones at half size and a
Slint gradient for the enlarged listening-screen eyes (§9.4 records the request for later).

### 8.3 Fonts

* Mac: `~/Library/Fonts/Inter-*.ttf` already present; Slint resolves `font-family: "Inter"`
  through the system.
* Pi: Arch ARM ships no Inter. Install it into the OS font path —
  `sudo install -Dm644 Inter-*.ttf /usr/share/fonts/inter/` + `fc-cache -f` — and add
  `fontconfig` to the package list. Keep the TTFs (`OFL`, so redistributable) in
  `device-shell/ui/assets/fonts/` with `OFL.txt` so the deploy step is one `cp`.
* **Check, don't assume:** A4 compares the clock's ink box against the 415×203 metal box. If
  the Pi falls back to Slint's built-in font, the box is wrong by tens of pixels and the check
  fails immediately. That is the point of the check.
* Verify at implementation time whether 1.19 can embed a font in the binary (search
  `docs.rs/slint` for "font"; the compiler has grown font handling recently). If it can,
  prefer embedding and drop the fontconfig dependency; if not, the font-path route above is
  fine. Do not spend more than 15 minutes on it.

---

## 9. Builds: `/Volumes/Builds` and the Pi

### 9.1 On the Mac

```
cd "device-shell"
cargo run                    # default features = mac (winit + femtovg)
cargo run -- --lang en --mode light
cargo run -- --face-states   # 8 states side by side, for A6
cargo run -- --bench-swipe 40
```

All artefacts land in `/Volumes/Builds/device-shell/target` via `.cargo/config.toml`. Sanity
check after the first build: `du -sh /Volumes/Builds/device-shell/target` ≈ 1.5 GB and
`df -h /` shows the internal disk unchanged within a few hundred MB.

`bash` in this project runs sandboxed with no network; the **first** `cargo build` needs
crates.io, so it must run with the network permission granted (or after a
`cargo fetch` that was). After that the build is offline.

### 9.2 For the Pi (step 5 detail, but the shape must be fixed now)

Per DESIGN §Platform: never build on the Pi. Build a **native aarch64 binary inside an arm64
container** rather than cross-compiling, because `backend-linuxkms-libseat` and
`-libinput` need `libseat`/`libinput`/`libdrm`/`libgbm` headers and pkg-config files for the
target, and cross pkg-config for those is the usual 2-hour detour:

```
docker run --rm --platform linux/arm64 -v "$PWD":/src -w /src \
  -v /Volumes/Builds:/out rust:1.98-bookworm bash -c '
    apt-get update && apt-get install -y libseat-dev libinput-dev libdrm-dev libegl-dev \
        libgles-dev libgbm-dev pkg-config &&
    cargo build --release --no-default-features --features pi &&
    cp target/release/device-shell /out/device-shell/'
```

`scripts/build-pi.sh` is a stub in this step containing exactly that, plus a `--check` mode
that only prints what would run. Bookworm's glibc is older than Arch ARM's, so a binary built
there runs on Arch; the reverse does not. Note it in the script's header.

The systemd unit and Arch install (seatd, `video`/`input` groups, DRM mode) belong to step 5;
step 4 only has to guarantee that nothing in `src/` or `ui/` is Mac-specific.

### 9.3 Backend selection at runtime

`SLINT_BACKEND` picks the backend; there is no code for it.

| host | value | notes |
|---|---|---|
| Mac | unset (only `backend-winit` is compiled in) or `winit` | |
| Pi, GL | `linuxkms-femtovg` | the intended path on VideoCore VI |
| Pi, fallback | `linuxkms-software` | measure it; it may be enough for this UI and it frees the GPU for libmpv later |

The exact `linuxkms` tuning variables (DRM device, connector, mode, input seat) were **not
verifiable during planning** — the crate's docs page is a stub. Read them at implementation
time from the vendored source after the first fetch:

```
ls ~/.cargo/registry/src/*/i-slint-backend-linuxkms-1.19.1/
grep -rn "SLINT_" ~/.cargo/registry/src/*/i-slint-backend-linuxkms-1.19.1/src/ | head -40
```

Write whatever they are into `device-shell/README.md` **in the same commit**, next to the
`SLINT_DEBUG_PERFORMANCE` value that works (try `new-fps-counter,console`; if the name has
changed, `grep -rn "SLINT_DEBUG_PERFORMANCE" ~/.cargo/registry/src/*/i-slint-*/src/`). Do not
guess these strings into a systemd unit and debug them on the Pi.

---

## 10. What to measure on the Pi (step 5, listed here so step 4 builds the hooks)

Step 4 must ship the **instruments**, not just the app, or step 5 becomes guesswork.

| # | metric | how | target (to confirm, not a promise) |
|---|---|---|---|
| M1 | cold start → first frame | `Instant::now()` at `main` entry, `eprintln!` after `ui.run()`'s first frame (a 1 ms one-shot `Timer` that logs once), plus `systemd-analyze blame` for boot→shell | < 4 s total boot to usable |
| M2 | RSS at idle 60 s | `grep VmRSS /proc/$(pidof device-shell)/status` | < 120 MB |
| M3 | RSS after 50 swipe cycles | same | +< 4 MB (no leak) |
| M4 | swipe-drag frame rate | `--bench-swipe 40` logs p50/p95 frame delta; also `SLINT_DEBUG_PERFORMANCE=new-fps-counter,console` | p95 ≤ 20 ms (≥ 50 fps) |
| M5 | idle CPU with only the blink timer | `top -b -n2 -d5 -p $(pidof device-shell)` | < 10 % of one core |
| M6 | CPU during a drag | same, during `--bench-swipe` | < 60 % of one core |
| M7 | GPU/thermal | `vcgencmd measure_temp`, `vcgencmd measure_clock v3d`, `vcgencmd get_throttled` | no throttle flag |
| M8 | font metrics | A4's clock-box comparison, on the panel | ±1 px vs the Mac |
| M9 | 8-hour soak | leave it on Home overnight; M2 + M3 again | no growth, no visible drift |

`bench.rs` owns M4: it cycles `page-x` 0 → -800 → 0 at 60 Hz for N cycles, times each frame
with a `slint::Timer` of 16 ms and records the delta actually achieved, then prints
`p50/p95/max` and the wall-clock duration. It is the same binary on both hosts, which is what
makes the Mac number and the Pi number comparable at all.

---

## 11. Acceptance checks

Each one is pass/fail with a command. Run all of them before calling the step done.

**A1 — builds clean.**
`cargo build` and `cargo clippy --all-targets -- -D warnings` on the Mac, then
`cargo build --release --no-default-features --features pi` in the arm64 container; both
succeed with no warnings. `cargo fmt --check` passes.

**A2 — it runs.** `cargo run` opens a 800×480 window, titles `device-shell`, and stays up. No
panic on a second launch (which happens on winit when a stale window state exists).

**A3 — geometry.** Screenshot with `scripts/shot.sh`, then a small Python comparison against
`screens/dark-01-home.webp` (Pillow only, no new tooling) that asserts, per widget from §6:
edge positions within **±3 px** and mean luminance error inside each widget rect **≤ 8/255**.
Report the whole table, not just pass/fail — a table of deltas is what the next iteration
needs. The clock and the four widget rects are compared on **chrome** (panel edges, rim,
veil), not on typography.

**A4 — the clock is really Inter.** Render `14:32`; compute the ink bounding box of the Text
element (`--capture` a screenshot and trim) and compare with
`magick clock-chrome-Regular-1432-168.png -trim -format "%wx%h+%X+%Y" info:`. Width, height
and offset each within **±3 px**. This is the font-resolution test.

**A5 — glass is anchored, not dragged.** Start a drag, capture at 50 % with
`--capture-at-gesture 0.5`, and assert that the backdrop's brightest ridge line is
*continuous* across a panel's left rim: sample the 9 pixels immediately outside and inside the
rim at the same y, and require `|ΔL| < 12`. If the plate were offset-wrong, the ridge would
jump by the page offset and this fails by a mile.

**A6 — the face matches its reference.** `cargo run -- --face-states` produces a layout that
matches `screens/dark-35-face-states.webp`: 8 states, same order, eye shapes per the table in
§5.4. Human check, one screenshot, no automation.

**A7 — gestures.** `cargo test` runs the 14 cases from §4.3 and all pass. Plus a manual pass:
a tap on the face widget opens the face screen; a slow 100 px drag reverts; a 250 px drag
commits; a fast 70 px flick commits; dragging right at Home rubber-bands and springs back; a
vertical drag does nothing.

**A8 — the settle animation.** From commit to rest takes 220 ms ± 20 ms (eyeball against a
screen recording is acceptable; do not build a timing harness).

**A9 — idle return.** Leave the face screen alone for 30 s → back to Home, `face = Idle`.

**A10 — assets fresh.** `python3 design/device-ui/gen_glass.py --check` exits 0 on a clean
tree; touch a byte in `backdrop-dark-800x480.png` → exits 1 and names the file.

**A11 — runtime guard.** `cargo run -- --verify-assets` exits 0; corrupt the committed
`glass-dark-800x480.png` (append a byte) → exits 1 with the file name.

**A12 — no Mac-isms.** `grep -rn "cfg(target_os" src/ ui/` returns nothing;
`grep -rn "std::process\|Command::new" src/` returns nothing.

**A13 — target dir.** `cargo metadata --format-version 1 | grep -o '"/Volumes/Builds/[^"]*"'`
shows the target dir on the SSD, and `du -sh ~/Library/Caches/cargo` did not grow by more than
a few MB after a clean build.

**A14 — README is true.** Follow `device-shell/README.md` verbatim on a clean shell (fresh
terminal, no env set): every command in it works, including the flags table and the note about
the `linuxkms` env variables found in §9.3.

---

## 12. Spikes — do these first, in this order, each with a stop point

The two things this plan could be wrong about are small and cheap to test. Do them before
writing the screens, each in a throwaway file, and do not proceed on a failed spine.

**S0 — `absolute-position` inside a moving clip (30 min).** One `.slint` file: an 800×480
image, a rounded `clip: true` rectangle over it whose `x` animates 0→300 and back on a 2 s
timer, and inside it an `Image` with `x: -root.absolute-position.x`, `width: 800px`. Gate: the
image inside the moving panel must appear *frozen against the window* (i.e. the panel behaves
like a hole in a card over a static photo), not dragged along. Run it on the Mac **and** on the
Pi with `linuxkms-femtovg` if the Pi is already imaged; on the Mac alone is enough to start.
If this fails: fall back to explicit `in property <length> plate-x;` set from the parent, and
add a debug assertion `plate-x == -absolute-position.x` in `--glass-debug`. Cost: one afternoon,
and it is the difference between a clean design and a fragile one.

**S1 — rounded clipping is really rounded (10 min, same file).** Set `border-radius: 30px` on
that panel and confirm the corners clip the image (not a square clip with a rounded outline).
If rounded clip does not work in 1.19, the fallback is per-panel *baked* plates with alpha
(`gen_glass.py --patch w x h r`), which is also the Stage-B optimisation — see §14 risk 3.

**S2 — 30 min, the plate looks right.** Take `screens/dark-01-home.webp`, run the §7.2
pipeline on a hand-drawn stand-in backdrop, and put one `GlassPanel` next to the prototype
crop at 1:1. Gate: at normal viewing distance the panel reads as glass over the scene, not as
a grey box. Tune `veil` (0.02–0.08) and `plate_blur` (12–24) here, then freeze those numbers
into the manifest.

**S3 — 15 min, fonts.** Confirm `font-family: "Inter"; font-size: 168px; font-weight: 400`
renders `14:32` into 415×203 ± 3 px on the Mac (§11/A4's comparison, done by hand). If it does
not, the problem is the weight (the metal asset is `Regular`, not `ExtraLight`) — fix it now,
because every subsequent pixel measurement depends on it.

Only after S0–S3: write `gesture.rs` + tests, then the screens, then `app.rs` wiring.

---

## 13. Risks and things deliberately left unverified

1. **`absolute-position` in a binding (S0).** Supported property, but the *cycle* question
   (a child reading its parent's absolute position) is the kind of thing that either works or
   panics at compile time. S0 answers it in 30 minutes. Fallback designed (§12 S0).
2. **`image-default-formats`.** `@image-url` PNG embedding normally just works, but the
   feature exists and the default feature set does not include it, which is suspicious enough
   to check on the first run. If the plate renders blank, the 3-line fallback is
   `slint::Image::load_from_path()` in Rust plus `in property <image> plate` — and then the
   assets must be deployed next to the binary on the Pi (note that in the README).
3. **Fill rate for the plate.** Each panel draws an 800×480 texture clipped to a small shape.
   Four panels = 4× full-screen overdraw. On VideoCore VI that should be ~1.5 Mpix/frame, fine
   at 60 Hz, but it is the one *performance* risk in the design. If M4 fails: switch to
   per-panel baked patches (`gen_glass.py --patch`), which draw 287×114 instead of 800×480 and
   are also what a "Stage B" would want. Do not optimise before M4 says so.
4. **KMS mode ≠ 800×480.** The plan centres a 1:1 canvas with black bars. If the real panel's
   native mode is 1024×600, centred 1:1 looks wrong and the answer is *not* to scale the
   canvas live (that would need every plate re-blurred at the new size) but to pick the
   800×480 mode in the KMS configuration, which is a step-5 decision. Record the panel's
   actual modes (`modetest -c`) before step 5 starts.
5. **`animate page-x { duration: dragging ? 0ms : 220ms; }`.** Conditional duration is the
   standard Slint idiom for "no animation while dragging", but confirm in S0-adjacent testing
   that 0 ms really snaps rather than interpolating over one frame. If it lags, the alternative
   is two properties (`page-x-drag`, `page-x-settle`) with a `dragging ? a : b` binding.
6. **Light mode is untuned.** Deliberate. Every light colour in `theme.slint` is a guess
   derived from DESIGN's description ("morning fog"); the acceptance checks only cover dark.
   Say so in the README so the next person does not think it is finished.
7. **No real eyes.** The listening-screen eyes are a Slint gradient, not liquid metal. Request
   from the design owner: `chrome-r-72x130-r36.png` and `chrome-r-34x64-r17.png`, both at 2×
   (144×260 and 68×128), rendered by `liquid_metal.py` — which is another session's file, so
   file it as a request, do not edit it. The swap is one line in `face.slint`.
8. **Battery / Wi-Fi are fake.** `battery-percent` defaults to 87 and `wifi` to true, matching
   the prototype. Marked `// TODO: real state` and not read from anything.
9. **Voice is absent, by design.** The listening screen shows a canned transcript and a
   synthetic level. Do not wire a microphone in this step; that is step 6-7 work and it will
   change the shape of `app.rs`.
10. **Slint licence.** The dependency is `GPL-3.0-only OR royalty-free-2.0 OR software-3.0`.
    The crate already declares `GPL-3.0-or-later` per the repo's precedent (`ytm-helper`), so
    there is no decision to make now — but whoever owns the product should pick a Slint licence
    before shipping publicly. Flagged, not blocking.

---

## 14. Commit plan

Five commits, in order, each green on its own. Stage explicitly (never `git add -A`), commit
through a private index because the working tree is shared:

```bash
GIT_INDEX_FILE=/tmp/devshell.index git read-tree HEAD
GIT_INDEX_FILE=/tmp/devshell.index git add device-shell/Cargo.toml device-shell/Cargo.lock ...
GIT_INDEX_FILE=/tmp/devshell.index git commit -m "feat(device-shell): ..."
```

1. `chore(device-shell): scaffold Slint crate with mac and pi features`
   `Cargo.toml`, `Cargo.lock`, `build.rs`, `.cargo/config.toml`, empty-but-compiling
   `main.rs` + `app-window.slint`, root `.gitignore` line.
2. `feat(device-shell): pre-blurred glass plates generated from the backdrop`
   `design/device-ui/gen_backdrop.py`, `design/device-ui/gen_glass.py`, the six PNGs,
   `glass-manifest.json`, `src/assets.rs` (+ the `--check` path).
3. `feat(device-shell): glass panel and backdrop components`
   `theme.slint`, `glass.slint`, `backdrop.slint`, plus the S2 comparison screenshot in the
   commit body (not in the tree).
4. `feat(device-shell): home screen with live clock and idle face`
   `home.slint`, the five widgets, `clock.rs`, `i18n.rs`, metal copies.
5. `feat(device-shell): face screen and swipe pager`
   `face-screen.slint`, `face.slint`, `gesture.rs` + tests, `app.rs` wiring, `bench.rs`,
   `README.md`, `scripts/`.

Commit 5 is the only big one; if the gesture tests take long, split it into
`gesture.rs + tests` and then the screens, and keep both green.

`git push` stays blocked (HANDOFF #2). Leave the commits local and say so when reporting.

---

## 15. One-paragraph handover

Build `device-shell/` as a single Rust binary with Slint `=1.19.1`, `mac` and `pi` features,
`target-dir` on `/Volumes/Builds`. Prove `absolute-position`-anchored pre-blurred plates first
(S0); everything else in the glass design depends on that one binding. The plates are
generated from the backdrop by Pillow in `design/device-ui/` and committed, and their freshness
is enforced by `gen_glass.py --check` plus a CRC list the binary verifies at startup — the
blur is *never* computed at runtime, and content behind a panel is hidden rather than blurred,
which is why nothing readable may sit behind glass. Geometry comes from the measured table in
§6, not from taste. Gestures live in a tested Rust state machine and only ever write
`page-x`, `dragging` and `face-state`. The Mac build is the reference; the same source builds
for the Pi with `--no-default-features --features pi`, where `SLINT_BACKEND=linuxkms-femtovg`
and `--bench-swipe` give the numbers step 5 needs.
