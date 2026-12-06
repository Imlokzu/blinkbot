# Driving the real app with a finger (`--drive`)

`--drive <out-dir>` runs the normal app window and takes commands on stdin,
one per line. Every action goes through real window pointer events, the same
path as the touch panel, so taps hit the same TouchAreas a person would. After
each command the app settles, a screenshot is saved as
`<out-dir>/NNN-<command>.png` at **800×480**, and one JSON line is printed.
Screenshot pixels are tap coordinates: what you see at (x, y) is what
`tap x y` presses.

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

## Testing like a user

Start on Home with no `go`: a person only has taps, swipes and the rail. Look
at every screenshot before choosing the next tap, the way a person looks at the
screen. Record where you hesitated, mis-tapped or could not find something.
The voice side (wake word, answers) is not wired to the shell yet, so voice
tasks can only be judged from the face and answer screens.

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
