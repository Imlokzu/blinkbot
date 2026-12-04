Building and running the release tests with `walk.rs` and `i-slint-backend-testing` now. I'll wait for the build and test run to finish before launching `--walk`.
Rebuilding and running the release tests with a 16 MiB stack for the Slint component tree in the headless tests. Waiting for the build and test run to finish.
Updated `walk.rs` to initialize `i_slint_backend_testing::init_no_event_loop()` on each test thread and sped up the mock-time loop. Waiting for `cargo test --release && cargo build --release` to complete.
Running `device-shell --walk /Volumes/Builds/claude-bot/shell/walk`. Waiting for the walkthrough to complete.
The sandboxed GUI process hung on macOS WindowServer/XPC initialization, so I restarted `--walk` outside the sandbox. Waiting for the walkthrough to finish.
Fixed `WalkHandle` to keep the `Runner` alive and flush `walk.log` after every step. Rebuilding and running the release test suite now.
All 41 release tests passed (`41 passed; 0 failed`). Running `device-shell --walk /Volumes/Builds/claude-bot/shell/walk` now and waiting for it to finish.
### Files changed / added
- [device-shell/Cargo.toml](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/Cargo.toml) — added `i-slint-backend-testing = "=1.19.1"` under `[dev-dependencies]`.
- [device-shell/Cargo.lock](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/Cargo.lock) — updated lockfile for `i-slint-backend-testing`.
- [device-shell/src/main.rs](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/src/main.rs) — added `mod walk;`, `--walk <out-dir>` argument extraction before `app::Options::parse`, and `walk::start(...)`.
- [device-shell/src/walk.rs](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/src/walk.rs) — implemented `walk` mode (synthetic `ui.invoke_pointer` tap/swipe sequences timed with `slint::Timer`, PNG snapshots, and `walk.log`) plus headless `#[cfg(test)]` tests using `i_slint_backend_testing::init_no_event_loop()` on a 16 MiB stack thread.
- [REPORT.md](file:///Volumes/Builds/claude-bot/shell/walk/REPORT.md) & [walk.log](file:///Volumes/Builds/claude-bot/shell/walk/walk.log) — walkthrough output in `/Volumes/Builds/claude-bot/shell/walk/`.

### Test result
```
test result: ok. 41 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 57.91s
```

### Steps walked
- **341 steps** (`001`–`341`, 341 PNGs and 341 lines in `walk.log`), covering Home ↔ Face swipes, all 4 Home widgets, and all 39 pushed routes in `ui/routes.slint` with left-edge swipe back.

### Bugs found (see [REPORT.md](file:///Volumes/Builds/claude-bot/shell/walk/REPORT.md) for full details & fixes)
1. **Settings left-rail selection persists after back** (`340-settings_wifi-open.png`, [ui/widgets/settings/shell.slint#L27-L28](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/widgets/settings/shell.slint#L27-L28)): switching to Sound in `SettingsWifi`, swiping back, and reopening `SettingsWifi` opens on Sound instead of Wi-Fi.
2. **App launcher Pages 1 & 2 icons are unclickable** (`230-apps-tap_page1_icon0.png`, [ui/screens/apps.slint#L404-L414](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/screens/apps.slint#L404-L414)): `tapped()` guards icon hits with `root.active-page == 0`.
3. **Shopping list voice-add increments counter (`3 з 8`) with no 8th row** (`250-shopping_list-tap_voice_add.png`, [ui/screens/shopping-list.slint#L142](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/screens/shopping-list.slint#L142), [ui/screens/shopping-list.slint#L196-L234](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/screens/shopping-list.slint#L196-L234)): `extra-visible` updates `total-count` to 8, but only 7 `ShoppingRow`s exist.
4. **Offline "Try again" overlapping double spinner** (`270-offline-tap_retry.png`, [ui/screens/offline.slint#L133-L172](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/screens/offline.slint#L133-L172)): `AppsSolidButton` draws a static 72% ring underneath `OfflineScreen`'s rotating `Path` arc.
5. **Music mix cards overlapped by MiniPlayer** (`004-music-tap_music_widget.png`, [ui/screens/music.slint#L191-L247](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/screens/music.slint#L191-L247)): mix cards (`y: 340..468`) sit under `MiniPlayer` (`y: 404..464`), which steals taps below `y = 404`.
6. **VideoSettings subtitle label out of sync with bar CC toggle** (`182-video_settings-open.png`, [ui/screens/video-settings.slint#L138-L142](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/screens/video-settings.slint#L138-L142), [ui/screens/video-player.slint#L383-L385](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/screens/video-player.slint#L383-L385)): toggling CC off in the player bar does not update `subtitle-idx`.
7. **VideoHome card taps ignore active chip** ([ui/screens/video-home.slint#L236-L241](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/screens/video-home.slint#L236-L241)): tapping Row 1 cards when `active-chip != 0` passes hardcoded chip-0 video metadata.
8. **VideoSubscriptions channel selection doesn't filter videos** (`131-video_subscriptions-tap_channel_0.png`, [ui/screens/video-subscriptions.slint#L161-L193](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/screens/video-subscriptions.slint#L161-L193)).
9. **Dead / unwired buttons across screens**:
   - `WeatherScreen` stub ([ui/screens/weather.slint#L8-L15](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/screens/weather.slint#L8-L15), `020-weather-tap_weather_widget.png`).
   - `MusicScreen` `yt-btn`, `search-btn`, and `MiniPlayer` body ([ui/screens/music.slint#L231-L243](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/screens/music.slint#L231-L243)).
   - `TimersScreen` secondary rows `row-0` / `row-1` ([ui/screens/timers.slint#L358-L362](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/screens/timers.slint#L358-L362)).
   - `DayScreen` chips & agenda rows ([ui/screens/day.slint#L311-L319](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/screens/day.slint#L311-L319)).
   - `MusicSearchScreen` search pill body / mic ([ui/screens/music-search.slint#L342-L346](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/screens/music-search.slint#L342-L346)).
   - `VideoHomeScreen` search pill, avatar, cards ([ui/screens/video-home.slint#L190-L251](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/screens/video-home.slint#L190-L251)).
   - `VideoSearchScreen` search pill & rows ([ui/screens/video-search.slint#L203-L223](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/screens/video-search.slint#L203-L223)).
   - `VideoChannelScreen` Tab 1 Playlists & Tab 0 upload navigation ([ui/screens/video-channel.slint#L355-L357](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/screens/video-channel.slint#L355-L357)).
   - `VideoShortsScreen` `comment-btn` & `share-btn` ([ui/screens/video-shorts.slint#L271-L275](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/screens/video-shorts.slint#L271-L275)).
   - `VideoLibraryScreen` playlists & continue watching navigation ([ui/screens/video-library.slint#L188-L194](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/screens/video-library.slint#L188-L194)).
   - `VideoPlayerScreen` & `VideoSettingsScreen` `VideoPlayerBar` sliders/volume icons ([ui/screens/video-player.slint#L373-L389](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/screens/video-player.slint#L373-L389), [ui/screens/video-settings.slint#L417-L432](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/screens/video-settings.slint#L417-L432)).
   - `VideoWatchScreen` `sum-btn` & thumb/Up Next navigation ([ui/screens/video-watch.slint#L296-L322](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/screens/video-watch.slint#L296-L322)).
   - `VideoCommentsScreen` `voice-btn` & Reply ([ui/screens/video-comments.slint#L283-L291](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/screens/video-comments.slint#L283-L291)).
   - `VideoSummaryScreen` `watch-btn` navigation ([ui/screens/video-summary.slint#L205-L215](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/screens/video-summary.slint#L205-L215)).
   - `AppsScreen` `store-btn` ([ui/screens/apps.slint#L393-L395](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/screens/apps.slint#L393-L395)).
   - `StoreScreen` `btn-0`, `btn-1`, `mic-btn`, and post-install `"Відкрити"` state (`state == 2`) ([ui/screens/store.slint#L372-L399](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/screens/store.slint#L372-L399)).
   - `AppDetailScreen` post-install `"Відкрити"` state (`install-state == 2`) ([ui/screens/app-detail.slint#L234-L241](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/screens/app-detail.slint#L234-L241)).
   - `OfflineScreen` `wifi-btn` ([ui/screens/offline.slint#L192-L195](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/screens/offline.slint#L192-L195)).
   - `SettingsPrivacyPane` `row-mem` & `SettingsAboutPane` `row-net` ([ui/widgets/settings/panes.slint#L566-L567](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/widgets/settings/panes.slint#L566-L567), [ui/widgets/settings/panes.slint#L922-L923](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/widgets/settings/panes.slint#L922-L923)).
10. **Clipped / sliced text & count mismatch**:
    - `DayScreen` `"Подзвонити ма"` clipped mid-word (`048-day-open.png`, [ui/screens/day.slint#L57-L63](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/screens/day.slint#L57-L63)).
    - `VideoChannelScreen` 3rd line sliced horizontally (`139-video_channel-open.png`, [ui/screens/video-channel.slint#L233-L251](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/screens/video-channel.slint#L233-L251)).
    - `VideoCommentsScreen` left video title 3rd line sliced (`207-video_comments-open.png`, [ui/screens/video-comments.slint#L59-L77](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/screens/video-comments.slint#L59-L77)).
    - `VideoWatchScreen` Up Next 3rd-line ascender fragments peeking (`195-video_watch-open.png`, [ui/screens/video-watch.slint#L262-L280](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/screens/video-watch.slint#L262-L280)).
    - `StoreScreen` popular app titles have no `width`/`elide` (`239-store-get_radio.png`, [ui/screens/store.slint#L231-L238](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/screens/store.slint#L231-L238)).
    - `SettingsAboutPane` update status elided to `"Оновлень немає · перевірено щой..."` (`326-settings_about-tap_check_update.png`, [ui/widgets/settings/panes.slint#L881-L887](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/widgets/settings/panes.slint#L881-L887)).
    - `AlbumScreen` subtitle says `"9 треків"` for 7 tracks (`064-album-open.png`, [ui/screens/album.slint#L96](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/screens/album.slint#L96)).
11. **Untranslated / hardcoded sample strings**:
    - `HomeScreen` `"Lviv"` (`001-home-initial.png`, [ui/screens/home.slint#L12](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/screens/home.slint#L12)).
    - `VideoCommentsScreen` description & comment #1 `"Marta"` (`207-video_comments-open.png`, [ui/screens/video-comments.slint#L111](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/screens/video-comments.slint#L111), [ui/screens/video-comments.slint#L163-L165](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/screens/video-comments.slint#L163-L165)).
    - `MusicScreen` `"Focus"` (`004-music-tap_music_widget.png`, [ui/screens/music.slint#L127](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/screens/music.slint#L127)).
    - `VideoShortsScreen` `"SHORTS"` in `.po` (`149-video_shorts-open.png`, [ui/screens/video-shorts.slint#L52](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/screens/video-shorts.slint#L52)).
    - Hardcoded clock/date on `ControlsScreen` (`"14:32"`), `DayScreen` (`"Четвер, 4 грудня"`), and `NightClockScreen` (`"02:47"`, `"П’ятниця, 5 грудня"`).
12. **Slint compiler drop-shadow warnings** ([ui/widgets/music/art.slint#L37](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/widgets/music/art.slint#L37), [ui/face.slint#L267](file:///Users/hhh/projects/maintained/claude%20bot/device-shell/ui/face.slint#L267)): `drop-shadow-*` on `Rectangle`s without `background` or `border` is ignored.

