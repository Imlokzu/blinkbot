# App icon sources and licenses

Every PNG here is rendered by `device-shell/scripts/gen_app_icons.mjs` from the
vendored SVGs in `src/`. Edit the script, not the PNGs. Fetched from npm on
2026-12-05.

| Set | Version | License | Where | Used for |
|---|---|---|---|---|
| [Simple Icons](https://simpleicons.org) (`simple-icons` on npm) | 16.39.0 | CC0-1.0 (`src/brand/LICENSE-simple-icons.md`) | `src/brand/*.svg` | brand marks of real services |
| [Lucide](https://lucide.dev) (`lucide-static` on npm) | 1.88.0 | ISC (`src/glyph/LICENSE-lucide.txt`) | `src/glyph/*.svg` | glyphs of our own apps |
| [resvg-js](https://github.com/thx/resvg-js) (`@resvg/resvg-js`) | 2.6.2 | MPL-2.0 | not vendored, generation time only | SVG → PNG renderer |

## Icons

| PNG | Source | Drawing |
|---|---|---|
| `youtube.png` | Simple Icons `youtube` | the red mark (#FF0000) on a white disc with a faint rim |
| `youtube-music.png` | Simple Icons `youtubemusic` | the red mark (#FF0000) filling the disc, white showing through |
| `telegram.png` | Simple Icons `telegram` | the blue mark (#26A5E4) filling the disc, white plane |
| `spotify.png` | Simple Icons `spotify` | the green mark (#1ED760) filling the disc, black waves |
| `alarm.png` | Lucide `alarm-clock` | red gradient disc, white glyph |
| `hourglass.png` | Lucide `hourglass` | orange |
| `weather.png` | Lucide `cloud-sun` | sky blue |
| `calendar.png` | Lucide `calendar-days` | teal |
| `notebook.png` | Lucide `notebook-pen` | yellow |
| `note.png` | Lucide `sticky-note` | yellow |
| `checklist.png` | Lucide `list-checks` | green |
| `convert.png` | Lucide `arrow-left-right` | violet |
| `gear.png` | Lucide `settings` | grey |
| `tomato.png` (Focus) | Lucide `target` | pink |
| `home.png` | Lucide `house` | indigo |
| `radio.png` | Lucide `radio` | dark system disc |

## Trademarks

Simple Icons' CC0 covers the SVG files, not the brands. YouTube, YouTube Music,
Telegram and Spotify are trademarks of their owners; the marks are used only to
show the user which service an app opens, in the services' own colours, without
changes to the marks (see `src/brand/LICENSE-simple-icons.md` and Simple Icons'
`DISCLAIMER.md`). Check each brand's guidelines before the repo or a device ships
publicly.
