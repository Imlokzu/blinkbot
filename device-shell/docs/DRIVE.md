# Driving the real app with a finger (`--drive`)

`--drive <out-dir>` runs the normal app window and takes commands on stdin,
one per line. Add `--size 1280x720` to exercise the physical panel aspect ratio
(the default remains `800x480`). The canvas keeps a 480 px logical height and
scales with the window; its width expands to fit without letterboxing. Pointer
commands and screenshots use **window pixels**, not internal canvas coordinates,
so multiply a logical control's coordinates by 1.5 at `1280x720`. `back` and
`rail` adapt automatically to the window size.
Every action goes through real window pointer events, the same
path as the touch panel, so taps hit the same TouchAreas a person would. After
each command the app settles, a screenshot is saved as
`<out-dir>/NNN-<command>.png` at the selected window size, and one JSON line is printed.
Screenshot pixels are tap coordinates: what you see at (x, y) is what
`tap x y` presses.

> **Use a scratch config.** The app loads and saves the launcher (clock face,
> widgets) in `$XDG_CONFIG_HOME/blink`, which defaults to the owner's
> `~/.config/blink`. A swipe on the clock during a drive run changes the
> owner's saved face. Run drives with a throwaway directory:
> `XDG_CONFIG_HOME=/Volumes/Builds/tmp/drive-cfg device-shell --drive ...`
> (seed `drive-cfg/blink/launcher.json` to pick a starting face).

```bash
B=/Volumes/Builds/claude-bot/shell/target-lead/release/device-shell
printf 'tap 180 390\nback\nrail\nstate\nquit\n' | $B --lang uk --drive /tmp/run1
```

```text
{"ready":true,"screen":[800,480],"out":"/tmp/run1","hint":"type help"}
{"n":1,"cmd":"tap 180 390","ok":true,"shot":"/tmp/run1/001-tap.png","route":"music","page":"pushed","face":"idle",...,"quiet":false,"mic_on":true,"playing":true,"track":"Нічний трамвай"}
```

## Commands

| Command | What it does |
|---|---|
| `tap X Y` | press and release, like a finger tap |
| `long X Y [MS]` | long press, default 700 ms |
| `swipe X0 Y0 X1 Y1 [MS]` | straight drag, default 220 ms |
| `back` | edge swipe from the left edge (system back) |
| `rail` | edge swipe from the right edge (opens the quick rail) |
| `wait MS` | let time pass (timers, animations) and screenshot |
| `shot [NAME]` | screenshot only |
| `state` | JSON state only, no screenshot |
| `go ROUTE` | jump to a screen by slug; hyphens and underscores both work (debug shortcut) |
| `video ID` | open and play a real YouTube video by its 11-character ID in the watch screen |
| `say "TEXT"` | submit a local voice command without audio input |
| `ring alarm` / `ring timer [SECS]` | trigger an alarm or start a short timer (debug shortcuts) |
| `media play "TITLE" "ARTIST"` | start the demo media source |
| `media pause\|next\|prev\|stop\|seek P` | control the active media source |
| `ambient` / `wake` | enter or leave the ambient screen |
| `help` / `quit` | list commands / close the app |

Lines starting with `#` are ignored, so a test can be a commented script file:
`$B --lang uk --mode light --drive out/ < task-3.txt`. stdin EOF closes the app.

Home editing starts with `long 360 200`; swipe down from the top edge to
open the quick menu. Use an isolated `XDG_CONFIG_HOME` when driving the
editor so saved layouts do not overwrite the owner's launcher settings.
The Music catalog now loads YouTube Music; without a selected track the
Now Bar is absent rather than showing sample playback.

## The state fields

`route` (the pushed screen slug or `none`), `page` (`home`, `face` or
`pushed`), `face` (bot face state), `push_x` / `page_x` (navigation offsets),
`dark`, `quiet` (Do not disturb), `mic_on`, `playing`, `track`.
Embedded YouTube playback also reports `video_frame` (a decoded frame is in the
Slint scene), `video_playing`, and `video_progress` (0–1).

## Testing like a user

Start on Home with no `go`: a person only has taps, swipes and the rail. Look
at every screenshot before choosing the next tap, the way a person looks at the
screen. Record where you hesitated, mis-tapped or could not find something.
The voice side (wake word, answers) is not wired to the shell yet, so voice
tasks can only be judged from the face and answer screens.

## YouTube failure diagnostics

Video settings has a **Diagnostics** row, also reachable from Settings → Video.
It shows the last 20 events (newest first, five per page), whether the cookie
file is present, the loadable libmpv library path, and the yt-dlp version. Refresh probes
the installed dependencies again. No cookie contents are displayed.

Failed catalog, search, channel, comments, library, lyrics, and playback requests
show a translated category and a single redacted detail line. Retry repeats the
failed operation rather than navigating away. libmpv client, software renderer,
and asynchronous playback errors are also reported. Network operations have bounded
deadlines; yt-dlp search/resolve has a 30-second process deadline and is killed
and reaped on timeout.

Production events are JSON lines in `~/.local/state/blink/youtube.log`
(`$XDG_STATE_HOME/blink/youtube.log` when set) and on stderr. Each has a timestamp,
operation, media ID when applicable, duration in milliseconds, result, category,
and sanitized detail. Rotation starts at approximately 1 MiB and retains three
archives. URLs and authentication-bearing details are redacted before truncation.

For a deterministic **real** missing-cookie error without modifying an account,
set `BLINK_NO_AUTO_FETCH=1`, point `BLINK_YOUTUBE_COOKIES` to a nonexistent path,
and drive `go video-subscriptions`. Use isolated `XDG_CONFIG_HOME`,
`XDG_STATE_HOME`, and `BLINK_YOUTUBE_CACHE` directories for screenshots. Retry
must append another event and return to an actionable error, not a spinner.

## Embedded video (Mac and Pi)

Playback uses dynamically loaded libmpv in-process (`vo=libmpv`,
`force-window=no`), never the mpv executable. Missing libmpv or missing software
render symbols reports the existing `mpv_missing` diagnostics category, with no
external-window fallback. `BLINK_LIBMPV` selects an explicit library path (and
can point to a nonexistent path to exercise that failure).

On macOS install mpv with Homebrew; the default path is
`/opt/homebrew/lib/libmpv.dylib`. On Raspberry Pi OS install the distro libmpv
runtime (`libmpv2`, or `libmpv1` on older releases). No headers or link-time
libmpv are required to build. The existing `--no-default-features --features pi`
build uses the same software path under Slint linuxkms/femtovg, without X11 or
Wayland. Actual Pi performance still needs hardware validation.

The render-update callback wakes a dedicated render thread. Software RGB0
frames are converted to opaque RGBA in three reusable SharedPixelBuffers;
only the newest frame is delivered by a 30 Hz UI timer. Surfaces match the
watch area (400×225) or player (800×480), bounded to 854×480 and 30 fps.
Posters remain until the first decoded frame. Audio-only playback disables
the video track and does not create a window. Pause, seeking, volume, captions,
speed, progress, and SponsorBlock use the same in-process client.

Muted smoke test (the app alone reads the existing cookie file):

```bash
osascript -e 'set volume output muted true'
export BLINK_YOUTUBE_COOKIES="$HOME/.config/blink/youtube/cookies.txt"
export BLINK_NO_AUTO_FETCH=1
printf 'video jNQXAC9IVRw\nwait 5000\nstate\nshot watch\ntap 200 150\nwait 1000\nshot player\nquit\n' \
  | "$B" --lang en --drive .context/embed
```

`mpv_embed` in the YouTube log records successful software-renderer startup;
`mpv_frame` records the first frame delivered to the UI after a source change.
Use `BLINK_LIBMPV=/nonexistent/libmpv` with the same drive command to verify
the dependency error. Keep the Mac muted afterwards.

Quality changes resolve independently of active playback, using a clone of the
active YouTube client so the standby resolver shares its signed-in RustyPipe
session rather than constructing a signed-out client. A second, muted
libmpv client renders into its own three-buffer software mailbox. After its
first frame, an exact seek synchronizes it to the live clock; a post-seek
frame within 150 ms of that clock is required before changing the visible
mailbox and audio ownership. Failure keeps the original player and shows a
translated, short-lived quality notice. A newer selection or departure from
watch/player/settings cancels and frees the standby client. Native subtitle
replacement and video-track toggles avoid reloading the active stream.

Driver replies include `timestamp_ms`, `video_position` (seconds),
`video_switching`, `video_loading`, and `video_buffering`. Capture repeated
`wait 80` / `shot switch-N` commands during resolution and synchronization;
`video_frame` must remain true, positions must advance, and the captured
video regions must continue changing. stderr `player_switch` lines record
the old/new clocks at promotion. Loading uses a once-prepared monochrome,
blurred thumbnail; buffering keeps the live picture and adds only a thin
ring. Reduced motion holds that ring still; both player modes remain dark.



## Touch player verification

Fullscreen video and controls occupy x=0..736 beside the dock; letterboxing
is black. Controls are white, shadowed glyphs with invisible 56 px targets:
back `(52,52)`, captions `(620,52)`, settings `(684,52)`, rewind `(256,240)`,
forward `(480,240)`. Play/pause is centred at `(368,240)` with a 72 px target.
`press` holds an icon at 90% scale and 70% opacity without a background flash;
moving outside its target or releasing clears that feedback. Active captions
have a small white underline, not a disc.

Background side thirds accept double-tap ±10 seconds; `double X Y` emits two
real pointer taps 100 ms apart and captures the icon/text over a light radial
wash (120 ms in, 400 ms hold, 250 ms out). Use `(120,240)` / `(612,240)` to
avoid the transport buttons. The center toggles playback when controls are
visible. A first tap with hidden controls reveals them; playback hides them
after 3 seconds without interaction. Drag the progress band at y=410,
x=32..704 to scrub; release commits the preview position.

Video settings stays over live frames and offers quality capped to the 480 px
panel, five playback rates, Ukrainian/English captions, SponsorBlock, and a
persisted cookie-browser choice. Safari falls back to Firefox and discovered
Zen profiles; None disables automatic refresh. Only a `sign_in` resolve failure
attempts one export-and-retry. Export diagnostics are discarded, unrelated
domains removed, and the final cookie file is private (0600).

Driver state includes `video_hud`, `video_captions`, `video_quality`,
`video_speed`, `video_subtitle`, and `video_ripple` for behavioral assertions.

`press X Y`, `move X Y`, and `release X Y` send individual real pointer
events. Use `press 180 410`, `move 220 410`, `move 320 410`, then
`shot scrub-preview` to inspect the thicker timeline and time bubble while
the finger remains down; `release 320 410` commits the seek.
## Unified Control Center

The top-edge pull and the rail's Controls shortcut show the same component,
layout, and device state. The centered grid uses 100 px cells with 12 px gaps:
six square toggles, two 1x2 vertical sliders, and a 2x2 media tile. Drag sliders
vertically. Mute silences the output volume and restores the previous level;
Microphone controls input separately. Night mode shares the Night clock setting.

Long-press a tile for 600 ms (or tap Edit) to arrange controls. Drag a tile onto
another to reorder, tap its minus badge to remove, and use + to open the tray
of available controls. Done atomically writes `blink/controls.json` under
`XDG_CONFIG_HOME` (default `~/.config`); Cancel or dismissing the sheet restores
the pre-edit layout. Failed saves keep the editor open. Empty layouts are valid.

For the default layout on the Controls screen, tile centers are: media
`(204,212)`, brightness `(372,212)`, volume `(484,212)`, Wi-Fi `(596,156)`,
Mute `(596,268)`, Quiet `(148,380)`, Night `(260,380)`, Mic `(372,380)`,
Output `(484,380)`. Sheet coordinates are 28 px farther right with the dock on.
Use isolated `XDG_CONFIG_HOME` directories for both themes when collecting
screenshots or testing persistence; never write the owner's saved layout.
