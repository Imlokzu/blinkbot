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
| `go ROUTE` | jump to a screen by slug (debug shortcut, a user cannot do this) |
| `help` / `quit` | list commands / close the app |

Lines starting with `#` are ignored, so a test can be a commented script file:
`$B --lang uk --mode light --drive out/ < task-3.txt`. stdin EOF closes the app.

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
