# `device-shell` Automated UI Walkthrough Report

- **Walk output:** `/Volumes/Builds/claude-bot/shell/walk/` (`341` steps, `341` PNGs, `walk.log`)
- **Mode tested:** default (`--lang uk --mode dark`), plus Light theme toggle check (`settings_display`)
- **Automated `walk.log` checks:** all `39` pushed routes in `ui/routes.slint` opened cleanly, responded to taps without panics, and returned home via left-edge swipe (`push_x = 800.0`, `Shell.route = Route.none`); Home ↔ Face swipe and all 4 Home widgets worked.

---

## 1. Functional & Navigation Bugs

### 1.1 Settings left-rail state persists across close/reopen (`wrong state after back`)
- **Screenshots:** `338-settings_wifi-rail_switch_sound.png`, `339-home-edge_back.png`, `340-settings_wifi-open.png`
- **Source:** `device-shell/ui/widgets/settings/shell.slint:27-28`, `device-shell/ui/widgets/settings/shell.slint:262`
- **Problem:** Opening `Route.settings_wifi` (`initial-section: 0`), tapping `"Звук"` on the left rail (`selected-section = 1`), swiping back to Home, and re-opening `Route.settings_wifi` displays the `"Звук"` (Sound) pane instead of `"Wi-Fi"` because `selected-section` is never reset when the screen closes.
- **Suggested fix:** Reset `selected-section = -1` whenever `SettingsShell` becomes hidden (`changed visible => { if !self.visible { root.selected-section = -1; } }`, or bind reset when `Shell.route == Route.none`).

### 1.2 App launcher Pages 1 and 2 icons are unclickable (`dead elements`)
- **Screenshots:** `229-apps-tap_dot_1.png`, `230-apps-tap_page1_icon0.png` (pixel diff: `0 px`)
- **Source:** `device-shell/ui/screens/apps.slint:163-226`, `device-shell/ui/screens/apps.slint:404-414`
- **Problem:** Tapping paging dots switches `active-page` to `1` or `2` and slides in those app grids, but `tapped()` guards icon hit-testing with `else if root.active-page == 0 && ...`. Every icon on Page 1 and Page 2 ignores taps.
- **Suggested fix:** Dispatch taps for `root.active-page == 1` (4 items) and `root.active-page == 2` (2 items) to `open-app(...)` using the same grid geometry.

### 1.3 Shopping list voice-add increments counter to `3 з 8` without adding an 8th row (`broken feature`)
- **Screenshots:** `247-shopping_list-open.png`, `250-shopping_list-tap_voice_add.png`
- **Source:** `device-shell/ui/screens/shopping-list.slint:139-142`, `device-shell/ui/screens/shopping-list.slint:196-234`, `device-shell/ui/screens/shopping-list.slint:309-333`
- **Problem:** After tapping `"Додати голосом"`, `voice-timer` sets `root.extra-visible = true`, which updates the header to `"3 з 8 куплено"` and turns on `r6.show-divider`, yet no 8th `ShoppingRow` exists in `list-card`, `toggle-row` only handles indices `0..6`, and `332px` clip height only fits 7 rows (`7 * 48px = 336px`).
- **Suggested fix:** Add the `r7` `ShoppingRow` (e.g. `@tr("shopping-list" => "Tomatoes")`) bound to `root.extra-done` and `visible: root.extra-visible`, reduce row height slightly (e.g. `42px`) or add scroll offset so all 8 rows fit inside `332px`, and handle index `7` in `toggle-row` / `tapped`.

### 1.4 Overlapping double loading spinner on Offline "Try again" button (`animation glitch`)
- **Screenshot:** `270-offline-tap_retry.png`
- **Source:** `device-shell/ui/screens/offline.slint:133-172`
- **Problem:** `retry-btn` (`AppsSolidButton`) already renders a 24×24 progress ring when `loading: root.probing` (`progress: 0.72`), and `OfflineScreen` renders a second rotating `Path` directly on top of it (`lines 147-172`), producing two mismatched overlapping rings.
- **Suggested fix:** Remove the extra overlay `Path` in `offline.slint` (or pass `loading: false` to `AppsSolidButton` when rendering the custom rotating spinner, hiding only the label while probing).

### 1.5 Music mix cards overlapped by MiniPlayer (`overlapping elements / stolen taps`)
- **Screenshots:** `004-music-tap_music_widget.png`, `012-music-tap_mix_0.png`
- **Source:** `device-shell/ui/screens/music.slint:191-228`, `device-shell/ui/screens/music.slint:231-247`
- **Problem:** The `"МІКСИ ДЛЯ ТЕБЕ"` row (`y: 340px`, height `128px`, extending to `y: 468px`) sits underneath `MiniPlayer` (`y: 404px`, height `60px`). `MiniPlayer` covers the bottom half of all 5 mix cards and intercepts taps in `y: 404..464`.
- **Suggested fix:** Either reduce the vertical spacing/heights of the `"CONTINUE"` and `"MIXES FOR YOU"` rows so mix cards end above `y: 396px`, or clip the mix viewport above `MiniPlayer` and make the row scrollable.

### 1.6 `VideoSettings` subtitles subtitle out of sync with `VideoPlayerBar` CC toggle (`wrong state`)
- **Screenshot:** `182-video_settings-open.png`
- **Source:** `device-shell/ui/screens/video-player.slint:383-385`, `device-shell/ui/screens/video-settings.slint:138-142`, `device-shell/ui/screens/video-settings.slint:424-425`
- **Problem:** Tapping the CC icon in `VideoPlayerBar` toggles `VideoState.captions-on` without updating `VideoState.subtitle-idx`. Opening `VideoSettings` while CC is off still displays `"Українська, автопереклад"` (`subtitle-idx == 0`) while the bottom bar shows CC disabled.
- **Suggested fix:** When `VideoState.captions-on` is toggled off, either show `@tr("video-settings" => "Off")` in the settings row (`!VideoState.captions-on ? @tr(...) : ...`) or update `subtitle-idx` when toggling CC from the bar.

### 1.7 `VideoHomeScreen` card taps ignore active category chip (`wrong data`)
- **Screenshots:** `104-video_home-tap_chip_1.png` .. `108-video_home-tap_chip_5.png`
- **Source:** `device-shell/ui/screens/video-home.slint:59-131`, `device-shell/ui/screens/video-home.slint:236-241`
- **Problem:** Switching `active-chip` (1..5) changes the displayed thumbnails/titles/channels on Row 1, but `tapped()` at lines 238 and 240 still calls `flash-card(...)` with hardcoded chip-0 video metadata (`"gwOrbr8KWDs"` / `"t5-NlTpmOhw"`).
- **Suggested fix:** Read the active chip's `vid`, `title`, channel, and duration from a shared structure/helper rather than hardcoding chip-0 values in `tapped()`.

### 1.8 `VideoSubscriptionsScreen` channel filter does not filter videos (`dead/incomplete filter`)
- **Screenshots:** `131-video_subscriptions-tap_channel_0.png` .. `133-video_subscriptions-tap_channel_5.png`
- **Source:** `device-shell/ui/screens/video-subscriptions.slint:161-193`
- **Problem:** Tapping a subscribed channel avatar highlights that avatar and dims others (`selected-channel`), and clears its unread dot, but the `"НОВЕ СЬОГОДНІ"` cards remain identical regardless of which channel is selected.
- **Suggested fix:** Filter or dim non-matching cards (or swap card data) based on `root.selected-channel`.

---

## 2. Dead Buttons & Unwired Navigation (`dead buttons`)

Many screens implement `public function tapped` with only a 90 ms `.pulse()` visual flash or update `MusicState`/`VideoState` without navigating to the corresponding registered `Route` (or have no handler at all):

| Screen | Screenshot | `.slint` file & line | Dead element / missing action |
|---|---|---|---|
| `WeatherScreen` | `020-weather-tap_weather_widget.png`, `021-weather-tap_center.png` | `ui/screens/weather.slint:8-15` | Stub `PlaceholderScreen` with empty `tapped()` |
| `MusicScreen` | `005-music-tap_yt_music_btn.png`, `006-music-tap_search_btn.png`, `004-music-tap_music_widget.png` | `ui/screens/music.slint:231-243` | `yt-btn` and `search-btn` only `.pulse()` (do not open `Route.music_search`); tapping MiniPlayer left area (`x: 40..632`) does nothing (does not open `Route.now_playing`) |
| `TimersScreen` | `028-timers-tap_row_0.png`, `029-timers-tap_row_1.png` | `ui/screens/timers.slint:358-362` | Tapping `row-0` ("Пральна машина") or `row-1` ("Чай") only flashes `flash-btn` for 90 ms without switching the active timer |
| `DayScreen` | `049-day-tap_chip_now.png` .. `051-day-tap_agenda_row0.png` | `ui/screens/day.slint:311-319` | `chip-now` / `chip-rain` only flash `flash-chip` for 90 ms; `AgendaRow`s have no tap handler |
| `MusicSearchScreen` | `088-music_search-tap_mic.png` | `ui/screens/music-search.slint:342-346` | Search pill body (`x: 40..700`) has no handler; `mic` only squashes for 90 ms |
| `VideoHomeScreen` | `101-video_home-tap_search_pill.png`, `110-video_home-tap_card_0.png` | `ui/screens/video-home.slint:190-195`, `212-251` | `search-pill` only pulses (does not open `Route.video_search`); avatar (`x: 712..760`) has no handler; `VideoCard` taps don't open `Route.video_watch` / `video_player` |
| `VideoSearchScreen` | `118-video_search-tap_search_pill.png` | `ui/screens/video-search.slint:203-223` | `search-pill` only pulses; rows don't navigate to `Route.video_watch` |
| `VideoChannelScreen` | `141-video_channel-tap_upload_0.png`, `143-video_channel-tap_tab_playlists.png` | `ui/screens/video-channel.slint:355-357` | Playlist cards on Tab 1 (`active-tab == 1`) have no tap handler; upload cards don't navigate |
| `VideoShortsScreen` | `152-video_shorts-tap_comments.png`, `153-video_shorts-tap_share.png` | `ui/screens/video-shorts.slint:271-275` | `comment-btn` and `share-btn` only call `.pulse()` |
| `VideoLibraryScreen` | `159-video_library-tap_continue_0.png` .. `165-video_library-tap_playlist_2.png` | `ui/screens/video-library.slint:188-194` | `tap-playlist` only flashes 90 ms; `tap-continue` doesn't navigate |
| `VideoPlayerScreen` | `167-video_player-open.png` | `ui/screens/video-player.slint:373-389` | Volume icon (`x: 556`) and settings sliders icon (`x: 718`) in `VideoPlayerBar` have no tap handler (sliders icon doesn't open `Route.video_settings`) |
| `VideoSettingsScreen` | `182-video_settings-open.png` | `ui/screens/video-settings.slint:417-432` | Next button (`x: 30..86`) and sliders icon (`x: 718`) in `VideoPlayerBar` have no handler; tapping outside sheet when `sub-page == 0` does nothing |
| `VideoWatchScreen` | `199-video_watch-tap_summarize.png`, `205-video_watch-tap_play_thumb.png` | `ui/screens/video-watch.slint:296-322` | `sum-btn` ("Переказати") only pulses (does not open `Route.video_summary`); play thumb / Up Next rows don't navigate to `Route.video_player` |
| `VideoCommentsScreen` | `213-video_comments-tap_voice_reply.png` | `ui/screens/video-comments.slint:283-291` | `voice-btn` ("Прокоментувати голосом") only pulses; `"Відповісти"` text has no separate action |
| `VideoSummaryScreen` | `221-video_summary-tap_watch_video.png` | `ui/screens/video-summary.slint:205-215` | `watch-btn` ("Дивитися відео") doesn't navigate to `Route.video_player` |
| `AppsScreen` | `224-apps-tap_store_btn.png` | `ui/screens/apps.slint:393-395` | `store-btn` ("Магазин") only pulses (does not open `Route.store`) |
| `StoreScreen` | `235-store-tap_mic.png`, `237-store-tap_open_0.png`, `238-store-tap_open_1.png`, `239-store-get_radio.png` | `ui/screens/store.slint:372-399` | `mic-btn` only flashes; search pill body has no handler; `btn-0` & `btn-1` ("Відкрити") only pulse; `featured-btn`, `btn-2`, `btn-3` do nothing once `state == 2` ("Відкрити") |
| `AppDetailScreen` | `243-app_detail-tap_install.png` | `ui/screens/app-detail.slint:234-241` | Once `install-state == 2` ("Відкрити"), tapping `install-btn` does nothing |
| `OfflineScreen` | `271-offline-tap_wifi_settings.png` | `ui/screens/offline.slint:192-195` | `wifi-btn` ("Налаштування Wi-Fi") only pulses (does not open `Route.settings_wifi`) |
| `SettingsPrivacyPane` | `306-settings_privacy-tap_memory.png` | `ui/widgets/settings/panes.slint:566-567` | `row-mem` ("Що я пам'ятаю") only pulses |
| `SettingsAboutPane` | `327-settings_about-tap_network.png` | `ui/widgets/settings/panes.slint:922-923` | `row-net` ("Мережа") only pulses |

- **Suggested fix:** Add a `navigate(Route)` callback on screens (and `Router`) for buttons that map to existing routes (`Music` -> `NowPlaying` / `MusicSearch`, `VideoHome` -> `VideoSearch` / `VideoWatch`, `VideoPlayer` -> `VideoSettings`, `VideoWatch` -> `VideoSummary` / `VideoPlayer`, `Apps` -> `Store`, `Offline` -> `SettingsWifi`, etc.) and handle `state == 2` ("Open") in `StoreScreen` / `AppDetailScreen`.

---

## 3. Clipped & Overlapping Text

### 3.1 `DayScreen` agenda title clipped mid-word (`"Подзвонити ма"`)
- **Screenshot:** `048-day-open.png`
- **Source:** `device-shell/ui/screens/day.slint:57-63` (`AgendaRow` title `width: 140px`)
- **Problem:** `"Подзвонити мамі"` (`@tr("day" => "Call Mom")`) exceeds `140px` at 19 px SemiBold and is clipped without ellipsis to `"Подзвонити ма"`.
- **Suggested fix:** Increase `width` from `140px` to `200px` (matching `place` at line 66 which is `196px`, since `"in 20 min"` badge is only on the first row `is-next`) and add `overflow: elide`.

### 3.2 `VideoChannelScreen` 3rd line of video titles sliced in half
- **Screenshot:** `139-video_channel-open.png`
- **Source:** `device-shell/ui/screens/video-channel.slint:233-251` (`height: 42px; clip: true`)
- **Problem:** Long 3-line video titles (`"How nuclear fusion works (3) - magnetic confinement, tokamaks, stellarators"`) wrap onto a 3rd line right inside the `42px` clipped box, slicing the tops of the 3rd line's letters along the bottom edge.
- **Suggested fix:** Increase the clipped container height to `46px` or `48px` (or truncate/elide to 2 lines cleanly).

### 3.3 `VideoCommentsScreen` left video title 3rd line sliced
- **Screenshot:** `207-video_comments-open.png`
- **Source:** `device-shell/ui/screens/video-comments.slint:59-77` (`height: 44px; clip: true`)
- **Problem:** The 3rd wrapped line (`"stellarators"`) has its ascenders sliced along the bottom of the `44px` clip box.
- **Suggested fix:** Increase container height to `48px` or shorten/elide the title to 2 lines.

### 3.4 `VideoWatchScreen` Up Next titles show 1–2 px sliced ascenders of line 3
- **Screenshot:** `195-video_watch-open.png`
- **Source:** `device-shell/ui/screens/video-watch.slint:262-280` (`height: 40px; clip: true`)
- **Problem:** On Up Next rows 0 and 1, the 3rd line starts around `y=38px` inside the `40px` clip box, leaving white pixel fragments peeking above the channel name.
- **Suggested fix:** Tighten the clip box height to `38px` (exact 2 lines at `15px`) or expand to `44px` and move channel `y` from `48px` to `50px`.

### 3.5 `StoreScreen` popular app titles lack `width` / `overflow: elide`
- **Screenshot:** `239-store-get_radio.png`
- **Source:** `device-shell/ui/screens/store.slint:231-238`, `266-273`, `301-308`, `338-345`
- **Problem:** App title `Text` items at `x: 120px` and `x: 488px` have no `width` or `overflow: elide`. `"Список покупок"` comes within ~2 px of `"Відкрити"` (`x: 280px`); any slightly longer app name would overlap the button.
- **Suggested fix:** Set `width: 152px` (col 0) / `152px` (col 1) and `overflow: elide` on each title and subtitle `Text`.

### 3.6 `SettingsAboutPane` update status subtitle clipped (`"Оновлень немає · перевірено щой..."`)
- **Screenshot:** `326-settings_about-tap_check_update.png`
- **Source:** `device-shell/ui/widgets/settings/panes.slint:881-887`, `device-shell/ui/widgets/settings/controls.slint:75-80`
- **Problem:** In `SettingsRowKind.button`, `text-w` reserves space for the right button (`408 - 105 - 22 = 281px`), eliding `"Оновлень немає · перевірено щойно"` to `"Оновлень немає · перевірено щой..."`.
- **Suggested fix:** Shorten the Ukrainian `.po` string (e.g. `"Оновлень немає · щойно"`) or slightly relax `text-w` (`416px - btn-w - lx`).

### 3.7 `AlbumScreen` track count mismatch (`"9 треків"` vs 7 rows)
- **Screenshot:** `064-album-open.png`
- **Source:** `device-shell/ui/screens/album.slint:96`, `device-shell/ui/screens/album.slint:185-193`
- **Problem:** Subtitle displays `"Nils Frahm · 2013 · 9 треків"`, while only 7 tracks are shown.
- **Suggested fix:** Change `"9 tracks"` to `"7 tracks"` (and update `.po`), or add tracks 8 and 9.

---

## 4. Untranslated & Hardcoded Sample Strings (`--lang uk`)

### 4.1 `HomeScreen` location hardcoded `"Lviv"`
- **Screenshot:** `001-home-initial.png`
- **Source:** `device-shell/ui/screens/home.slint:12` (`in property <string> location: "Lviv";`)
- **Problem:** Displays `"Lviv"` in English while the rest of the Home screen is Ukrainian (`"П'ятниця, 4 грудня"`, `"Хмарно"`, `"Паста"`).
- **Suggested fix:** Localize via `@tr("home" => "Lviv")` (or format in `src/clock.rs` / `src/app.rs` using `Lang`).

### 4.2 `VideoCommentsScreen` description and comment #1 hardcoded in English
- **Screenshot:** `207-video_comments-open.png`
- **Source:** `device-shell/ui/screens/video-comments.slint:111`, `device-shell/ui/screens/video-comments.slint:163-165`
- **Problem:** Description (`"A look at the magnetic approach to achieving controlled thermonuclear fusion as a viable energy source."`) and comment #1 (`"M"`, `"Marta"`, `"Can you do one on stellarators next?"`) lack `@tr(...)` and appear in English while comments #0 and #2 are translated to Ukrainian.
- **Suggested fix:** Wrap description and comment #1 fields in `@tr("video-comments" => ...)` and add Ukrainian translations to `device-shell/i18n/uk/LC_MESSAGES/device-shell.po`.

### 4.3 `MusicScreen` `"Focus"` playlist label not wrapped in `@tr(...)`
- **Screenshot:** `004-music-tap_music_widget.png`
- **Source:** `device-shell/ui/screens/music.slint:40`, `device-shell/ui/screens/music.slint:127`
- **Problem:** `"Focus"` is hardcoded without `@tr`, whereas `"Silence"` (`"Тиша"`) and `"Lullabies"` (`"Колискові"`) on adjacent items and `"Focus"` in `apps.slint`/`store.slint` (`"Фокус"`) are translated.
- **Suggested fix:** Wrap `"Focus"` in `@tr("music" => "Focus")` and translate to `"Фокус"`.

### 4.4 `VideoShortsScreen` `"SHORTS"` untranslated in `.po`
- **Screenshot:** `149-video_shorts-open.png`
- **Source:** `device-shell/ui/screens/video-shorts.slint:52`, `device-shell/i18n/uk/LC_MESSAGES/device-shell.po`
- **Problem:** `msgid "SHORTS"` has `msgstr "SHORTS"` instead of Ukrainian.
- **Suggested fix:** Translate if Ukrainian eyebrow copy is desired (e.g. `"КОРОТКІ"` / `"SHORTS"` per brand decision).

### 4.5 Hardcoded clock / date placeholders on secondary screens
- **Screenshots:** `038-controls-open.png`, `048-day-open.png`, `053-night_clock-open.png`
- **Source:** `device-shell/ui/screens/controls.slint:206` (`"14:32"`), `device-shell/ui/screens/day.slint:244` (`"Thursday, 4 December"`), `device-shell/ui/screens/night-clock.slint:48,57,76` (`"02:47"`, `"Friday, 5 December"`, `"07:00"`)
- **Problem:** Clock and date are hardcoded sample literals that disagree with `HomeData` (`17:57`, `П'ятниця, 4 грудня`).
- **Suggested fix:** Bind clock digits and date lines on `ControlsScreen`, `DayScreen`, and `NightClockScreen` to `HomeData`.

---

## 5. Slint Compiler Warnings (Silent Drop-Shadow No-ops)

- **Source:** `device-shell/ui/widgets/music/art.slint:37`, `device-shell/ui/face.slint:267`
- **Problem:** Slint emits repeated build warnings: `Set a 'background' or border to cast a drop shadow; children don't contribute to it`. Because those wrapper `Rectangle`s have no `background`, their `drop-shadow-*` properties do not render.
- **Suggested fix:** Set `background` on the shadow-casting `Rectangle` (matching `border-radius`), or move `drop-shadow-*` onto the inner filled `Rectangle`.
