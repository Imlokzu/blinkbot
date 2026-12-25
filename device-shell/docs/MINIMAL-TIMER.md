# Minimal timer preview

The desktop example owns one window and one input surface. It has no route,
audio, service connection or saved state. The existing shell timer is unchanged.

From `device-shell` on the Mac with the Builds volume mounted, use the same
translation catalog as the shell. The example compiles its own Slint root, so
the bundle path must be set **when building** for Ukrainian.

```sh
export CARGO_HOME=/Volumes/Builds/cargo-home
export CARGO_TARGET_DIR=/Volumes/Builds/cargo-target/device-minimal
export TMPDIR=/Volumes/Builds/tmp
export SLINT_BUNDLE_TRANSLATIONS="$PWD/i18n"
export CARGO_BUILD_JOBS=2
cargo test --locked --example minimal_timer
cargo run --locked --example minimal_timer -- --lang en
cargo run --locked --example minimal_timer -- --lang uk --calm
cargo run --locked --example minimal_timer -- --capture "$CARGO_TARGET_DIR/en"
cargo run --locked --example minimal_timer -- --lang uk --capture "$CARGO_TARGET_DIR/uk"
cargo run --locked --example minimal_timer -- --bench
```

Pull along the arc and release to start. Hold the right end to extend the
scale to three hours. Pull again to replace a countdown. The two controls
pause or resume, and cancel. At zero, dismiss the eyes or start one more minute.

## Drawing and motion

`ui/minimal/kit.slint` holds the palette, Onest type sizes, fixed digit slots,
rib arc and buttons. Buttons expose hit tests in their parent's coordinates.
The preview forwards pointer events in the 1280 × 720 canvas, including when
the window is resized. The timer drawing owns no input surface.

Slint 1.19.1 preserves velocity when a native spring is retargeted. This
gesture also adds velocity to each crossed rib, moves a wave back through the
lit ribs, and couples the scale to the selection. `motion.rs` advances all
of them together at 240 Hz, independent of redraws. `timer.rs` counts integer
ticks and accepts the same steps from a monotonic clock or a scripted drag.
Slint receives the lift model and scalar frame values. `--calm` snaps springs
to their targets and suppresses the idle hint animation and release wave.

## Replaying a drag

`--capture DIR` uses a graphics-capable desktop and synthetic window events.
It overwrites the named PNGs in DIR. The reference moments are `open`,
`pulling`, `running`, `done` (200 ms after zero) and `settled` (1.2 s).
Extra frames show `release`, `split`, `paused` and `maximum`. The script also
checks the time and button responses. It advances the real countdown in
simulated time, skipping the middle of long waits.

`--bench` sweeps the pointer back and forth along the arc. After a 500 ms
warm-up it reports 240 intervals between render starts, plus elapsed time
between Slint's before/after rendering notifications. The latter excludes
presentation and does not measure GPU completion. Both describe the host
running the example. Measure separately on the speaker.
