# Device UI User Test Report — Personas 1–3 (`device-shell`)

**Scope & method:** Read-only usability and flow audit of `device-shell` (5" / 800×480 Slint UI) across Personas 1 (**Alina**), 2 (**Taras**), and 3 (**Halyna**) from [`user-test-plan.md`](./user-test-plan.md), grounded in `/Volumes/Builds/claude-bot/shell/usertest/shots/{dark,light}-*.png`, `/Volumes/Builds/claude-bot/shell/lead-walk/*.png`, `device-shell/ui/**/*.slint`, `device-shell/src/nav.rs`, `device-shell/src/gesture.rs`, `device-shell/src/app.rs`, and `device-shell/docs/MOTION-PASS.md`. Because this is a static/walk-capture review without a live microphone or Pi hardware, live ASR/LLM/wake-word timing could not be measured (`N/A`); local UI transition timing is evaluated from the spring/motion specs (`Spring1D` stepped at `8 ms` in `app.rs:22`, `Motion.micro` = `90 ms`, `Motion.snappy` = `160 ms`, `Motion.standard` = `240 ms`).

---

## 1. Summary Table

| Persona | Task | Result | Score (Latency / Failure Class) | Top Issue |
|---|---|---|---|---|
| **1. Alina** (Student desk) | 1. Silent study session via right-edge rail | **Fail** | Touch `< 150 ms` (rail), Intent `N/A` · `Touch target miss` / unwired app | Light-mode rail renders dark `#0b0b0c` icons/text on `#121215f7` (`light-rail.png`); **Фокус** opens a stub card (`apps.slint:478`); **Таймери** cannot create a 25-min timer by touch. |
| **1. Alina** (Student desk) | 2. Convert units without speaking aloud | **Fail** | Touch `< 150 ms` (keypad) · `Touch target miss` / unwired nav | **Конвертер** in `AppsScreen` opens a placeholder sheet instead of `Route.converter` (`apps.slint:474`); category chips are `40 px` tall (`converter.slint:15`); no visible Back button. |
| **1. Alina** (Student desk) | 3. Find long technical video & summarize | **Fail** | Voice `N/A`, Touch `Blocked` · `Illegible at distance` / unwired nav | No UI entry point to Video from Home, Rail, or Apps; tapping **Пошук** / cards / **Переказати** / **Дивитися відео** never navigates (`Navigator.go` unused); series titles elide identically (`dark-video-summary.png`). |
| **1. Alina** (Student desk) | 4. Video playback controls & SponsorBlock skip | **Fail** | Touch `< 150 ms` (HUD) · `Touch target miss` / unwired nav | Settings icon in `VideoPlayerBar` never opens `Route.video_settings` (`video-player.slint:433`); **Лише звук** (`Екран гасне`) leaves screen lit (`190-video_settings-toggle_audio_only.png`); speed pill is `32 px` high (`video/controls.slint:847`). |
| **1. Alina** (Student desk) | 5. Multi-turn question without repeating «Блінк» | **Pass with friction** | Voice `N/A`, Touch `< 150 ms` · `Broken recovery/offline` | `FaceScreen` enters `Listening` (`dark-face.png`), but `Listening -> Thinking -> Answer -> 5–6 s follow-up` state machine is not wired in `app.rs`; 30 s idle timer returns Home regardless of TTS reading. |
| **1. Alina** (Student desk) | 6. Reply to incoming Telegram message by voice | **Fail** | Voice `N/A`, Touch `< 150 ms` · `Broken recovery/offline` | `MessageScreen` covers Home with a full-screen dark scrim (`dark-message.png`) instead of a top strip; tapping **Відповісти** freezes auto-dismiss on `"Слухаю відповідь..."` with no transcript, confirm, cancel, or send (`265-message-tap_reply.png`). |
| **2. Taras** (Noisy kitchen) | 1. Set & label multiple concurrent timers by voice | **Fail** | Voice `N/A`, Intent `N/A` · `Illegible at distance` / unimplemented NLU | No local voice intent parser; `HomeScreen` `TimerWidget` is hardcoded to `"Паста"` / `"12:40"` and never ticks or syncs with `TimersScreen`; `"12:40"` chrome numerals lose contrast on dark ring (`dark-timers.png`). |
| **2. Taras** (Noisy kitchen) | 2. Add +1 min and pause/stop timer with wet hands | **Pass with friction** | Touch `< 150 ms` · `Touch target miss` (missing Back / 2-step stop) | Large `64–84 px` buttons work well, **but** secondary rows (`Пральна машина`, `Чай`) lack inline Pause/Stop, stopping leaves a `00:00` ghost entry (`026-timers-tap_stop.png`), and there is no visible Back button. |
| **2. Taras** (Noisy kitchen) | 3. Hands-free ducking + add groceries while music plays | **Fail** | Voice `N/A` · `Unexpected speech/noise` / unimplemented audio | No audio ducking or voice-to-list wiring; volume state is fragmented across 4 disconnected properties (`MusicState.volume`, `ControlsScreen.volume`, `SettingsState.volume`, `VideoState.muted`). |
| **2. Taras** (Noisy kitchen) | 4. Check off groceries by touch & add by voice | **Fail** | Touch `< 150 ms`, Voice `N/A` · `Touch target miss` | Unreachable from `AppsScreen` (`apps.slint:472`); 8th item shrinks row pitch to `42 px` (`shopping-list.slint:164`); **Додати голосом** runs a fake 1.4 s timer that always adds `"Помідори"` (`250-shopping_list-tap_voice_add.png`). |
| **2. Taras** (Noisy kitchen) | 5. Silence ringing timer without touching screen | **Fail** | Voice `N/A` · `Unexpected speech/noise` / missing alert | Timers reaching `00:00` silently set `t0-stopped = true` (`timers.slint:200`) with no ringing overlay, chime, or voice `"стоп"` handler. |
| **2. Taras** (Noisy kitchen) | 6. Adjust volume quickly without Settings | **Fail** | Touch `Blocked` · `Touch target miss` / missing drag | Top-edge swipe down is swallowed (`nav.rs:268`); `ControlsScreen` vertical sliders (`controls.slint:317`) only support tap-to-jump, not drag; volume (`45%`) does not update `MusicState` or `SettingsState`. |
| **3. Halyna** (67, bedside) | 1. Read time, weather & next alarm without glasses | **Pass with friction** | Glance `< 150 ms` · `Illegible at distance` | Home `18:33` & `3°` are crisp, **but** Home shows no next alarm (`home.slint:78`); Night Clock chrome `18:33` at `opacity: 0.36` breaks up on black (`dark-night-clock.png`), `"07:00"` is hardcoded/dim (`25%` alpha), and the bright rail handle (`4×80 px`) leaks light on the right edge. |
| **3. Halyna** (67, bedside) | 2. Set morning alarm by voice & verify | **Fail** | Voice `N/A`, Intent `N/A` · unimplemented alarm store | No alarm data model or voice/touch alarm creation; `"07:00"` is hardcoded in `alarm.slint:138` and `night-clock.slint:80`; `"Будильник"` in Apps opens a placeholder stub. |
| **3. Halyna** (67, bedside) | 3. Verify zero 3 AM disturbances & true dark sleep | **Fail** | Recovery `Blocked` · `Broken recovery/offline` | **Critical:** `IDLE_TIMEOUT = 30s` (`app.rs:18, 466`) auto-closes `Route::NightClock` back to bright `HomeScreen` after 30 s! `22:00–07:00` schedule in `SettingsState` is unwired; tapping anywhere wakes straight to bright Home. |
| **3. Halyna** (67, bedside) | 4. Snooze & dismiss ringing alarm half-asleep | **Fail** | Touch `< 150 ms` (Snooze) / `Blocked` (Stop) · `Touch target miss` | **Critical:** **Проведи, щоб вимкнути** cannot be dragged (`nav.rs:258` swallows non-edge horizontal drags; tapping only nudges 18 px in `034-alarm-tap_swipe_pill.png`). Meanwhile left-edge swipe (`x < 28`) & rail & 30 s idle bypass alarm safety. |
| **3. Halyna** (67, bedside) | 5. Check morning briefing ("The Day") | **Fail** | Touch `Blocked` · `Illegible at distance` / unwired nav | `Route.day` has no UI entry point from Home, Rail, Apps, or post-alarm; next-event title `"Стендап"` is capped at `100 px` width (`day.slint:59`); no visible Back button. |
| **3. Halyna** (67, bedside) | 6. Mute mics without breaking alarm volume | **Fail** | Touch `< 150 ms` · `Broken recovery/offline` / unwired state | Privacy mic card (`dark-settings-privacy.png`) & Rail `"Мікрофон"` toggle `SettingsState.mic-on`, **but** `Shell.face-state` never changes to `FaceState::Muted` on Home; muted subtitle elides (`303-settings_privacy-toggle_mic.png`); rail `"Мікрофон вимк."` overflows `60 px` label box. |

**Overall tally (18 tasks):** `0 Pass`, `3 Pass with friction`, `15 Fail`.

---

## 2. Per-Task Walkthroughs & Findings

### Persona 1: Alina, 21 — University Student at Her Study Desk

#### Task 1.1 — Start a silent study session via the right-edge rail
* **Walkthrough:**
  1. Swipe inward from the right edge (`x: 782..800`, `edge-w: 18px` in `device-shell/ui/widgets/rail/rail.slint:164, 200-206`).
  2. Rail opens (`dark-rail.png`), showing shortcuts (`Параметри`, `Керування`, `Wi-Fi`, `Нічний`, `Таймери`, `Програми`), wide toggles (`Тихо`, `Мікрофон`), and the bottom Bot button.
  3. Tap **Тихо** (`rail.slint:452-460`) -> `SettingsState.dnd-on` flips to `true`.
  4. Tap **Програми** (`rail.slint:413-418`) -> `AppsScreen` (`dark-apps.png`), then tap **Фокус** (`apps.slint:275, 478`).
* **Result & Score:** `Fail` · Touch transition `< 150 ms` (rail opens 1:1 with `240 ms` settle); intent execution `N/A`; failure class: `Touch target miss` / unwired feature.
* **Problems found:**
  1. **Blocker — Light-mode Rail is black-on-black / unreadable:** `Rail` panel background is hardcoded dark (`#121215f7`, `rail.slint:255`), while `RailRow`, `RailShortcut`, `Back`, and the clock header draw icons and captions using `Theme.fg` (`#0b0b0c` in light mode) and `#ffffff` sub-text. In `light-rail.png`, `"18:33"`, `<`, `"Параметри"`, `"Керування"`, `"Нічний"`, `"Таймери"`, `"Програми"`, `"Тихо"`, and `"Мікрофон"` render dark-on-dark and are nearly invisible.
     * *Evidence:* `/Volumes/Builds/claude-bot/shell/usertest/shots/light-rail.png`; `device-shell/ui/widgets/rail/rail.slint:98, 128, 255, 295, 331`.
     * *Fix:* Either give `Rail` a light glass/sheet palette when `!Theme.dark`, or lock all rail icons/text to `#ffffff` / `#ffffffd9` on `#121215f7` instead of `Theme.fg`.
  2. **Blocker — Focus app is a dead placeholder card; Timers cannot set 25 min by touch:** Tapping **Фокус** in `AppsScreen` expands `launch-sheet` showing only `"Фокус"` and `"Натисни назад, щоб повернутися"` (`apps.slint:415-454, 478`). Falling back to **Таймери** in the rail opens `TimersScreen` (`dark-timers.png`), which has only 3 hardcoded timers (`Паста`, `Пральна машина`, `Чай`) and no `+ New timer` / `25:00` preset control.
     * *Evidence:* `device-shell/ui/screens/apps.slint:458-484`; `device-shell/ui/screens/timers.slint:117-134`; `/Volumes/Builds/claude-bot/shell/lead-walk/225-apps-launch_alarm.png`.
     * *Fix:* Wire `Focus` icon to a real Focus/Pomodoro screen (or `Navigator.go(Route.timers)` with a 25-min preset) and add a `+ Новий` / preset creator on `TimersScreen`.
  3. **Major — DND ("Тихо") does not suppress `MessageScreen` and `edge-w: 18px` is tight:** `SettingsState.dnd-on` is never checked before showing `Route.message` (`message.slint`), and the `18 px` right-edge drag strip (`rail.slint:164`) is ~2 mm wide beside a physical bezel.
     * *Evidence:* `device-shell/ui/widgets/rail/rail.slint:164, 452-460`; `device-shell/ui/screens/message.slint:13-33`.
     * *Fix:* Widen `edge-w` to `28–32 px` (matching left-edge `28 px` back zone) and gate non-alarm banners in `app.rs` on `!SettingsState.dnd-on`.
  4. **Minor — Rail overlaps Home status bar `"87%"` (`dark-rail.png`):** When the rail opens (`x: 680..800`), `StatusBar` (`status-bar.slint:12-18`) keeps `"87%"` visible right up against the rail's left shadow edge (`x: 600..686`).
     * *Evidence:* `/Volumes/Builds/claude-bot/shell/usertest/shots/dark-rail.png`; `device-shell/ui/app-window.slint:159-164`.
     * *Fix:* Fade `StatusBar` opacity with `1 - rail.pos`.

#### Task 1.2 — Convert units mid-problem without speaking aloud
* **Walkthrough:** Open rail -> **Програми** -> tap **Конвертер** (`apps.slint:273, 474`) -> switch chip to **Довжина** (`Length`) -> clear `100` -> enter `250` -> tap swap (`56×56` disc) -> read output.
* **Result & Score:** `Fail` · Touch `< 150 ms` inside Converter; failure class: `Touch target miss` / unwired navigation.
* **Problems found:**
  1. **Blocker — Converter cannot be opened from `AppsScreen`:** Tapping **Конвертер** calls `open-app(7, ...)` (`apps.slint:474`) which opens the static placeholder card (`launch-sheet`), never `Navigator.go(Route.converter)`.
     * *Evidence:* `device-shell/ui/screens/apps.slint:57-71, 474, 533`.
     * *Fix:* Route built-in apps (`Будильник`, `Таймер`, `Музика`, `Погода`, `Календар`, `Покупки`, `Конвертер`, `Налаштування`, `Магазин`) via `Navigator.go(...)` after the 340 ms launch zoom (or directly).
  2. **Major — Category chips are `40 px` tall (`< 44 px`):** `"Вага"`, `"Довжина"`, `"Об'єм"`, `"Температура"` (`dark-converter.png`) have `height: 40px` (`converter.slint:15`).
     * *Evidence:* `device-shell/ui/screens/converter.slint:15, 342`; `/Volumes/Builds/claude-bot/shell/usertest/shots/dark-converter.png`.
     * *Fix:* Increase `CategoryChip` height and hit rect to `46–48 px`.
  3. **Minor — No visible Back button & no Clear (`C`) key:** Switching to **Довжина** pre-fills `100`, requiring 3 backspace taps before typing `250` (as seen in `262-converter-tap_swap.png` where 1 backspace left `25` -> `2512,5`). Exiting relies entirely on the hidden `28 px` left-edge swipe (`nav.rs:16`).
     * *Evidence:* `device-shell/ui/screens/converter.slint:292-312, 520-551`; `/Volumes/Builds/claude-bot/shell/lead-walk/262-converter-tap_swap.png`.
     * *Fix:* Add a `48×48` glass Back button in the header (or long-press `bs` / `C` key to clear).

#### Task 1.3 — Find a long technical video and ask the bot to summarize it
* **Walkthrough:** Attempt to open Video from Home/Rail/Apps -> voice search `"Блінк, знайди лекцію про термоядерний синтез"` -> filter 20+ min -> open watch page -> tap **Переказати** -> tap **Дивитися відео**.
* **Result & Score:** `Fail` · Voice `N/A`; Touch navigation `Blocked`; failure class: `Illegible at distance` / unwired navigation.
* **Problems found:**
  1. **Blocker — Zero UI entry points to `Route.video_home`:** Video is absent from `HomeScreen` (`dark-home.png`), `Rail` (`dark-rail.png`), and `AppsScreen` (`dark-apps.png`). A user cannot reach any of the 11 video screens without an external command.
     * *Evidence:* `device-shell/ui/screens/home.slint:64-92`; `device-shell/ui/widgets/rail/rail.slint:364-420`; `device-shell/ui/screens/apps.slint:143-150, 271-278`.
     * *Fix:* Add a **Відео** app icon to `AppsScreen` (page 0) and/or a shortcut in `Rail` / `Music` switcher.
  2. **Blocker — Video flow screens are disconnected (`Navigator.go` never called):**
     - `VideoHomeScreen` (`dark-video-home.png`): tapping search pill/mic (`video-home.slint:380-385`) or a video card (`410-424`) only pulses / sets `VideoState`, never opens `Route.video_search` or `Route.video_watch`.
     - `VideoSearchScreen` (`dark-video-search.png`): tapping a result row (`video-search.slint:280-282`) highlights it without opening `Route.video_watch`.
     - `VideoWatchScreen` (`dark-video-watch.png`): tapping **Переказати** (`sum-btn`, `video-watch.slint:350-351`) only pulses, never triggers `Thinking` -> `Route.video_summary`.
     - `VideoSummaryScreen` (`dark-video-summary.png`): tapping **Дивитися відео** (`watch-btn`, `video-summary.slint:258-268`) never opens `Route.video_player`.
     * *Evidence:* `device-shell/ui/screens/video-home.slint:379-425`; `video-search.slint:255-283`; `video-watch.slint:331-362`; `video-summary.slint:257-275`.
     * *Fix:* Wire `Navigator.go(...)` across Search Pill -> `video_search`, Cards/Rows -> `video_watch`, **Переказати** -> `video_summary`, and **Дивитися відео** / thumbnail Play -> `video_player`.
  3. **Major — `"Увесь цикл"` (`Full series`) episode titles elide identically (`dark-video-summary.png`):** Episodes 1–3 all display `"How nuclear fusion wo..."` at `180 px` width (`video-summary.slint:200-203, 225-231`), hiding the episode number `(1)`, `(2)`, `(3)` at desk distance.
     * *Evidence:* `/Volumes/Builds/claude-bot/shell/usertest/shots/dark-video-summary.png`; `device-shell/ui/screens/video-summary.slint:222-232`.
     * *Fix:* Prefix rows with `"1 · ..."`, `"2 · ..."` or allow 2-line title wrap with 1-line subtitle.
  4. **Major — Unintuitive feed scroll-up (`dark-video-home.png`):** Vertical drags are swallowed (`nav.rs:268`); tapping the peeking row 2 scrolls down (`video-home.slint:416-417`), and the only way back up is tapping the `"Відео"` heading (`40..200, 26..80`, `video-home.slint:408-409`), which has no visual affordance.

#### Task 1.4 — Check video playback controls & SponsorBlock skip
* **Walkthrough:** On `VideoPlayerScreen` (`dark-video-player.png`), tap bottom-right settings icon (`sliders`) to open `VideoSettingsScreen` (`dark-video-settings.png`), change speed to `1,25×`, enable Ukrainian captions, verify SponsorBlock skip markers, and toggle **Лише звук** (`Екран гасне`).
* **Result & Score:** `Fail` · Touch `< 150 ms`; failure class: `Touch target miss` / unwired nav.
* **Problems found:**
  1. **Blocker — Cannot open Video Settings from Video Player:** Tapping the sliders icon (`x: 704..756`, `video-player.slint:433-435`) only calls `bar.pulse-sliders()` and never calls `Navigator.go(Route.video_settings)`.
     * *Evidence:* `device-shell/ui/screens/video-player.slint:433-435`.
     * *Fix:* Call `Navigator.go(Route.video_settings)` from `bar.pulse-sliders()`.
  2. **Blocker — `"Лише звук"` (`Екран гасне`) does nothing visually:** Toggling `VideoState.audio-only` in `VideoSettingsScreen` (`video-settings.slint:483`) leaves the video frame and bright sheet fully lit (`190-video_settings-toggle_audio_only.png`), and `IDLE_TIMEOUT = 30s` (`app.rs:18`) would kick the user off `VideoPlayer` to Home after 30 s anyway!
     * *Evidence:* `/Volumes/Builds/claude-bot/shell/lead-walk/190-video_settings-toggle_audio_only.png`; `device-shell/ui/screens/video-settings.slint:482-484`; `device-shell/src/app.rs:18, 446-482`.
     * *Fix:* Render a pure-black tap-to-wake audio-only overlay when `VideoState.audio-only` is true, and exempt active media/night-clock routes from `IDLE_TIMEOUT`.
  3. **Major — No subtitle text rendered & small visual bar buttons (`< 44 px`):** Even with `Субтитри: Українська, автопереклад` and `captions-on: true`, `VideoPlayerScreen` renders no caption box (`dark-video-player.png`). In `VideoPlayerBar` (`video/controls.slint:808-884`), the visual discs for volume, captions, and sliders are `36×36 px` and the speed pill is `52×32 px`; inside `VideoSettingsScreen`, the sub-page back button (`video-settings.slint:300-303`) is also `36×36 px`.
     * *Evidence:* `device-shell/ui/widgets/video/controls.slint:808-884`; `device-shell/ui/screens/video-settings.slint:300-303`; `/Volumes/Builds/claude-bot/shell/usertest/shots/dark-video-player.png`.
     * *Fix:* Enlarge visual targets to `44×44 px` (speed pill `56×44 px`), add a caption preview overlay when `captions-on`, and support drag-scrubbing on the progress bar.

#### Task 1.5 — Ask a multi-turn question without repeating «Блінк»
* **Walkthrough:** Tap `FaceWidget` (`84×114 px`, `home.slint:85`) or Bot button in Rail (`rail.slint:478`) -> `FaceScreen` enters `СЛУХАЮ` (`dark-face.png`) -> speak query -> `ДУМАЮ` -> Answer (`FaceAnswerCard`) -> follow-up without «Блінк» or tap **Погодинно** / **На тиждень** -> 30 s idle return to Home.
* **Result & Score:** `Pass with friction` · Touch `< 150 ms`, Voice `N/A`; failure class: `Broken recovery/offline`.
* **Problems found:**
  1. **Major — Voice loop states (`Thinking`, `Speaking`/Answer, 5–6 s follow-up window) are not wired in `app.rs`:** `open-face()` sets `FaceState::Listening` with static sample text `"Яка завтра погода у Львові?"` (`face-screen.slint:160`, `app.rs:606-618`). There is no interactive transition to `Thinking` (`thinking-pill.slint`), `Speaking` (`answer-card.slint`), or a `5–6 s` follow-up listening window (`SettingsState.follow-up` in `settings-voice` is UI-only).
     * *Evidence:* `device-shell/src/app.rs:573-580, 606-618`; `device-shell/ui/screens/face-screen.slint:156-175`.
     * *Fix:* Wire the real voice pipeline (or a demo state sequencer) from `Listening` -> `Thinking` -> `Speaking` -> 5–6 s `Listening` follow-up before returning to `Idle`.
  2. **Minor — 30 s idle timer does not account for long answers:** `IDLE_TIMEOUT = 30s` (`app.rs:18, 446-482`) starts as soon as `FaceScreen` opens, so a slow answer + reading can be cut off mid-glance unless pointer input refreshes it.
     * *Evidence:* `device-shell/src/app.rs:18, 446-482`.
     * *Fix:* Reset `timers.idle` when TTS finishes speaking, not only on pointer events.

#### Task 1.6 — Reply to an incoming Telegram message by voice
* **Walkthrough:** Incoming `MessageScreen` (`dark-message.png`) -> tap **Відповісти** (`164×56 px`, `message.slint:110`) -> dictate reply `"Будеш..."` -> verify transcript -> send.
* **Result & Score:** `Fail` · Touch `< 150 ms`, Voice `N/A`; failure class: `Broken recovery/offline`.
* **Problems found:**
  1. **Blocker — Dead-end `"Слухаю відповідь..."` state with no transcript, confirm, cancel, or send:** Tapping **Відповісти** (`265-message-tap_reply.png`) sets `root.replying = true` (`message.slint:126`), pauses `auto-dismiss`, and changes text to `"Слухаю відповідь..."` / button to `"Слухаю"`. Nothing records, transcribes, confirms, or sends; tapping `"Слухаю"` again silently cancels back to the original message, and tapping below the banner discards without feedback.
     * *Evidence:* `/Volumes/Builds/claude-bot/shell/lead-walk/265-message-tap_reply.png`; `device-shell/ui/screens/message.slint:18-27, 99-129`.
     * *Fix:* Transition **Відповісти** into a compact dictation + transcript preview state inside the banner (with **Надіслати** / **Скасувати** pills and auto-send countdown).
  2. **Major — Full-screen dark takeover instead of top-strip overlay:** Because `MessageScreen` is a `Router` sheet with `BackdropLayer` + `AppsBackdropScrim` (`app-window.slint:147`, `message.slint:35-38`), receiving a message hides Home/Video/Music completely under a dark blurred screen (`dark-message.png`).
     * *Evidence:* `/Volumes/Builds/claude-bot/shell/usertest/shots/dark-message.png`; `device-shell/ui/screens/message.slint:35-38`.
     * *Fix:* Render incoming message banners as a floating overlay layer in `AppWindow` above `Router` (like `Rail`), keeping the active screen visible underneath.

---

### Persona 2: Taras, 36 — Parent Cooking in a Noisy Kitchen

#### Task 2.1 — Set and label multiple concurrent timers over kitchen noise
* **Walkthrough:** Say «Блінк, постав таймер на пасту 12 хвилин», then «Блінк, постав таймер на чай 3 хвилини» -> verify `TimersScreen` (`dark-timers.png`) and Home `TimerWidget` (`dark-home.png`).
* **Result & Score:** `Fail` · Voice `N/A`, Intent `N/A`; failure class: `Illegible at distance` / unimplemented NLU.
* **Problems found:**
  1. **Blocker — Home `TimerWidget` is hardcoded & out of sync with `TimersScreen`:** `HomeData` (`home.slint:21-22`) hardcodes `"Паста"` / `"12:40"`, never ticks, and never updates when timers are paused, added, or swapped on `TimersScreen` (`timers.slint:117-134`). Also, `TimersScreen` has no touch `+ Новий таймер` button if kitchen noise defeats voice.
     * *Evidence:* `device-shell/ui/screens/home.slint:21-22, 78-84`; `device-shell/ui/screens/timers.slint:117-134`.
     * *Fix:* Move timers into a shared `TimerState` global (or Rust model) ticked in `app.rs` so Home's `TimerWidget` always reflects the soonest active timer, and add a touch preset/create button on `TimersScreen`.
  2. **Major — `ScaledMetalClock` `"12:40"` inside dark timer ring loses legibility at 1.5 m (`dark-timers.png`):** At `size: 64` (`timers.slint:303-309`), dark chrome reflections break up the thin strokes of `4` and `0` against the dark background—noticeably less readable across a kitchen than the crisp flat white `28 px` numbers (`"38:10"`, `"02:55"`) on the secondary cards.
     * *Evidence:* `/Volumes/Builds/claude-bot/shell/usertest/shots/dark-timers.png`; `device-shell/ui/screens/timers.slint:303-309`.
     * *Fix:* Use flat high-contrast Inter Light `64–72 px` tabular figures for the active timer countdown (reserving liquid metal for ≥ 150 px clocks).

#### Task 2.2 — Add +1 minute and pause a timer with wet hands
* **Walkthrough:** Tap `TimerWidget` (`156×114 px`) -> tap **+1 хв** (`136×64 px`) -> tap **Pause** (`84×84 px`) -> tap secondary timer row (`360×76 px`) -> tap **Stop** (`112×64 px`).
* **Result & Score:** `Pass with friction` · Touch `< 150 ms`; failure class: `Touch target miss` (missing Back / 2-step stop).
* **Problems found:**
  1. **Major — Stopping a secondary timer requires 2 steps & leaves a `00:00` ghost row (`026-timers-tap_stop.png`, `028-timers-tap_row_0.png`):** Secondary rows (`TimerRow`) have no inline Pause/Stop control; tapping a row swaps it with `t0` (`timers.slint:154-188`), and tapping Stop (`timers.slint:490-494`) sets `t0-stopped = true; t0-rem = 0` without removing or dismissing it, leaving `"Паста 00:00"` stuck in the ring/list.
     * *Evidence:* `/Volumes/Builds/claude-bot/shell/lead-walk/026-timers-tap_stop.png`, `028-timers-tap_row_0.png`; `device-shell/ui/screens/timers.slint:490-501`.
     * *Fix:* Add a `48×48` inline Stop/Remove button on secondary `TimerRow`s, and clear/collapse stopped timers (or offer a quick `"Скинути"` / dismiss action).
  2. **Major — No visible Back button on `TimersScreen` (`dark-timers.png`):** With wet hands, Taras must swipe from the `28 px` left edge (`nav.rs:16`) or open the `18 px` right-edge rail.

#### Task 2.3 — Hands-free pause/ducking while music or a recipe video plays
* **Walkthrough:** Music playing at 65% -> say «Блінк, додай два кілограми картоплі і помідори до списку покупок» -> music ducks -> items added -> music restores to 65%.
* **Result & Score:** `Fail` · Voice `N/A`; failure class: `Unexpected speech/noise` / unimplemented audio.
* **Problems found:**
  1. **Blocker — No voice/audio ducking pipeline & fragmented volume state:** `MusicState.volume` (`0.56`, `music/state.slint:17`), `ControlsScreen.volume` (`0.45`, `controls.slint:198`), `SettingsState.volume` (`0.60`, `settings/state.slint:12`), and `VideoState.muted` (`video/state.slint:29`) are four unrelated variables. Nothing ducks music during `FaceState::Listening` / `Speaking`.
     * *Evidence:* `device-shell/ui/widgets/music/state.slint:17`; `device-shell/ui/screens/controls.slint:198`; `device-shell/ui/widgets/settings/state.slint:12`; `device-shell/src/app.rs:573-618`.
     * *Fix:* Unify master volume in `SettingsState.volume` (or a Rust `AudioState` global) and wire `FaceState::Listening`/`Speaking` to duck media gain smoothly.

#### Task 2.4 — Check off groceries by touch and add one more by voice
* **Walkthrough:** Open **Shopping list** (`dark-30-shopping-list`) -> tap 3 items -> tap **Додати голосом** (`200×56 px`) -> say `"Молоко"`.
* **Result & Score:** `Fail` · Touch `< 150 ms`, Voice `N/A`; failure class: `Touch target miss` / fake voice-add.
* **Problems found:**
  1. **Blocker — Unreachable from `AppsScreen` & `"Додати голосом"` is a hardcoded 1.4 s mock:** Tapping **Покупки** in `AppsScreen` (`apps.slint:472`) opens a placeholder card instead of `Route.shopping_list`. Inside `ShoppingListScreen`, tapping **Додати голосом** starts a `1400 ms` timer (`shopping-list.slint:171-179`) that does not listen for speech and always reveals hardcoded `"Помідори"` (`r7`, `250-shopping_list-tap_voice_add.png`). (Also `"Молоко"` is already pre-populated as checked at row 4!).
     * *Evidence:* `device-shell/ui/screens/apps.slint:472`; `device-shell/ui/screens/shopping-list.slint:171-179, 284-323`; `/Volumes/Builds/claude-bot/shell/lead-walk/250-shopping_list-tap_voice_add.png`.
     * *Fix:* Wire `AppsScreen` **Покупки** to `Navigator.go(Route.shopping_list)` and connect **Додати голосом** to real ASR/list insertion.
  2. **Major — 8th item shrinks touch row height to `42 px` (`< 44 px`):** When `"Помідори"` appears (`shopping-list.slint:164`), `row-pitch` drops from `48 px` to `42 px` (`250-shopping_list-tap_voice_add.png`)—below the 44 px minimum for wet kitchen hands, with no scrolling for >8 items and no "Clear bought" button. Also no visible Back button.
     * *Evidence:* `device-shell/ui/screens/shopping-list.slint:18, 164`.
     * *Fix:* Keep `row-height` ≥ `48–56 px` inside a `Flickable` list and add a header `"Очистити куплені"` action.

#### Task 2.5 — Silence a ringing timer without touching the screen
* **Walkthrough:** Wait for a timer to reach `00:00` at 1.5 m -> say «Блінк, стоп».
* **Result & Score:** `Fail` · Voice `N/A`; failure class: `Unexpected speech/noise` / missing feature.
* **Problems found:**
  1. **Blocker — No timer-ringing overlay, alert sound, or voice stop:** When a timer hits `0` (`timers.slint:198-209`), it silently sets `t0-stopped = true` and sits at `00:00` (`026-timers-tap_stop.png`). On `HomeScreen`, `TimerWidget` doesn't tick at all. There is no full-screen/banner timer alert when `00:00` is reached from any screen and no `"стоп"` intent.
     * *Evidence:* `device-shell/ui/screens/timers.slint:198-209`; `device-shell/ui/screens/home.slint:78-84`.
     * *Fix:* Add a ringing timer overlay (similar to `AlarmScreen` with large `"00:00"` + timer label + big **Вимкнути** / **+1 хв** buttons) triggered globally from Rust when any timer expires, plus local `"стоп"` voice handling.

#### Task 2.6 — Adjust volume quickly without diving into Settings
* **Walkthrough:** Swipe down from the top edge -> open `ControlsScreen` (`dark-controls.png`) -> drag vertical volume slider from `65%` down to `30%`.
* **Result & Score:** `Fail` · Touch `Blocked`; failure class: `Touch target miss` / missing drag.
* **Problems found:**
  1. **Blocker — Top-edge swipe down does nothing (`nav.rs:266-268`):** `Axis::Vertical => Drag::Swallow` disables top/bottom edge drawers completely. Taras must discover and pull the `18 px` right-edge rail, then tap **Керування** (`44×44` disc).
     * *Evidence:* `device-shell/src/nav.rs:266-268`.
     * *Fix:* Implement `Drag::TopDrawer` (from `y < 28px`, `dy > 0`) in `nav.rs` to open `Route::Controls`, and `Drag::BottomDrawer` (`y > 452px`, `dy < 0`) for `Route::Apps`.
  2. **Blocker — Vertical sliders cannot be dragged:** `AppWindow`'s full-canvas `TouchArea` (`app-window.slint:168-181`) routes all drags to `nav.rs`, which swallows vertical movement (`Drag::Swallow`). `ControlsScreen` (`controls.slint:317-321`) only responds to `tapped(x, y)`—so dragging a finger on the `144×332 px` brightness/volume bars does nothing!
     * *Evidence:* `device-shell/ui/screens/controls.slint:128-184, 317-321`; `device-shell/src/nav.rs:268`.
     * *Fix:* Forward vertical drags over `ControlsScreen` slider bounds (`x: 460..760, y: 96..428`) to live slider value updates (or add a local `TouchArea` / `Nav` slider drag mode).
  3. **Major — Stale clock `"14:32"` & disconnected volume on `ControlsScreen` (`dark-controls.png`):** Top-right clock is hardcoded `"14:32"` (`controls.slint:232`) instead of `HomeData`, and `volume` (`0.45`) is disconnected from `SettingsState.volume` (`0.60`) and `MusicState.volume` (`0.56`). Also no Back button.
     * *Evidence:* `/Volumes/Builds/claude-bot/shell/usertest/shots/dark-controls.png`; `device-shell/ui/screens/controls.slint:198, 232`.
     * *Fix:* Bind clock to `HomeData` and `volume` to `SettingsState.volume`.

---

### Persona 3: Halyna, 67 — Older Adult Using It as a Bedside Clock

#### Task 3.1 — Read time, weather, and next alarm without glasses
* **Walkthrough:** View `HomeScreen` (`dark-home.png`, `light-home.png`) and `NightClockScreen` (`dark-night-clock.png`, `light-night-clock.png`) from ~0.7–1 m without glasses.
* **Result & Score:** `Pass with friction` · Glance `< 150 ms`; failure class: `Illegible at distance`.
* **Problems found:**
  1. **Major — Home screen shows NO next alarm (`dark-home.png`):** `HomeScreen` has `NowPlayingWidget`, `WeatherWidget`, `TimerWidget` (`"Паста 12:40"`), and `FaceWidget` (`home.slint:64-92`), with zero next-alarm badge in `StatusBar` or widgets. Halyna cannot tell from Home whether her `07:00` alarm is set.
     * *Evidence:* `/Volumes/Builds/claude-bot/shell/usertest/shots/dark-home.png`; `device-shell/ui/screens/home.slint:64-92`; `device-shell/ui/status-bar.slint:7-21`.
     * *Fix:* Show the next enabled alarm (e.g., bell icon + `07:00`) in `StatusBar` or replace `TimerWidget` with the next alarm when no timer is active.
  2. **Major — Night Clock chrome digits break up at `opacity: 0.36` & alarm text is too dim (`dark-night-clock.png`):** `NightMetalClock` renders `176 px` chrome bitmaps at `opacity: 0.36` over `#000000` (`night-clock.slint:49-56`). Because the chrome texture has dark specular bands, thin parts of `1`, `8`, `3`, `3` disappear into black, reducing legibility without glasses compared to flat ~35% white ExtraLight digits. Meanwhile `"Субота, 5 грудня"` (`18 px`, `#ffffff38` = 22% alpha) and hardcoded `"07:00"` (`17 px`, `#ffffff40` = 25% alpha) are too faint and small at 1 m.
     * *Evidence:* `/Volumes/Builds/claude-bot/shell/usertest/shots/dark-night-clock.png`; `device-shell/ui/screens/night-clock.slint:49-83`.
     * *Fix:* Use flat `Inter` ExtraLight `#ffffff59` (~35% white) digits on Night Clock (matching `DESIGN.md` §8), enlarge next-alarm readout to `22–24 px` at `#ffffff66`, and bind it to real alarm state.
  3. **Major — Bright right-edge Rail handle glows on Night Clock (`dark-night-clock.png`, `light-night-clock.png`):** Because `Rail` sits above `Router` (`app-window.slint:185`), its `4×80 px` `#ffffff` handle (`opacity: 0.35`, `rail.slint:186-195`) remains visible as a glowing white bar on the right edge of the pure-black Night Clock!
     * *Evidence:* `/Volumes/Builds/claude-bot/shell/usertest/shots/dark-night-clock.png`, `light-night-clock.png`; `device-shell/ui/widgets/rail/rail.slint:186-195`.
     * *Fix:* Hide the rail handle (`visible: Shell.route != Route.night_clock && Shell.route != Route.alarm && root.pos < 0.99`) while Night Clock or Alarm is active.

#### Task 3.2 — Set a morning alarm by voice and verify confirmation
* **Walkthrough:** Say «Блінк, постав будильник на 7 ранку» -> read confirmation -> verify alarm on Home and Night Clock (`24h` format).
* **Result & Score:** `Fail` · Voice `N/A`, Intent `N/A`; failure class: unimplemented alarm model.
* **Problems found:**
  1. **Blocker — No alarm state, confirmation card, or alarm editor:** `"07:00"` is hardcoded in `alarm.slint:138` and `night-clock.slint:80`. `AppsScreen` `"Будильник"` opens a placeholder card (`apps.slint:460`), and `app.rs` has no alarm store or voice confirmation flow (though 24-hour formatting is consistently locked across `clock.rs`, `alarm.slint`, and `night-clock.slint`).
     * *Evidence:* `device-shell/ui/screens/alarm.slint:138`; `device-shell/ui/screens/night-clock.slint:80`; `device-shell/ui/screens/apps.slint:460`.
     * *Fix:* Add an `AlarmState` global / Rust alarm list with plain-language confirmation banner (`"Завтра о 07:00"`) and an Alarms management route opened from Home/Apps.

#### Task 3.3 — Verify zero 3 AM disturbances & true dark sleep
* **Walkthrough:** Enter `NightClockScreen` (`dark-night-clock.png`) or rely on `22:00–07:00` schedule in `SettingsDisplayScreen` (`dark-settings-display.png`), leave overnight.
* **Result & Score:** `Fail` · Recovery `Blocked`; failure class: `Broken recovery/offline`.
* **Problems found:**
  1. **Blocker — `IDLE_TIMEOUT = 30s` kicks Night Clock back to bright `HomeScreen` after 30 seconds!** In `app.rs:18, 250, 446-482, 652`, `is_away_from_home()` returns `true` for ANY open `Route` (`self.nav.route_open`), and `refresh_idle_timer` schedules `st.navigate(Route::None)` after **30 seconds**. Entering `Route::NightClock` therefore automatically closes Night Clock 30 seconds later and flashes the bright `HomeScreen` (with `Theme.dark` / glass panels) into a dark bedroom!
     * *Evidence:* `device-shell/src/app.rs:18, 249-251, 446-482, 652`.
     * *Fix:* Exempt `Route::NightClock`, `Route::Alarm`, `Route::VideoPlayer`, `Route::NowPlaying`, and `Route::Setup` from `IDLE_TIMEOUT` auto-return.
  2. **Blocker — `22:00–07:00` Night Clock schedule & 3-min idle trigger are not wired:** `SettingsState.night-clock` (`panes.slint:274-282`) is never checked in `app.rs`; there is no automatic switch to `Route::NightClock` after 3 min idle or at `22:00`, and no schedule time picker.
     * *Evidence:* `device-shell/ui/widgets/settings/panes.slint:274-282`; `device-shell/src/app.rs` (only 30 s Home return exists).
     * *Fix:* Implement the 3-min idle / scheduled Night Clock transition in `app.rs` (only when `SettingsState.night-clock` is true and no media/alarm is active).
  3. **Major — Accidental single-tap wake to full brightness & no "Screen off in dark" option:** `NightClockScreen` (`night-clock.slint:111-114`) calls `root.back()` on any tap anywhere on screen, and `SettingsDisplayPane` lacks a `"Вимикати екран у темряві"` (screen-off for IPS backlight bleed) toggle.
     * *Evidence:* `device-shell/ui/screens/night-clock.slint:111-114`; `device-shell/ui/widgets/settings/panes.slint:217-293`.
     * *Fix:* Require a 2-step wake (first tap softly brightens or shows a small wake hint for 5 s; second tap or wake word opens Home), and add an optional screen-off in dark mode toggle.

#### Task 3.4 — Snooze and then dismiss a ringing alarm while half-asleep
* **Walkthrough:** On `AlarmScreen` (`dark-alarm.png`), tap **Ще 10 хвилин** (`244×76 px`), then when it rings again, drag the `64×64` chrome knob along **Проведи, щоб вимкнути** (`460×76 px`).
* **Result & Score:** `Fail` · Touch `< 150 ms` (Snooze) / `Blocked` (Stop); failure class: `Touch target miss` / missing drag handler.
* **Problems found:**
  1. **Blocker — `"Проведи, щоб вимкнути"` (`Slide to stop`) CANNOT BE SLID:** `AppWindow`'s top-level `TouchArea` (`app-window.slint:168-181`) feeds all drags to `nav.rs`, where horizontal drags starting at `x >= 28px` (the knob sits at `x: 46..110px`, `alarm.slint:193-196`) are swallowed (`Drag::Swallow`, `nav.rs:258-260`). `alarm.slint` only implements `tapped()` (`knob-nudge = 18px` recoil, verified in `034-alarm-tap_swipe_pill.png`). Halyna literally cannot turn off the alarm!
     * *Evidence:* `/Volumes/Builds/claude-bot/shell/lead-walk/034-alarm-tap_swipe_pill.png`; `device-shell/ui/screens/alarm.slint:193-196, 269-278`; `device-shell/src/nav.rs:249-260`.
     * *Fix:* Add a `Drag::AlarmKnob` (or `Shell`-forwarded drag) in `nav.rs` / `alarm.slint` that tracks the finger from `x: 46px` across the `460 px` track and dismisses at `>= 75%` travel.
  2. **Blocker — Left-edge swipe, Rail Back/Home, and 30 s `IDLE_TIMEOUT` bypass alarm safety:** While `Route::Alarm` is open, swiping from `x < 28px` (`nav.rs:254-257`), tapping `<` / Home in the Rail (whose handle is visible on `dark-alarm.png`), or waiting 30 s (`app.rs:466`) silently closes the ringing alarm without dismissing or snoozing!
     * *Evidence:* `/Volumes/Builds/claude-bot/shell/usertest/shots/dark-alarm.png`; `device-shell/src/nav.rs:254`; `device-shell/src/app.rs:466`.
     * *Fix:* Lock navigation while `Shell.route == Route.alarm` (disable edge-back, hide Rail, exempt from `IDLE_TIMEOUT`) so only Snooze, Slide-to-stop, or voice `"стоп"` can exit.

#### Task 3.5 — Check morning briefing ("The Day")
* **Walkthrough:** Dismiss alarm or ask «Блінк, що у мене сьогодні?» -> read `DayScreen` (`dark-day.png`, `light-day.png`).
* **Result & Score:** `Fail` · Touch `Blocked`; failure class: `Illegible at distance` / unwired nav.
* **Problems found:**
  1. **Blocker — `Route.day` has no UI entry point:** Not linked from Home, Rail, Apps (**Календар** opens a placeholder card, `apps.slint:468`), or after dismissing `AlarmScreen`.
     * *Evidence:* `device-shell/ui/screens/apps.slint:468`; `device-shell/ui/screens/alarm.slint:65`.
     * *Fix:* Link **Календар** / post-alarm morning summary (and an optional Rail/Home tap) to `Navigator.go(Route.day)`.
  2. **Major — Next-event title clipped to `100 px` & small `15 px` secondary labels (`dark-day.png`):** In `day.slint:59`, `is-next` caps the event title to `width: 100px` (`"Стендап"`) so any longer morning appointment truncates aggressively before `"за 20 хв"`. Times (`09:30`), places (`Кав'ярня на Ринку`), and `"Субота, 5 грудня"` are `15 px` `Theme.fg-muted`—small for 67-year-old eyes at 1 m without glasses. Also no visible Back button.
     * *Evidence:* `/Volumes/Builds/claude-bot/shell/usertest/shots/dark-day.png`, `light-day.png`; `device-shell/ui/screens/day.slint:51-72`.
     * *Fix:* Widen `is-next` title to `150–160 px` (or put `"за 20 хв"` below/inline), bump timeline time/place text to `17–18 px`, and add a `48×48` Back button.

#### Task 3.6 — Mute microphones without breaking morning alarm volume
* **Walkthrough:** Mute mic via Rail (`rail.slint:461-471`) or **Параметри -> Приватність** (`dark-settings-privacy.png`) -> verify `FaceWidget` / `FaceScreen` shows **Mic muted** -> verify Alarm volume (`dark-settings-sound.png`) remains independent.
* **Result & Score:** `Fail` · Touch `< 150 ms`; failure class: `Broken recovery/offline` / unwired state.
* **Problems found:**
  1. **Blocker — Muting mic never updates `Home` / `FaceWidget` / `FaceScreen` to `FaceState::Muted`:** Flipping `SettingsState.mic-on = false` in Privacy (`303-settings_privacy-toggle_mic.png`) or the Rail leaves `Shell.face-state` at `FaceState::Idle` (`app.rs:235`). On Home (`dark-home.png`), Halyna sees normal open blinking eyes with **zero indication** that mics are muted!
     * *Evidence:* `device-shell/src/app.rs:235, 573-638`; `device-shell/ui/screens/home.slint:85-92`; `/Volumes/Builds/claude-bot/shell/lead-walk/303-settings_privacy-toggle_mic.png`.
     * *Fix:* Bind `Shell.face-state` (or `HomeScreen` `FaceWidget.state`) to `SettingsState.mic-on`: when `mic-on == false` and idle, display `FaceState::Muted` with its mute badge.
  2. **Major — Truncated Ukrainian labels when muted (`303-settings_privacy-toggle_mic.png`, `rail.slint:465`):**
     - In `SettingsPrivacyPane` (`panes.slint:515`), `"Ключове слово вимкнено. Натисни, щоб говорити."` truncates at `360 px` width to `"Ключове слово вимкнено. Натисни, щоб гово..."` (`303-settings_privacy-toggle_mic.png`).
     - In `RailRow` (`rail.slint:89-97, 465`), `"Мікрофон"` already touches the right edge of the `60 px` text box (`dark-rail.png`), so `"Мікрофон вимк."` (`device-shell.po:1827`) will elide.
     * *Evidence:* `/Volumes/Builds/claude-bot/shell/lead-walk/303-settings_privacy-toggle_mic.png`; `/Volumes/Builds/claude-bot/shell/usertest/shots/dark-rail.png`; `device-shell/ui/widgets/settings/panes.slint:512-520`; `device-shell/ui/widgets/rail/rail.slint:89-98`.
     * *Fix:* Enable `wrap: word-wrap` (or shorten string) on the Privacy mic subtitle, and use `"Мікр. вимк."` / wider label area in `RailRow`.
  3. **Major — Discoverability for an older first-time user & no mic toggle in `ControlsScreen`:** An older user who knows how to open `ControlsScreen` sees speaker **"Без звуку"** (`controls.slint:257`)—not microphone mute—and may confuse speaker mute with mic mute, while the actual mic mute is hidden behind an `18 px` right-edge swipe or 2-level Settings.
     * *Evidence:* `/Volumes/Builds/claude-bot/shell/usertest/shots/dark-controls.png`.
     * *Fix:* Clearly label speaker mute (`"Звук вимк."` / `"Динамік"`) or expose mic mute alongside a physical hardware switch state, and verify `SettingsState.alarm-volume` (`dark-settings-sound.png`) stays strictly isolated from media/mic mute.

---

## 3. Competitive Comparison vs. `station-reviews.md`

### What We Already Beat
1. **100% Ad-free, promo-free Home (`dark-home.png`):** Avoids Echo Show's "rotating billboard" / $2.99/mo ad tax and Yandex Duo Max's unremovable promo banners.
2. **Pre-blurred static glass + 8 ms Rust springs (`nav.rs`, `app.rs`):** Beats Nest Hub (Fuchsia GPU stutter), Echo Show 5 (laggy menus), and YaOS X (11 ms GL blur stalls).
3. **Transparent Privacy & isolated Alarm channel (`dark-settings-privacy.png`, `dark-settings-sound.png`):** Solid mic-status card, Camera off by default, readable/deletable memory facts, QR phone pairing without cramped 5" typing, and explicit `"Окремо від музики"` alarm volume (avoiding Xiaomi's global-alarm-mute bug and HomeView's lack of privacy controls).
4. **Expressive Bot Face + live transcript + Thinking progress pill (`dark-face.png`, `thinking-pill.slint`):** Beats HomePod mini 2's ambiguous top glow and Gemini/Siri AI's silent stalls.
5. **Open YouTube client with SponsorBlock + series summaries (`dark-video-player.png`, `dark-video-summary.png`):** Beats HomeView's CarPlay-template lock-out (no YouTube).

### What We Are Missing (Ranked for Alina, Taras, and Halyna)
1. **Working physical/touch ergonomics on core actions:** Alarm slide-to-stop, draggable vertical volume/brightness sliders, top/bottom edge drawers, and visible Back buttons for older/wet-handed users (Echo Show 5 top-tap snooze, BORK tactile dial/swipes).
2. **Rock-solid bedside Night Clock behavior:** Zero 30 s auto-exit, no glowing rail handle, readable flat ~35% dim digits, 22:00–07:00 schedule execution, optional screen-off in pitch dark (Xiaomi, HomeView 0.3 nit), and gradual Sunrise Alarm (Nest Hub, Xiaomi, Lenovo).
3. **Always-visible Mic-Muted feedback + hardware switch parity:** Muting the mic must visibly show `FaceState::Muted` on Home and everywhere (BORK, Duo Max, Nest Hub).
4. **Local deterministic voice intent parser + audio ducking + 5–6 s follow-up listening:** Timers, alarms, shopping-list adds, and playback controls must execute locally in `< 1.5 s` with smooth music ducking (VK Capsula Pro) and terse confirmations (HomePod mini 2).
5. **Next-alarm visibility on Home + alarm/timer creation & ringing overlays:** Xiaomi, Lenovo, and HomeView show the next alarm on Home and sound/display clear timer/alarm alerts with voice `"стоп"`.
6. **Full-screen transient feedback & distance-adaptive timer scaling (BORK, Nest Hub):** Large transient volume/pause overlays and high-contrast flat timer digits readable across a kitchen at 1.5 m.

---

## 4. Ranked Fix List (Top 15)

| Rank | Severity | Fix | File(s) to Change |
|---:|---|---|---|
| **1** | **Blocker** | **Make Alarm "Slide to stop" actually draggable & lock navigation during ringing:** Implement `Drag::AlarmKnob` (or forward horizontal drag inside `swipe-pill`) to move `knob` to `>= 75%` and dismiss; block left-edge back, hide Rail handle, and exempt `Route.alarm` from `IDLE_TIMEOUT`. | `device-shell/src/nav.rs`, `device-shell/ui/screens/alarm.slint`, `device-shell/ui/widgets/rail/rail.slint`, `device-shell/src/app.rs` |
| **2** | **Blocker** | **Stop `IDLE_TIMEOUT` (30 s) from kicking Night Clock / Video / Music back to Home:** Exempt `Route::NightClock`, `Route::Alarm`, `Route::VideoPlayer`, `Route::NowPlaying`, and `Route::Setup` from the 30 s Home auto-return; wire the `22:00–07:00` / 3-min idle Night Clock trigger. | `device-shell/src/app.rs`, `device-shell/ui/widgets/settings/state.slint` |
| **3** | **Blocker** | **Fix Light-mode Rail black-on-black illegibility & Home overlap:** Use light-on-dark colors (`#ffffff` / `#ffffffd9`) consistently inside the dark `#121215f7` rail (or theme the rail background for light mode), hide the rail edge handle on `NightClock` / `Alarm`, and fade `StatusBar` while rail opens. | `device-shell/ui/widgets/rail/rail.slint`, `device-shell/ui/app-window.slint` |
| **4** | **Blocker** | **Wire `SettingsState.mic-on` to `Shell.face-state` (`FaceState::Muted`) & fix truncated muted text:** Show `FaceState::Muted` on `HomeScreen` `FaceWidget` and `FaceScreen` whenever `mic-on == false`; wrap/shorten `"Ключове слово вимкнено..."` in Privacy and `"Мікрофон вимк."` in Rail. | `device-shell/src/app.rs`, `device-shell/ui/screens/home.slint`, `device-shell/ui/widgets/settings/panes.slint`, `device-shell/ui/widgets/rail/rail.slint`, `device-shell/i18n/uk/LC_MESSAGES/device-shell.po` |
| **5** | **Blocker** | **Wire `AppsScreen` launches to real routes (`Converter`, `ShoppingList`, `Timers`, `Day`, `Store`, `Settings`, `Video`):** Add **Відео** icon to `AppsScreen`; call `Navigator.go(...)` for built-in apps and `Store` button instead of leaving them on the dead `launch-sheet` card. | `device-shell/ui/screens/apps.slint`, `device-shell/ui/routes.slint` |
| **6** | **Blocker** | **Wire Video screen navigation & `Audio only` screen-off mode:** Connect `VideoHome` (search pill -> `video_search`, cards -> `video_watch`), `VideoWatch` (**Переказати** -> `video_summary`, play -> `video_player`), `VideoSummary` (**Дивитися відео** -> `video_player`), and `VideoPlayer` (sliders button -> `video_settings`). Dim/blacken screen with tap-to-wake when `VideoState.audio-only` is enabled, and render captions overlay. | `device-shell/ui/screens/video-home.slint`, `device-shell/ui/screens/video-search.slint`, `device-shell/ui/screens/video-watch.slint`, `device-shell/ui/screens/video-summary.slint`, `device-shell/ui/screens/video-player.slint`, `device-shell/ui/screens/video-settings.slint` |
| **7** | **Blocker** | **Implement top-down / bottom-up edge drawers & draggable `Controls` sliders:** Replace `Axis::Vertical => Drag::Swallow` with top-edge swipe-down for `Controls` and bottom-edge swipe-up for `Apps`; support live vertical drag on `VerticalSlider` (and unify `ControlsScreen.volume` with `SettingsState.volume` / `MusicState.volume` + live `HomeData` clock). | `device-shell/src/nav.rs`, `device-shell/ui/screens/controls.slint`, `device-shell/ui/widgets/settings/state.slint`, `device-shell/ui/widgets/music/state.slint` |
| **8** | **Blocker** | **Sync `TimersScreen` with Home, add timer-ringing overlay, touch creation, & inline row stop:** Share timer state globally so `HomeScreen` `TimerWidget` ticks and shows the soonest timer; remove/collapse stopped `00:00` timers, add inline Stop on secondary `TimerRow`s, add a `+ Новий` / preset creator, and trigger a ringing timer overlay + voice `"стоп"` when any timer hits `00:00`. | `device-shell/ui/screens/timers.slint`, `device-shell/ui/screens/home.slint`, `device-shell/src/app.rs`, `device-shell/ui/router.slint` |
| **9** | **Blocker** | **Replace full-screen `MessageScreen` takeover & dead `"Слухаю відповідь..."` state:** Render incoming message banner as a non-blocking top overlay in `AppWindow`; wire **Відповісти** to show live dictation transcript + **Надіслати** / **Скасувати** confirmation, and honor `SettingsState.dnd-on`. | `device-shell/ui/screens/message.slint`, `device-shell/ui/app-window.slint` |
| **10** | **Major** | **Improve Night Clock legibility, alarm visibility on Home, & 2-tap wake:** Replace `opacity: 0.36` metallic `NightMetalClock` with flat `Inter` ExtraLight `#ffffff59` digits; enlarge next-alarm readout (`07:00`) to `22–24 px` and bind it to real alarm state; surface next alarm on `HomeScreen` / `StatusBar`; require 2-step tap (dim preview -> wake) on `NightClockScreen` and add "screen off in dark" option in Display settings. | `device-shell/ui/screens/night-clock.slint`, `device-shell/ui/screens/home.slint`, `device-shell/ui/status-bar.slint`, `device-shell/ui/widgets/settings/panes.slint` |
| **11** | **Major** | **Wire voice loop (`Listening -> Thinking -> Answer -> 5–6 s follow-up`) & shopping-list voice-add:** Connect real/sequenced ASR/NLU states in `app.rs` (timers, alarms, shopping list, weather/video Q&A) with audio ducking during `Listening`/`Speaking`, and replace the hardcoded 1.4 s `"Помідори"` timer on `ShoppingListScreen`. | `device-shell/src/app.rs`, `device-shell/ui/screens/face-screen.slint`, `device-shell/ui/screens/shopping-list.slint` |
| **12** | **Major** | **Fix touch targets `< 44 px` across Converter, Shopping List, Video Player, & Rail:** Raise `Converter` `CategoryChip` height (`40 -> 48 px`), keep `ShoppingRow` pitch `>= 48 px` inside a `Flickable` (fixing the `42 px` 8-item squeeze), enlarge `VideoPlayerBar` / `VideoSettings` back buttons (`32–36 px -> 44 px`), and widen `Rail` `edge-w` (`18 -> 30 px`). | `device-shell/ui/screens/converter.slint`, `device-shell/ui/screens/shopping-list.slint`, `device-shell/ui/widgets/video/controls.slint`, `device-shell/ui/screens/video-settings.slint`, `device-shell/ui/widgets/rail/rail.slint` |
| **13** | **Major** | **Add visible Back buttons on single-depth pushed screens & widen `DayScreen` entry/text:** Add a `48×48` glass Back button (or consistent header back affordance) for older/wet-handed users on `Timers`, `Controls`, `Converter`, `ShoppingList`, and `Day`; link **Календар** / post-alarm to `Route.day`; widen `is-next` title from `100 px` to `160 px` and bump `15 px` metadata to `17 px`. | `device-shell/ui/screens/timers.slint`, `device-shell/ui/screens/controls.slint`, `device-shell/ui/screens/converter.slint`, `device-shell/ui/screens/shopping-list.slint`, `device-shell/ui/screens/day.slint` |
| **14** | **Major** | **Improve distance legibility on `TimersScreen` ring & `VideoSummary` series list:** Use crisp flat white `Inter` Light numerals inside the dark `TimersScreen` ring instead of `ScaledMetalClock` at `64 px`; prefix `"Увесь цикл"` items with `"1 · "`, `"2 · "` or allow 2-line titles so episodes don't elide identically as `"How nuclear fusion wo..."`. | `device-shell/ui/screens/timers.slint`, `device-shell/ui/screens/video-summary.slint` |
| **15** | **Minor** | **Fix `AppsScreen` paging dots & `WeatherScreen` stub:** Widen paging dot hit zones (`AppsScreen` currently gives page 2 a `16 px` sliver) and support horizontal swipe paging inside `AppsScreen`; implement `WeatherScreen` (linked from Home's `WeatherWidget`) so tapping weather does not hit a placeholder dead end. | `device-shell/ui/screens/apps.slint`, `device-shell/ui/screens/weather.slint`, `device-shell/src/nav.rs` |
