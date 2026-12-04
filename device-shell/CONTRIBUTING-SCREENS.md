# Contributing Screens to `device-shell`

This guide is the recipe for building a new screen in `device-shell/` in parallel with other workers without causing merge conflicts or breaking the glass/gesture architecture.

All code, `.slint` identifiers, comments, and commit messages in `device-shell/` must be **English only**. Ukrainian lives only in `device-shell/i18n/uk/LC_MESSAGES/device-shell.po`.

---

## 1. File Layout & Naming

Create **one `.slint` file per screen** under `device-shell/ui/screens/`:

| Artifact | Convention | Example |
|---|---|---|
| Screen file | `ui/screens/<slug>.slint` (matches `ROWS` slug in `design/device-ui/build_prototypes.py`) | `ui/screens/timers.slint` |
| Screen component | `export component <PascalCase>Screen inherits Rectangle` | `export component TimersScreen inherits Rectangle` |
| Screen data global (optional) | `export global <PascalCase>Data { ... }` inside the same file | `export global HomeData { ... }` |
| Route variant | `snake_case` / lowercase matching `<slug>` in `ui/routes.slint` | `timers` (`Route.timers`) |
| i18n context | `<slug>` or short screen key in `@tr(...)` and `.po` `msgctxt` | `@tr("timers" => "Pause")` |

### Required screen interface (pushed routes)

Every screen mounted inside `ui/router.slint` takes `plate`, emits `back()`, and handles taps forwarded from `AppWindow`:

```slint
export component ExampleScreen inherits Rectangle {
    in property <image> plate;
    callback back();

    // Screen content...

    public function tapped(x: length, y: length) {
        // Hit-test buttons in page coordinates (0..800, 0..480).
    }
}
```

> [!IMPORTANT]
> **Do not add a full-screen `TouchArea` inside a screen.** `ui/app-window.slint` owns a single top-level `TouchArea` covering the 800×480 canvas that feeds `src/gesture.rs` and `src/nav.rs`. A competing `TouchArea` inside a screen steals pointer events and breaks edge-back swipes and paging. Always implement `public function tapped(x: length, y: length)` instead.

---

## 2. Geometry & Visual Reference

1. Find your screen in `design/device-ui/build_prototypes.py` (`ROWS` at the bottom lists every `(fn, title, slug)`).
2. Open the matching 1:1 800×480 reference image at `design/device-ui/screens/dark-NN-<slug>.webp` (and `light-NN-<slug>.webp` for structure, though dark mode is the tuned baseline).
3. Copy exact `(x, y, width, height, cornerRadius)` and font `(fontSize, fontStyle, letterSpacing)` values from `build_prototypes.py` using explicit `x:` and `y:` coordinates. Do not replace pixel-positioned layouts with `VerticalLayout`/`HorizontalLayout` where elements would drift by >3 px.
4. Minimum readable font size is `15px`; always set `font-family: "Inter";` (embedded from `ui/assets/fonts/Inter-{Light,Regular,Medium,SemiBold}.ttf`).
5. **2× Metal assets:** files in `ui/assets/metal/*.png` are rendered at 2× pixel resolution. Always give `Image` an explicit `width` and `height` at **half** the PNG's pixel dimensions (for example, `48px` × `48px` for `chrome-e-48x48-r0.png`, which is `96×96` px).
6. **Icons:** use `Icon` and `IconKind` from `ui/icon.slint` (Lucide 24 px stroke paths matching `build_prototypes.py` `ICONS`). If you need another icon from `ICONS`, add its variant to `IconKind` in `ui/icon.slint` at the end of the enum.

---

## 3. Theme & Motion Tokens

Import tokens from `../theme.slint` and `../motion.slint` — never hardcode theme colours or raw bezier curves.

### `Theme` (`ui/theme.slint`)

- Canvas & grid: `Theme.design-w` (`800px`), `Theme.design-h` (`480px`), `Theme.margin` (`40px`), `Theme.gap` (`12px`), `Theme.r-widget` (`30px`), `Theme.r-card` (`28px`).
- Mode & inks: `Theme.dark` (`bool`), `Theme.fg`, `Theme.fg-muted`, `Theme.fg-faint`, `Theme.solid`, `Theme.on-solid`.
- Glass & shadow: `Theme.glass-top`, `Theme.glass-bottom`, `Theme.glass-rim`, `Theme.shadow`.
- Face & eye: `Theme.eye-top`, `Theme.eye-bottom`, `Theme.eye-glow`.
- Type sizes: `Theme.fs-eyebrow` (`15px`), `Theme.fs-body` (`20px`).

### `Motion` (`ui/motion.slint`)

- Reduced-motion toggle: `Motion.reduced-motion` (`bool`).
- Durations: `Motion.micro` (`90ms`), `Motion.snappy` (`160ms`), `Motion.standard` (`240ms`), `Motion.deliberate` (`340ms`), `Motion.blink-half` (`60ms`), `Motion.drift` (`1800ms`), `Motion.glint` (`1400ms`).
- Easings (valid Slint 1.19.1 `easing` properties): `Motion.ease-snappy`, `Motion.ease-standard`, `Motion.ease-deliberate`, `Motion.ease-blink-in`, `Motion.ease-blink-out`, `Motion.ease-drift`.

Rules:
- Animate only `x`, `y`, `width`, `height`, `opacity`, or colours inside `animate` blocks. Never bind `animation-tick()` on idle screens.
- Bind `visible: self.opacity > 0.01` on hidden sheets/overlays so Slint skips painting them.
- Never animate `page-x` or `push-x` in `.slint`; `src/nav.rs` drives them via `Spring1D`.

---

## 4. Glass & Layering Rules

Slint has no runtime `backdrop-filter`. `GlassPanel` (`ui/glass.slint`) draws a window-anchored pre-blurred `plate` offset by `-root.absolute-position.{x,y}` inside a rounded clip.

Two non-negotiable constraints:
1. **Explicit size on `GlassPanel`:** always pass `width` and `height` (never let size depend on children's `preferred-width`/`preferred-height`, or `absolute-position` can cycle).
2. **One window plate:** pass `plate: root.plate` straight through; never create per-panel cropped images.

Because `GlassPanel` is **opaque**, follow the three glass tiers (`docs/PLAN.md` §7.4):
- **Tier A (static backdrop):** use `GlassPanel { plate: root.plate; ... }`. Pushed screens already sit over `BackdropLayer` in `ui/app-window.slint`, so **do not** instantiate `BackdropLayer` or `StatusBar` inside a pushed screen.
- **Tier B (static scrim):** used on the face screens (`FrostPlate` + `glass-face-<mode>-800x480.png`).
- **Tier C (over live/scrolling/video content):** **not allowed.** Use flat solid surfaces (`FLAT` in `build_prototypes.py`: `#1C1C1F` / `#2C2C30` in dark mode) or move glass panels outside the live area.

---

## 5. Strings & i18n (`@tr` and `.po`)

Never write hardcoded user-visible strings without `@tr`.

1. In `.slint`, wrap every visible string with a screen context:
   ```slint
   text: @tr("timers" => "Pause");
   ```
2. Add the Ukrainian translation in `device-shell/i18n/uk/LC_MESSAGES/device-shell.po`, grouped under `# --- <context> ---` so parallel workers do not collide:
   ```po
   # --- timers ---
   msgctxt "timers"
   msgid "Pause"
   msgstr "Пауза"
   ```
3. Dynamic strings fed from Rust (like dates in `src/clock.rs`) belong in Rust i18n tables, not `.slint` literals.

---

## 6. Registering a New Screen

Keep shared-file edits minimal and isolated on their own lines so parallel branches merge cleanly:

1. **`device-shell/ui/routes.slint`**: append the new variant at the **end** of `export enum Route { ... }`. Never reorder existing variants.
2. **`device-shell/ui/router.slint`**:
   - Add `import { MyScreen } from "screens/my-screen.slint";`.
   - In `public function tapped(x: length, y: length)`, add:
     ```slint
     if Shell.route == Route.my_route { my_route.tapped(x, y); }
     ```
   - Add (or replace the `PlaceholderScreen` block with) one block separated by a blank line:
     ```slint
     my_route := MyScreen {
         visible: Shell.route == Route.my_route;
         plate: root.plate;
         back => { root.back(); }
     }
     ```
3. **`device-shell/ui/app-window.slint`**: only touch this file if your screen adds a new `<Name>Data` global that Rust must write — import it and add it to `export { Theme, Shell, HomeData, Route, ... }`.
4. **`src/nav.rs` and `src/app.rs`**:
   - `src/nav.rs` handles every `Route` generically (`open_route()`, `close_route()`, `Effect::RouteClosed` via `push_x`) — **you do not need to edit `src/nav.rs` when adding a pushed `Route`.**
   - `src/app.rs` forwards `ui.on_navigate(|route| ...)` and `ui.on_back(|| ...)` for every `Route` generically. You only need Rust wiring (with the lead) when populating a new `<Name>Data` global or handling screen-specific callbacks.

---

## 7. Note on the Face Screen (`ui/screens/face-screen.slint` & `ui/face.slint`)

`ui/screens/face-screen.slint` and `ui/face.slint` currently implement a minimal placeholder (`idle`, `listening`, `thinking`, `speaking`, eyebrow, and cancel button). To finish the face screen (`dark-02-listening.webp` .. `dark-04-answer.webp` and `dark-35-face-states.webp`):

1. Extend `export enum FaceState` in `ui/face.slint` with `happy`, `confused`, `muted`, `asleep`, and add their branches to the existing state table in `Face` (matching `build_prototypes.py` `face()` and `dark-35-face-states.webp`).
2. In `ui/screens/face-screen.slint`, add the live transcript text and the `300×64` level pill (`x: 288px; y: 384px; radius: 32px`) driven by `Shell.level`.

---

## 8. Worked Example: `ui/screens/home.slint`

Compare `device-shell/ui/screens/home.slint` with `home_content()` in `design/device-ui/build_prototypes.py` and `design/device-ui/screens/dark-01-home.webp`:

1. **Root component & state boundary:**
   - `HomeScreen` inherits `Rectangle` (transparent, because `AppWindow` renders `BackdropLayer` behind the pager and `StatusBar` at top right).
   - Dynamic fields live in `export global HomeData` (written by Rust in `src/app.rs` / `src/clock.rs`), while global bot state (`face-state`, `level`, `eye-open`, `page-vel`) is read from `Shell`.
   - `plate` is passed in from `AppWindow`; callbacks `navigate(Route)` and `open-face()` notify `AppWindow` -> `src/app.rs` -> `src/nav.rs`.
2. **Exact prototype geometry:**
   - Location (`x: 40px; y: 21px`), date line (`y: 70px`), `MetalClock` centred at `y: 82px` (digits `h0`, `h1`, `m0`, `m1` because Slint cannot slice strings).
   - Four widgets at `y: 330px`, height `114px`, `12px` gaps:
     - `NowPlayingWidget` (`x: 40px`, `288×114`)
     - `WeatherWidget` (`x: 340px`, `156×114`)
     - `TimerWidget` (`x: 508px`, `156×114`)
     - `FaceWidget` (`x: 676px`, `84×114`)
   - Each widget (`ui/widgets/*.slint`) inherits `GlassPanel` with `plate: root.plate` and explicit `width`/`height`. Notice `NowPlayingWidget` sizes its 2× play-disc metal PNG to `48px × 48px`.
3. **Strings:**
   - Weather condition uses `@tr("home" => "Cloudy")` and timer label uses `@tr("home" => "Pasta")`, matched by `msgctxt "home"` entries in `i18n/uk/LC_MESSAGES/device-shell.po`.
   - `HomeData.date-line` is formatted by `src/clock.rs` (`Lang::Uk` / `Lang::En`).
4. **Tap hit-testing:**
   - Instead of per-widget `TouchArea`s, `HomeScreen` exposes `public function tapped(x: length, y: length)` and checks each widget's `(x, y, width, height)` box, firing `root.open-face()` for `face` and `root.navigate(Route.*)` for the other widgets.

---

## 9. What NOT to Touch

Do **not** modify any of these from a screen branch:
- `device-shell/Cargo.toml`, `device-shell/Cargo.lock`, `device-shell/build.rs`, `device-shell/.cargo/config.toml`
- `device-shell/src/main.rs`, `src/app.rs`, `src/clock.rs`, `src/gesture.rs`, `src/nav.rs`, `src/spring.rs`
- `device-shell/ui/glass.slint`, `ui/backdrop.slint`, `ui/status-bar.slint`, `ui/motion.slint`, `ui/theme.slint`, `ui/clock.slint`, `ui/clock-glyphs.slint`
- `device-shell/ui/assets/*` (generated by `device-shell/scripts/gen_assets.py`)
- `design/device-ui/build_prototypes.py`, `design/device-ui/liquid_metal.py`, `design/device-ui/screens/*`

---

## 10. How the Lead Builds, Tests, and Verifies Screenshots

After merging your screen file and route registration, the lead validates with:

```bash
cd device-shell

# Unit tests + Slint UI compilation (both languages/modes)
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check

# Interactive Mac run (default: uk + dark)
cargo run
cargo run -- --lang en --mode light

# Asset manifest check (if any asset changed)
python3 scripts/gen_assets.py --check

# Raspberry Pi 4B KMS build (inside arm64 bookworm container, see docs/PLAN.md §9.2)
cargo build --release --no-default-features --features pi
```

For visual verification, the lead captures the running 800×480 window on the route (`dark` mode first) and compares it against `design/device-ui/screens/dark-NN-<slug>.webp`, checking widget/panel edges within **±3 px** and verifying that `GlassPanel` blur remains anchored during edge-back swipes.
