# Live Finger-Driven User Test Report — Personas 1–3 (`device-shell`)

**Binary tested:** `/Volumes/Builds/claude-bot/shell/target-lead/release/device-shell` (`--drive`, 800×480 real window pointer events, starting fresh from Home on every run with zero `go` shortcuts).  
**Evidence directory:** `/Volumes/Builds/claude-bot/shell/usertest/live-a/` (`--lang uk` dark mode, `--mode light` for daytime kitchen/desk checks, and `--reduced-motion` for accessibility verification).  
**Personas covered:** **1 Alina** (student desk, 6 tasks), **2 Taras** (noisy kitchen, 6 tasks), **3 Halyna** (67, bedside clock, 6 tasks).  
**Voice scope:** Wake word, ASR, NLU, and TTS are not wired to `device-shell` yet; voice tasks are evaluated strictly from live touch entry, UI feedback, and screen states.

---

## 1. Summary Table

| Persona | Task | Result | Taps / Gestures Needed | Score (Latency / Failure Class) | Top Issue |
|---|---|---|---|---|---|
| **1. Alina** | 1.1 Start silent study session via right-edge rail | **Fail** | 3 (`rail` -> `Тихо` -> `Програми`) + blocked at `Фокус` | **2/5** · Touch `< 150 ms`; `Touch target miss` / unwired app | `swipe 775->620` misses the `18 px` rail strip; Light-mode rail renders near-black icons/clock on `#121215f7`; `Фокус` opens a static stub card (`apps.slint:478`); `Таймери` cannot create a 25-min timer. |
| **1. Alina** | 1.2 Convert units mid-problem without speaking aloud | **Fail** | 3 attempted (`bottom swipe` ignored; `rail` -> `Програми` -> `Конвертер`), blocked | **1/5** · Touch `< 150 ms`; `Touch target miss` / dead launch | Bottom-up swipe (`400,475->400,240`) does nothing; `Конвертер` on both Page 1 & Page 2 opens a stub card (`apps.slint:474,492`), never `ConverterScreen`. |
| **1. Alina** | 1.3 Find a long technical video & summarize it | **Fail** | 0 reachable (`Home`, `Rail`, `Apps` p1–3, `Music` checked) | **1/5** · Voice `N/A`, Touch `Blocked`; `Unreachable route` | Zero UI entry point to `VideoHome` anywhere from Home, Rail, `AppsScreen` (3 pages), or `MusicScreen`. |
| **1. Alina** | 1.4 Check video playback controls & SponsorBlock skip | **Fail** | 0 reachable (no entry path from Home) | **1/5** · Touch `Blocked`; `Unreachable route` | `VideoPlayer` and `VideoSettings` are unreachable without `go`; `Audio only` / captions cannot be reached by a user. |
| **1. Alina** | 1.5 Ask a multi-turn question without repeating «Блінк» | **Pass with friction** | 1 (`tap 710 380` after settle, or `swipe 650->150`, or `Rail Bot`) | **2/5** · Touch `< 150 ms` (except `t=0` drop); `Broken recovery/offline` | Immediate `t=0` tap on `FaceWidget` (`710,380`) dropped; `FaceScreen` enters `СЛУХАЮ` but stays frozen there after `3500 ms` and taps on face/pill (`face-screen.slint:156-175`). |
| **1. Alina** | 1.6 Reply to incoming Telegram message by voice | **Fail** | 0 reachable (no live trigger from Home) | **1/5** · Voice `N/A`, Touch `Blocked`; `Broken recovery/offline` | No live trigger surfaces `MessageScreen` from Home; in UI (`message.slint:99-129`) `Відповісти` only flips text to `"Listening for reply..."` with no transcript/confirm/send and uses a full-screen scrim. |
| **2. Taras** | 2.1 Set & label multiple concurrent timers over kitchen noise | **Fail** | 1 (`tap 570 380` opens `Timers`, no create button) | **2/5** · Voice `N/A`, Tick live `1 s`; `Illegible at distance` | No `+ New` touch timer button and no voice NLU; `Home` `TimerWidget` stays frozen at `"Паста 12:40"` out of sync with `TimersScreen`; Dark `ScaledMetalClock` strokes break up (`p2-t1-t2-dark/006-tap.png`), though Light gunmetal reads clearly. |
| **2. Taras** | 2.2 Add +1 min and pause/stop a timer with wet hands | **Pass with friction** | 4 (`Timers` -> `+1 хв` -> `Pause` -> row -> `Stop`) | **3/5** · Touch `< 150 ms`; `Touch target miss` (missing Back / 2-step stop) | `+1 хв`, `Pause`, and row swap work cleanly on large targets in Light & Dark modes, **but** secondary rows lack inline Stop, stopping leaves `"00:00"` ghost row, and there is no visible Back button. |
| **2. Taras** | 2.3 Hands-free pause/ducking while music or recipe video plays | **Fail** | 2 checked (`Controls` vs `Settings -> Звук`) | **1/5** · Voice `N/A`; `Unexpected speech/noise` / disconnected audio | No ducking or voice-to-shopping pipeline; volume sliders in `Controls` (`30%`) and `Settings -> Звук` (`60%`) are completely disconnected (`p2-t3-vol-sync/008-settings_sound_after_controls.png`). |
| **2. Taras** | 2.4 Check off groceries by touch & add one more by voice | **Fail** | 3 (`rail` -> `Програми` -> `Покупки`), blocked at stub | **1/5** · Touch `< 150 ms`; `Touch target miss` / unwired launch | Both Page 1 & Page 2 `Покупки` icons open the placeholder stub (`p2-t4-shopping-b/006-apps_shopping.png`), leaving `ShoppingListScreen` unreachable. |
| **2. Taras** | 2.5 Silence a ringing timer without touching screen | **Fail** | 0 (no ringing alert exists) | **1/5** · Voice `N/A`; `Unexpected speech/noise` / missing alert | Stopping/expiring sets `t0-stopped = true` at `00:00` (`timers.slint:200`) with no timer-ringing overlay, chime, or voice `"стоп"`. |
| **2. Taras** | 2.6 Adjust volume quickly without diving into Settings | **Fail** | 3 (`top swipe` failed; `rail` -> `Керування` -> `tap` volume) | **2/5** · Touch `Blocked` on swipe & drag; `Touch target miss` | Top-edge swipe down (`400,10->400,300`) does nothing (`nav.rs:268`); vertical drag on Volume (`688,260->688,340`) does nothing (only tap-to-jump works); stale `"14:32"` clock; `"Без звуку"` doesn't affect slider. |
| **3. Halyna** | 3.1 Read time, weather, and next alarm without glasses | **Pass with friction** | 2 (`Home` glance; `rail` -> `Нічний`) | **3/5** · Glance `< 150 ms`; `Illegible at distance` | `Home` shows **no** next alarm (`07:00` absent); Night Clock chrome `18:54` breaks up on black (`p3-t1-tap/004-night_dark.png`), `"07:00"` is dim (`#ffffff40`), and bright `4×80 px` rail handle leaks light on the right edge. |
| **3. Halyna** | 3.2 Set a morning alarm by voice and verify confirmation | **Fail** | 3 (`rail` -> `Програми` -> `Будильник`), blocked at stub | **1/5** · Voice `N/A`; unimplemented alarm model | `Будильник` in `AppsScreen` opens a static stub (`p3-t2-t5-apps/005-apps_alarm.png`); `"07:00"` is hardcoded in `night-clock.slint:80` with no alarm editor or voice creation. |
| **3. Halyna** | 3.3 Verify zero 3 AM disturbances & true dark sleep | **Fail** | 2 (`rail` -> `Нічний`), fails after 30 s or 1 tap | **1/5** · Recovery `Blocked`; `Broken recovery/offline` | **Blocker verified live:** `IDLE_TIMEOUT = 30s` (`app.rs:460-467`) kicks `NightClock` back to bright `Home` (`p3-t3-idle/007-night_after_31s.png`); single tap (`400,240`) immediately flashes bright `Home`; `22:00–07:00` schedule is unwired. |
| **3. Halyna** | 3.4 Snooze & dismiss a ringing alarm while half-asleep | **Fail** | 0 reachable (`Apps -> Будильник` is a stub) | **1/5** · Touch `Blocked`; `Touch target miss` | No live way to trigger/open `AlarmScreen` without `go`; source inspection (`alarm.slint:273-277`, `nav.rs:258`) confirms `"Проведи, щоб вимкнути"` only nudges `18 px` on tap and cannot be dragged. |
| **3. Halyna** | 3.5 Check morning briefing ("The Day") | **Fail** | 3 (`rail` -> `Програми` -> `Календар`), blocked at stub | **1/5** · Touch `Blocked`; `Illegible at distance` / dead nav | `Календар` opens a static stub (`p3-t2-t5-apps/009-apps_calendar.png`), leaving `DayScreen` unreachable; source (`day.slint:51-71`) caps next-event title to `100 px` and metadata to `15 px`. |
| **3. Halyna** | 3.6 Mute mics without breaking morning alarm volume | **Fail** | 2 (`rail` -> `Мікрофон`) or 4 (`Параметри` -> `Приватність` -> Mic) | **2/5** · Touch `< 150 ms`; `Broken recovery/offline` | `mic_on: false` syncs to Privacy, **but** Home `FaceWidget` stays normal `idle` (`p3-t6-mic/007-home_mic_off.png`), `FaceScreen` still enters `СЛУХАЮ`, Rail label clips to **`"Мікроф..."`**, Privacy subtitle clips (`"...щоб гово..."`), and Alarm slider in `Звук` cannot be dragged. |

**Live tally (18 tasks):** `0 Pass`, `3 Pass with friction`, `15 Fail`.

---

## 2. Per-Task Notes & Exact Command Scripts

### Persona 1: Alina, 21 — University Student at Her Study Desk

#### Task 1.1 — Start a silent study session via the right-edge rail
* **Result:** `Fail` · **Taps/swipes:** `3` (`rail` -> `Тихо` -> `Програми`) + dead end at `Фокус` (or `Timers`) · **Score:** `2/5` (Touch `< 150 ms`, `Touch target miss` / unwired feature)
* **Scripts run:**
```bash
# Edge-width sensitivity, Quiet toggle, and Focus fallback to Timers (dark & light)
printf 'swipe 775 240 620 240\nstate\nswipe 795 240 620 240\nstate\ntap 740 330\nstate\nquit\n' | $B --lang uk --drive /Volumes/Builds/claude-bot/shell/usertest/live-a/p1-t1-a
printf 'rail\ntap 740 330\nstate\nquit\n' | $B --lang uk --mode light --drive /Volumes/Builds/claude-bot/shell/usertest/live-a/p1-t1-light
printf 'swipe 795 240 620 240\ntap 740 330\ntap 765 264\ntap 462 324\nwait 400\ntap 62 52\nswipe 795 240 620 240\ntap 710 264\nstate\nquit\n' | $B --lang uk --drive /Volumes/Builds/claude-bot/shell/usertest/live-a/p1-t1-d
printf 'rail\ntap 740 330\ntap 300 240\nshot home_quiet\ntap 288 418\nstate\nquit\n' | $B --lang uk --drive /Volumes/Builds/claude-bot/shell/usertest/live-a/p1-t1-quiet-home
```
* **Where the user hesitates / mis-taps / cannot read:**
  1. **[Major] Narrow `18 px` right-edge rail strip (`rail.slint:164`)**: Swiping inward from `x=775` (`25 px` from the edge) fails completely (`p1-t1-a/001-swipe.png` stays on Home), whereas `x=795` opens the rail (`003-swipe.png`).
  2. **[Blocker] Light-mode rail black-on-black illegibility**: On `p1-t1-light/002-tap.png`, the rail keeps its dark `#121215f7` sheet (`rail.slint:255`) while `18:49`, `<`, `Параметри`, `Керування`, `Нічний`, `Таймери`, `Програми`, `Мікрофон` icons, and the active `Wi-Fi` label render in near-black `Theme.fg` (`#0b0b0c`) — unreadable in a bright study room.
  3. **[Blocker] `Фокус` is a stub card & `Таймери` cannot add a 25-min timer**: Tapping `Фокус` (`462, 324`) opens `"Фокус / Натисни назад, щоб повернутися"` (`p1-t1-c/005-wait.png`). Falling back to `Таймери` (`p1-t1-d/008-tap.png`) shows only `Паста`, `Пральна машина`, and `Чай` with no `+ Новий` / `25:00` preset.
  4. **[Major] No Quiet/DND status on Home & Rail overlaps `"87%"`**: Tapping `Тихо` sets `quiet: true`, yet closing the rail (`p1-t1-quiet-home/004-home_quiet.png`) shows zero DND indicator on Home; when open, the rail clips `"87%"` in `StatusBar` (`run-00-home/002-rail.png`).
  5. **[Major] Rail quick-reopen trap (`rail.slint:217`)**: Immediately calling `rail` after closing it via scrim tap (`tap 300 240`) fails (`p3-extra-1/007-rail.png`) because the full-screen scrim stays active while `pos > 0.001` during the `240 ms` close ease; waiting `300 ms` first succeeds (`p3-home-swipe/015-rail_after_300ms.png`).
* **Concrete fix:** Widen `edge-w` to `28–32 px` (`rail.slint:164`), disable scrim hit-testing while closing (`enabled: root.pos > 0.05 && !closing`), lock rail inactive ink to `#ffffff` / `#ffffffd9` (or theme the rail light in Light mode), fade `StatusBar` with `1 - rail.pos`, wire `Фокус` to a real Focus/Pomodoro screen (or `Timers` with a 25-min preset + `+ Новий`), and show a subtle DND icon in `StatusBar` when `quiet` is on.

#### Task 1.2 — Convert units mid-problem without speaking aloud
* **Result:** `Fail` · **Taps/swipes:** `3` attempted (`bottom swipe` failed -> `rail` -> `Програми` -> `Конвертер`), blocked · **Score:** `1/5` (Touch `< 150 ms`; `Touch target miss` / dead launch)
* **Scripts run:**
```bash
printf 'swipe 400 475 400 240\nstate\nswipe 795 240 620 240\ntap 765 264\ntap 214 324\nwait 400\nstate\nquit\n' | $B --lang uk --drive /Volumes/Builds/claude-bot/shell/usertest/live-a/p1-t2-a
printf 'rail\ntap 765 264\ntap 418 452\nshot dot2\ntap 434 452\nshot dot3\nswipe 600 240 200 240\nshot swipe_p2\ntap 708 52\nshot store_btn\nquit\n' | $B --lang uk --drive /Volumes/Builds/claude-bot/shell/usertest/live-a/p1-t2-b
printf 'rail\ntap 765 264\ntap 402 452\nshot dot_402\ntap 396 452\nshot dot_396\nquit\n' | $B --lang uk --drive /Volumes/Builds/claude-bot/shell/usertest/live-a/p1-t2-c
```
* **Where the user hesitates / mis-taps / gets lost:**
  1. **[Blocker] Bottom-up drawer swipe is unimplemented (`nav.rs:268`)**: `swipe 400 475 400 240` does nothing (`p1-t2-a/001-swipe.png`).
  2. **[Blocker] `Конвертер` opens a placeholder card (`apps.slint:474, 492`)**: Tapping `Конвертер` opens `"Конвертер / Натисни назад, щоб повернутися"` (`p1-t2-a/006-wait.png`), never `Route.converter`.
  3. **[Major] `AppsScreen` Page 2/3 bugs discovered live (`apps.slint:486-524`)**: Horizontal swipe inside `AppsScreen` (`600,240->200,240`) does nothing (`p1-t2-b/008-swipe_p2.png`); Page 2's dot hit zone is only `16 px` wide (`x: 394..409`), so tapping `418, 452` skips straight from Page 1 to Page 3 (`p1-t2-b/004-dot2.png`); Page 2 duplicates `Покупки`, `Конвертер`, `Фокус` and labels its first icon `Магазин` with `home.png` (`p1-t2-c/004-dot_402.png`), while Page 3 duplicates `Погода` and `Радіо`. Top-right `Магазин` (`708, 52`) does nothing (`p1-t2-b/010-store_btn.png`).
* **Concrete fix:** Implement bottom-edge swipe-up (`Drag::BottomDrawer` in `nav.rs`) to open `Apps`, wire `Конвертер` (`apps.slint:474`) to `Navigator.go(Route.converter)` (and remove duplicated/broken Page 2–3 entries, widen paging dot tap zones to `44 px`, and support horizontal page swipe inside `AppsScreen`).

#### Task 1.3 — Find a long technical video and ask the bot to summarize it
* **Result:** `Fail` · **Taps:** `0` reachable (`Home`, `Rail`, `Apps` p1–3, `Music`, `Settings -> Відео` checked) · **Score:** `1/5` (Voice `N/A`, Touch `Blocked`; `Unreachable route`)
* **Scripts run:**
```bash
printf 'tap 150 380\nstate\nback\ntap 400 380\nstate\nback\ntap 570 380\nstate\nback\ntap 710 380\nstate\nback\nrail\ntap 765 264\ntap 402 452\ntap 106 152\nwait 400\nstate\nquit\n' | $B --lang uk --drive /Volumes/Builds/claude-bot/shell/usertest/live-a/p1-t3-entry
printf 'tap 150 380\ntap 620 52\nstate\ntap 736 52\nstate\nquit\n' | $B --lang uk --drive /Volumes/Builds/claude-bot/shell/usertest/live-a/p1-t3-check
```
* **Where the user gets lost:**
  1. **[Blocker] Zero UI entry points to Video**: Checking all 4 Home widgets (`p1-t3-entry/001..010`), all Rail shortcuts (`run-00-home/002-rail.png`), all 3 `AppsScreen` pages (`p1-t1-b/003-tap.png`, `p1-t2-c/004-dot_402.png`, `p1-t2-b/004-dot2.png`), and `MusicScreen` (`YT Music` pill `620, 52` & search icon `736, 52` in `p1-t3-check/002-tap.png`, `004-tap.png`) yields zero paths to `Route.video_home`.
* **Concrete fix:** Add a `Відео` app icon to `AppsScreen` page 0 (replacing duplicate apps) wired to `Navigator.go(Route.video_home)`, and wire `VideoHome` -> `VideoSearch` / `VideoWatch` -> `VideoSummary` -> `VideoPlayer`.

#### Task 1.4 — Check video playback controls & SponsorBlock skip
* **Result:** `Fail` · **Taps:** `0` reachable · **Score:** `1/5` (Touch `Blocked`; `Unreachable route`)
* **Scripts run:** Same entry probe (`p1-t3-entry`, `p1-t3-check`, plus `p3-t6-settings` checking `Settings -> Відео` in `013-s_video.png`).
* **Where the user gets lost:**
  1. **[Blocker] Completely unreachable without `go`**: Even `Settings -> Відео` (`p3-t6-settings/013-s_video.png`) only exposes SponsorBlock/RYD toggles, with no launcher path to `VideoPlayer` or `VideoSettings`.
* **Concrete fix:** Wire `VideoHome` -> `VideoWatch` -> `VideoPlayer`, wire the sliders button on `VideoPlayerBar` (`video-player.slint:433`) to `Navigator.go(Route.video_settings)`, implement the black tap-to-wake overlay for `Audio only`, and exempt `Route.video_player` from `IDLE_TIMEOUT`.

#### Task 1.5 — Ask a multi-turn question without repeating «Блінк»
* **Result:** `Pass with friction` · **Taps/swipes:** `1` (`wait 300` + `tap 710 380`, or `swipe 650 240 150 240`, or `rail` -> `tap 740 438`) · **Score:** `2/5` (Touch `< 150 ms`, Voice `N/A`; `Broken recovery/offline`)
* **Scripts run:**
```bash
# t=0 tap test vs settled tap test + Rail Bot button + Home horizontal pager swipe + reduced motion
printf 'tap 710 380\nwait 3500\nstate\ntap 400 200\nwait 1500\nstate\ntap 500 410\nwait 1500\nstate\nquit\n' | $B --lang uk --drive /Volumes/Builds/claude-bot/shell/usertest/live-a/p1-t5-a
printf 'wait 300\ntap 710 380\nstate\nwait 3500\nstate\ntap 400 200\nstate\ntap 500 410\nstate\nquit\n' | $B --lang uk --drive /Volumes/Builds/claude-bot/shell/usertest/live-a/p1-t5-b
printf 'rail\ntap 740 438\nstate\nwait 3500\nstate\nquit\n' | $B --lang uk --drive /Volumes/Builds/claude-bot/shell/usertest/live-a/p1-t5-rail
printf 'wait 300\nswipe 650 240 150 240\nstate\nshot swipe_left_from_home\nswipe 150 240 650 240\nstate\nquit\n' | $B --lang uk --drive /Volumes/Builds/claude-bot/shell/usertest/live-a/p3-home-swipe
printf 'rail\ntap 710 264\nback\nwait 300\ntap 710 380\nback\nrail\ntap 765 264\nback\nstate\nquit\n' | $B --lang uk --reduced-motion --drive /Volumes/Builds/claude-bot/shell/usertest/live-a/p1-reduced-motion
```
* **Where the user hesitates / gets stuck:**
  1. **[Major] Voice loop never leaves `СЛУХАЮ`**: Once `FaceScreen` opens (`p1-t5-b/002-tap.png`, `p1-t5-rail/002-tap.png`, `p3-home-swipe/004-swipe_left_from_home.png`, `p1-reduced-motion/005-tap.png`), it displays `"Яка завтра погода у Львові?"` (`face-screen.slint:160`) and stays frozen in `face: listening` after `wait 3500` (`p1-t5-b/004-wait.png`) and taps on the face (`400, 200`) or waveform (`500, 410`). There is no transition to `Thinking`, `Answer` (`FaceAnswerCard`), or a 5–6 s follow-up listening window.
  2. **[Minor] Startup first-frame tap/rail drop**: In `p1-t5-a/001-tap.png` (`tap 710 380` at `t=0`) and `p2-t4-shopping-check/001-rail.png` (`rail` at `t=0`), the very first pointer event at launch was ignored, whereas after `wait 300` both succeeded consistently.
* **Concrete fix:** Wire `FaceScreen` state progression (`Listening -> Thinking -> Answer -> 5–6 s Listening follow-up`) in `app.rs`, reset `IDLE_TIMEOUT` when TTS finishes, and ensure initial Slint layout settles before accepting first-frame pointer events.

#### Task 1.6 — Reply to an incoming Telegram message by voice
* **Result:** `Fail` · **Taps:** `0` reachable (no live trigger) · **Score:** `1/5` (Voice `N/A`, Touch `Blocked`; `Broken recovery/offline`)
* **Scripts run:** Checked Home idle and `Тихо` (`p1-t1-quiet-home`); source verified at `device-shell/ui/screens/message.slint:95-130`.
* **Where the user gets stuck:**
  1. **[Blocker] Unreachable in live session & dead `"Listening for reply..."` state (`message.slint:99-129`)**: `MessageScreen` cannot be triggered during live use without `go`/backend notification; in code, tapping `Reply` (`110-126`) only toggles `root.replying = !root.replying` with no dictation transcript, confirm, cancel, or send, and ignores `SettingsState.dnd-on`.
* **Concrete fix:** Render message banners as a non-blocking top strip overlay in `AppWindow` gated on `!SettingsState.dnd-on`, and wire `Reply` to show live transcript + `Send` / `Cancel` pills.

---

### Persona 2: Taras, 36 — Parent Cooking in a Noisy Kitchen

#### Task 2.1 — Set and label multiple concurrent timers over kitchen noise
* **Result:** `Fail` · **Taps:** `1` (`tap 570 380` opens `Timers`, no creation UI) · **Score:** `2/5` (Voice `N/A`, Timer ticks every `1 s`; `Illegible at distance`)
* **Scripts run:**
```bash
printf 'tap 570 380\nwait 2500\ntap 566 344\ntap 442 344\ntap 580 222\ntap 702 344\nback\nstate\nquit\n' | $B --lang uk --mode light --drive /Volumes/Builds/claude-bot/shell/usertest/live-a/p2-t1-t2-light
printf 'tap 570 380\nwait 2500\ntap 566 344\ntap 442 344\ntap 580 222\ntap 702 344\nback\nstate\nquit\n' | $B --lang uk --drive /Volumes/Builds/claude-bot/shell/usertest/live-a/p2-t1-t2-dark
```
* **Where the user cannot read / gets stuck:**
  1. **[Blocker] Home `TimerWidget` frozen & disconnected from `TimersScreen` (`home.slint:78-84`)**: After bumping `Паста` to `13:37`, pausing it, and swapping/stopping `Чай` in `TimersScreen`, swiping `back` to Home (`p2-t1-t2-light/007-back.png`) still shows hardcoded `"Паста 12:40"`.
  2. **[Blocker] No `+ New timer` touch creation & no voice NLU**: `TimersScreen` has only 3 preset rows (`Паста`, `Пральна машина`, `Чай`) and zero way to start a new timer if kitchen noise blocks voice.
  3. **[Major — Dark mode only] `ScaledMetalClock` strokes break up inside dark timer ring**: In `p2-t1-t2-dark/006-tap.png` (`00:00`) and `p1-t1-d/008-tap.png` (`12:40`), metallic chrome reflections blend into the black ring background, making main digits harder to read at 1.5 m than the flat `28 px` row text (`"38:05"`). In **Light mode** (`p2-t1-t2-light/001-tap.png`, `003-tap.png`), however, gunmetal numerals read crisply against white glass!
* **Concrete fix:** Move timer state into a shared Rust/Slint global ticked in `app.rs` so Home's `TimerWidget` tracks the soonest active timer, add a `+ Новий` preset/keypad modal on `TimersScreen`, and render dark-mode timer ring digits in flat high-contrast Inter Light white.

#### Task 2.2 — Add +1 minute and pause/stop a timer with wet hands
* **Result:** `Pass with friction` · **Taps:** `4` (`tap 570 380` -> `+1 хв` -> `Pause` -> `Чай` row -> `Stop`) · **Score:** `3/5` (Touch `< 150 ms`; `Touch target miss` / 2-step stop & no visible Back)
* **Scripts run:** Same `p2-t1-t2-light` and `p2-t1-t2-dark` scripts above.
* **Where the user hesitates / mis-taps:**
  1. **[Positive live observation]**: All three timers tick live (`12:40 -> 12:38`, `38:10 -> 38:08`, `02:55 -> 02:53` in `p2-t1-t2-light/002-wait.png`), `+1 хв` jumps `12:38 -> 13:37` (`003-tap.png`), `Pause` freezes `Паста` while secondary timers keep ticking (`004-tap.png`), and tapping `Чай` swaps it cleanly to the main ring (`005-tap.png`).
  2. **[Major] Stopping leaves a `00:00` ghost entry & requires 2 steps**: Tapping `Stop` (`702, 344`) leaves `"00:00 Чай"` stuck in the main ring (`p2-t1-t2-light/006-tap.png`, `p2-t1-t2-dark/006-tap.png`), and secondary rows (`Пральна машина`, `Паста`) have no inline Pause/Stop button.
  3. **[Major] No visible Back button**: With wet hands, exiting `TimersScreen` requires a `28 px` left-edge swipe or opening the rail (`p3-extra-3/005-rail.png`).
* **Concrete fix:** Add an inline `48×48` Stop/Dismiss button on secondary `TimerRow`s, remove/collapse stopped `00:00` timers, and add a `48×48` glass Back button in the header.

#### Task 2.3 — Hands-free pause/ducking while music or a recipe video plays
* **Result:** `Fail` · **Taps:** `2` checked across `Controls` and `Settings -> Звук` · **Score:** `1/5` (Voice `N/A`; `Unexpected speech/noise` / disconnected volume)
* **Scripts run:**
```bash
printf 'rail\ntap 765 132\ntap 688 330\nback\nrail\ntap 710 132\ntap 140 114\nshot settings_sound_after_controls\ntap 140 162\ntap 600 148\nstate\nshot display_light_toggle\nquit\n' | $B --lang uk --drive /Volumes/Builds/claude-bot/shell/usertest/live-a/p2-t3-vol-sync
```
* **Where it fails:**
  1. **[Blocker] Fragmented volume state & zero audio ducking**: Setting volume to `30%` on `ControlsScreen` (`p2-t6-b/006-tap_vol.png`) leaves `Settings -> Звук` at `60%` (`p2-t3-vol-sync/008-settings_sound_after_controls.png`). No audio ducking runs when entering `FaceScreen` (`СЛУХАЮ`).
* **Concrete fix:** Unify volume into one Rust-backed `AudioState` (shared by `Controls`, `Settings -> Звук`, and `Music`) and duck media gain automatically while `FaceState` is `Listening` or `Speaking`.

#### Task 2.4 — Check off groceries by touch and add one more by voice
* **Result:** `Fail` · **Taps:** `3` (`rail` -> `Програми` -> `Покупки`), blocked at stub · **Score:** `1/5` (Touch `< 150 ms`; `Touch target miss` / unwired launch)
* **Scripts run:**
```bash
printf 'wait 300\nrail\ntap 765 264\ntap 90 324\nwait 400\nshot apps_shopping\ntap 62 52\ntap 402 452\ntap 230 152\nwait 400\nshot apps_p2_shopping\nstate\nquit\n' | $B --lang uk --mode light --drive /Volumes/Builds/claude-bot/shell/usertest/live-a/p2-t4-shopping-b
```
* **Where the user gets lost:**
  1. **[Blocker] `ShoppingListScreen` is completely unreachable from `AppsScreen` (`apps.slint:472, 490`)**: Both Page 1 (`006-apps_shopping.png`) and Page 2 (`011-apps_p2_shopping.png`) `Покупки` icons open the placeholder stub `"Покупки / Натисни назад, щоб повернутися"` instead of `Route.shopping_list`.
* **Concrete fix:** Wire `AppsScreen` `Покупки` to `Navigator.go(Route.shopping_list)`, replace the 1.4 s hardcoded `"Помідори"` timer in `ShoppingListScreen` with real ASR item insertion, and keep row pitch `>= 48 px` inside a `Flickable`.

#### Task 2.5 — Silence a ringing timer without touching the screen
* **Result:** `Fail` · **Taps:** `0` (no alert overlay exists) · **Score:** `1/5` (Voice `N/A`; `Unexpected speech/noise` / missing alert)
* **Scripts run:** Verified via `p2-t1-t2-light` / `p2-t1-t2-dark` (`006-tap.png`) and `device-shell/ui/screens/timers.slint:198-210`.
* **Where it fails:**
  1. **[Blocker] Zero timer-expiration alert**: At `0` seconds (`timers.slint:200, 204, 208`), `TimersScreen` silently sets `stopped = true` at `00:00` with no sound, no full-screen/overlay alert, and no `"стоп"` voice handler.
* **Concrete fix:** Trigger a global ringing-timer overlay (`00:00` + label + large **Вимкнути** / **+1 хв** targets) from `app.rs` when any timer expires, plus local `"стоп"` voice cancellation.

#### Task 2.6 — Adjust volume quickly without diving into Settings
* **Result:** `Fail` · **Taps/swipes:** `3` attempted (`top swipe` failed -> `rail` -> `Керування` -> `drag` failed -> `tap` jumped) · **Score:** `2/5` (Touch `Blocked` on swipe & drag; `Touch target miss`)
* **Scripts run:**
```bash
printf 'swipe 400 10 400 300\nstate\nswipe 795 240 620 240\ntap 765 132\nstate\nquit\n' | $B --lang uk --mode light --drive /Volumes/Builds/claude-bot/shell/usertest/live-a/p2-t6-a
printf 'rail\ntap 765 132\nswipe 688 260 688 340\nshot drag_vol\ntap 688 330\nshot tap_vol\ntap 344 350\nstate\ntap 140 350\nstate\ntap 344 170\nstate\nquit\n' | $B --lang uk --mode light --drive /Volumes/Builds/claude-bot/shell/usertest/live-a/p2-t6-b
```
* **Where the user hesitates / mis-taps:**
  1. **[Blocker] Top-edge swipe down does nothing (`nav.rs:268`)**: `swipe 400 10 400 300` stays on Home (`p2-t6-a/001-swipe.png`).
  2. **[Blocker] Vertical volume slider cannot be dragged (`controls.slint:317-321`, `nav.rs:268`)**: Dragging `688,260 -> 688,340` leaves volume stuck at `45%` (`p2-t6-b/004-drag_vol.png`), whereas tapping `(688, 330)` jumps to `30%` (`006-tap_vol.png`).
  3. **[Major] Stale `"14:32"` clock & decoupled `"Без звуку"` tile**: `ControlsScreen` shows `"14:32"` while Home is `"18:53"` (`p2-t6-a/004-tap.png`), toggling `"Без звуку"` (`011-tap.png`) leaves the `30%` volume bar untouched, and `"Нічний режим"` (`009-tap.png`) toggles its `"з 22:00"` subtitle without changing display mode. Also no visible Back button.
* **Concrete fix:** Add `Drag::TopDrawer` (`y < 28 px`, `dy > 0`) in `nav.rs`, forward vertical drags over `ControlsScreen` slider bounds to live slider updates, bind the header clock to `HomeData`, sync `volume`/`mute` to `AudioState`, and add a Back button.

---

### Persona 3: Halyna, 67 — Older Adult Using It as a Bedside Clock

#### Task 3.1 — Read time, weather, and next alarm without glasses
* **Result:** `Pass with friction` · **Taps:** `2` (`Home` glance; `rail` -> `Нічний`) · **Score:** `3/5` (Glance `< 150 ms`; `Illegible at distance`)
* **Scripts run:**
```bash
printf 'shot home\nrail\nstate\nquit\n' | $B --lang uk --drive /Volumes/Builds/claude-bot/shell/usertest/live-a/run-00-home
printf 'rail\ntap 765 198\nwait 900\nshot night_dark\ntap 400 240\nstate\nshot after_single_tap\nquit\n' | $B --lang uk --drive /Volumes/Builds/claude-bot/shell/usertest/live-a/p3-t1-tap
printf 'rail\ntap 765 198\nwait 900\nstate\nshot night_from_light\nquit\n' | $B --lang uk --mode light --drive /Volumes/Builds/claude-bot/shell/usertest/live-a/p3-t3-light-night
```
* **Where the user cannot read:**
  1. **[Major] `Home` shows NO next alarm (`run-00-home/001-home.png`)**: Halyna sees music, weather (`3°`), timer (`Паста 12:40`), and face, with zero indication of whether her `07:00` alarm is active.
  2. **[Major] Night Clock chrome `18:54` breaks up & `"07:00"` is faint (`p3-t1-tap/004-night_dark.png`)**: `NightMetalClock` at `opacity: 0.36` (`night-clock.slint:49-56`) has dark metallic reflections that vanish into `#000000`, breaking up `8`, `5`, `4` without glasses; `"Субота, 5 грудня"` (`18 px`, `22%` white) and hardcoded `"07:00"` (`17 px`, `25%` white) are small and faint at 1 m.
  3. **[Major] Bright white rail handle glows on Night Clock (`p3-t1-tap/004-night_dark.png`, `p3-t3-light-night/005-night_from_light.png`)**: The `4×80 px` `#ffffff` handle (`rail.slint:186-195`) glows on the right border over pure black. (Positive: entering Night Clock from Light mode forces `#000000` cleanly.)
* **Concrete fix:** Replace `NightMetalClock` on Night Clock with flat `Inter` ExtraLight `#ffffff59` (`35%` white) digits, enlarge the next-alarm badge to `22–24 px` bound to real alarm state, show next alarm on `Home` (`StatusBar` or widget), and hide the rail handle when `Route.night_clock` or `Route.alarm` is active.

#### Task 3.2 — Set a morning alarm by voice and verify confirmation
* **Result:** `Fail` · **Taps:** `3` (`rail` -> `Програми` -> `Будильник`), blocked at stub · **Score:** `1/5` (Voice `N/A`; unimplemented alarm store)
* **Scripts run:**
```bash
printf 'rail\ntap 765 264\ntap 90 152\nwait 400\nshot apps_alarm\ntap 62 52\ntap 586 152\nwait 400\nshot apps_calendar\nstate\nquit\n' | $B --lang uk --drive /Volumes/Builds/claude-bot/shell/usertest/live-a/p3-t2-t5-apps
```
* **Where the user gets stuck:**
  1. **[Blocker] No alarm store, editor, or voice confirmation**: `Apps -> Будильник` opens a stub card (`p3-t2-t5-apps/005-apps_alarm.png`); `"07:00"` is hardcoded in `night-clock.slint:80` (though 24h formatting stays cleanly locked everywhere).
* **Concrete fix:** Add a shared `AlarmState` model, wire `Apps -> Будильник` to an Alarms list/editor screen, and show a plain-language confirmation card (`"Завтра о 07:00"`) when set by voice.

#### Task 3.3 — Verify zero 3 AM disturbances & true dark sleep
* **Result:** `Fail` · **Taps:** `2` (`rail` -> `Нічний`), fails after `30 s` or `1` accidental tap · **Score:** `1/5` (Recovery `Blocked`; `Broken recovery/offline`)
* **Scripts run:**
```bash
# Live 31-second overnight-idle test on NightClockScreen
printf 'rail\ntap 765 198\nwait 900\nshot night_before\nwait 31000\nstate\nshot night_after_31s\nquit\n' | $B --lang uk --drive /Volumes/Builds/claude-bot/shell/usertest/live-a/p3-t3-idle
```
* **Where it fails (live proof):**
  1. **[Blocker] `IDLE_TIMEOUT = 30s` kicks Night Clock back to bright `Home` after 30 seconds (`app.rs:460-467`)**: `p3-t3-idle/004-night_before.png` enters `route: "night_clock"`; after `wait 31000`, `p3-t3-idle/007-night_after_31s.png` returns `route: "none"` (`HomeScreen`)! At 3 AM, this flashes the Home screen brightly 30 seconds after Night Clock opens.
  2. **[Blocker] Scheduled `22:00–07:00` Night Clock is unwired**: Toggling `Нічний годинник` in `Settings -> Екран` (`p3-t6-settings/007-s_display.png`) never schedules `Route.night_clock` in `app.rs`.
  3. **[Major] Single accidental tap anywhere wakes straight to full brightness (`night-clock.slint:111-114`)**: `tap 400 240` immediately jumps from pure black (`p3-t1-tap/004-night_dark.png`) to bright Home (`007-after_single_tap.png`), and Display settings lack an optional "screen off in pitch dark" mode for IPS backlight bleed.
* **Concrete fix:** Exempt `Route::NightClock`, `Route::Alarm`, `Route::VideoPlayer`, `Route::NowPlaying`, and `Route::Setup` from `IDLE_TIMEOUT`; wire the `22:00–07:00` / 3-min idle switch in `app.rs`; require a 2-step tap (first tap shows a dim wake hint for 5 s, second tap exits) on `NightClockScreen`; and add a "screen off in dark" toggle in `SettingsDisplayPane`.

#### Task 3.4 — Snooze and then dismiss a ringing alarm while half-asleep
* **Result:** `Fail` · **Taps:** `0` reachable (no live alarm trigger) · **Score:** `1/5` (Touch `Blocked`; `Touch target miss`)
* **Scripts run:** Verified via `p3-t2-t5-apps` (`Apps -> Будильник` stub) and source inspection at `device-shell/ui/screens/alarm.slint:269-278` and `device-shell/src/nav.rs:249-260`.
* **Where it fails:**
  1. **[Blocker] Unreachable in live session & non-draggable stop slider (`alarm.slint:273-277`, `nav.rs:258`)**: `AlarmScreen` has no live trigger without `go`. In `alarm.slint`, `Проведи, щоб вимкнути` only implements `tapped()` (`knob-nudge = 18px`), while `nav.rs:258` swallows horizontal drags starting at `x >= 28 px` — so the knob cannot actually be dragged, while `x < 28 px` left-edge back or `IDLE_TIMEOUT` silently dismisses `Route::Alarm` without snooze/stop.
* **Concrete fix:** Add `Drag::AlarmKnob` in `nav.rs` / `alarm.slint` to track the knob across the track and dismiss at `>= 75%`, and lock navigation (`edge-back`, `Rail`, `IDLE_TIMEOUT`) while `Route::Alarm` is ringing.

#### Task 3.5 — Check morning briefing ("The Day")
* **Result:** `Fail` · **Taps:** `3` (`rail` -> `Програми` -> `Календар`), blocked at stub · **Score:** `1/5` (Touch `Blocked`; `Illegible at distance` / dead nav)
* **Scripts run:** `p3-t2-t5-apps` (`009-apps_calendar.png`) + source inspection at `device-shell/ui/screens/day.slint:51-71`.
* **Where it fails:**
  1. **[Blocker] `Route.day` has zero UI entry points**: `Календар` in `AppsScreen` opens a stub card (`p3-t2-t5-apps/009-apps_calendar.png`), and there is no Home/Rail/post-alarm link to `DayScreen`.
  2. **[Major] Next-event title capped at `100 px` & `15 px` metadata (`day.slint:51-71`)**: Hard for a 67-year-old without glasses at 1 m, with no visible Back button.
* **Concrete fix:** Wire `Apps -> Календар` (and post-alarm morning briefing) to `Navigator.go(Route.day)`, widen `is-next` title to `160 px`, bump metadata to `17–18 px`, and add a `48×48` Back button.

#### Task 3.6 — Mute microphones without breaking morning alarm volume
* **Result:** `Fail` · **Taps:** `2` (`rail` -> `Мікрофон`) or `4` (`rail` -> `Параметри` -> `Приватність` -> Mic) · **Score:** `2/5` (Touch `< 150 ms`; `Broken recovery/offline`)
* **Scripts run:**
```bash
printf 'rail\ntap 740 380\nstate\nshot rail_mic_off\ntap 300 240\nstate\nshot home_mic_off\ntap 710 380\nstate\nshot face_mic_off\nback\nrail\ntap 710 132\nstate\nshot settings_wifi\nquit\n' | $B --lang uk --drive /Volumes/Builds/claude-bot/shell/usertest/live-a/p3-t6-mic
printf 'rail\ntap 740 380\ntap 710 132\ntap 140 114\nshot s_sound\ntap 140 162\nshot s_display\ntap 140 210\nshot s_voice\ntap 140 258\nshot s_privacy\ntap 140 354\nshot s_video\nquit\n' | $B --lang uk --drive /Volumes/Builds/claude-bot/shell/usertest/live-a/p3-t6-settings
printf 'wait 300\nrail\ntap 710 132\ntap 140 114\nswipe 660 220 500 220\nshot sound_drag\ntap 500 220\nshot sound_tap\nquit\n' | $B --lang uk --drive /Volumes/Builds/claude-bot/shell/usertest/live-a/p3-extra-2
```
* **Where the user hesitates / cannot read / is misled:**
  1. **[Blocker] Muting mic does NOT show `FaceState::Muted` on Home or `FaceScreen`**: Flipping `mic_on: false` via Rail syncs to `Settings -> Приватність` (`p3-t6-settings/011-s_privacy.png`), **but** Home `FaceWidget` stays normal `idle` (`p3-t6-mic/007-home_mic_off.png`) and tapping it still opens `СЛУХАЮ` with an un-slashed mic (`010-face_mic_off.png`).
  2. **[Major] Worse-than-expected Rail & Privacy text truncation**: In the Rail, muting mic causes the label to clip all the way down to **`"Мікроф..."`** (`p3-t6-mic/004-rail_mic_off.png`). In Privacy (`011-s_privacy.png`, `panes.slint:489-520`), the muted subtitle clips mid-word (`"...Натисни, щоб гово..."`), the card drops from solid to subtle glass, and the icon stays an un-slashed microphone.
  3. **[Major] Alarm volume slider in `Settings -> Звук` cannot be dragged**: Dragging `660,220 -> 500,220` leaves the `Будильник` slider unchanged (`p3-extra-2/020-sound_drag.png`); only tapping (`500, 220`, `022-sound_tap.png`) moves it, with no numeric `%` readout. (Positive: `Будильник` is clearly separated from media volume as `"Окремо від музики"`.)
  4. **[Minor] `Home` `StatusBar` ignores Rail Wi-Fi toggle**: Turning Wi-Fi off in Rail updates the Rail badge (`p3-extra-1/004-rail_wifi_off.png`) while Home `StatusBar` still shows a connected Wi-Fi icon (`006-home_wifi_off.png`).
* **Concrete fix:** Bind idle `Shell.face-state` to `SettingsState.mic-on` (`FaceState::Muted`), block passive wake when muted, fix Rail muted label (`"Мікр. вимк."` + wider row) and Privacy muted subtitle (`wrap: word-wrap` + `mic_off` slashed icon), and support horizontal dragging on `SettingsSound` sliders.

---

## 3. Static-Pass Hypotheses (`usertest-a.md`): Confirmed vs. Overturned / New Findings

| Claim from Static Pass (`usertest-a.md`) | Live Verdict | Live Evidence & Nuance |
|---|---|---|
| Light-mode Rail renders near-black icons/text on `#121215f7` (`T1.1 #1`) | **Confirmed** | `p1-t1-light/002-tap.png`: clock `18:49`, `<`, shortcuts, and active `Wi-Fi` label are black-on-dark-charcoal. |
| `AppsScreen` Focus/Converter/Shopping/Alarm/Calendar open stubs (`T1.1–T3.5`) | **Confirmed + Expanded** | Every single app on `AppsScreen` (`Фокус`, `Конвертер`, `Покупки`, `Будильник`, `Календар`, `Таймер`, `Музика`, `Налаштування`, `Магазин`) opens a stub or dead-pulses. **New live finds:** Page 2 (`p1-t2-c/004-dot_402.png`) duplicates 3 apps + uses `home.png` for `Магазин`; Page 3 duplicates `Погода`/`Радіо`; Page 2's dot hit zone is only `16 px` (`418,452` skips to Page 3); horizontal page swipe fails. |
| Right-edge `18 px` rail strip is tight (`T1.1 #3`) | **Confirmed + Expanded** | `swipe 775->620` misses (`p1-t1-a/001-swipe.png`); `795->620` hits (`003-swipe.png`). **New live find:** Re-opening the rail immediately after tapping outside to close fails during the `240 ms` scrim fade (`p3-extra-1/007-rail.png` vs `p3-home-swipe/015-rail_after_300ms.png`). |
| `IDLE_TIMEOUT = 30s` kicks Night Clock back to bright Home (`T3.3 #1`) | **Confirmed live** | `p3-t3-idle/004-night_before.png` (`route: "night_clock"`) auto-exits to `007-night_after_31s.png` (`route: "none"`, bright Home) after `wait 31000`. |
| Night Clock chrome digits break up, `"07:00"` faint, white rail handle leaks light (`T3.1 #2–#3`) | **Confirmed live** | `p3-t1-tap/004-night_dark.png`; single tap `400,240` wakes straight to Home (`007-after_single_tap.png`). Confirmed positive: opening from Light mode forces `#000000` (`p3-t3-light-night/005-night_from_light.png`). |
| `TimersScreen` `"12:40"` chrome loses legibility & timers never sync to Home (`T2.1`) | **Nuanced / Partially Overturned** | **Confirmed:** Home `TimerWidget` stays frozen at `"Паста 12:40"` (`p2-t1-t2-light/007-back.png`) and Dark mode chrome strokes break up (`p2-t1-t2-dark/006-tap.png`). **Overturned/refined:** Inside `TimersScreen`, all 3 timers tick live every second (`p2-t1-t2-light/002-wait.png`), `+1 хв` / `Pause` / row swap work smoothly, and **Light mode** gunmetal digits read cleanly (`001-tap.png`). |
| Top-edge swipe down & `Controls` sliders fail on drag (`T2.6 #1–#2`) | **Confirmed + Expanded** | `swipe 400,10->400,300` ignored (`p2-t6-a/001-swipe.png`); vertical volume drag ignored (`p2-t6-b/004-drag_vol.png`), tap-to-jump works (`006-tap_vol.png`), and volume doesn't sync to `Settings -> Звук` (`p2-t3-vol-sync/008-settings_sound_after_controls.png`). **New live find:** `Settings -> Звук` horizontal `Будильник` slider ALSO fails on drag (`p3-extra-2/020-sound_drag.png`). |
| Rail `"Мікрофон вимк."` will elide & Privacy subtitle truncates (`T3.6 #2`) | **Confirmed (Worse Live)** | Rail clips even `"Мікрофон"` down to **`"Мікроф..."`** when muted (`p3-t6-mic/004-rail_mic_off.png`); Privacy clips `"...щоб гово..."` (`p3-t6-settings/011-s_privacy.png`) and Home `FaceWidget` stays `idle` (`p3-t6-mic/007-home_mic_off.png`). |
| `FaceWidget` & `NowPlayingWidget` behavior (`T1.5`, `T4.1`) | **Confirmed + New Find** | `FaceWidget` opens `СЛУХАЮ` and freezes (`p1-t5-b/004-wait.png`); Home `▶` disc opens `Music` instead of toggling playback (`p1-t1-quiet-home/005-tap.png`). **New live find:** First pointer event at `t=0` (`tap 710 380` or `rail`) dropped on startup in `p1-t5-a` and `p2-t4-shopping-check`; Home horizontal swipe (`650->150`) swipes cleanly to `FaceScreen` (`p3-home-swipe/004-swipe_left_from_home.png`). |
| Sub-screen internals (`Alarm` drag knob, `Converter` chips, `ShoppingList` 8th row, `Day` 100 px title, `Message` reply, `VideoSettings` audio-only) | **Unreachable via live touch** | Confirmed unreachable from Home without `go`; source behavior verified directly in `alarm.slint:269-278`, `nav.rs:258`, `day.slint:59`, `message.slint:99-129`. |

---

## 4. Ranked Fix List (Top 15)

| Rank | Severity | Fix | File(s) |
|---:|---|---|---|
| **1** | **Blocker** | **Exempt `NightClock`, `Alarm`, `VideoPlayer`, `NowPlaying`, and `Setup` from `IDLE_TIMEOUT` (30 s)** and wire the `22:00–07:00` / 3-min idle Night Clock trigger so bedside sleep never flashes bright Home at 3 AM. | `device-shell/src/app.rs`, `device-shell/ui/widgets/settings/state.slint` |
| **2** | **Blocker** | **Wire `AppsScreen` icons to real routes & fix Page 2/3 duplicates and dot hit zones:** Route `Будильник`, `Таймер`, `Музика`, `Погода`, `Календар`, `Покупки`, `Конвертер`, `Налаштування`, `Магазин`, and add `Відео` via `Navigator.go(...)`; remove duplicated Page 2/3 items, fix `Магазин`'s House icon, widen paging dot targets, and support horizontal swipe paging. | `device-shell/ui/screens/apps.slint`, `device-shell/ui/routes.slint` |
| **3** | **Blocker** | **Fix Light-mode Rail contrast, `"Мікроф..."` truncation, scrim reopen trap, and `StatusBar` overlap:** Lock Rail inactive icons/clock to light ink on `#121215f7` (or add a light Rail surface), widen `edge-w` (`18 -> 30 px`), stop the closing scrim (`pos > 0.05`) from blocking a quick reopen, hide the handle on `NightClock` / `Alarm`, fade `StatusBar` (`1 - rail.pos`), and shorten muted label (`"Мікр. вимк."`). | `device-shell/ui/widgets/rail/rail.slint`, `device-shell/ui/app-window.slint`, `device-shell/i18n/uk/LC_MESSAGES/device-shell.po` |
| **4** | **Blocker** | **Implement top/bottom edge drawers & draggable sliders across `ControlsScreen` and `SettingsSound`:** Replace `Axis::Vertical => Drag::Swallow` with top-down `Controls` and bottom-up `Apps` drawers; forward drags inside vertical (`Controls`) and horizontal (`SettingsSound`) slider bounds; unify `ControlsScreen.volume`, `SettingsState.volume`, and `MusicState.volume` + live `HomeData` clock. | `device-shell/src/nav.rs`, `device-shell/ui/screens/controls.slint`, `device-shell/ui/widgets/settings/panes.slint`, `device-shell/ui/widgets/settings/state.slint`, `device-shell/ui/widgets/music/state.slint` |
| **5** | **Blocker** | **Wire `SettingsState.mic-on` to `Shell.face-state` (`FaceState::Muted`) & fix Privacy mute card:** Display `FaceState::Muted` on `HomeScreen` `FaceWidget` and `FaceScreen` whenever `mic-on == false`, prevent passive wake when muted, wrap/shorten Privacy's truncated `"Ключове слово вимкнено..."` subtitle, and add a slashed `mic_off` icon. | `device-shell/src/app.rs`, `device-shell/ui/screens/home.slint`, `device-shell/ui/screens/face-screen.slint`, `device-shell/ui/widgets/settings/panes.slint`, `device-shell/ui/widgets/settings/icon.slint` |
| **6** | **Blocker** | **Make Alarm "Slide to stop" draggable & lock navigation during ringing:** Implement `Drag::AlarmKnob` (`>= 75%` travel to dismiss) in `nav.rs` / `alarm.slint`, disable left-edge back & Rail during `Route::Alarm`, and add a real `AlarmState` store + voice/touch alarm creation. | `device-shell/src/nav.rs`, `device-shell/ui/screens/alarm.slint`, `device-shell/src/app.rs` |
| **7** | **Blocker** | **Sync `TimersScreen` with Home `TimerWidget`, add `+ Новий` touch creation, ringing overlay & inline Stop:** Share ticked timer state globally so Home reflects the soonest timer, remove/collapse stopped `00:00` rows, add inline Stop on secondary rows, add a `+ Новий` timer creator, and trigger a ringing overlay + voice `"стоп"` at `00:00`. | `device-shell/ui/screens/timers.slint`, `device-shell/ui/screens/home.slint`, `device-shell/src/app.rs`, `device-shell/ui/router.slint` |
| **8** | **Blocker** | **Wire Video client navigation (`VideoHome` -> `Search`/`Watch` -> `Summary` -> `Player` -> `Settings`) & `Audio only` screen-off:** Connect all Video CTAs to `Navigator.go(...)`, render the black tap-to-wake overlay for `Audio only`, and show subtitle overlays when `captions-on`. | `device-shell/ui/screens/video-home.slint`, `device-shell/ui/screens/video-search.slint`, `device-shell/ui/screens/video-watch.slint`, `device-shell/ui/screens/video-summary.slint`, `device-shell/ui/screens/video-player.slint`, `device-shell/ui/screens/video-settings.slint` |
| **9** | **Blocker** | **Replace full-screen `MessageScreen` takeover & dead `"Listening for reply..."` state:** Render incoming message banners as a non-blocking top strip in `AppWindow`, gate them on `!SettingsState.dnd-on`, show a DND icon in `StatusBar`, and wire `Відповісти` to dictation transcript + `Надіслати` / `Скасувати`. | `device-shell/ui/screens/message.slint`, `device-shell/ui/app-window.slint`, `device-shell/ui/status-bar.slint` |
| **10** | **Major** | **Fix Night Clock legibility, next-alarm visibility on Home, and 2-tap wake:** Replace `opacity: 0.36` `NightMetalClock` with flat `Inter` ExtraLight `#ffffff59` digits, enlarge next-alarm (`22–24 px`) bound to real alarm state, surface next alarm on Home, and require 2-step tap (dim preview -> wake) on `NightClockScreen` plus a "screen off in dark" setting. | `device-shell/ui/screens/night-clock.slint`, `device-shell/ui/screens/home.slint`, `device-shell/ui/status-bar.slint`, `device-shell/ui/widgets/settings/panes.slint` |
| **11** | **Major** | **Wire voice state loop (`Listening -> Thinking -> Answer -> 5–6 s follow-up`), audio ducking, and Shopping List voice-add:** Connect ASR/NLU states in `app.rs`, duck media playback during `Listening`/`Speaking`, replace the 1.4 s hardcoded `"Помідори"` mock in `ShoppingListScreen`, and fix first-frame startup tap drop (`t=0`). | `device-shell/src/app.rs`, `device-shell/ui/screens/face-screen.slint`, `device-shell/ui/screens/shopping-list.slint` |
| **12** | **Major** | **Improve Dark-mode `TimersScreen` ring contrast:** Use flat crisp white `Inter` Light numerals inside the Dark-mode timer ring (reserving liquid metal for `>= 150 px` Home clocks and Light-mode gunmetal). | `device-shell/ui/screens/timers.slint` |
| **13** | **Major** | **Add visible `48×48` Back buttons on single-depth pushed screens & fix `DayScreen` legibility:** Add header Back buttons on `Timers`, `Controls`, `Converter`, `ShoppingList`, `Weather`, and `Day`; widen `DayScreen`'s `is-next` title from `100 px` to `160 px` and bump `15 px` labels to `17–18 px`. | `device-shell/ui/screens/timers.slint`, `device-shell/ui/screens/controls.slint`, `device-shell/ui/screens/converter.slint`, `device-shell/ui/screens/shopping-list.slint`, `device-shell/ui/screens/weather.slint`, `device-shell/ui/screens/day.slint` |
| **14** | **Major** | **Fix `StatusBar` Wi-Fi icon ignoring Rail Wi-Fi toggle & Home `NowPlayingWidget` play disc:** Bind `StatusBar.wifi` to `SettingsState.wifi-on` and hit-test the `48×48` play disc on Home's `NowPlayingWidget` to toggle `MusicState.toggle-play()` instead of pushing `Route.music`. | `device-shell/ui/status-bar.slint`, `device-shell/ui/screens/home.slint`, `device-shell/ui/app-window.slint` |
| **15** | **Major** | **Fix touch targets `< 44 px` in Converter, Shopping List, and Video Player:** Raise `CategoryChip` height (`40 -> 48 px`), keep `ShoppingRow` pitch `>= 48 px` inside a `Flickable`, and enlarge `VideoPlayerBar` / `VideoSettings` back controls (`32–36 -> 44 px`). | `device-shell/ui/screens/converter.slint`, `device-shell/ui/screens/shopping-list.slint`, `device-shell/ui/widgets/video/controls.slint`, `device-shell/ui/screens/video-settings.slint` |
