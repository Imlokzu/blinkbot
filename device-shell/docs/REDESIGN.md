# Native 5-inch design

The default app draws the speaker layout on a 1280 × 720 logical canvas. Other
window sizes fit the canvas without changing its aspect ratio. Text, shapes,
controls, rows and masks are Slint items. Pictures, fonts and reusable blur
plates are packaged separately; a reference screenshot is never a runtime
background or an input surface.

The four redesign modules follow the design manifest order. The route table
contains only hit bounds and destination metadata. System, music, video and
apps use codes 1–18, 101–128, 201–215 and 301–321 respectively. Escape and a
rightward left-edge swipe return to the last screen. The front layer forwards
navigation and supported media actions to the existing native state and playback
adapters. The central touch surface forwards timer, alarm and settings touches
to their owning components. `--legacy-ui` is available for old diagnostics.

The dark styles reflect the supplied dark references. Tour fixtures show a
particular selected state without mutating clock alarms, the music queue,
accounts or a running player. Podcast artwork and metadata can be presented,
but the existing shell does not supply a separate live podcast backend.

## Isolated visual capture

Run on a desktop build with a graphics-capable window backend:

```sh
export CARGO_TARGET_DIR=/Volumes/Builds/cargo-target/device-shell
export CARGO_HOME=/Volumes/Builds/cargo-home
export TMPDIR=/Volumes/Builds/tmp
cd device-shell
cargo run -- --tour-out /Volumes/Builds/tmp/dot/impl-qa
```

`--tour` defaults to `redesign-captures` in the current folder. Capture opens the
same Slint front end, at 1280 × 720, with fixed test inputs and English copy.
It does not wire the device control, weather, playback or voice adapters.
Every screen is captured as a PNG in its own area subfolder.

Onest is bundled under the SIL OFL in `ui/redesign/assets/brand/`. The Turn
mark is shared by the boot screen and the native window icon. The only reused
legacy design assets are compact compatibility fixtures for the diagnostic UI,
which no longer depend on ignored files from the developer's checkout.
