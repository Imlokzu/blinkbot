# Porting the minimal screens

The approved playable screens are JavaScript on a 1280 x 720 canvas. Each one
becomes a pair of files here. Copy look, texts, motion and gestures; do not redesign.

## No builds

Never run cargo, rust-analyzer or any other full build: it overloads the
development Mac. One build happens at the end, for all screens together. Check with

    scripts/check_minimal.sh <screen>

It runs your unit tests with plain rustc and compiles your Slint file with a
prebuilt interpreter, both in seconds.

## Files

- `ui/minimal/<screen>.rs`: all state, motion and hit testing. Only `std` and
  `super::motion`. No Slint types, clock, threads, files or network, so it can be tested alone.
- `ui/minimal/<screen>.slint`: drawing only. No `TouchArea`, no `animate`, no timers,
  no `animation-tick()`. Imports `kit.slint` and nothing from other screens.
- `ui/minimal/<screen>_view.rs`: the thin bridge that copies the Rust frame into the
  Slint struct and models. It is the only file not checked before the final build, so
  keep it mechanical and free of decisions.
- `i18n/minimal/<screen>.po`: Ukrainian for every `@tr` string of the screen.

`timer.rs` and `timer.slint` are the reference for style and precision. Where they
differ from the contract below, the contract wins for new screens.

## Contract

`<screen>.rs` for a screen called Radio:

    pub struct Radio { .. }
    impl Radio {
        pub fn new(calm: bool) -> Self;          // sample data comes from here
        pub fn step(&mut self);                   // one tick of 1/240 s (motion::STEP)
        pub fn down(&mut self, x: f64, y: f64);   // 1280 x 720 design coordinates
        pub fn drag(&mut self, x: f64, y: f64);
        pub fn up(&mut self);
        pub fn frame(&self) -> RadioFrame;        // plain numbers, bools, Strings, Vecs
        pub fn quiet(&self) -> bool;              // true when nothing moves, so drawing can stop
    }
    #[derive(Clone, Debug, PartialEq)]
    pub struct RadioFrame { .. }

`<screen>.slint`:

    export struct RadioFrame { .. }               // same field names, kebab-case
    export component MinimalRadio inherits Rectangle {
        width: 1280px; height: 720px;
        in property <RadioFrame> state;           // plus one `in property <[..]>` per list
    }

`<screen>_view.rs`:

    use super::radio::Radio;
    pub fn show(ui: &crate::System, radio: &Radio)  // sets `radio-state` and its models on the root

The root component `System` declares one property per screen, named `<screen>-state`,
and one per list, named `<screen>-<list>`. List yours in your report. Reuse a
`VecModel` and update changed rows; do not allocate a new model on every frame.

## Rules

- All springs use `motion::Spring` with the constants of the original: `new S(x, k, z)`
  is `Spring::new(x, k, z)`. `calm` is reduced motion.
- Canvas text is placed by baseline, Slint by box. Convert like `timer.slint`
  (`y: baseline - height / 2 - font-size * 0.3325` with centred text). Digits that change use `FixedDigits`.
- Slint has no path for each frame for free: draw arcs, waves and curves with a few
  `Path`s whose commands come from Rust, or with repeated rectangles. No blur, no shaders,
  no per-pixel work. The target is an Orange Pi 5.
- Visible words are `@tr("<screen>" => "...")`. Rust never holds user-visible sentences,
  only sample names, titles and numbers. Leave about 30% room for Ukrainian.
- Touch areas at least 96 x 96. Keep x 440..840 below y 676 and everything above y 34 free:
  the system's own gestures start there.
- Do not edit `kit.slint`, `motion.rs`, `mod.rs`, `timer.*` or another screen's files.
  Helpers live in your own file; mention the ones worth sharing.
- English only in code and comments. No git commands: the lead commits.

## Slint traps

- `a.mix(b, k)`: `k` is the share of `a`. The canvas `rgb(a, b, k)` gives it to `b`, so swap them.
- An element without `x` is centred in its parent. Give text with a fixed `width` an `x`.
- A number joined into a string uses the language's decimal separator: Ukrainian writes `0,5`
  and breaks path commands. Use `MoveTo` / `ArcTo` elements or build the string in Rust.
- Rounded clipping needs `border-radius` bound inside the component that sets `clip`.

## Tests

In `<screen>.rs`: every gesture reaches its result, limits hold, an interrupted motion
continues from where it is, `calm` jumps, `quiet()` becomes true at rest.
