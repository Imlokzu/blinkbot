# Live user test B: Maksym (music), Olena (privacy), cross-cutting pass

**Date:** 2026-12-05. **Build:** `/Volumes/Builds/claude-bot/shell/target-lead/release/device-shell`
(prebuilt, not rebuilt), driven with `--drive` (see `device-shell/docs/DRIVE.md`).
**Method:** every run starts fresh on Home. Only `tap`, `long`, `swipe`, `back`, `rail` and `wait`
were used, never `go`. Each screenshot was viewed before the next tap was chosen, and the
script was then extended and rerun from Home. Runs: `--lang uk` dark (default), `--mode light`
(`o5-light`, `m-light`) and `--reduced-motion` (`x-reduced`).
**Evidence root:** `OUT = /Volumes/Builds/claude-bot/shell/usertest/live-b/`. Each run folder holds
`script.txt` (the exact commands), the numbered PNGs (800x480, pixel = tap coordinate) and
`stderr.txt`. Contact sheets: `sheet-anim.png`, `sheet-misc.png`, `sheet-m2.png`.
**Static-pass hypotheses checked:** `usertest-b.md` (personas 4-5 + cross-cutting) and the
cross-cutting parts of `usertest-a.md`.

Voice is not wired to the shell, so voice tasks are judged only by what the screens show.

---

## 1. Summary

Score: 1 = cannot do it, 5 = smooth. Taps count every touch action, including `rail` and `back`.

| Persona | Task | Result | Taps | Score | Top issue |
|---|---|---|---|---|---|
| 4 Maksym | T1 Resume a mix in two taps from Home | **Pass with friction** | 2 | 3 | Home widget shows ▶ and the wrong cover while music plays; its play disc opens Music instead of playing. |
| 4 Maksym | T2 Control playback (pause, scrub, skip, volume) | **Fail** | — | 1 | Now Playing can't be reached by touch. Only pause and next on the mini player work; scrub and volume can't be reached. |
| 4 Maksym | T3 Queue + Lyrics via the rail | **Fail** | — | 1 | On Music the rail shows «Тихо»/«Мікрофон», not Queue/Lyrics. Its music context only applies on Now Playing, which can't be reached. |
| 4 Maksym | T4 Search for an album (voice/screen) | **Fail** | — | 1 | The search button only pulses. Album and Search can't be reached. |
| 4 Maksym | T5 Cached music when Wi-Fi drops | **Fail** | 4 | 1 | Turning Wi-Fi off changes nothing outside the rail: status bar still shows Wi-Fi, no offline screen, nothing marked as cached. |
| 5 Olena | T1 Pair the phone without typing | **Pass with friction** | 4 | 4 | The QR sheet is good, but the first-run Setup flow can't be reached from a running device, so it could not be tested live. |
| 5 Olena | T2 Audit privacy, memory, wipe | **Pass with friction** | 4-8 | 3 | «34 факти» shows 4; a deleted fact leaves a hole; the mic-off text is cut off and keeps an unslashed icon; «Забути все» leaves history at «30 днів»; Settings closes itself after 30 s. |
| 5 Olena | T3 Check Store permissions before installing | **Fail** | — | 1 | «Магазин» only pulses. The Store and the app's detail page can't be reached. |
| 5 Olena | T4 Voice settings: wake word, offline TTS | **Pass with friction** | 5 | 3 | «Лише кнопка» selects, but Privacy still says «Слухаю лише після «Блінк»». «Мій голос» silently cycles voices, with no preview. |
| 5 Olena | T5 No ads or promos on Home | **Pass** | 0 | 5 | Clean in dark and light, and after 40 s idle. Minor: the timer widget is frozen at 12:40. |
| 5 Olena | T6 Recovery from a misunderstood command or network drop | **Fail** | — | 1 | Tapping the face shows a ready-made transcript «Яка завтра погода у Львові?» as if heard, **even with the mic off**. Confused and Offline screens can't be reached. |

**Bottom line:** the screens themselves mostly look finished. Navigation is not. Below Music and Apps, no screen pushes another
(`Navigator.go` is declared in `ui/shell.slint:32` and never called by any screen). The rail is the only
way between screens, so 6 of 11 tasks can't even be started.

---

## 2. Per-task notes

### 4.1 Resume a mix in two taps from Home — Pass with friction (2 taps, 3/5)

Scripts (`m1a`, `m1b`, `m1c`, `m1d`):
```
# m1a                 # m1b                 # m1c
tap 288 418           tap 288 418           tap 288 418
shot after-play       tap 250 180           tap 662 434   # mini pause
tap 180 380           wait 300              tap 719 434   # mini next
wait 60               back                  tap 180 434   # mini body
                      wait 300              wait 300
```
- **Home widget lies about playback (major).** `state` says `playing:true, track:"Нічний трамвай"`, but
  the widget shows the ▶ icon and the piano cover of *Amber & Felt*. Music's mini player shows
  the neon-city cover and ⏸ for the same track (`r01/001-home.png` vs `m1a/001-tap.png`). After
  switching to *Soft Pedals* the widget title updates but the icon stays ▶ (`m1b/005-wait.png`).
  Cause: the cover is hardcoded `cover-1-80.jpg` (`ui/widgets/now-playing.slint:33`) and the icon is a fixed
  `MusicIconKind.play` (`:92`).
- **The play disc is not a play button (major).** Tapping the 48 px ▶ disc opens Music
  (`m1a/001-tap.png`, `ui/screens/home.slint:103`). Maksym's "two taps to resume" becomes "open the app".
  He has to read the screen to learn that, which breaks the "touch confirms" principle.
- «ПРОДОВЖИТИ» is the first row, with no promos above it. Good, as the plan requires.
- Tapping a Continue cover starts that album's first track **without leaving Music** (`m1b/003-wait.png`:
  the mini player changes to *Soft Pedals*). The only feedback is a 90 ms flash (`ui/screens/music.slint:36-40`),
  which is **skipped entirely under `--reduced-motion`**, leaving nothing near the finger to confirm the tap.
- I mis-tapped once: `tap 180 380` landed in the 20 px gap between cover 0 and cover 1 and did nothing
  (`m1a/003-tap.png`). Hit boxes cover only the 128 px art (`music.slint:72-76`), not the title under it.
- The «МІКСИ ДЛЯ ТЕБЕ» row is cut off by the mini player. A vertical swipe does not scroll it
  (`m1d/002-swipe.png` = `003-wait.png`), so the hint that the page scrolls leads nowhere.

### 4.2 Control playback by touch — Fail (1/5)

Scripts (`m1c` above, `m2a`):
```
tap 288 418 / wait 300 / long 180 434 / wait 300 / swipe 180 440 180 150 250 / wait 300 / tap 636 52 / wait 300
```
- Mini player ⏸ toggles (`m1c/002`: `playing:false`) and ⏭ skips to *Paper Wing* (`m1c/003`). Both work
  on the first tap.
- **There is no path to Now Playing (blocker).** Tapping the mini player body (`m1c/004`), a long press
  (`m2a/004`) and a swipe up (`m2a/006`) all leave you on Music. `MusicScreen.tapped`
  (`ui/screens/music.slint:270-287`) handles only ⏸, ⏭, YT Music and Search. So scrubbing to 3:12 and
  the volume slider can't be reached. The static claims about scrubber/thumb desync could not be
  checked live for the same reason.

### 4.3 Queue and Lyrics from the rail — Fail (1/5)

Script `m3a`: `tap 288 418 / rail / wait 400`.
- On Music the rail's bottom pair is «Тихо» / «Мікрофон» (`m3a/003-wait.png`). `music-ctx` is true only for
  `now-playing | queue | lyrics` (`ui/widgets/rail/rail.slint:165`), and none of those can be reached.
  The static claim is **confirmed**.

### 4.4 Album search — Fail (1/5)

Script `m1d`: `tap 288 418 / swipe 400 300 400 120 300 / wait 300 / tap 738 52 / wait 200 / tap 636 52 / wait 200`.
- 🔍 only pulses (`m1d/005-wait.png`, `music.slint:283`). There is no route to Music Search or Album.
- «YT Music» lights up as a toggle, but the content is identical before and after
  (`m2a/008-wait.png`, `music.slint:281`). A toggle that changes nothing is worse than none.
- Voice: nothing on Music says "say «Блінк, увімкни…»", and there is no mic affordance on this screen.

### 4.5 Cached music when Wi-Fi drops — Fail (4 taps, 1/5)

Script `m5a`:
```
rail / wait 400 / tap 712 198   # Wi-Fi off
wait 400 / tap 740 332          # Quiet on
wait 300 / tap 740 380          # Mic off
wait 300 / shot rail-all-toggled / tap 300 200 / wait 400
tap 288 418 / wait 400 / rail / wait 400
```
- In the rail, Wi-Fi turns into a slashed tile and the header drops «· Wi-Fi» (`m5a/009`). That is the only
  sign. On Home the status bar still shows the full Wi-Fi icon (`m5a/011-wait.png`): `StatusBar.wifi` is
  never bound (`ui/app-window.slint:162-167`, default `true` in `ui/status-bar.slint:9`).
- No offline screen appears. The `offline` route can't be reached by touch at all. Music keeps listing every
  streaming item and keeps playing (`m5a/015-wait.png`). Nothing says which items are cached.
- Static claims «"Налаштувати Wi-Fi" is dead» and «Retry gives no feedback» could not be tested: the
  screen is unreachable, which is the bigger problem.

### 5.1 Phone pairing without typing — Pass with friction (4 taps, 4/5)

Script `o1a`: `rail / wait 400 / tap 712 136 / wait 500 / tap 538 372 / wait 500 / tap 300 300 / wait 400`.
- Rail → «Параметри» lands on Wi-Fi. «Підключити з телефону — Покажу QR-код, введеш пароль там» is
  plain and right. It opens a white card with a large QR, a wide quiet zone, «або відкрий blink.local»
  and «Закрити» (`o1a/006-wait.png`). Tapping outside does **not** dismiss it (`o1a/008`), which is correct
  while a phone camera is aimed at it.
- The first-run `setup` route can't be reached from a running device, so the static concern (a tap
  anywhere on the QR card advances the step, `setup.slint:301-303`) is **not tested live**.
- Settings has no on-screen back button (`o2a/004-wait.png`). Olena has to know the left-edge swipe or the rail.

### 5.2 Audit Privacy, memory, wipe — Pass with friction (3/5)

Scripts (`o2b`…`o2h`, `o2c2`). Common prefix `rail / wait 400 / tap 712 136 / wait 500 / tap 160 264 / wait 500`, then:
```
o2c2: tap 538 132 / wait 400                     # mic card off
o2d : tap 538 282 / wait 500 / swipe 538 400 538 150 300 / wait 400   # memory, try to scroll
o2h : tap 538 282 / wait 500 / tap 727 147 / wait 400 / tap 727 147 / wait 400 / tap 338 50 / wait 400
o2e : tap 705 414 / wait 500                     # «Стерти» once
o2g : tap 705 414 / wait 300 / tap 705 414 / wait 600 / tap 538 282 / wait 500
o2f : tap 538 349 / wait 500                     # history row
```
- Good: the left column stays put while switching sections. The mic card is the solid, standout card
  at the top. Camera is off by default. «Забути все» needs a second tap («Стерти» → «Точно?» → «Стерто»,
  `o2e/008`, `o2g/010`). After the wipe, memory shows a calm empty state «Поки немає збережених фактів»
  (`o2g/012`).
- **Mic off reads as broken (major).** The subtitle is cut off: «Ключове слово вимкнено. Натисни, щоб гово…»
  (`o2c2/008-wait.png`; `ui/widgets/settings/panes.slint:509-520`, 360 px with `overflow: elide`). The
  icon stays an unslashed mic. The card goes from solid to glass, which makes the safer state look
  *less* important.
- **«34 факти» shows four (major).** The list has no scroll (`o2d/010`). Deleting a fact fades it in
  place and leaves a hole at the top. My second tap on the same spot hit nothing, and the count went to 33
  (`o2h/012-wait.png`; rows are fixed at `y: 118px + i * 68px` with opacity 0, `panes.slint:636-645`).
- **«Забути все» promises «Пам'ять і історію», but history still reads «30 днів»** after the wipe
  (`o2g/010`). Olena will notice.
- The «Історія розмов» row has a chevron but tapping it silently cycles the value
  (30 днів → Вимкнено, `o2f/008`; `panes.slint:713`). A chevron means "opens a page".
- **Settings closes itself after 30 s** (`o5-idle-pushed/006-wait.png`: `route` went from `settings_wifi`
  to `none` between 15 s and 31 s, with no touch). `IDLE_TIMEOUT` (`src/app.rs:18`, `:446-470`) treats a person
  reading the privacy page like an abandoned screen.
- Apps → «Налаштування» opens a placeholder «Натисни назад, щоб повернутися», not Settings
  (`o2-appsettings/006-wait.png`). There are two «Settings» entry points, and one is fake.
- In light mode the page reads well; the solid black mic card is the clear anchor (`o5-light/009`).

### 5.3 Store permissions — Fail (1/5)

Scripts `o3a`: `rail / wait 400 / tap 767 260 / wait 400 / tap 690 52 / wait 500`. `x-apps-p2`: `… / swipe 600 250 150 250 250`.
- «Магазин» only pulses (`o3a/006`, `ui/screens/apps.slint:516`). Store and App detail can't be reached,
  so the plain-language permission copy (which the static pass liked) can't be seen.
- Swiping the app grid left does nothing (`x-apps-p2/006`). The three page dots are the only pager, and they are 16-34 px
  targets (`apps.slint:517-525`).
- App icons are distinct coloured discs (`x-apps2/004`). That part of the plan passes.

### 5.4 Voice settings — Pass with friction (5 taps, 3/5)

Scripts `o4b`, `o4c`:
```
o4b: rail / wait 400 / tap 712 136 / wait 500 / tap 160 214 / wait 500 / tap 690 140 / wait 300
     tap 538 206 / wait 400 / rail / wait 400 / tap 767 78 / wait 500 / shot … / tap 718 386 / wait 600
o4c: … / tap 690 140 / wait 300 / tap 160 264 / wait 500
```
- The segmented «Блінк / Гей, бот / Лише кнопка» control switches on the first tap (`o4b/010`). Tap-to-talk on the
  face still works afterwards (`o4b/017`: `face:listening`), which is right.
- **The copy contradicts the setting (major for Olena).** With «Лише кнопка» on, Privacy still says
  «Слухаю лише після «Блінк»» (`o4c/010-wait.png`), and «Слухати після відповіді» still says «Уточнюй без «Блінк»».
  `wake-idx` drives nothing outside its own control (`panes.slint:354`, `:403-407`).
- «Мій голос» has a chevron but cycles Оксана → Тарас → … on tap, with no sample (`o4b/010`, `panes.slint:411`).
  «працює без інтернету» is stated, which Olena wants.

### 5.5 No ads or promos on Home — Pass (0 taps, 5/5)

Scripts `o5-idle` (`wait 20000` ×2) and `o5-light` (`shot home-light …`).
- Home after 40 s idle (`o5-idle/002`) and in light mode (`o5-light/001`): date, clock, four widgets, nothing
  sponsored, no "try asking…" banners. **Static claim confirmed.**
- Minor: the timer widget is still «Паста 12:40» after 40 s (it never ticks). The track progress bar does move.
- The rail handle (a grey bar at x≈792, y 200-280) is visible on every screen, including the Night clock
  (`x-night/004-wait.png`). Static claim confirmed.

### 5.6 Recovery from a misunderstood command or network drop — Fail (1/5)

Scripts `o-micoff-face`, `x-face`, `o6a`, `x-nav3`:
```
o-micoff-face: rail / wait 400 / tap 740 380 / wait 300 / tap 300 200 / wait 400 / tap 718 386 / wait 60 / wait 600 / wait 3000
o6a:          tap 718 386 / wait 400 / tap 244 415 / wait 400
x-nav3:       swipe 600 240 100 240 250 / wait 400 / back / wait 300 / …
```
- **Invented input, even with the mic off (blocker).** With the mic switched off in the rail
  (`mic_on:false`), tapping the face shows «● СЛУХАЮ», a moving level meter and the transcript
  «Яка завтра погода у Львові?» (`o-micoff-face/010-wait.png`). The transcript is a fixed string
  (`ui/screens/face-screen.slint:160`). `open_face` sets `Listening` without checking `mic-on`
  (`src/app.rs:606-614`). For Olena this is the trust failure she bought the device to avoid: it shows
  words she never said, from a mic she turned off.
- A horizontal swipe left anywhere on Home also starts listening (`x-nav3/001`: `page:face, face:listening`),
  so an accidental brush opens the mic.
- The ✕ cancels straight back to Home (`o6a/004`). Good.
- Confused and Offline states can't be reached by touch. The listening screen doesn't move on within 3.6 s
  (no thinking or timeout), so "never spins forever" can't be checked.

---

## 3. Cross-cutting pass

**Back / Home / rail / push.**
- The back stack is correct. Rail → Settings, then rail → Apps, `back` returns to Settings and `back` again
  returns to Home (`x-nav1/009`, `/011`). The rail's ⌂ always goes Home (`x-nav2/012`).
- The rail is the only way between screens. No screen calls `Navigator.go` (grep: zero callers outside
  `ui/shell.slint`).
- On-screen back buttons are inconsistent. The placeholder sheets and the memory sub-page have «‹»
  (`o2-appsettings/006`, `o2d/010`). Music, Apps and Settings have none (`m1a/001`, `x-apps2/004`, `o2a/004`).
- There are no top or bottom edge drawers. `swipe 400 2 400 300` and `swipe 400 478 400 150` on Home do nothing
  (`x-edges/002`, `/004`). Static claim confirmed.
- 30 s idle returns every pushed screen to Home, including Settings and Music (`o5-idle-pushed/006`).

**Quiet and Mic state.**
- The state field changes correctly from the rail and from the Privacy card, and the two stay in sync
  (`o2c/010`: the Privacy card says «Мікрофон вимкнено» and the rail tile shows the slashed mic).
- **Outside the rail, nothing shows it.** With Quiet on and the mic off, Home looks exactly like it does
  normally (`m5a/011-wait.png`): no Quiet or mic-off glyph in the status bar, and the face widget keeps
  open, idle eyes, although `FaceState::Muted` exists (`src/app.rs:53`). The rail's own face button also
  shows normal eyes (`m5a/009`).
- The rail label for the off state is cut off at exactly the part that carries the state:
  «Мікрофон вимк.» renders as «Мікроф…» (`m5a/009`; the label is 60 px, `rail.slint:91`, `:465`).
- On pushed screens the status bar is hidden by design (`app-window.slint:158-167`), so there Quiet and Mic
  live only in the rail.

**Offline and empty states.**
- Turning Wi-Fi off produces no offline UI anywhere (see 4.5).
- The memory empty state is good (`o2g/012`). The memory list after a delete is not (see 5.2).

**Light mode.**
- **The rail can't be read in light mode (blocker in a daytime kitchen).** The panel stays `#121215f7`,
  but the clock, ‹, icons and the Wi-Fi caption use `Theme.fg` (near-black). The clock «18:54» is almost
  invisible (`o5-light/004-rail-light.png`; `rail.slint:255`, `:295`, `:331`, `:83`, `:128`). Static claim confirmed.
- Music in light mode reads fine (`m-light/002`).

**Do animations help?**
- `--drive` waits for each command to settle, so `wait 60` frames already show the finished state
  (`sheet-anim.png`: `x-anim/001`, `002` and `003` are the same). Motion can't be judged frame by frame with
  this tool, and the static pass's motion claims stay unverified.
- One flake: in `x-apps` the `rail` command's own screenshot showed no rail (`x-apps/001-rail.png`), and an
  immediate `tap 767 260` closed it without opening Apps (`x-apps/003`). With `wait 400` in between, it worked every
  time (`x-apps2`, `x-anim`). This could be a tap during the opening spring being eaten as an
  "outside" tap, or a harness timing race. **Unconfirmed.** Worth a test in `src/nav.rs` either way.
- `--reduced-motion` (`x-reduced/005`) produces the same end states, but the cover-tap flash is removed and
  nothing replaces it (see 4.1).

---

## 4. Static-pass claims: confirmed or overturned

| Static claim (`usertest-b.md` unless noted) | Live verdict | Evidence |
|---|---|---|
| Home play disc navigates instead of toggling | **Confirmed** | `m1a/001` |
| Music can't open Now Playing | **Confirmed** (tap, long press and swipe up all tried) | `m1c/004`, `m2a/004`, `m2a/006` |
| Home widget cover is hardcoded | **Confirmed, worse than stated**: the icon is wrong too (▶ while playing) | `r01/001`, `m1b/005` |
| Scrubber/volume drag swallowed, thumb desync | **Not testable**: Now Playing can't be reached | — |
| Rail `music-ctx` misses Music | **Confirmed** | `m3a/003` |
| Light-mode rail has near-black icons | **Confirmed** (the clock too) | `o5-light/004` |
| Lyrics fallback shows the wrong song | **Not testable** | — |
| Music search button dead, filters cosmetic | **Confirmed** for 🔍; YT Music toggle also cosmetic | `m1d/005`, `m2a/008` |
| Offline «Налаштувати Wi-Fi» dead | **Not testable**: the offline screen never appears, even with Wi-Fi off | `m5a/011`, `m5a/015` |
| Setup: tap on the QR card advances the step | **Not testable** (Setup can't be reached). The Settings QR sheet is safe: it doesn't dismiss on outside taps | `o1a/008` |
| Memory: «34 факти», 4 rows, non-editable | **Partly confirmed**: 4 rows, no scroll. Deleting **works** (✕), editing doesn't. New: deleting leaves a hole | `o2d/010`, `o2h/012` |
| Muted mic subtitle cut off, icon unslashed | **Confirmed** | `o2c2/008` |
| Store button only pulses; apps open stubs | **Confirmed**; Apps → «Налаштування» is a stub too | `o3a/006`, `o2-appsettings/006` |
| `wake-idx` not wired | **Confirmed**, and visible in the copy | `o4c/010` |
| No ads on Home | **Confirmed** | `o5-idle/002`, `o5-light/001` |
| Bright rail handle on the Night clock | **Confirmed** | `x-night/004` |
| Confused has no recovery prompt | **Not testable**. New, worse: listening invents a transcript even with the mic off | `o-micoff-face/010` |
| Status bar has no Quiet/Mic icons; Wi-Fi unbound | **Confirmed** | `m5a/011` |
| Face never shows Muted | **Confirmed** (the Home widget and the rail face button) | `m5a/011`, `m5a/009` |
| Rail «Мікрофон вимк.» overflows | **Confirmed**: it reads «Мікроф…» | `m5a/009` |
| No top/bottom edge drawers | **Confirmed** | `x-edges/002`, `/004` |
| Pushed screens lack a back button | **Confirmed** for Music, Apps and Settings | `m1a/001`, `x-apps2/004`, `o2a/004` |
| 30 s idle closes pushed screens (`usertest-a.md`) | **Confirmed** for Settings | `o5-idle-pushed/006` |

---

## 5. Ranked fixes (top 15)

The look and hierarchy stay as they are. These are wiring, binding and copy fixes inside the
existing components.

| # | Sev. | Fix | Files |
|---:|---|---|---|
| 1 | Blocker | **Respect the mic switch in the face flow.** When `mic-on` is false, tapping the face or swiping to the face page goes to `FaceState::Muted` (closed or slashed eyes, «Мікрофон вимкнено — увімкни в рейці»), never `Listening`. Remove the fixed sample transcript from the live state: show an empty line, then a placeholder «Говори…», until real ASR text arrives. | `src/app.rs` (`open_face` :606-614, page-1 handler :574), `ui/screens/face-screen.slint:155-160` |
| 2 | Blocker | **Wire screen-to-screen pushes in Music** with `Navigator.go`: mini player body → `now-playing`, 🔍 → `music-search`, a cover's title area → `album` (keep tap-on-art = play), search top result → `album`. | `ui/screens/music.slint:270-287`, `ui/screens/music-search.slint`, `ui/screens/album.slint` |
| 3 | Blocker | **Make the light-mode rail readable.** Inside the always-dark panel use fixed light ink (`#ffffff` / `#ffffffd9`) for the clock, ‹, glyphs and captions instead of `Theme.fg`; keep the chrome `on` state as it is. | `ui/widgets/rail/rail.slint` (:83, :128, :143, :295, :331, :355) |
| 4 | Blocker | **Show Quiet, Mic off and Wi-Fi off outside the rail.** Bind `StatusBar.wifi` to `SettingsState.wifi-on`; add a Quiet glyph and a slashed-mic glyph to the status bar; set the Home face widget and the rail face button to the Muted face when `!mic-on`. | `ui/app-window.slint:162-167`, `ui/status-bar.slint`, `ui/widgets/face-widget.slint`, `ui/widgets/rail/rail.slint` |
| 5 | Blocker | **Wire Apps:** «Магазин» → `store`, store rows → `app-detail`, and grid icons with a real screen (Таймер, Музика, Погода, Покупки, Конвертер, Налаштування) → their routes instead of the placeholder sheet. Keep the sheet only for apps that don't exist yet. | `ui/screens/apps.slint:57, :342, :460-500, :516`, `ui/screens/store.slint`, `ui/screens/app-detail.slint` |
| 6 | Major | **Make the Home now-playing widget honest.** Bind the cover to `MusicState.cover-id` and the icon to `MusicState.playing` (▶/⏸); make the 48 px disc toggle play, and leave the rest of the card opening Music. | `ui/widgets/now-playing.slint:33, :78-92`, `ui/screens/home.slint:100-104` |
| 7 | Major | **Offline mode that shows itself.** When `wifi-on` goes false, open `offline` once (or show a top strip), mark cached items in Music and dim streaming-only ones; «Музика з пам'яті» opens Music filtered to cache. | `src/app.rs`, `ui/screens/offline.slint`, `ui/screens/music.slint`, `ui/widgets/music/state.slint` |
| 8 | Major | **Rail music context includes Music itself** (`music`, `album`, `music-search`), so Queue and Lyrics are one swipe away from where Maksym actually is. | `ui/widgets/rail/rail.slint:165` |
| 9 | Major | **Fix the mic-off card in Privacy:** shorter copy that fits («Ключове слово вимкнено. Говори через кнопку.»), a slashed-mic icon, and keep the card visually strong in the off state. | `ui/widgets/settings/panes.slint:495-520`, `ui/widgets/settings/icon.slint`, `device-shell/i18n/uk/LC_MESSAGES/device-shell.po` |
| 10 | Major | **Make privacy copy follow `wake-idx`.** For «Лише кнопка»: «Слухаю лише після натискання. Звук не зберігаю.», and the same for «Гей, бот» and the «Слухати після відповіді» subtitle. | `ui/widgets/settings/panes.slint:354-411, :509-520`, `.po` |
| 11 | Major | **Memory list:** reflow rows after a delete (filter instead of opacity 0), make it scroll (`Flickable`) so «34 факти» is true, and have «Забути все» also reset history (or change its subtitle). | `ui/widgets/settings/panes.slint:536-570, :571-720`, `ui/widgets/settings/state.slint` |
| 12 | Major | **Idle return should not apply while reading:** skip the 30 s timeout on Settings, Music, Now Playing, Queue, Lyrics and Apps (keep it for Face/Listening and transient sheets), or raise it to a few minutes there. | `src/app.rs:18, :446-470` |
| 13 | Major | **Let the Music page scroll vertically** (route vertical drags inside the content `Flickable` instead of swallowing them), so the cut-off «Мікси» row works as the "scrolls" hint it is meant to be; also let the app grid page by horizontal swipe. | `src/nav.rs` (vertical/inside-content drags), `ui/screens/music.slint:128-140`, `ui/screens/apps.slint:517-525` |
| 14 | Minor | **Rail label overflow and the off state:** widen the `RailRow` label (or use the short «Вимк.» under the icon), so «Мікрофон вимк.» is never cut off at the state word. | `ui/widgets/rail/rail.slint:91, :465` |
| 15 | Minor | **Consistent back and honest rows:** add the existing «‹» header button to Music, Apps and Settings; make chevron rows («Історія розмов», «Мій голос») open a picker or drop the chevron; give cover taps a non-motion acknowledgement under reduced motion (outline or tick for 300 ms); dim the rail handle on the Night clock. | `ui/screens/music.slint`, `ui/screens/apps.slint`, `ui/widgets/settings/shell.slint`, `ui/widgets/settings/panes.slint:411, :713`, `ui/screens/music.slint:36-58`, `ui/widgets/rail/rail.slint:189` |

**To verify once fixed:** rerun the scripts in each run folder (`script.txt`). Each one is a
regression script for its finding: they start on Home and use no `go`.
