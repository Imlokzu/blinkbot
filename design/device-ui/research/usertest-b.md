# Device UI User Test Report — Personas 4 & 5 + Cross-Cutting Pass

**Scope:** Read-only usability and interaction evaluation of `device-shell` (`800×480` Slint UI) for **Persona 4 (Maksym, 29 — Music Lover)** and **Persona 5 (Olena, 33 — Privacy-Conscious Remote Engineer)** from [`user-test-plan.md`](./user-test-plan.md), plus a cross-cutting pass and competitive comparison against [`station-reviews.md`](./station-reviews.md).  
**Evidence inspected:** `/Volumes/Builds/claude-bot/shell/usertest/shots/{dark,light}-*.png`, `/Volumes/Builds/claude-bot/shell/lead-walk/*.png`, `device-shell/ui/**/*.slint`, `device-shell/src/{app,nav,gesture,walk}.rs`, `device-shell/i18n/uk/LC_MESSAGES/device-shell.po`, and [`device-shell/docs/MOTION-PASS.md`](../../../device-shell/docs/MOTION-PASS.md).

> **Note on scoring latency:** Because this review is based on static screenshots, automated walk captures, and source inspection (no live hardware run), `Latency` records whether the UI implementation meets local transition/animation targets (`< 150 ms` touch feedback, `< 300 ms` wake/drawer, `< 1.5 s` local intent) versus where animations stall or backend/audio hooks are still prototype-only.

---

## 1. Summary Table

| Persona | Task | Result | Score / Latency | Top Issue |
|---|---|---|---|---|
| **4. Maksym** | T1. Resume personal mixes in two taps from Home | **Fail** | 2/5 · Touch `< 150 ms` locally, flow blocked at Music Home | Home `NowPlayingWidget` play disc navigates instead of toggling play (`home.slint:103`), and `MusicScreen` cannot navigate to `NowPlayingScreen` (`music.slint:270-287`). |
| **4. Maksym** | T2. Control playback by touch and verify visual feedback | **Pass with friction** | 3/5 · Tap `90 ms`, scrubber desync `220 ms`, no drag | Dragging scrubber/volume is swallowed (`nav.rs:254-268`), thumb lags fill bar mid-scrub (`061-now_playing-scrub_progress.png`), and volume has no numeric `%` readout. |
| **4. Maksym** | T3. Switch to Queue & Synced Lyrics via right-edge rail | **Pass with friction** | 3/5 · Swap spring smooth, blocked in Light mode / non-`music-ctx` | `music-ctx` misses `music`/`album`/`music-search` (`rail.slint:165`), Light-mode rail has near-black icons on `#121215f7` (`light-rail.png`), and `LyricsScreen` shows wrong song lyrics when `lyrics-id == 0` (`lyrics.slint:17`). |
| **4. Maksym** | T4. Voice search for an album while music is playing | **Fail** | 1/5 · Mic button only pulses (`90 ms`), no route wiring | `search-btn` on `MusicScreen` is dead (`music.slint:282-284`), `MusicSearchScreen` mic does not listen (`music-search.slint:337-341`), filter chips only dim cards (`091-music_search-tap_chip_2.png`), and Top Result cannot open `AlbumScreen`. |
| **4. Maksym** | T5. Play cached/local music when Wi-Fi disconnects | **Fail** | 2/5 · Offline UI clear, recovery navigation broken | `"Налаштувати Wi-Fi"` does nothing (`271-offline-tap_wifi_settings.png`), `"Музика з пам'яті"` has no offline/cached badge or filter in `MusicScreen`, and `"YT Music"` toggle is cosmetic (`music.slint:280-281`). |
| **5. Olena** | T1. First-time Wi-Fi & phone pairing without 5" keyboard | **Pass with friction** | 4/5 · QR contrast high, step progression overly fragile | Tapping anywhere on the white QR card advances `step` (`setup.slint:301-303`), risking accidental skips while scanning; Step 2 `"Готово"` calls `root.back()` instead of going Home (`setup.slint:296-297`). |
| **5. Olena** | T2. Audit Privacy status, bot memory, and wipe history | **Pass with friction** | 3/5 · Stationary rail great, memory list & mute UX incomplete | `"Що я пам'ятаю"` claims `"34 факти... переглянь і виправ"` (`dark-settings-privacy.png`) but shows only 4 non-editable items; muted mic subtitle clips (`303-settings_privacy-toggle_mic.png`: `"...Натисни, щоб гово..."`) and keeps an un-slashed mic icon. |
| **5. Olena** | T3. Review Store app permissions before installing | **Fail** | 2/5 · App Detail permissions clear, navigation completely unwired | `AppsScreen` `"Магазин"` button only pulses (`apps.slint:514-516`), Store cards never open `AppDetailScreen`, and `"Відкрити"` buttons on Store/Detail/Apps never launch the real apps (`225-apps-launch_alarm.png`, `243-app_detail-tap_install.png`). |
| **5. Olena** | T4. Check Voice settings & switch wake word / offline TTS | **Pass with friction** | 4/5 · Settings UI crisp (`< 180 ms`), `Button only` not enforced in shell | `SettingsVoicePane` cleanly shows `"Лише кнопка"` and `"Оксана · працює без інтернету"` (`295-settings_voice-wake_button_only.png`), but `SettingsState.wake-idx` / `mic-on` are not wired to `app.rs` or `FaceState`. |
| **5. Olena** | T5. Confirm zero unsolicited ads, promos, or lock-in on Home | **Pass** | 5/5 · Zero frame clutter, ad-free idle & Night Clock | `dark-home.png`, `light-home.png`, and `dark-night-clock.png` contain zero ads/promos; minor issue is the bright grey rail edge handle (`x=791`) glowing on `dark-night-clock.png`. |
| **5. Olena** | T6. Recover from un-understood command or network drop | **Fail** | 2/5 · Offline card clear, Confused & Retry recovery incomplete | `FaceState.confused` shows only `"CONFUSED"` eyebrow with zero recovery prompt or action chip (`face-screen.slint:136`); `OfflineScreen` `"Налаштувати Wi-Fi"` is dead (`271-offline-tap_wifi_settings.png`) and retry failure gives no status feedback. |

---

## 2. Per-Persona & Per-Task Walkthrough

### Persona 4: Maksym, 29 — Music Lover & Desk Audio Listener

#### Task 4.1 — Resume personal mixes in two taps from Home
* **Target flow (`user-test-plan.md`):** Tap the Now Playing glass widget on `dark-01-home` (or open Music from rail/drawer -> `dark-10-music-home`) and start a playlist from `"ПРОДОВЖИТИ"` / `"МІКСИ ДЛЯ ТЕБЕ"`, with `"ПРОДОВЖИТИ"` at the top, direct Play on Home widget without opening extra screens, and persistent MiniPlayer across Music screens.
* **Step-by-step here:**
  1. On `dark-home.png` (`home.slint:64-70`), Maksym sees the bottom-left widget: cover art, `"Нічний трамвай"`, `"Solomiia Ve..."`, progress bar, and a solid white circle with a play triangle (`▶`).
  2. If he taps the white `▶` button expecting instant playback without leaving Home, `HomeScreen.tapped()` (`home.slint:103-105`) ignores the button bounds and opens `Route.music` instead. Worse, the widget shows `▶` even when `MusicState.playing` is `true` (`dark-home.png` vs `dark-music.png`, which shows `⏸` on `"Нічний трамвай"`).
  3. On `dark-music.png` (`music.slint`), `"ПРОДОВЖИТИ"` is at the top with 5 albums (`"Нічний трамвай"`, `"Amber & Felt"`, `"Cold Fjord"`, `"Moss & Cedar"`, `"Lighter Than Air"`), and `"МІКСИ ДЛЯ ТЕБЕ"` sits below, peeking behind the floating `MiniPlayer`.
  4. Tapping a card in `"ПРОДОВЖИТИ"` or `"МІКСИ ДЛЯ ТЕБЕ"` updates `MusicState` and starts playing, **staying on `MusicScreen`**. If Maksym wants to get to `NowPlayingScreen` (`dark-now-playing.png`) from `MusicScreen`—for example by tapping the left side of the `MiniPlayer` (`x: 40..632`)—nothing happens (`music.slint:271-278`). There is no route from `MusicScreen` to `NowPlayingScreen` or `AlbumScreen` anywhere in the UI.
* **Scoring:** **Result:** `Fail` | **Latency:** Local sheet push + `90 ms` tap flash within budget; flow fails to reach `NowPlayingScreen` | **Failure class:** Dead navigation / `Touch target miss` (Home play button hijacked by card tap).
* **Problems found:**
  1. **[Blocker] No navigation from `MusicScreen` to `NowPlayingScreen` or `AlbumScreen`.** `MusicScreen` never imports `Navigator`, tapping the `MiniPlayer` body (`x < 632`) does nothing (`music.slint:271-278`), and tapping a `"ПРОДОВЖИТИ"` / `"МІКСИ ДЛЯ ТЕБЕ"` card stays on `MusicScreen` (`music.slint:72-82`).  
     *Fix:* Import `Navigator` in `music.slint`; tapping the `MiniPlayer` body (`x >= 40 && x < 632`) calls `Navigator.go(Route.now-playing)`, and tapping an album/mix card navigates to `Route.album` or `Route.now-playing`.
  2. **[Major] Home `NowPlayingWidget` play disc neither toggles playback nor reflects `MusicState.playing`.** In `dark-home.png`, the widget displays `▶` even while `MusicState.playing == true`, always displays `cover-1-80.jpg` (`widgets/now-playing.slint:33`) instead of `MusicState.cover-id` (cover 4 in `dark-music.png`), and `home.slint:103-105` routes taps on the `48×48` play disc (`x=224, y=64` inside widget -> `x=264..312, y=394..442` on screen) to `Route.music` instead of toggling `MusicState.toggle-play()`. Also `"Solomiia Ve..."` elides unnecessarily at `width: 100px` (`widgets/now-playing.slint:58`).  
     *Fix:* Hit-test the play disc (`x >= 256px && x < 328px && y >= 386px && y < 444px`) in `home.slint` to toggle `MusicState.toggle-play()` directly; bind icon to `MusicState.playing` (`pause` vs `play`) and artwork to `MusicState.cover-id`; widen artist `Text` to `108px`.
  3. **[Minor] `"МІКСИ ДЛЯ ТЕБЕ"` cards have no titles and sit partially obscured behind `MiniPlayer`.** In `dark-music.png`, the 5 covers under `"МІКСИ ДЛЯ ТЕБЕ"` have no text labels (making them visually indistinguishable from generic art) and their lower ~40% is clipped/covered by `MiniPlayer` (`y=404`). (`music.slint:138-257` uses a `Flickable`, though vertical drag is swallowed by `nav.rs:268`).  
     *Fix:* Forward vertical drags inside `Flickable` bounds in `nav.rs` and add compact single-line mix labels (`15px`) so scrolling reveals the whole card cleanly.

#### Task 4.2 — Control playback by touch and verify visual feedback
* **Target flow (`user-test-plan.md`):** On `dark-11-now-playing`, pause, scrub timeline to `3:12`, skip forward, and adjust volume on the bottom slider; zero scrub jitter, `< 100 ms` feedback.
* **Step-by-step here:**
  1. Looking at `dark-now-playing.png` / `light-now-playing.png` (`now-playing.slint`), hierarchy is strong: `300×300` artwork, `"ЗАРАЗ ГРАЄ"`, `"Нічний трамвай"`, `"Solomiia Veres · Дощ на склі"`, `1:42` / `3:48`, liquid-metal `88×88` `PlayPauseButton`, `64×64` skip discs, `44×44` shuffle/repeat/heart/queue buttons.
  2. Tapping Pause (`play-btn`), Next (`next-btn`), Prev (`prev-btn`) works with `90 ms` squash and `160 ms` play/pause morph.
  3. **Scrubbing fails on drag:** When Maksym drags his finger along the timeline (`y=229`) or bottom volume bar (`y=418`), `Nav::pointer()` (`nav.rs:258-260, 268`) swallows all drags starting at `x >= 28px`, so only single-point taps work (`now-playing.slint:400-408`).
  4. **Scrubber thumb/bar desync on tap:** In `061-now_playing-scrub_progress.png`, tapping the scrubber caused the white progress fill to jump ahead to ~58% while the white thumb knob lagged behind near ~13%, because the fill `width` animates `220 ms linear` independently of the thumb `x` (`220 ms linear` referencing `self.width` which simultaneously animates `16px -> 22px` in `90 ms`, `now-playing.slint:133-159`).
  5. **Volume bar lacks drag, thumb, and numeric feedback:** At `x=416, y=418` (`height: 5px`), there is no thumb handle, no press/drag visual feedback, and no `%` readout when tapped at 0.5–1.0 m desk distance (`062-now_playing-tap_volume.png` shows the bar moved right, with no percentage confirmation). Moreover, `MusicState.volume` (`0.56`) is disconnected from `SettingsState.volume` (`0.6`) and `ControlsScreen.volume` (`0.45`).
* **Scoring:** **Result:** `Pass with friction` | **Latency:** Tap morphs `90–160 ms`, but scrub animation `220 ms` + missing drag causes visual lag | **Failure class:** `UI lag/stutter` (scrubber desync) + broken drag interaction.
* **Problems found:**
  1. **[Major] Horizontal dragging is swallowed across `NowPlayingScreen` scrubber and volume bar.** `nav.rs:254-260` swallows any horizontal drag with `x >= 28px`.  
     *Fix:* Add pointer-drag forwarding (or a Slint drag region whitelist in `nav.rs` / `app.rs`) for interactive horizontal sliders (`now-playing.slint` scrubber `y=208..262` and volume `y=398..448`, `lyrics.slint` scrubber, `alarm.slint` knob).
  2. **[Major] Scrubber fill bar and thumb knob visually desync during jump (`061-now_playing-scrub_progress.png`).**  
     *Fix:* Compute thumb `x` directly from `380px + 380px * root.clamped-progress` inside a centered `22×22` container (or remove the `220 ms` `animate width`/`x` during interactive scrubs so bar and thumb share one instantaneous binding).
  3. **[Minor] Volume bar has no numeric `%` confirmation or thumb indicator, and `volume` is split across 3 globals.**  
     *Fix:* Sync `MusicState.volume` with `SettingsState.volume` (and `ControlsScreen`); show a transient large monochrome `%` pill/overlay or right-aligned `15px` `%` label while adjusting volume.
  4. **[Minor] Inline `"UP NEXT"` sheet duplicates and conflicts with `QueueScreen`.** Tapping the top-right queue icon (`now-playing.slint:83-89, 259-366`) opens a 5-track inline overlay without shuffle/repeat/drag grips, whereas `Route.queue` (`queue.slint`) has 6 tracks with shuffle/repeat/grips.  
     *Fix:* Have `queue-btn` call `Navigator.go(Route.queue)` (removing the redundant inline sheet) and add a `Lyrics` icon button next to `like-btn` so Lyrics is reachable without discovering the hidden rail.

#### Task 4.3 — Switch to Queue and Synced Lyrics using the right-edge rail
* **Target flow (`user-test-plan.md`):** On `dark-11-now-playing`, swipe open the right-edge rail (`dark-rail.png`), tap contextual `"Черга"` (`dark-13-queue`), open rail again, tap `"Текст"` (`dark-14-lyrics`). Active track pinned in Queue; current lyric line large, bright, synced; surrounding lines fade smoothly.
* **Step-by-step here:**
  1. On `NowPlayingScreen`, swiping from the right `18px` edge (`rail.slint:164, 200-214`) opens the `120px` rail. Because `Shell.route == Route.now-playing`, `music-ctx` (`rail.slint:165`) becomes `true`, replacing `"Тихо"` and `"Мікрофон"` with `"Черга"` and `"Текст"`.
  2. Tapping `"Черга"` pushes `Route.queue` with the spring swap. `dark-queue.png` looks clean: `"Черга"`, `"Змішати"`, `"Повтор"`, `"Нічний трамвай"` pinned in the top glass pill with `"Зараз 3:48"`, and 5 queued rows with `=` handles.
  3. Re-opening the rail and tapping `"Текст"` pushes `Route.lyrics` (`dark-lyrics.png`). The active line (`"гріє руки паперове горня,"`) is `32px SemiBold`, neighbours fade at `24px` (`0.52`) and `21px` (`0.30`).
  4. **Friction points:**
     - **If Maksym is in Light mode (`light-rail.png`):** The rail panel stays `#121215f7` while all inactive icons and the `18:33` clock use `Theme.fg` (`#0b0b0c`), turning them black-on-charcoal and almost unreadable.
     - **If Maksym opens the rail from `MusicScreen`, `AlbumScreen`, or `MusicSearchScreen`:** `music-ctx` (`rail.slint:165`) is `false`, so `"Черга"` and `"Текст"` do NOT appear at all—only `"Тихо"` and `"Мікрофон"`. Conversely, while `music-ctx` is `true`, Maksym loses quick access to `"Тихо"` and `"Мікрофон"` from the rail.
     - **If an instrumental track (e.g. `"Soft Pedals"`) is playing and he opens Lyrics:** `lyrics.slint:17-27` silently falls back to `eff-lyrics-id = 1` (`"Нічний трамвай"` by `"Solomiia Veres"`) on an un-synced `local-secs` timer instead of saying no lyrics are available!
     - **In `QueueScreen` (`dark-queue.png`, `queue.slint:206-214, 288-298`):** Rows display `=` drag grips, but vertical drags are swallowed by `nav.rs:268`; tapping any row immediately promotes it to `"Зараз"` and restarts playback (`076-queue-promote_slot_1.png`), so Maksym cannot reorder upcoming tracks without interrupting the current song. Also `QueueScreen` has no `<` back button, whereas `LyricsScreen` has `X` top-right (`716, 30`) and `AlbumScreen` has `<` top-left (`40, 24`).
* **Scoring:** **Result:** `Pass with friction` | **Latency:** Swap transition smooth (`~19 ms` software frame, `MOTION-PASS.md §5`), `340 ms` lyrics scroll smooth | **Failure class:** `Illegible at distance` (Light-mode rail contrast) + `Touch target miss` (`RailRow` height `44px` < `56px` spec, drag grips non-draggable).
* **Problems found:**
  1. **[Blocker] Light-mode Rail has near-black icons & clock on dark `#121215f7` panel (`light-rail.png`, `rail.slint:295, 331, 355, 128, 83`).**  
     *Fix:* Since the rail panel uses a fixed dark surface `#121215f7`, replace `Theme.fg` inside `rail.slint` with explicit light ink (`#ffffff` / `#ffffffd9`) for all inactive elements and clock text.
  2. **[Major] `LyricsScreen` displays wrong track's lyrics when active track has `lyrics-id == 0` (`lyrics.slint:17-27`).** Playing `"Soft Pedals"` and opening Lyrics shows `"Нічний трамвай"` by `"Solomiia Veres"`.  
     *Fix:* Show the actual `MusicState.track-title` / `track-artist` in the header and render an explicit centered empty state (`"No synced lyrics for this track"`) when `MusicState.lyrics-id == 0`.
  3. **[Major] `QueueScreen` `=` drag grips cannot drag-reorder tracks (`queue.slint:206-214, 295-297`, `nav.rs:268`).** Tapping a row immediately interrupts the playing track.  
     *Fix:* Forward vertical drags inside `x: 40..92` (the grip column) to reorder slots without changing slot 0 playback, leaving taps on the track body to play now.
  4. **[Minor] `music-ctx` in `rail.slint:165` omits `music`, `album`, and `music-search`, and hides `Quiet` / `Mic`.**  
     *Fix:* Include `Route.music` and `Route.album` in `music-ctx` (or keep `Queue` / `Lyrics` shortcuts inside the Music screens themselves so the rail always preserves `Quiet` and `Mic`).

#### Task 4.4 — Voice search for a specific album while music is playing
* **Target flow (`user-test-plan.md`):** Say `"Блінк, увімкни альбом..."` (or use `dark-15-music-search`), then inspect `AlbumScreen` (`dark-12-album`). Best match card + track list; currently playing track shows equalizer glyph on `dark-12-album`.
* **Step-by-step here:**
  1. **From Music Home (`dark-music.png`):** Tapping the magnifying glass (`search-btn` at `716, 30`) only triggers a `90 ms` pulse (`music.slint:282-284`); it never opens `Route.music-search`.
  2. **On `dark-music-search.png` (`music-search.slint`):** The search pill is hardcoded to `"марек садовський"` (`L135`). Tapping the mic button (`x=666, y=6` inside pill) or the pill body only flashes for `90 ms` (`L337-346`) and never opens voice search (`FaceScreen`).
  3. Tapping filter chips (`"Усе"`, `"Пісні"`, `"Альбоми"`, `"Виконавці"`, `"Плейлисти"`): tapping `"Альбоми"` (`091-music_search-tap_chip_2.png`) leaves `"НАЙКРАЩИЙ ЗБІГ"` (`Marek Sadowski`) dimmed to `35%` opacity while keeping `"ПІСНІ"` bright, and tapping `"Плейлисти"` dims **both** columns to `35%` opacity (`music-search.slint:200, 282`) with zero album/playlist results.
  4. Tapping the `"Marek Sadowski"` Top Result card (`music-search.slint:359-370`) only handles the `56×56` play disc (playing `"Soft Pedals"`). Tapping the card title/art does **not** open `Route.album`. Thus `dark-album.png` (`album.slint`) is unreachable from search or Music Home.
  5. Additionally, `MusicSearchScreen` lists `"North Light"` as `Marek Sadowski · Cold Fjord` (`L88, 273`), contradicting `MusicScreen` where `Cold Fjord` is by `Astrid Holm` (`music.slint:46, 160`).
* **Scoring:** **Result:** `Fail` | **Latency:** Local `90 ms` tap animations work; voice search & album navigation unimplemented | **Failure class:** Dead controls / broken navigation (`MusicScreen` -> `MusicSearch` -> `Album` disconnected).
* **Problems found:**
  1. **[Blocker] `MusicSearchScreen` is unreachable from `MusicScreen`, and `AlbumScreen` is unreachable from both (`music.slint:282-284`, `music-search.slint:337-372`).**  
     *Fix:* Wire `search-btn` on `MusicScreen` to `Navigator.go(Route.music-search)`, wire Top Result card tap (outside `top-play-btn`) on `MusicSearchScreen` to `Navigator.go(Route.album)`, and wire the mic button to `open-face()` (or inline voice-search sheet).
  2. **[Major] Filter chips `"Альбоми"` and `"Плейлисти"` on `MusicSearchScreen` only dim existing cards instead of showing albums/playlists (`091-music_search-tap_chip_2.png`, `music-search.slint:200, 282`).**  
     *Fix:* Render album rows/cards (e.g., `"Amber & Felt"`, `"Cold Fjord"`) when `active-chip == 2` (`"Альбоми"`) and an explicit empty/curated state for `"Плейлисти"`, instead of leaving `"Marek Sadowski"` dimmed and `"ПІСНІ"` lit.
  3. **[Minor] Catalog metadata mismatch across `music.slint` and `music-search.slint`.** `"Cold Fjord"` is credited to `"Astrid Holm"` in `music.slint:160` and `"Marek Sadowski"` in `music-search.slint:88`.  
     *Fix:* Consolidate catalog entries into `widgets/music/state.slint` so every Music screen shares one consistent track/album/artist table.

#### Task 4.5 — Play cached/local music when Wi-Fi disconnects
* **Target flow (`user-test-plan.md`):** Disconnect Wi-Fi while music or Home is open, inspect `dark-33-offline`, and play cached music without infinite spinner.
* **Step-by-step here:**
  1. Toggling Wi-Fi off via the Rail (`rail.slint:392`) or `SettingsWifiPane` updates `SettingsState.wifi-on = false`, **but** does not trigger `Route.offline`, nor does Home `StatusBar` update (`status-bar.slint:9` hardcodes `wifi: true`).
  2. When viewing `dark-offline.png` (`offline.slint`), the copy is clear and calm: `"Немає інтернету"`, `"Поки зв'язку немає, я не відповідаю на запитання. Решта працює:"`, with four capability pills: `"Годинник"`, `"Будильники"`, `"Таймери"`, `"Музика з пам'яті"`.
  3. However, tapping `"Музика з пам'яті"` does nothing (pills are non-interactive `Rectangle`s, `offline.slint:126-148`), tapping `"Налаштувати Wi-Fi"` (`271-offline-tap_wifi_settings.png`) only pulses without navigating to `Route.settings-wifi` (`offline.slint:235-240`), and `"Спробувати ще"` (`270-offline-tap_retry.png`) spins for 2 seconds and silently stops with no error message (`offline.slint:25-32`).
  4. On `MusicScreen` (`dark-music.png`), there is no distinction between cached/offline tracks and online YT Music tracks, and the `"YT Music"` header pill (`music.slint:100-110, 280-281`) only toggles an outline locally without filtering or disabling unavailable online items when `SettingsState.wifi-on == false`.
* **Scoring:** **Result:** `Fail` | **Latency:** Retry spinner runs 2 s (`1000 ms/rev`), then stops silently | **Failure class:** `Broken recovery/offline`.
* **Problems found:**
  1. **[Blocker] `"Налаштувати Wi-Fi"` button on `OfflineScreen` does not open Wi-Fi settings (`271-offline-tap_wifi_settings.png`, `offline.slint:235-240`).**  
     *Fix:* Call `Navigator.go(Route.settings-wifi)` in `OfflineScreen.tapped()` when `wifi-btn` is tapped.
  2. **[Major] No offline/cached state in `MusicScreen` and non-interactive `"Музика з пам'яті"` pill (`offline.slint:126-148`, `music.slint:100-110`).**  
     *Fix:* Allow tapping `"Музика з пам'яті"` on `OfflineScreen` to jump directly to `Navigator.go(Route.music)` filtered to cached tracks, and when `!SettingsState.wifi-on`, visually mark online-only tracks as unavailable (`0.45` opacity) while keeping cached tracks playable.
  3. **[Minor] `"Спробувати ще"` gives zero result feedback after 2 s probe (`270-offline-tap_retry.png`, `offline.slint:25-32`).**  
     *Fix:* Display a brief inline status line (`"Still offline — check router or Wi-Fi"`) below the subtitle when probing completes without connection.

---

### Persona 5: Olena, 33 — Privacy-Conscious Remote Engineer

#### Task 5.1 — First-time Wi-Fi & phone pairing without typing on a 5" keyboard
* **Target flow (`user-test-plan.md`):** Boot into Setup (`dark-34-setup`), scan the white-card QR code with a phone (or open `blink.local`), and connect to Wi-Fi in `<= 3` steps without on-screen keyboard entry.
* **Step-by-step here:**
  1. On `dark-setup.png` / `light-setup.png` (`setup.slint`), Olena sees the idle face, `"Привіт! Я Blink."`, `"Відскануй код телефоном, щоб під'єднати мене до Wi-Fi."`, `"Крок 1 з 3"`, and a large `304×352` pure paper-white card with a crisp `225×225` QR code and `"або відкрий blink.local"`.
  2. Step 2 (`274-setup-tap_qr_card.png`): `"Під'єднай телефон"`, `"КОД ПІДКЛЮЧЕННЯ"`, `"482 910"`, `"Введи цей код на blink.local"`, and a solid `"Далі"` pill.
  3. Step 3 (`275-setup-tap_step_bar.png`): Happy eyes, `"Усе готово!"`, `"Wi-Fi підключено"`, `"Готовий до розмови"`, `"Готово"` button.
  4. **Friction points:**
     - In Step 0, `setup.slint:301-303` advances `root.step` if the user touches **anywhere** on the QR card (`qx..qx+304, qy..qy+352`), AND `setup.slint:304-306` advances `step` if the user touches the `"Крок 1 з 3"` progress bar (`x=40..260, y=400..444`). If Olena steadies the desk device or taps near the QR code while aiming her phone camera, Step 0 jumps straight to `"482 910"` and hides the QR code before her phone finishes scanning—with **no Back button** to return to Step 0 (tapping `"Далі"` goes to Step 3, not Step 1).
     - At Step 3 (`step == 2`), tapping `"Готово"` (`setup.slint:296-297`) calls `root.back()`, which pops to whatever route was underneath instead of explicitly completing onboarding to Home (`Navigator.go(Route.none)`).
     - Also in `SettingsWifiPane` (`336-settings_wifi-open_qr_overlay.png`), `"Підключити з телефону"` -> `"Скануй телефоном"` QR overlay works cleanly, though the QR code is a static prototype matrix (`seed=5`).
* **Scoring:** **Result:** `Pass with friction` | **Latency:** Instantaneous step switch; zero keyboard needed | **Failure class:** `Touch target miss` (overly broad accidental tap zone hiding QR code, no Back step).
* **Problems found:**
  1. **[Major] Tapping the QR card or progress bar accidentally hides the QR code with no way back (`setup.slint:287-307`).**  
     *Fix:* Remove the whole-card and step-bar tap triggers; instead add an explicit `"Skip"` / `"Next"` pill on Step 0 (or advance via backend pairing event) and a `"Back"` button on Step 1 so Olena can re-open the QR code.
  2. **[Minor] Step 2 `"Готово"` calls `root.back()` instead of navigating to Home (`setup.slint:296-297`).**  
     *Fix:* Call `Navigator.go(Route.none)` when finishing onboarding.

#### Task 5.2 — Audit Privacy status, bot memory, and wipe history
* **Target flow (`user-test-plan.md`):** Open Settings via rail/drawer, go to `Приватність` (`dark-40-settings-privacy`), keep left column stationary, verify solid Mic card, Camera OFF by default, inspect/edit `"Що я пам'ятаю"`, and verify `"Забути все"` confirmation & clear.
* **Step-by-step here:**
  1. Olena opens the right-edge rail (`dark-rail.png`), taps `"Параметри"` (`rail.slint:372`, opens `Route.settings-wifi`), then taps `"Приватність"` in the left column (`dark-settings-privacy.png`, `light-settings-privacy.png`). The left glass column remains completely stationary while the right pane cross-fades cleanly (`160 ms`).
  2. **Top Mic card:** When ON, it is a standout solid card (`"Мікрофон увімкнено"`, `"Слухаю лише після «Блінк». Звук не зберігаю."`). Below it, `"Камера"` is OFF by default (`"Лише коли ти просиш фото"`).
  3. **Muting the Mic (`303-settings_privacy-toggle_mic.png`):** Tapping the Mic card switches it to `"Мікрофон вимкнено"` (`panes.slint:455-522`), **but**:
     - The subtitle `"Ключове слово вимкнено. Натисни, щоб гово..."` clips mid-word!
     - The icon remains an active, un-slashed microphone (`SettingsIconKind.mic`—`settings/icon.slint` has no `mic_off` icon).
     - The card drops from solid to subtle glass, making the muted state *less* prominent than active, and muting here does NOT update the Home `FaceWidget` to `FaceState.muted`.
  4. **Inspecting `"Що я пам'ятаю"` (`306-settings_privacy-tap_memory.png`):** Shows `"34 факти про тебе — переглянь і виправ"` and lists only **4** facts (`"Живе у Львові"`, `"Ранковий будильник о 07:00"`, `"Надає перевагу відповідям українською"`, `"Любить спокійну фортепіанну музику"`). Tapping `×` deletes the item and decrements the header (`"33 фактів про тебе — переглянь і виправ"` in `308-settings_privacy-forget_step1.png`), **but** there is no scrolling to view the remaining 30 facts, no way to **edit/correct** (`"виправ"`) a fact, and deleting the 4 visible rows leaves an empty blank void (no `"No saved facts yet"` message inside `memory-open`).
  5. **Wiping via `"Забути все"` (`panes.slint:558-568, 714-728`):** Uses a clean two-tap inline confirmation (`"Стерти"` -> `"Confirm?"` -> `"Erased"`), setting `memory-facts = 0` and hiding all 4 facts. However, `"Історія розмов"` (`"30 днів"`) has no relationship to `"Забути все"` (leaving `"30 днів"` selected after erasing) and `"Confirm?"` / `"Erased"` have no explanatory subtitle warning.
* **Scoring:** **Result:** `Pass with friction` | **Latency:** Left rail steady, pane switch `160 ms` | **Failure class:** `Illegible at distance` (elided muted-mic subtitle, un-slashed mic icon) + incomplete feature (`"34 facts"` truncated to 4, uneditable).
* **Problems found:**
  1. **[Major] Muted mic subtitle elides (`"Ключове слово вимкнено. Натисни, щоб гово..."`) and keeps un-slashed mic icon (`303-settings_privacy-toggle_mic.png`, `panes.slint:489-521`).**  
     *Fix:* Add `SettingsIconKind.mic_off` (slashed mic) in `ui/widgets/settings/icon.slint`, shorten the Ukrainian `.po` string (e.g., `"Лише натисканням на обличчя"`), and use a clear high-contrast border/badge when muted.
  2. **[Major] `"Що я пам'ятаю"` promises `"34 факти... переглянь і виправ"` but shows only 4 static non-editable items (`306-settings_privacy-tap_memory.png`, `panes.slint:630-672`).**  
     *Fix:* Place facts inside a scrollable `Flickable`, add an empty-state message when `memory-facts == 0`, and either implement an edit/correct flow (e.g., tap row -> `"Correct by voice"`) or change the copy to match delete-only (`"переглянь і видали"`).
  3. **[Minor] `"Забути все"` two-step button label (`"Стерти"` -> `"Confirm?"`) leaves `"Історія розмов"` (`"30 днів"`) unchanged.**  
     *Fix:* Ensure `"Confirm?"` / `"Erased"` are verified in `uk` `.po` and visually clear any cached session state cleanly.

#### Task 5.3 — Review Store app permissions before installing
* **Target flow (`user-test-plan.md`):** Swipe up for `Застосунки` (`dark-27-apps`), tap `Магазин` (`dark-28-store`), open an app page (`dark-29-app-detail`), read `"Що бачить застосунок"`, and install/open it.
* **Step-by-step here:**
  1. **Swipe up for Apps fails (`nav.rs:268`):** Swiping up from Home does nothing because vertical drags are swallowed; Olena must discover the right-edge rail and tap `"Програми"`.
  2. **On `dark-apps.png` (`apps.slint`):** The `6×2` coloured disc grid (`"Будильник"`, `"Таймер"`, `"Музика"`, `"Погода"`, `"Календар"`, `"Нотатки"`, `"Покупки"`, `"Конвертер"`, `"Радіо"`, `"Фокус"`, `"Дім"`, `"Налаштування"`) scans instantly. **However**, tapping `"Магазин"` top-right (`apps.slint:514-516`) only pulses (`90 ms`) and never navigates to `Route.store` (`224-apps-tap_store_btn.png`). Furthermore, tapping any app icon (e.g. `"Будильник"` in `225-apps-launch_alarm.png`) opens a dummy placeholder sheet (`"Натисни назад, щоб повернутися"`) instead of the actual screen (`Route.alarm`, `Route.timers`, `Route.shopping-list`, `Route.converter`, `Route.settings-wifi`).
  3. **On `dark-store.png` (`store.slint`):** Search pill `"Знайти застосунок"` and mic button only pulse. Tapping `"Встановити"` on `"Фокус"` or `"Отримати"` on `"Радіо"` / `"Календар"` animates a circular progress ring cleanly and switches to `"Відкрити"`, **but**:
     - During the `180 ms` fade-out from progress ring to `"Відкрити"`, a faint crescent artifact sits behind `"дк"` in `"Відкрити"` (`236-store-install_featured.png`).
     - Tapping any app row/icon (`"Список покупок"`, `"Конвертер"`, `"Радіо"`, `"Календар"`, `"Фокус"`) does **not** open `AppDetailScreen` (`Route.app-detail`), and tapping `"Відкрити"` on any installed app does nothing (`store.slint:438-460`).
  4. **On `dark-app-detail.png` / `light-app-detail.png` (`app-detail.slint`):** `"Що бачить застосунок"` is exemplary (`"Мікрофон: Ні — команди йдуть через бота"`, `"Інтернет: Лише синхронізація з телефоном"`, `"Нагадування: Так, коли ти попросиш"`). Yet after tapping `"Встановити"`, `"Відкрити"` also exhibits the mid-fade crescent behind `"Відкрити"` (`243-app_detail-tap_install.png`) and is dead when tapped (`app-detail.slint:270-277`). Also `"ЗНІМКИ"` shows abstract wireframe lines rather than actual app previews.
* **Scoring:** **Result:** `Fail` | **Latency:** Zoom/progress animations smooth (`180–340 ms`), end-to-end flow completely unwired | **Failure class:** Dead navigation / `Touch target miss` (bottom swipe ignored; Store & App Detail unreachable).
* **Problems found:**
  1. **[Blocker] `AppsScreen` -> `StoreScreen` -> `AppDetailScreen` -> App launch chain is completely unwired (`apps.slint:458-516`, `store.slint:427-461`, `app-detail.slint:270-277`).**  
     *Fix:* Wire `store-btn` -> `Navigator.go(Route.store)`; wire Store card/icon bodies -> `Navigator.go(Route.app-detail)`; wire `"Open"` / `"Відкрити"` in Store, App Detail, and App Launcher icons -> `Navigator.go(...)` for Tier 1 routes (`timers`, `music`, `weather`, `shopping-list`, `converter`, `settings-wifi`).
  2. **[Blocker] Bottom-edge swipe up to open `AppsScreen` (and top-edge swipe down for `ControlsScreen`) is disabled (`nav.rs:266-268`).**  
     *Fix:* Implement vertical edge-drawer tracking (`y < 40px` -> `Controls`, `y > 440px` -> `Apps`) in `nav.rs`.
  3. **[Minor] Progress ring crescent artifact remains briefly behind `"Відкрити"` label (`236-store-install_featured.png`, `243-app_detail-tap_install.png`).**  
     *Fix:* Snap `loading` spinner opacity out faster (`60 ms`) before fading `"Відкрити"` in (or delay label fade-in by `80 ms`) in `widgets/apps/controls.slint:117-175, 267-317`.

#### Task 5.4 — Check Voice settings & switch wake word / offline TTS
* **Target flow (`user-test-plan.md`):** Open `Голос` (`dark-39-settings-voice`), switch `"ЯК МЕНЕ ПОКЛИКАТИ"` (`«Блінк»` / `«Гей, бот»` / `Лише кнопка`), verify offline Piper voice (`"Оксана · працює без інтернету"`), toggle `"Слухати після відповіді"`.
* **Step-by-step here:**
  1. On `dark-settings-voice.png` and `295-settings_voice-wake_button_only.png` (`panes.slint:324-423`), all controls work cleanly by touch: segmented pill slides smoothly (`180 ms`) to `"Лише кнопка"`, `"Мій голос"` cycles `"Оксана · працює без інтернету"` -> `"Тарас · працює без інтернету"` (`297-settings_voice-cycle_voice.png`) -> `"Емма · онлайн"`, `"Мова"` toggles Ukrainian/English, `"Швидкість мови"` cycles `0.9×..1.3×`, and `"Слухати після відповіді"` toggles cleanly.
  2. **Integration gap:** `SettingsState.wake-idx` and `SettingsState.mic-on` exist only inside Slint (`ui/widgets/settings/state.slint`) and are **never read by Rust** (`app.rs`). Switching to `"Лише кнопка"` does not update any status badge, and there is no confirmation/explanation under the segmented control (unlike `SettingsDisplayPane` which displays `"Light by day, dark after sunset"` below its segmented control) confirming that passive wake-word listening is now off and tap-to-talk still works.
* **Scoring:** **Result:** `Pass with friction` | **Latency:** `180 ms` pill slide, `90 ms` row pulse | **Failure class:** State not wired to shell/backend (`wake-idx` isolated in Slint).
* **Problems found:**
  1. **[Major] `SettingsState.wake-idx == 2` (`"Лише кнопка"`) and `SettingsState.mic-on` are not exposed to Rust or reflected in `Shell.face-state` / `StatusBar` (`app.rs:574`, `panes.slint:347-355`).**  
     *Fix:* Export/sync `mic-on` and `wake-mode` between Rust and Slint so passive wake word is disabled in `Button only` mode while tap-on-Face still enters `Listening`, and show a brief helper line under `"ЯК МЕНЕ ПОКЛИКАТИ"` when `"Лише кнопка"` is selected.

#### Task 5.5 — Confirm zero unsolicited ads, promos, or lock-in on Home
* **Target flow (`user-test-plan.md`):** Observe `dark-01-home` and `dark-08-night-clock` across mode transitions: zero sponsored cards, zero `"try asking..."` spam, zero paywalls; strictly clock, date, location, and 4 widgets.
* **Step-by-step here:**
  1. `dark-home.png` (`18:33`, `"Львів"`, `"Субота, 5 грудня"`, 4 widgets: Now Playing, Weather `3°`, Timer `12:40 Паста`, Face) and `light-home.png` contain **zero** ads, tips, banners, or account lock-in nudges.
  2. `dark-night-clock.png` (`18:33` at `0.36` opacity on `#000000`, `"Субота, 5 грудня"`, `"07:00"`, `--` sleeping eyes) is pure black with zero promos or glow cards.
  3. **One minor dark-room blemish:** On `dark-night-clock.png`, the persistent white right-edge rail grab handle (`x=791, width=4px, height=80px, opacity=0.35`, `rail.slint:186-195`) remains brightly visible on the right border over the pure-black sleep screen.
* **Scoring:** **Result:** `Pass` | **Latency:** Zero unwanted transitions/popups (`idle` timer returns Home after 30 s cleanly) | **Failure class:** Minor visual blemish (`Illegible` / unwanted edge glow on Night Clock).
* **Problems found:**
  1. **[Minor] Right-edge rail handle (`rail.slint:186-195`) stays visible at `0.35` white opacity on `NightClockScreen` (`dark-night-clock.png`).**  
     *Fix:* Hide or dim the edge handle to `0.06` (or `visible: Shell.route != Route.night-clock`) while Night Clock is active, while keeping the `18px` touch drag strip active.

#### Task 5.6 — Recover gracefully from an un-understood command or network drop mid-query
* **Target flow (`user-test-plan.md`):** Ask an ambiguous/impossible query -> `FaceState.confused` (`dark-35`) with a helpful prompt instead of hallucinating success; unplug internet -> `dark-33-offline` with working Retry & Wi-Fi shortcut.
* **Step-by-step here:**
  1. **Ambiguous command (`FaceState.confused`):** In `face-screen.slint:135-139`, when `Shell.face-state == FaceState.confused`, the screen renders asymmetric eyes, `"CONFUSED"` (`@tr("face" => "CONFUSED")`) eyebrow, and a single `X` cancel button (`other-cancel-btn`). **There is NO text prompt, NO suggestion ("Try rephrasing" / "What did you mean?"), and NO mic/retry button**—Olena has to close out and re-open voice! Also during `FaceState.thinking`, there is no cancel button at all (`face-screen.slint:231-243`).
  2. **Network drop (`dark-offline.png`, `270-offline-tap_retry.png`, `271-offline-tap_wifi_settings.png`):** `OfflineScreen` communicates clearly what failed and what works (`"Годинник"`, `"Будильники"`, `"Таймери"`, `"Музика з пам'яті"`), **but** `"Налаштувати Wi-Fi"` does not navigate to `Route.settings-wifi` (`offline.slint:239`), and `"Спробувати ще"` stops spinning after 2 s with zero feedback.
* **Scoring:** **Result:** `Fail` | **Latency:** No live network hook yet; UI recovery paths blocked | **Failure class:** `Broken recovery/offline`.
* **Problems found:**
  1. **[Major] `FaceState.confused` displays only a `"CONFUSED"` label with no helpful recovery prompt or retry-voice action (`face-screen.slint:135-139, 246-281`).**  
     *Fix:* Show a calm 1–2 line recovery prompt (e.g., `"Didn't quite catch that — try saying it another way"`) and a `"Try again"` / mic button next to `X` when `Shell.face-state == FaceState.confused`.
  2. **[Major] `FaceState.thinking` has no cancel button (`face-screen.slint:231-243`).** If a request stalls mid-drop, Olena cannot tap to abort.  
     *Fix:* Show `cancel-btn` beside `FaceThinkingPill` (or allow tapping the pill) to call `root.cancel()`.
  3. **[Blocker] `OfflineScreen` `"Налаштувати Wi-Fi"` is dead (`271-offline-tap_wifi_settings.png`, `offline.slint:239`).** *(Same root cause as Maksym Task 4.5 #1.)*

---

## 3. Cross-Cutting Pass

### 3.1 Navigation Consistency (Back, Home, Right-Edge Rail, Screen-to-Screen Push)
1. **Left-edge back swipe (`EDGE_BACK = 28px`, `nav.rs:16`) is invisible and inconsistent:**
   - Screens with a visible `<` or `X` button: `AlbumScreen` (`<` top-left), `AppDetailScreen` (`<` top-left), `AppsScreen` launch sheet (`<` top-left), `LyricsScreen` (`X` top-right), `SettingsPrivacyPane` memory sub-pane (`<` top-left).
   - Screens with **NO** back button at all (relying 100% on the hidden `28px` edge swipe or opening the rail): `MusicScreen`, `NowPlayingScreen`, `QueueScreen`, `MusicSearchScreen`, `TimersScreen`, `ControlsScreen`, `OfflineScreen`, `StoreScreen`, all 8 `Settings*` screens, `DayScreen`, `WeatherScreen` (`dark-weather.png` even has to instruct users in text: `"Проведіть вправо від лівого краю, щоб повернутись."`).
   - Meanwhile `NightClockScreen` (`night-clock.slint:111-114`) wakes on tap anywhere, and `MessageScreen` (`message.slint:127-129`) dismisses on tap below the banner.
2. **Vertical edge drawers (`Controls` from top, `Apps` from bottom) are unimplemented (`nav.rs:266-268`):** `Axis::Vertical => Drag::Swallow` means users cannot pull down Controls or pull up Apps as `DESIGN.md` specifies; the right-edge rail is the *only* entry point.
3. **`Navigator.go` has 0 callers in `.slint` screens (`device-shell/ui/`):** Even though `Navigator` and `Nav::swap_forward` / `Drag::Pop` are fully built in Rust (`app.rs:656-677`, `nav.rs:162-183`), **no screen calls `Navigator.go(...)`**, stranding ~30 of 39 routes outside `lead-walk` / `Rail`.
4. **Right-edge rail (`rail.slint`, `dark-rail.png`, `light-rail.png`):**
   - **Light-mode contrast failure (`light-rail.png`):** Panel background is `#121215f7`, while inactive icons & top clock use `Theme.fg` (`#0b0b0c` in Light mode), rendering them nearly invisible black-on-dark-grey.
   - **Sub-spec touch targets & tiny text:** `DESIGN.md` mandates `15px` minimum text and `>= 56px` touch targets, yet `RailShortcut` discs are `44×44` (`rail.slint:116-117`), `RailRow` buttons are `104×44` (`rail.slint:437-464`), shortcut captions are `10px` (`rail.slint:140`), and the battery/Wi-Fi line is `11px` (`rail.slint:303`).
   - **Status bar clipping (`dark-rail.png`):** Opening the `120px` rail covers the right side of Home's `StatusBar`, slicing `"87%"` right through `"%"`.
   - **Settings shortcut hardcodes Wi-Fi (`rail.slint:372`):** Always opens `Route.settings-wifi` (`Section 0`) even if you want Privacy or Voice (though `SettingsShell` left column makes switching easy once inside).
5. **Screen-to-screen push (`dark-swap.png`) & tap guard on close (`app-window.slint:71-79`):**
   - `dark-swap.png` shows the swap push cleanly: `Music` drifts left at `0.3×` and dims while `Таймери` enters over a `32px` gradient edge.
   - However, `AppWindow.tapped` (`app-window.slint:72`) checks `if Shell.route != Route.none`, which remains true while a sheet is sliding *closed* (`nav.closing() == true`) until `Effect::RouteClosed` fires—allowing stray taps during exit animation.

### 3.2 Quiet / Mic State Clarity Everywhere
1. **`StatusBar` (`status-bar.slint`) shows neither Quiet nor Mic-off, nor live Wi-Fi:** It hardcodes `battery: 87` and `wifi: true` (`L8-9`), ignoring `SettingsState.wifi-on`, `SettingsState.dnd-on`, and `SettingsState.mic-on`. Outside the open rail or `SettingsPrivacyPane`, there is **zero** persistent indicator that Quiet mode or Mic mute is active.
2. **Mic mute does not drive the Bot Face (`app.rs:235, 574`):** `face.slint` has an unmistakable `FaceState.muted` design (small circles + metal mute badge), **but** toggling `SettingsState.mic-on = false` in the rail (`rail.slint:470`) or Privacy (`panes.slint:701`) leaves `Home` `FaceWidget` in `FaceState.idle`, and swiping to `FaceScreen` still forces `FaceState.listening` (`app.rs:574`)!
3. **Disconnected Mute / Volume state (`controls.slint:194-198`):** `ControlsScreen` uses a local `mute-on` (`"Без звуку"` = audio mute) and local `volume: 0.45` completely independent from `SettingsState.mic-on`, `SettingsState.volume` (`0.6`), and `MusicState.volume` (`0.56`).
4. **In-page Privacy card (`303-settings_privacy-toggle_mic.png`):** Muted state drops from solid to glass, clips `"Ключове слово вимкнено. Натисни, щоб гово..."`, and lacks a slashed mic icon.

### 3.3 Empty / Offline / Error States
* **Offline (`dark-offline.png`, `light-offline.png`):** Strong visual clarity, **but** `"Налаштувати Wi-Fi"` is dead (`271-offline-tap_wifi_settings.png`), `"Музика з пам'яті"` pill is non-interactive, and `"Спробувати ще"` ends silently after 2 s (`270-offline-tap_retry.png`).
* **Weather (`dark-weather.png`):** Still an unbuilt `PlaceholderScreen` (`"Погода / Ще не зроблено..."`) reachable directly from Home's Weather widget.
* **Lyrics (`lyrics.slint:17-27`):** No empty state when `lyrics-id == 0`; shows wrong song's lyrics (`"Нічний трамвай"`) instead.
* **Memory (`panes.slint:630-672`):** No empty state inside `memory-open` when `memory-facts == 0`, and only 4 of 34 facts exist.
* **Confused Face (`face-screen.slint:136`):** No explanatory prompt or retry action when the bot fails to understand.

### 3.4 Do Animations Help or Get in the Way? (`dark-swap.png`, `dark-rail.png`, `MOTION-PASS.md`)
* **Where motion clearly helps:**
  * Replacing full-screen live blurs with pre-blurred plates + `32px` gradient edge strips (`app-window.slint:131-136`, `router.slint:89-94`, `dark-swap.png`) cuts still frame times by `27–48%` (`MOTION-PASS.md §5`) while giving clear spatial hierarchy (`0.3×` parallax + `35%` dim).
  * `MetalClock` `140 ms` digit rise (`clock.slint:26-41`), `SettingsShell` `180 ms` gliding active pill (`shell.slint:91-104`), and `Rail` `25 ms` group stagger (`rail.slint:285-477`) feel snappy and purposeful, and `AppWindow` stops spring/level timers at rest (`app.rs:394-396, 439-441`).
  * `NightClockScreen` (`night-clock.slint:101-109`) uses an `800 ms` fade from black and zero ongoing motion (blinks off), respecting bedside sleep.
* **Where motion gets in the way or glitches:**
  * **`NowPlayingScreen` scrubber (`061-now_playing-scrub_progress.png`):** Independent `220 ms linear` `width` animation on the bar and `x`+`width` animation on the thumb causes the knob to visibly trail behind the progress fill on jump, and `220 ms` animation feels sluggish under a finger.
  * **`AppsScreen` zoom-from-icon (`225-apps-launch_alarm.png`, `apps.slint:342-456`):** Spends `340 ms` animating an `800×480` clipped box + `FrostPlate` only to land on a dead placeholder card instead of launching the app.
  * **`StoreScreen` / `AppDetailScreen` install morph (`236-store-install_featured.png`, `243-app_detail-tap_install.png`):** `180 ms` spinner fade-out overlaps `"Відкрити"`, leaving a faint crescent behind the text right as installation completes.
  * **Heavy `GlassPanel` stacks on `ControlsScreen` (`MOTION-PASS.md §5`: `22.99 ms` vs `10–17 ms` elsewhere):** 6 clipped `800×480` plates + `36px` drop shadows + `rail.slint:261`'s `28px` live drop-shadow on the sliding rail panel risk frame drops on Pi 4B.

---

## 4. Competitive Comparison vs. `station-reviews.md`

### What We Already Beat
1. **Zero ads, promos, or subscription lock-in on Home & Night Clock:** Beats Amazon Echo Show 5/8 ("rotating billboard", 3 AM full-screen ads, $2.99/mo ad removal) and Yandex Duo Max (unremovable promo/Afisha banners, Yandex Plus paywall).
2. **Pre-blurred static glass instead of live GPU blur:** Avoids the 11 ms GL waits and stuttered taps documented on Google Nest Hub 2, Echo Show 5, and YaOS X (`MOTION-PASS.md §3`).
3. **True dark Night Clock without 3 AM boot-logo flashes:** Beats Nest Hub 2's 3 AM white/grey "G" crashes and Echo Show 5's 24h->12h clock bugs (`dark-night-clock.png`).
4. **QR / phone device-flow pairing (`dark-setup.png`, `336-settings_wifi-open_qr_overlay.png`):** Avoids typing Wi-Fi passwords or URLs on a cramped 4–5" screen (beating Duo Max's broken browser bar).
5. **Transparent Privacy & plain-language app permissions (`dark-settings-privacy.png`, `dark-app-detail.png`, `dark-settings-video.png`):** Camera off by default, RYD/SponsorBlock/proxy-thumbs toggles, and human-readable `"Що бачить застосунок"` sentences beat opaque permission dialogs and un-shuttered bedside cameras (Apple HomeView).
6. **Personal Music first (`dark-music.png`) & isolated Alarm volume (`dark-settings-sound.png`):** `"ПРОДОВЖИТИ"` sits at the top ahead of mixes (beating Echo Show 8 pushing recommendations first), and Alarm volume is explicitly `"Окремо від музики"` (avoiding Xiaomi Mi Smart Clock's catastrophic mic-mute alarm bug).

### What We Are Missing That Maksym & Olena Would Want (Ranked)
1. **Working intra-app navigation (`Navigator.go` across screens)** — unlike BORK/Nest Hub/HomeView where Music, Search, Store, and Offline->Wi-Fi are connected flows, our screens are currently isolated islands.
2. **Hardware mic-mute switch + unmistakable global Mic/Quiet status** — BORK, Duo Max, Nest Hub, and Lenovo Smart Clock 2 all provide a physical mute switch plus persistent screen status; our `StatusBar` and Home `FaceWidget` ignore `mic-on` and `dnd-on`.
3. **Direct touch dragging on sliders, scrubbers, and queue grips** — BORK/Echo Show/Nest Hub let you drag timelines, volume, and lists smoothly; `nav.rs` currently swallows all intra-screen drags.
4. **Full-screen transient action feedback on music/volume (from Yandex BORK)** — flashing a large liquid-metal pause/skip/`%` icon on `NowPlayingScreen` makes desk adjustments readable at 1–1.5 m without squinting.
5. **True screen-off darkness option (from Xiaomi / HomeView 0.3 nit) & no edge-handle glow on Night Clock** — `dark-night-clock.png` still shows the bright right-edge rail pill, and IPS panels leak grey light unless screen-off-in-darkness is an option.
6. **Real offline cached-music mode (for Maksym)** — `"Музика з пам'яті"` is promised in `OfflineScreen` (`dark-offline.png`) but has no offline cache view or fallback in `MusicScreen`.
7. **Real scrollable & editable Memory + Confused recovery (for Olena)** — `"Що я пам'ятаю"` only renders 4 static items and `FaceState.confused` offers no helpful follow-up.
8. **Live voice ducking + enforced `"Лише кнопка"` mode + terse confirmations (from HomePod mini 2 & VK Capsula Pro)** — backend wiring so `"Button only"` actually stops passive wake-word triggers and music ducks smoothly during voice queries.

---

## 5. Ranked Fix List (Top 15)

| Rank | Severity | Problem & Concrete Fix | File(s) to Change |
|---:|---|---|---|
| **1** | **Blocker** | **Fix Light-mode Rail near-black icons/clock on dark `#121215f7` panel (`light-rail.png`).** Replace `Theme.fg` inside the dark rail panel with light ink (`#ffffff` / `#ffffffd9`) so icons, captions, and clock stay readable in Light mode. | `device-shell/ui/widgets/rail/rail.slint` |
| **2** | **Blocker** | **Wire `Navigator.go(...)` across Music, Apps, Store, App Detail, and Offline.** Connect `MusicScreen` (MiniPlayer -> `now-playing`, `search-btn` -> `music-search`, cards -> `album`/`now-playing`), `MusicSearchScreen` (Top Result -> `album`), `AppsScreen` (`store-btn` -> `store`, icons -> real Tier 1 routes), `StoreScreen` (rows -> `app-detail`, `"Open"` -> route), `AppDetailScreen` (`"Open"` -> route), and `OfflineScreen` (`"Налаштувати Wi-Fi"` -> `settings-wifi`). | `device-shell/ui/screens/music.slint`, `music-search.slint`, `apps.slint`, `store.slint`, `app-detail.slint`, `offline.slint` |
| **3** | **Blocker** | **Enable vertical edge drawers (`Controls` / `Apps`) and intra-screen touch dragging in `nav.rs`.** Add top/bottom edge-drawer drags (`y < 40`, `y > 440`) and route horizontal/vertical drags inside active slider/scrubber/Flickable/grip regions instead of swallowing them. | `device-shell/src/nav.rs`, `device-shell/src/app.rs`, `device-shell/ui/screens/now-playing.slint`, `controls.slint`, `queue.slint`, `lyrics.slint` |
| **4** | **Blocker** | **Sync `StatusBar`, `Home` `FaceWidget`, and `FaceScreen` with `SettingsState.mic-on`, `dnd-on`, `wifi-on`, and `wake-idx`.** Show persistent Quiet and Mic-off icons in `StatusBar`, bind `wifi` to `SettingsState.wifi-on`, reflect `mic-on == false` as `FaceState::Muted` on Home/Face, and enforce `"Button only"` (`wake-idx == 2`) in Rust. | `device-shell/ui/status-bar.slint`, `device-shell/src/app.rs`, `device-shell/ui/app-window.slint`, `device-shell/ui/widgets/settings/state.slint` |
| **5** | **Major** | **Make Home `NowPlayingWidget` play button toggle playback directly and reflect live state.** Hit-test the `48×48` play disc separately from card navigation, swap icon between `play`/`pause` using `MusicState.playing`, bind `cover-id` instead of hardcoded `cover-1-80.jpg`, and widen artist text from `100px` to `108px`. | `device-shell/ui/screens/home.slint`, `device-shell/ui/widgets/now-playing.slint` |
| **6** | **Major** | **Fix `SettingsPrivacyPane` muted-mic clipped text, missing `mic_off` icon, and unscrollable 4-item Memory list (`303`, `306`).** Add `SettingsIconKind.mic_off`, shorten Ukrainian muted subtitle so it fits without `...`, keep strong visual emphasis when muted, wrap Memory facts in a `Flickable` with an empty state, and either support editing or align copy (`"переглянь і видали"`). | `device-shell/ui/widgets/settings/panes.slint`, `device-shell/ui/widgets/settings/icon.slint`, `device-shell/i18n/uk/LC_MESSAGES/device-shell.po` |
| **7** | **Major** | **Fix `NowPlayingScreen` scrubber thumb/fill desync (`061`), add `%` volume feedback, and unify Queue/Lyrics access.** Drive thumb `x` and fill `width` without competing `animate` timers during scrub, sync `MusicState.volume` with `SettingsState.volume` / `ControlsScreen`, add a `%` readout, and replace the duplicate inline `"UP NEXT"` sheet with `Navigator.go(Route.queue)` + a Lyrics button. | `device-shell/ui/screens/now-playing.slint`, `device-shell/ui/screens/controls.slint`, `device-shell/ui/widgets/music/state.slint` |
| **8** | **Major** | **Fix `LyricsScreen` fallback bug when `lyrics-id == 0`.** Show the playing track's actual metadata and an honest `"No synced lyrics available"` empty state instead of silently displaying `"Нічний трамвай"` lyrics for instrumental tracks. | `device-shell/ui/screens/lyrics.slint` |
| **9** | **Major** | **Implement real `MusicSearchScreen` filtering and voice search trigger.** Wire mic button to voice search (`open-face()`), display album/artist/playlist views for chips `"Альбоми"` / `"Плейлисти"` instead of dimming cards (`091`), and unify catalog data with `MusicState`. | `device-shell/ui/screens/music-search.slint`, `device-shell/ui/widgets/music/state.slint` |
| **10** | **Major** | **Support offline cached-music mode and actionable `OfflineScreen` feedback.** Make `"Музика з пам'яті"` pill navigate to cached music on `MusicScreen`, dim online-only items when `!SettingsState.wifi-on` (and wire `"YT Music"` filter), and show a status line if `"Спробувати ще"` remains offline. | `device-shell/ui/screens/offline.slint`, `device-shell/ui/screens/music.slint` |
| **11** | **Major** | **Prevent accidental QR dismissal on `SetupScreen` and fix `"Готово"` exit.** Remove whole-card/step-bar tap advancement on Step 0 in favor of an explicit `"Next"` / `"Skip"` button, add a `"Back"` button on Step 1, and route `"Готово"` to `Route.none` (Home). | `device-shell/ui/screens/setup.slint` |
| **12** | **Major** | **Add recovery prompts/buttons to `FaceState.confused` and cancel support to `FaceState.thinking`.** Give Olena a brief helpful prompt + `"Try again"` voice button on `confused` and a cancel button during `thinking`. | `device-shell/ui/screens/face-screen.slint` |
| **13** | **Major** | **Enforce Rail `>= 15px` type and `>= 44–56px` targets, expand `music-ctx`, and prevent status-bar clipping (`dark-rail.png`).** Bump `10px`/`11px` captions to `13–15px`, keep `Quiet` and `Mic` accessible alongside music shortcuts (or move Queue/Lyrics onto Music screens), and fade `StatusBar` when the rail opens. | `device-shell/ui/widgets/rail/rail.slint`, `device-shell/ui/app-window.slint` |
| **14** | **Minor** | **Hide or dim the persistent white rail handle on `NightClockScreen` (`dark-night-clock.png`) and bind live alarm time.** Suppress the `0.35` white bar at `x=791` when `Shell.route == Route.night-clock` (keep touch strip active), bind alarm `"07:00"` to alarm state, and add a `"Screen off in darkness"` toggle in `SettingsDisplayPane`. | `device-shell/ui/widgets/rail/rail.slint`, `device-shell/ui/screens/night-clock.slint`, `device-shell/ui/widgets/settings/panes.slint` |
| **15** | **Minor** | **Clean up navigation consistency, closing-tap guard, and install-spinner overlap (`236`, `243`).** Add a consistent `<` back button across pushed screens that lack one (`Controls`, `Timers`, `Music`, `NowPlaying`, `Queue`, `Store`, `Settings`), block `AppWindow.tapped` while `nav.closing()`, and fade out the install spinner faster before showing `"Відкрити"`. | `device-shell/ui/app-window.slint`, `device-shell/ui/widgets/apps/controls.slint`, `device-shell/ui/screens/{music,now-playing,queue,timers,controls,store}.slint`, `device-shell/ui/widgets/settings/shell.slint` |
