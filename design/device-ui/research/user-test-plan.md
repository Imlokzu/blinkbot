# User Test Plan — 5" Desk Device («Блінк»)

Usability and reliability test script for evaluating our 5" 800×480 voice-first desk device after the UI build is complete. Derived from competitive failure modes documented in [`station-reviews.md`](./station-reviews.md) and mapped to the screens in [`DESIGN.md`](../DESIGN.md) and [`rail-concept.png`](../rail-concept/rail-concept.png).

## Test Setup & Ground Rules

- **Viewing distance:** Place the device on a real desk/counter/nightstand and test from **0.5–1.5 m** for voice/glance tasks and **arm's length (~0.35–0.5 m)** for touch tasks.
- **No developer coaching:** Hand the tester only the persona brief and task prompt; do not explain gestures (top-down shade, bottom-up app drawer, right-edge rail, left-edge back) unless a task fails and you log a discoverability defect.
- **Pass bar:** A task passes only when **both** the outcome succeeds **and** every "What Good Looks Like" criterion is met without retries, crashes, or lag > 150 ms on local UI transitions.

---

## Persona 1: Alina, 21 — University Student at Her Study Desk

**Context:** Keeps the device beside her laptop in a dorm/shared apartment. Uses it to block distractions, convert engineering units, watch/summarize technical YouTube lectures, and glance at Telegram messages without unlocking her phone.

### Tasks

1. **Start a silent study session via the right-edge rail**
   - *Action:* From any screen, swipe open the right-edge rail, tap **Quiet / Do Not Disturb**, then open the **Focus** app (or set a 25-minute focus timer).
   - *Screens:* `rail-concept` -> `dark-05-controls` / `dark-27-apps` -> `dark-07-timers`.
   - *What "Good" Looks Like:* Rail opens smoothly on the first swipe (no frame drop); Quiet toggle flips immediately to active state; notifications/message banners are suppressed while timers remain visible on Home (`dark-01-home`).

2. **Convert units mid-problem without speaking aloud**
   - *Action:* Open **Converter** (`dark-31-converter`) from the rail or app drawer, switch category to Weight or Length, enter `250`, tap swap, and read the output.
   - *Screens:* `dark-27-apps` -> `dark-31-converter`.
   - *What "Good" Looks Like:* Keypad hits register on the first tap with zero double-entry lag; category chips and swap button respond immediately; numerals are crisp at 0.6 m; swapping preserves or cleanly recalculates values.

3. **Find a long technical video and ask the bot to summarize it**
   - *Action:* Open **Video** (`dark-16-video-home`), search by voice ("Блінк, знайди лекцію про термоядерний синтез"), open a 20+ minute result, and tap **Переказати / Summarize** (`dark-26-video-summary`).
   - *Screens:* `dark-16-video-home` -> `dark-17-video-search` -> `dark-24-video-watch` -> `dark-26-video-summary`.
   - *What "Good" Looks Like:* Spoken search text appears clearly in the pill; while summarizing, the bot face shows the **Thinking** state (`dark-03-thinking`) with a progress label so it never feels hung; the 40-second summary + episode list are legible without squint-scrolling, and tapping **Watch video** jumps straight to `dark-22-video-player`.

4. **Check video playback controls & SponsorBlock skip**
   - *Action:* Play a video (`dark-22-video-player`), open Video Settings (`dark-23-video-settings`), switch speed to `1.25×` or enable Ukrainian captions, and observe a sponsor segment.
   - *Screens:* `dark-22-video-player` -> `dark-23-video-settings`.
   - *What "Good" Looks Like:* Controls sit cleanly on dark discs over video; SponsorBlock dashed markers appear on the scrubber and the skip notice chip appears unobtrusively; tapping **Audio-only** turns the screen dark/off while audio continues uninterrupted.

5. **Ask a multi-turn question without repeating «Блінк»**
   - *Action:* Tap the Bot Face in the rail or say «Блінк, яка завтра погода у Львові?» (`dark-02-listening` -> `dark-04-answer`), then immediately ask a follow-up ("А коли почнеться дощ?") or tap the **Погодинно / Hourly** follow-up chip.
   - *Screens:* `dark-02-listening` -> `dark-03-thinking` -> `dark-04-answer`.
   - *What "Good" Looks Like:* Live transcript updates smoothly while speaking; follow-up listening stays active for ~5–6 s without needing «Блінк» again; spoken text on left + structured hourly forecast card on right stay readable from 1 m away; screen returns to Home after 30 s idle.

6. **Reply to an incoming Telegram message by voice**
   - *Action:* When a message banner (`dark-32-message`) appears over Home, tap **Відповісти / Reply** and dictate a short response ("Буду за 10 хвилин").
   - *Screens:* `dark-32-message` -> `dark-02-listening` -> confirmation.
   - *What "Good" Looks Like:* Banner covers only the top strip without jarring full-screen takeover; single tap enters Listening immediately; bot reads back or shows the exact transcript before/as it sends so errors can be cancelled cleanly.

---

## Persona 2: Taras, 36 — Parent Cooking in a Noisy Kitchen

**Context:** Device sits on the kitchen counter 1 m from the sink and stove. Background noise includes running water, an extractor fan, and kids talking. Hands are frequently wet or flour-dusted.

### Tasks

1. **Set and label multiple concurrent timers over kitchen noise**
   - *Action:* With a kettle/faucet running nearby, say «Блінк, постав таймер на пасту 12 хвилин», then «Блінк, постав таймер на чай 3 хвилини».
   - *Screens:* `dark-02-listening` -> `dark-07-timers` -> `dark-01-home`.
   - *What "Good" Looks Like:* Wake word triggers reliably on the first try over running water; **local intent parser** starts each timer in < 1.5 s without cloud LLM stalling; both named timers ("Паста", "Чай") appear in `dark-07-timers` and the next-up timer pins to the Home widget (`dark-01-home`).

2. **Add +1 minute and pause a timer with wet hands**
   - *Action:* From `dark-07-timers`, tap **+1 хв**, then **Pause**, then **Stop** on a secondary timer.
   - *Screens:* `dark-07-timers`.
   - *What "Good" Looks Like:* Every button (>= 56–88 px) registers accurately on the first wet-finger tap; the countdown ring and remaining time update immediately; pausing does not reset the label or remaining seconds.

3. **Hands-free pause/ducking while music or a recipe video plays**
   - *Action:* While music plays at 65% volume, say «Блінк, додай два кілограми картоплі і помідори до списку покупок».
   - *Screens:* `dark-11-now-playing` -> `dark-02-listening` -> `dark-30-shopping-list` (or brief confirmation).
   - *What "Good" Looks Like:* Music smoothly **ducks** (does not crash or stay permanently muted) as soon as «Блінк» is heard; items appear in `dark-30-shopping-list` (not a commercial store cart!); music smoothly restores to 65% volume right after confirmation.

4. **Check off groceries by touch and add one more by voice**
   - *Action:* Open **Shopping list** (`dark-30-shopping-list`), check off 3 items with a finger, then tap **Додати голосом / Add by voice** on the right panel to add "Молоко".
   - *Screens:* `dark-30-shopping-list`.
   - *What "Good" Looks Like:* Checked items strike through and update the header counter (`3 з 7 куплено`) instantaneously; tapping **Add by voice** starts listening immediately without saying «Блінк»; the new item appears in the list within 2 s.

5. **Silence a ringing timer without touching the screen**
   - *Action:* Let a timer reach `00:00` while standing 1.5 m away, then say «Блінк, стоп» (or tap the big screen stop control).
   - *Screens:* `dark-07-timers` / timer alert overlay.
   - *What "Good" Looks Like:* Alert is loud enough to hear over kitchen noise, cancels within 1 s of "стоп", and does not kill background music permanently or trigger unrelated dialogs.

6. **Adjust volume quickly without diving into Settings**
   - *Action:* Swipe down from the top edge (`dark-05-controls`) and drag the vertical volume slider from 65% down to 30%.
   - *Screens:* `dark-05-controls`.
   - *What "Good" Looks Like:* Swipe-down shade tracks the finger smoothly; tall vertical volume slider responds continuously with zero 1–2 s lag and shows an unmistakable large level indicator.

---

## Persona 3: Halyna, 67 — Older Adult Using It as a Bedside Clock

**Context:** Device sits on a nightstand 0.7 m from the pillow. She takes off her glasses at night, is light-sensitive when sleeping, wants zero surprises at 3 AM, and prefers simple, high-contrast controls.

### Tasks

1. **Read time, weather, and next alarm without glasses**
   - *Action:* Place the tester 1 m away (without reading glasses if applicable, or simulating low-contrast glance) and view Home (`dark-01-home`) and Night Clock (`dark-08-night-clock`).
   - *Screens:* `dark-01-home`, `dark-08-night-clock`.
   - *What "Good" Looks Like:* Clock digits (150–176 px) and temperature (`3°`) are effortlessly readable at 1 m; Night Clock shows only dim numerals (~35% white on pure black), closed sleeping eyes (`--`), and the next alarm time (`07:00`) with zero glass blur, zero glow spots, and zero flickering.

2. **Set a morning alarm by voice and verify confirmation**
   - *Action:* Say «Блінк, постав будильник на 7 ранку» and observe the confirmation and Home widget.
   - *Screens:* `dark-02-listening` -> confirmation -> `dark-01-home`.
   - *What "Good" Looks Like:* Device replies briefly and displays a plain-language confirmation ("Завтра 07:00"); next alarm appears clearly on Home / Night Clock (`dark-08-night-clock`); no ambiguity between AM and PM (24-hour format stays locked and never resets to 12h).

3. **Verify zero 3 AM disturbances & true dark sleep**
   - *Action:* Trigger Night Clock (`dark-08-night-clock`) in a darkened room (or test `dark-38-settings-display` night schedule `22:00–07:00`), then simulate a quiet background sync or Wi-Fi reconnect.
   - *Screens:* `dark-08-night-clock`, `dark-38-settings-display`.
   - *What "Good" Looks Like:* Screen brightness drops smoothly to minimum (or turns completely off if configured); background tasks, notifications, or Wi-Fi reconnects **never** flash the screen bright or wake the room with a chime.

4. **Snooze and then dismiss a ringing alarm while half-asleep**
   - *Action:* Trigger the alarm (`dark-06-alarm`). First tap **Ще 10 хвилин / Snooze**; when it rings again, use **Проведи, щоб вимкнути / Swipe to stop**.
   - *Screens:* `dark-06-alarm`.
   - *What "Good" Looks Like:* Snooze button is huge and impossible to miss; **Swipe to stop** requires an intentional drag (cannot be triggered by an accidental sleepy tap, yet completes smoothly in one drag); friendly morning weather line ("Доброго ранку. Надворі +1°, хмарно") is readable immediately.

5. **Check morning briefing ("The Day")**
   - *Action:* After dismissing the alarm or saying «Блінк, що у мене сьогодні?», read `dark-09-day`.
   - *Screens:* `dark-09-day`.
   - *What "Good" Looks Like:* Left column gives a calm, concise summary + weather pills; right timeline clearly highlights the next upcoming event (`за 20 хв`); text >= 15–20 px is comfortable to read from the pillow.

6. **Mute microphones without breaking morning alarm volume**
   - *Action:* Mute the mic (hardware switch or rail/Privacy screen `dark-40-settings-privacy`), verify the bot face shows **Mic muted** (`dark-35-face-states`), and let a test alarm ring.
   - *Screens:* `rail-concept` -> `dark-40-settings-privacy` -> `dark-35-face-states` -> `dark-06-alarm`.
   - *What "Good" Looks Like:* Muted state is unmistakable on both the bot face and rail; alarm rings at the full configured **Alarm volume** (`dark-37-settings-sound`)—completely isolated from media mute or mic mute.

---

## Persona 4: Maksym, 29 — Music Lover & Desk Audio Listener

**Context:** Keeps the device on his desk next to his monitor for all-day music (YT Music / local cache). Cares deeply about instant transport controls, queue/lyrics access, zero playback drop-offs, and not having recommendations shoved in his face ahead of his own music.

### Tasks

1. **Resume personal mixes in two taps from Home**
   - *Action:* Tap the Now Playing glass widget on `dark-01-home` (or open Music from the rail/drawer -> `dark-10-music-home`) and start a playlist from "Continue" / "Mixes".
   - *Screens:* `dark-01-home` -> `dark-10-music-home` -> `dark-11-now-playing`.
   - *What "Good" Looks Like:* "Continue" row is at the very top (never buried under forced promos); tapping play on the Home widget starts playback immediately without opening extra screens; mini-player persists cleanly across Music screens.

2. **Control playback by touch and verify visual feedback**
   - *Action:* On `dark-11-now-playing`, pause, scrub the timeline to `3:12`, skip forward, and adjust volume on the bottom slider.
   - *Screens:* `dark-11-now-playing`.
   - *What "Good" Looks Like:* Scrubber tracks the finger without jitter; pause/skip/volume changes take effect within 100 ms with large, unmistakable visual feedback; audio does not pop, clip, or go silent after previous video playback.

3. **Switch to Queue and Synced Lyrics using the right-edge rail**
   - *Action:* While on `dark-11-now-playing`, swipe open the right-edge rail (`rail-concept`) and tap the contextual **Черга / Queue** button (`dark-13-queue`), then open the rail again and tap **Текст / Lyrics** (`dark-14-lyrics`).
   - *Screens:* `rail-concept` -> `dark-13-queue` -> `dark-14-lyrics`.
   - *What "Good" Looks Like:* Contextual rail swaps its 2 bottom action buttons to Queue and Lyrics automatically; active track in Queue is pinned cleanly; current lyric line in `dark-14-lyrics` is large, bright, and stays synced within 0.3 s of vocals while surrounding lines fade smoothly.

4. **Voice search for a specific album while music is playing**
   - *Action:* Say «Блінк, увімкни альбом Spaces Нілса Фрама» (or use `dark-15-music-search`), then inspect the Album view (`dark-12-album`).
   - *Screens:* `dark-02-listening` -> `dark-15-music-search` -> `dark-12-album`.
   - *What "Good" Looks Like:* Mics detect «Блінк» accurately even with music playing at 70% volume; best match appears as a clear card beside track matches; `dark-12-album` highlights the currently playing track with an equalizer glyph.

5. **Play cached/local music when Wi-Fi disconnects**
   - *Action:* Disconnect router/Wi-Fi while music or Home is open, inspect `dark-33-offline`, and play cached music.
   - *Screens:* `dark-33-offline` -> `dark-10-music-home` / `dark-11-now-playing`.
   - *What "Good" Looks Like:* `dark-33-offline` states plainly what stopped working and lists **Clock, Alarms, Timers, and Cached Music** as still active; tapping or playing cached music works offline without throwing an infinite spinner.

---

## Persona 5: Olena, 33 — Privacy-Conscious Remote Engineer

**Context:** Skeptical of smart displays after seeing ads on Echo Show and confusing data policies on Google/Apple hubs. Evaluates first-run onboarding, permission transparency, memory inspection, and local fallback before trusting the device in her home office.

### Tasks

1. **First-time Wi-Fi & phone pairing without typing on a 5" keyboard**
   - *Action:* Boot into Setup (`dark-34-setup`), scan the white-card QR code with a phone (or open `blink.local`), and connect to Wi-Fi.
   - *Screens:* `dark-34-setup` -> `dark-36-settings-wifi`.
   - *What "Good" Looks Like:* QR card maintains a high-contrast white quiet zone even in dark mode so phone cameras lock onto it in < 2 s; Wi-Fi credentials transfer from the phone without forcing password entry on a cramped 5" on-screen keyboard; setup completes in <= 3 steps.

2. **Audit Privacy status, bot memory, and wipe history**
   - *Action:* Open Settings via the rail/app drawer, navigate to **Приватність / Privacy** (`dark-40-settings-privacy`), inspect **What I remember**, edit/delete a fact, and verify the **Forget everything** flow.
   - *Screens:* `dark-40-settings-privacy` (+ left-rail Settings shell `dark-36`..`dark-43`).
   - *What "Good" Looks Like:* Left settings column stays stationary while switching sections (zero layout jump); Microphone status is the standout solid card at the top ("Listening only after «Блінк». Audio not stored"); Camera is **OFF by default**; stored memory facts are human-readable and editable; "Forget everything" prompts one clear confirmation and actually clears memory & history.

3. **Review Store app permissions before installing**
   - *Action:* Swipe up for **Apps** (`dark-27-apps`), tap **Магазин / Store** (`dark-28-store`), open an app page (`dark-29-app-detail`), read "What the app sees", and install/open it.
   - *Screens:* `dark-27-apps` -> `dark-28-store` -> `dark-29-app-detail`.
   - *What "Good" Looks Like:* App icons are distinct coloured discs (instant visual scan); App Detail translates permissions into plain-language sentences ("Microphone: No — commands go through the bot; Internet: Phone sync only") rather than opaque technical flags; installing is one solid button press with no hidden ads or upsells.

4. **Check Voice settings & switch wake word / offline TTS**
   - *Action:* Open **Голос / Voice** (`dark-39-settings-voice`), switch wake word mode (`«Блінк»` / `«Гей, бот»` / `Button only`), verify offline Piper voice (`Оксана · works offline`), and toggle **Listen after reply**.
   - *Screens:* `dark-39-settings-voice`.
   - *What "Good" Looks Like:* Selecting **Button only** disables passive wake-word listening immediately while keeping tap-to-talk via the Bot Face (`dark-01-home` / `rail-concept`) working; offline Piper voice speaks naturally even when internet is unplugged.

5. **Confirm zero unsolicited ads, promos, or lock-in on Home**
   - *Action:* Leave the device idle on `dark-01-home` for 15 minutes across theme/mode transitions and interact with widgets.
   - *Screens:* `dark-01-home`, `dark-08-night-clock`.
   - *What "Good" Looks Like:* Zero sponsored cards, zero "try asking..." spam banners, zero forced subscription paywalls; the Home screen displays strictly the clock, date, location/status, and the user's four chosen widgets.

6. **Recover gracefully from an un-understood command or network drop mid-query**
   - *Action:* Ask an ambiguous or impossible query, then unplug internet mid-request.
   - *Screens:* `dark-35-face-states` (Confused) -> `dark-33-offline`.
   - *What "Good" Looks Like:* Face shows the unmistakable asymmetric **Confused** eyes (`dark-35-face-states`) with a brief helpful prompt instead of hallucinating success ("Timer set" when none was set); network drop cleanly surfaces `dark-33-offline` with a **Retry** button and Wi-Fi shortcut rather than spinning forever.

---

## Test Scoring Sheet (Per Session)

Log each task with:
- **Result:** `Pass` / `Pass with friction` / `Fail`
- **Latency:** Voice wake-to-listening (< 300 ms target), local intent execution (< 1.5 s target), touch transition (< 150 ms target)
- **Failure class:** `Missed wake word` · `Touch target miss` · `UI lag/stutter` · `Illegible at distance` · `Broken recovery/offline` · `Unexpected speech/noise`
