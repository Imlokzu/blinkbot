# Device UI: handoff (2026-12-04)

Written to the SSD because the Mac's internal disk was full (ENOSPC).
Copy to `design/device-ui/HANDOFF.md` in the repo and commit once there is room.
Repo: `/Users/hhh/projects/maintained/claude bot`. Design: `design/device-ui/DESIGN.md`.

## Decisions made with the owner

| Topic | Decision | Status |
|---|---|---|
| Board | Raspberry Pi 4B (4 GB). Orange Pi 5 8 GB postponed: needs mainline kernel (Panthor) + Mesa >= 24.1. | decided |
| OS | **Arch Linux ARM** (aarch64), no desktop. Rolling release: freeze updates, try them on the test Pi first. | decided |
| Shell | **No KDE / GNOME / X11 / Wayland.** Our Slint app *is* the shell: Slint `linuxkms` backend (DRM/KMS + libinput), systemd unit, GPU access through `seatd`. | decided |
| Video | libmpv rendered into Slint's GL layer (rendering notifier), hardware decode, 720p. | decided |
| Apps | **Old HTML store dropped** (5 apps). Rewrite in Rust + Slint. Tier 1: system apps compiled into the shell. Tier 2: store apps = `.slint` loaded by `slint-interpreter` + logic as WASM (Rust -> `wasm32`, `wasmtime`), permissions from the manifest. No `.so` plugins, no separate processes on KMS. | decided |
| Browser | **Yes.** Servo embedded in Slint (`examples/servo` in the Slint repo, experimental); web apps stay simple HTML, video always via libmpv. Fallback `cage` + `cog`. Servo sources and `target/` live on the SSD. | decided 2026-12-04 |
| Builds | On the external SSD (`/Volumes/Builds`). Cross-compile in an arm64 Docker container on the Mac, never on the Pi. Servo alone needs 15-20 GB of `target/`. | decided |
| Style | Deep monochrome, colour only with a written reason; video client flat and bold. Another session added liquid metal + coloured app icons (see DESIGN.md). | decided |

## What exists

Committed on `main`, **not pushed**: `985796f7` .. `c8bb2cff` (later commits from
other sessions may sit on top).

- `design/device-ui/build_prototypes.py` - generates `device-ui-prototypes.figcraft`
  headless (FigCraft CLI). 36 screens x 2 modes. Edit the script, not the file.
- `device-ui-prototypes.png` overview + `screens/<mode>-<nn>-<name>.webp` (72).
- `DESIGN.md` - design system, every screen, navigation, motion, Slint notes.
- `fetch_video_assets.py` - real CC YouTube metadata/thumbnails (search listing,
  no cookies); `assets/video/videos.json` + `CREDITS.md`; images gitignored.

Not committed: `Virtual Bot/video_votes.py` (Return YouTube Dislike client).
Owner paused the feature - do not continue without asking. Plan was a
`show_dislikes` setting (off by default), `/api/video/votes`, offline tests.

Not mine, leave alone: changes in `Virtual Bot/main.py`, `video_control.py`,
`static/screen/app-icons.js`, and the liquid-metal / app-icon parts of the design.

## Blocked

1. ~~Internal disk full~~ Freed to 27 GB on 2026-12-04 (build outputs and caches removed).
2. `git push` -> 403 from relay.mirasim.ai: reconnect GitHub in mirasim
   (Settings > Linked accounts).
3. ~~`DESIGN.md` out of date~~ Updated 2026-12-04: section "Platform: OS, shell and app tiers".

## Next steps, in order

1. Free disk, push, commit this file into the repo.
2. Update `DESIGN.md` + memory (`bot-hardware-plan.md`): Arch, Slint shell, app tiers, builds on SSD.
3. ~~Owner: browser app yes/no.~~ Yes, Servo (2026-12-04). Prove `examples/servo` builds and runs on the Mac first.
4. Slint shell skeleton on the Mac (winit): home, face, gestures. Prove the
   pre-blurred glass trick first (no live blur in Slint).
5. Same binary on the Pi 4B, Arch on a **separate SD card** (the current Debian 13
   card runs litellm/hermes/docker/node). Measure start, memory, fps.
6. libmpv: one video in the Slint layer; check yt-dlp still gets streams
   (anonymous extraction asks for sign-in: PO-token plugin or a bot account,
   cookies in the agents' vault).
7. Native package format (manifest + `.slint` + WASM, host API with
   permissions). First app Converter (no network/storage), then Shopping list
   (storage + voice), then the other three.

## Gotchas

- FigCraft CLI: `/Users/hhh/.local/share/figcraft-cli/figcraft-cli` (`run`,
  `render`, `export`); node ids sequential from 2; `image.place` creates no
  node; `dropShadow` takes `offset: [x, y]`.
- Inter 4.1 static weights must be in `~/Library/Fonts`.
- Shared working tree: commit through a private index
  (`GIT_INDEX_FILE=/tmp/x git read-tree HEAD; git add <files>; commit`), never `git add -A`.
- `/Volumes/Shared` is exFAT: keep build dirs inside `/Volumes/Builds` (APFS image).
