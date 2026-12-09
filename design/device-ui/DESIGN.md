# Device UI: design decisions

The touch screen on the bot itself: a 4" 800x480 panel driven by Slint on a
Raspberry Pi 4B (4 GB). This is separate from the 320x240 `/screen` web stage
described in the root `DESIGN.md`.

- Source: `build_prototypes.py` generates `device-ui-prototypes.figcraft`
  headless. Edit the script, not the file, and rebuild.
- Previews: `device-ui-prototypes.png` (all 72 screens at 0.4 scale) and
  `screens/<mode>-<nn>-<name>.webp` (one per screen, 1:1).
- Status: prototypes, approved direction on 2026-12-04. Not built yet.

## Context that drives everything

- **The screen is glanced at, not held.** It sits on a desk 0.5-1.5 m away.
  At ~233 ppi, 15 px is the smallest text we allow; primary content is 20 px
  or more; the clock is 150-176 px.
- **The bot is a character first.** Its face (two pill eyes) is on every
  screen, so you always know whether it is idle, listening, thinking or
  asleep. The face replaces status icons for anything about the bot itself.
- **Voice comes first, touch confirms.** Every screen must make sense without
  touching it; touch is for corrections, controls and things voice is bad at
  (scrubbing, sliders, choosing from a list).

## Visual system

- **Depth comes from layers, not colour.** There are three planes:
  1. *Backdrop*: a monochrome atmospheric scene (night sky with ridges in
     dark mode, morning fog in light mode). It never carries information.
  2. *Glass*: content panels. The backdrop behind them appears blurred
     (pre-blurred image trick, since Slint has no live blur), with a lighter
     top edge, a hairline rim and a soft drop shadow.
  3. *Solid*: the one primary action or active state on a screen (white in
     dark mode, near-black in light mode).
- **Monochrome chrome.** Two broad UI colour passes were tried and rejected.
  Owner-approved exception (2026-12-06): launcher clock faces may use one chosen
  hue (including a wallpaper-derived hue), with contrast-mapped light-mode ink.
  This personalizes the large clock without recolouring navigation or widgets.
  Metal stays neutral; no rainbow or blue-to-purple gradients on clock faces.
- **Urgency comes from scale and contrast.** The alarm uses a huge clock,
  a solid knob and a full-width control instead of a red screen.
- **Type: Inter** (OFL, bundled with the app). ExtraLight for large
  numerals, Regular/Medium for body, SemiBold for titles. Use tabular
  figures for anything that ticks. Eyebrow labels are upper case only when
  they contain no single-letter words: "Крок 1 з 3" in capitals reads as
  "1 3 3".
- **Grid:** 40 px outer margin and 12 px gaps. Corner radii: 30 for widgets
  and tiles, 34-36 for cards and sheets, height/2 for pills. Corner
  smoothing 0.6. Touch targets are at least 56 px; primary buttons are
  64-88 px.
- **Two modes, chosen by time of day.** Light from sunrise to sunset, dark
  otherwise. The night clock is always dark.

## Screens

Thirty-six screens per mode, in seven groups. Numbers match `screens/`.

Core loop:
1. **Home**: the date, a very large clock, then four glass widgets (now
   playing, weather, the next timer, and the face). Tapping the face starts
   a conversation.
2. **Listening**: the backdrop frosts over, the eyes grow and glow, the
   live transcript is centred, and a level meter sits next to a cancel
   button.
3. **Thinking**: the eyes look up and to the side, the transcript dims, and
   a progress pill names what the bot is doing, so a slow answer doesn't
   look like a hang.
4. **Answer**: the spoken text on the left, a rich card on the right, and
   follow-up chips. The face shrinks into a capsule because the content
   matters now.
5. **Controls** (swipe down): 2x2 toggles plus two tall sliders for
   brightness and volume, which work by touch.

Time:
6. **Alarm ringing**: the only screen that demands an action. Swipe to stop
   (hard to hit by accident) or a large snooze button.
7. **Timers**: a ring for the main timer, other timers listed, and pause,
   +1 min and stop.
8. **Night clock**: no glass, no blur, about 35% white on black, the eyes
   closed, and the next alarm. It is for sleeping beside, not looking at.
9. **The day**: a morning briefing. A one-paragraph summary on the left and
   a timeline on the right, with the next event marked.

Music client (YouTube Music behind it, as `ytmusic.py` today):
10. **Music home**: "continue" and "mixes" rows of large covers. The second
    row runs under a glass mini player, which signals that the page scrolls
    and keeps playback one tap away on every music screen.
11. **Now playing**: large artwork, scrubbable progress, transport and
    volume.
12. **Album**: the cover and a play/shuffle pair on the left; the track list
    on the right, with the playing track as a glass row and an equaliser
    mark in place of its number.
13. **Queue**: the current track pinned as a glass row, drag handles on the
    rest, and shuffle and repeat at the top.
14. **Lyrics**: synced lines. The current line is large and solid, and its
    neighbours fade with distance (`lyrics.py` already fetches them).
15. **Search**: voice-first. The query pill shows what was heard, type chips
    filter, the best match is a large card, and songs are listed beside it.

Video client (our own front end for YouTube, not the YouTube app). These
screens use real Creative Commons videos fetched by `fetch_video_assets.py`:
titles, channels, view counts, durations, thumbnails, avatars and banners are
real (credits in `assets/video/CREDITS.md`). YouTube's search listing has no
likes, subscriber counts or reliable dates, so the screens leave them out
rather than invent them. Comments on screen 25 are sample text.

The video client is deliberately **flat and bold**, unlike the rest of the
UI: solid surfaces instead of glass, no backdrop, bold titles, two large
cards per row on the feed, and 44-96 px controls. Thumbnails are busy and
colourful, and glass over them only adds noise. Controls drawn on top of
video are dark discs without blur.

Find:
16. **Feed**: a search pill you can speak into, category chips, and two
    large cards per row with channel avatars and bold two-line titles. The
    next row peeks in at the bottom, so the feed reads as scrollable.
17. **Search**: the spoken query, filters ("over 20 min", "4K") and result
    rows. The bot adds a short note to the best match, taken from facts it
    has (length, quality), which is where it beats a plain client.
18. **Subscriptions**: a row of channel avatars, where a dot marks new
    uploads, then today's new videos.
19. **Channel**: the real banner fading into the page, avatar, name, a
    subscribe button, tabs and the channel's videos.
20. **Shorts**: a vertical clip in the middle of the landscape screen, its
    own blurred copy filling the sides, up/down buttons on the left (no
    vertical swipe needed), and actions on the right. No CC-licensed Shorts
    turned up, so this frame is a crop of a regular video.
21. **Library**: continue watching (thumbnails with a progress line) and
    playlists drawn as stacks, including one the bot keeps ("Для бота: на
    вечір").

Watch:
22. **Player**: always black with white controls, in both modes, because
    video is the content and the chrome must not tint it. Captions and
    video settings sit top right. Skippable SponsorBlock intervals use a
    restrained amber tint only on the timeline, distinguishing them from
    chapters and buffered progress. Controls remain white on dark translucent
    discs in both themes; the primary play button has no metal texture.
23. **Video settings**: a glass sheet over the dimmed video. It holds
    quality capped to the screen, speed, Ukrainian/English subtitles, sponsor skipping
    and audio-only, which turns the screen off for music and podcasts.
24. **Watch page**: the video, title, channel with a subscribe button,
    like/dislike, "Переказати" and save. Up next is on the right.
25. **Comments**: the video and its real description on the left; comments
    in a glass sheet on the right, with "comment by voice" as the main action.
26. **Bot summary**: the bot retells a 24-minute lecture in 40 seconds and
    shows the whole series, so you can jump to the part you need. This is
    the reason to build our own client: the bot can read the transcript.

Apps:
27. **All apps** (swipe up): a 6x2 grid of glass icons, with the store in
    the corner and paging dots below.
28. **Store**: one featured app with a solid install button, then popular
    apps as rows with open/get actions.
29. **App page**: the icon, name, size and install button; a plain
    description; screenshots; and "what the app can see" written as
    sentences (microphone: no, the bot handles commands), not as a
    permission list. This follows the store's trust rule: show actual
    access before install.
30. **Shopping list** (an app in use): check off by touch, add by voice. The
    face sits in the voice panel because the bot is the input method.
31. **Converter**: unit chips, two value cards with a swap button, and a
    large keypad, because numbers are faster to tap than to dictate.

System:
32. **Message**: a glass banner over whatever is on screen, with a single
    "Відповісти" action that replies by voice.
33. **Offline**: says plainly what does not work and lists what still does
    (clock, alarms, timers, cached music), with retry and Wi-Fi settings.
34. **First start**: the face says hello, and a QR code pairs a phone. The
    QR card is paper-white in both modes because scanners need the quiet
    zone.
35. **Settings**: sections in a glass column on the left, details on the
    right. The display page has the theme (auto/light/dark), auto
    brightness, the night clock schedule and the backdrop.
36. **Face states**: idle, listening, thinking, speaking, happy, confused,
    mic muted, asleep. This is the reference for the eye animation.

### Shared rules for content screens

- Real covers and thumbnails appear only inside their own frames; the
  chrome around them stays monochrome. Music screens still use abstract
  monochrome art as stand-ins.
- Durations and "live" badges are dark pills on the picture in both modes,
  because they sit on images, not on the UI.
- Lists use 56-64 px rows. The active row is a glass pill, not a colour.
- Before the repo is published, check `assets/video/CREDITS.md`: the
  thumbnails are CC-licensed, but channel avatars and banners are not, and
  they are embedded in `device-ui-prototypes.figcraft` and `screens/`.

## Navigation

- Tap the face, or say the wake word, to talk.
- Swipe down from the top for controls; swipe up from the bottom for apps.
- Swipe from the left edge to go back. After 30 s idle, the screen returns
  home. After 3 min idle, or from 22:00 to 07:00, it switches to the night
  clock.
- Long-press a widget to edit the home screen. Not drawn yet.

## Motion (spec for the build)

- Eyes blink at random every 3-7 s (120 ms). While listening, their height
  follows the audio level. While thinking, they drift slowly. While
  speaking, they bounce with syllables.
- Sheets and banners slide from their edge in 240 ms ease-out and fade the
  scrim in.
- The night clock has no motion other than the minute change; blinks stop.

## Engineering notes for Slint

- **No live blur in Slint.** The backdrop is static per mode, so glass
  panels use a pre-blurred copy of the backdrop clipped to each panel's shape.
  This costs nothing per frame, and must be proven in a small prototype
  before building the real panels.
- All strings are i18n keys (uk and en). The Ukrainian text in the
  prototypes is sample copy, not source strings.
- Ship Inter's static weights (Thin to Bold) with the app; don't rely on
  system fonts.
## Platform: OS, shell and app tiers

Decisions settled on 2026-12-04:

- **Board:** Raspberry Pi 4B (4 GB). Orange Pi 5 (8 GB) is postponed until
  mainline kernel Panthor and Mesa >= 24.1 are ready.
- **OS:** Arch Linux ARM (`aarch64`), no desktop. Because it is a rolling
  release, freeze updates and test them on a test Pi first.
- **Shell:** No KDE, GNOME, X11 or Wayland. The Slint app *is* the shell:
  Slint's `linuxkms` backend (DRM/KMS + `libinput`), launched as a `systemd`
  unit, with GPU access via `seatd`.
- **Video:** `libmpv` rendered into Slint's GL layer via a rendering notifier,
  using hardware decode at 720p.
- **Apps:** The old HTML store (5 apps) is dropped; apps are rewritten in
  Rust + Slint across two tiers:
  - *Tier 1 (system apps):* compiled directly into the shell binary.
  - *Tier 2 (store apps):* `.slint` UI loaded by `slint-interpreter` with
    logic compiled to WASM (`Rust -> wasm32`, run in `wasmtime`), gated by
    permissions from a manifest. No `.so` plugins, and no separate processes
    on KMS.
- **Browser:** Yes (decided 2026-12-04). Servo embedded in Slint
  (experimental, `examples/servo` in the Slint repo) with `cage` + `cog` as
  fallback; video playback always goes through `libmpv`. Servo sources and
  its `target/` live on the external SSD.
- **Builds:** Cross-compile inside an `arm64` Docker container on the Mac
  with outputs on the external SSD (`/Volumes/Builds`) — never build on the
  Pi. If Servo is included, budget 15-20 GB for `target/`.

