//! In-process libmpv playback with a portable software render surface.
//! Never spawns mpv, and never permits a window-creating video output.
use std::ffi::{CStr, CString, c_void};
use std::path::PathBuf;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::frames::{FRAME_INTERVAL, FramePipeline};
use super::mpv_native::{Api, Arguments, EndFile, Property, RenderParam, library_candidates};
use super::types::MpvStatus;
use serde_json::{Value, json};

#[derive(Clone, Debug, PartialEq)]
pub struct MpvSnapshot {
    pub status: MpvStatus,
    pub position_secs: f64,
    pub duration_secs: f64,
    pub paused: bool,
    pub volume: f64,
    pub muted: bool,
    pub speed: f64,
    pub buffered_secs: f64,
    pub eof_reached: bool,
    pub subtitle_text: String,
    pub buffering: bool,
    pub seeking: bool,
    pub error: Option<String>,
}
impl Default for MpvSnapshot {
    fn default() -> Self {
        Self {
            status: MpvStatus::Idle,
            position_secs: 0.0,
            duration_secs: 0.0,
            paused: false,
            volume: 60.0,
            muted: false,
            speed: 1.0,
            buffered_secs: 0.0,
            eof_reached: false,
            error: None,
            subtitle_text: String::new(),
            buffering: false,
            seeking: false,
        }
    }
}

pub fn find_mpv_library() -> Option<PathBuf> {
    Api::load(&library_candidates()).ok().map(|(_, path)| path)
}

struct Core {
    api: Arc<Api>,
    handle: *mut c_void,
}
// SAFETY: libmpv client functions are thread-safe. Only the event thread calls
// wait_event; only the render thread owns/calls the render context. Core's Arc
// keeps the handle/library alive until both threads have stopped.
unsafe impl Send for Core {}
unsafe impl Sync for Core {}
impl Drop for Core {
    fn drop(&mut self) {
        unsafe { (self.api.terminate)(self.handle) };
    }
}
impl Core {
    fn new(api: Arc<Api>) -> Result<Arc<Self>, String> {
        let handle = unsafe { (api.create)() };
        if handle.is_null() {
            return Err("mpv playback: libmpv initialization failed".into());
        }
        let core = Arc::new(Self { api, handle });
        for (name, value) in [
            ("vo", "libmpv"),
            ("force-window", "no"),
            ("terminal", "no"),
            ("config", "no"),
            ("idle", "yes"),
            ("keep-open", "yes"),
            ("ytdl", "no"),
            ("hwdec", "no"),
            ("sub-pos", "80"),
            ("sub-margin-y", "20"),
            ("osd-level", "0"),
            ("volume", "60"),
        ] {
            let name = CString::new(name).unwrap();
            let value = CString::new(value).unwrap();
            core.api
                .check(unsafe { (core.api.option)(handle, name.as_ptr(), value.as_ptr()) })
                .map_err(|e| format!("{e} (option {})", name.to_string_lossy()))?;
        }
        core.api.check(unsafe { (core.api.initialize)(handle) })?;
        Ok(core)
    }
    fn command(&self, value: Value) -> Result<(), String> {
        let mut args = Arguments::default();
        // set_property is an IPC operation, not an mpv input command. Pass a
        // typed node through the native setter so flags/numbers stay typed.
        if value.get(0).and_then(Value::as_str) == Some("set_property") {
            let name = CString::new(value[1].as_str().unwrap_or_default())
                .map_err(|_| "mpv playback: invalid property name".to_owned())?;
            let mut node = args.node(&value[2])?;
            return self
                .api
                .check(unsafe {
                    (self.api.set_property)(
                        self.handle,
                        name.as_ptr(),
                        6,
                        (&mut node as *mut super::mpv_native::Node).cast(),
                    )
                })
                .map_err(|e| format!("{e} (set {})", name.to_string_lossy()));
        }
        let mut node = args.node(&value)?;
        self.api
            .check(unsafe { (self.api.command)(self.handle, &mut node, ptr::null_mut()) })
            .map_err(|e| {
                format!(
                    "{e} (client command {})",
                    value
                        .get(0)
                        .or_else(|| value.get("_name"))
                        .and_then(Value::as_str)
                        .unwrap_or("unknown")
                )
            })
    }
}

struct RenderWake {
    thread: thread::Thread,
    dirty: AtomicBool,
}
unsafe extern "C" fn render_wakeup(data: *mut c_void) {
    // SAFETY: the boxed callback state lives until after render_context_free.
    let wake = unsafe { &*data.cast::<RenderWake>() };
    wake.dirty.store(true, Ordering::Release);
    wake.thread.unpark();
}

struct Player {
    core: Arc<Core>,
    stop: Arc<AtomicBool>,
    video_enabled: Arc<AtomicBool>,
    render_thread: Option<JoinHandle<()>>,
    event_thread: Option<JoinHandle<()>>,
}
impl Player {
    fn start(
        api: Arc<Api>,
        frames: Arc<FramePipeline>,
        snapshot: Arc<Mutex<MpvSnapshot>>,
    ) -> Result<Self, String> {
        let core = Core::new(api)?;
        let stop = Arc::new(AtomicBool::new(false));
        let video_enabled = Arc::new(AtomicBool::new(true));
        let (tx, rx) = mpsc::sync_channel(1);
        let render_thread = {
            let core = core.clone();
            let stop = stop.clone();
            let frames = frames.clone();
            let snapshot = snapshot.clone();
            thread::Builder::new()
                .name("mpv-software-render".into())
                .spawn(move || {
                    // No client API calls on this thread after context creation.
                    let mut context = ptr::null_mut();
                    let mut params = [
                        RenderParam {
                            kind: 1,
                            data: c"sw".as_ptr().cast_mut().cast(),
                        },
                        RenderParam {
                            kind: 0,
                            data: ptr::null_mut(),
                        },
                    ];
                    let result = core
                        .api
                        .check(unsafe {
                            (core.api.render_create)(&mut context, core.handle, params.as_mut_ptr())
                        })
                        .map_err(|e| format!("{e} (software render context)"));
                    if let Err(e) = result {
                        let _ = tx.send(Err(e));
                        return;
                    }
                    let mut wake = Box::new(RenderWake {
                        thread: thread::current(),
                        dirty: AtomicBool::new(true),
                    });
                    unsafe {
                        (core.api.render_callback)(
                            context,
                            Some(render_wakeup),
                            (&mut *wake as *mut RenderWake).cast(),
                        )
                    };
                    let _ = tx.send(Ok(()));
                    let mut scratch: Vec<u32> = Vec::new();
                    let mut last = Instant::now() - FRAME_INTERVAL;
                    let mut last_size = (0, 0);
                    while !stop.load(Ordering::Acquire) {
                        let resized =
                            frames.size() != last_size && frames.ready.load(Ordering::Acquire);
                        if !wake.dirty.swap(false, Ordering::AcqRel) && !resized {
                            thread::park_timeout(Duration::from_millis(100));
                            continue;
                        }
                        let elapsed = last.elapsed();
                        if elapsed < FRAME_INTERVAL {
                            thread::sleep(FRAME_INTERVAL - elapsed);
                        }
                        let flags = unsafe { (core.api.render_update)(context) };
                        if flags & 1 == 0 && !resized {
                            continue;
                        }
                        let Some(mut frame) = frames.acquire() else {
                            continue;
                        };
                        let (w, h) = (frame.pixels.width(), frame.pixels.height());
                        last_size = (w, h);
                        scratch.resize((w * h) as usize, 0);
                        let mut size = [w as i32, h as i32];
                        let mut stride = w as usize * 4;
                        let mut params = [
                            RenderParam {
                                kind: 17,
                                data: size.as_mut_ptr().cast(),
                            },
                            RenderParam {
                                kind: 18,
                                data: c"rgb0".as_ptr().cast_mut().cast(),
                            },
                            RenderParam {
                                kind: 19,
                                data: (&mut stride as *mut usize).cast(),
                            },
                            RenderParam {
                                kind: 20,
                                data: scratch.as_mut_ptr().cast(),
                            },
                            RenderParam {
                                kind: 0,
                                data: ptr::null_mut(),
                            },
                        ];
                        let result = core
                            .api
                            .check(unsafe { (core.api.render)(context, params.as_mut_ptr()) });
                        last = Instant::now();
                        match result {
                            Ok(()) => {
                                FramePipeline::copy_rgb0(&mut frame, &scratch);
                                frames.submit(frame);
                            }
                            Err(e) => {
                                frames.recycle(frame);
                                snapshot.lock().unwrap().error = Some(e);
                                break;
                            }
                        }
                    }
                    unsafe {
                        (core.api.render_callback)(context, None, ptr::null_mut());
                        (core.api.render_free)(context);
                    }
                    // Callback memory remains valid through context destruction.
                    drop(wake);
                })
                .map_err(|e| format!("mpv playback: render thread: {e}"))?
        };
        match rx.recv() {
            Ok(Ok(())) => (),
            result => {
                let _ = render_thread.join();
                return Err(match result {
                    Ok(Err(e)) => e,
                    Err(e) => format!("mpv playback: render startup: {e}"),
                    _ => unreachable!(),
                });
            }
        }
        let mut player = Self {
            core,
            stop,
            video_enabled,
            render_thread: Some(render_thread),
            event_thread: None,
        };
        for (idx, (name, format)) in [
            ("time-pos", 5),
            ("duration", 5),
            ("pause", 3),
            ("volume", 5),
            ("mute", 3),
            ("speed", 5),
            ("demuxer-cache-duration", 5),
            ("eof-reached", 3),
            ("sub-text", 1),
            ("paused-for-cache", 3),
            ("seeking", 3),
        ]
        .into_iter()
        .enumerate()
        {
            let name = CString::new(name).unwrap();
            player
                .core
                .api
                .check(unsafe {
                    (player.core.api.observe)(player.core.handle, idx as u64, name.as_ptr(), format)
                })
                .map_err(|e| format!("{e} (observe {})", name.to_string_lossy()))?;
        }
        let core = player.core.clone();
        let stop = player.stop.clone();
        let video = player.video_enabled.clone();
        player.event_thread = Some(
            thread::Builder::new()
                .name("mpv-client-events".into())
                .spawn(move || {
                    while !stop.load(Ordering::Acquire) {
                        let event = unsafe { &*(core.api.wait)(core.handle, 0.1) };
                        let mut snap = snapshot.lock().unwrap();
                        match event.id {
                            6 => {
                                snap.eof_reached = false;
                                snap.error = None;
                                snap.status = MpvStatus::Playing;
                            }
                            8 => {
                                frames
                                    .ready
                                    .store(video.load(Ordering::Acquire), Ordering::Release);
                            }
                            7 if !event.data.is_null() => {
                                let end = unsafe { &*event.data.cast::<EndFile>() };
                                if end.reason == 4 {
                                    snap.status = MpvStatus::Idle;
                                    snap.error = core.api.check(end.error).err();
                                    frames.ready.store(false, Ordering::Release);
                                } else if end.reason == 0 {
                                    snap.eof_reached = true;
                                    snap.status = MpvStatus::Paused;
                                }
                            }
                            22 if !event.data.is_null() => {
                                let prop = unsafe { &*event.data.cast::<Property>() };
                                if prop.data.is_null() {
                                    continue;
                                }
                                let name =
                                    unsafe { CStr::from_ptr(prop.name) }.to_str().unwrap_or("");
                                let value = unsafe {
                                    match prop.format {
                                        1 => {
                                            let text = *prop.data.cast::<*const std::ffi::c_char>();
                                            if text.is_null() {
                                                json!("")
                                            } else {
                                                json!(CStr::from_ptr(text).to_string_lossy())
                                            }
                                        }
                                        3 => json!(*prop.data.cast::<i32>() != 0),
                                        5 => json!(*prop.data.cast::<f64>()),
                                        _ => continue,
                                    }
                                };
                                apply_property(&mut snap, name, &value);
                            }
                            _ => (),
                        }
                    }
                })
                .map_err(|e| format!("mpv playback: event thread: {e}"))?,
        );
        Ok(player)
    }
}
impl Drop for Player {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.render_thread.take() {
            thread.thread().unpark();
            let _ = thread.join();
        }
        if let Some(thread) = self.event_thread.take() {
            let _ = thread.join();
        }
        // Core is destroyed only after the render context has been freed.
    }
}

fn apply_property(s: &mut MpvSnapshot, name: &str, value: &Value) {
    match name {
        "time-pos" => {
            if let Some(v) = value.as_f64() {
                s.position_secs = v.max(0.0);
            }
        }
        "duration" => {
            if let Some(v) = value.as_f64() {
                s.duration_secs = v.max(0.0);
            }
        }
        "pause" => {
            if let Some(v) = value.as_bool() {
                s.paused = v;
                if matches!(s.status, MpvStatus::Playing | MpvStatus::Paused) {
                    s.status = if v {
                        MpvStatus::Paused
                    } else {
                        MpvStatus::Playing
                    };
                }
            }
        }
        "volume" => {
            if let Some(v) = value.as_f64() {
                s.volume = v.clamp(0.0, 100.0);
            }
        }
        "mute" => {
            if let Some(v) = value.as_bool() {
                s.muted = v;
            }
        }
        "speed" => {
            if let Some(v) = value.as_f64() {
                s.speed = v.clamp(0.25, 4.0);
            }
        }
        "demuxer-cache-duration" => {
            if let Some(v) = value.as_f64() {
                s.buffered_secs = v.max(0.0);
            }
        }
        "sub-text" => {
            if let Some(text) = value.as_str() {
                s.subtitle_text = text.to_owned();
            }
        }
        "eof-reached" => {
            if let Some(v) = value.as_bool() {
                s.eof_reached = v;
            }
        }
        "paused-for-cache" => {
            if let Some(v) = value.as_bool() {
                s.buffering = v;
            }
        }
        "seeking" => {
            if let Some(v) = value.as_bool() {
                s.seeking = v;
            }
        }
        _ => (),
    }
}

pub struct MpvController {
    api: Result<Arc<Api>, String>,
    player: Mutex<Option<Player>>,
    snapshot: Arc<Mutex<MpvSnapshot>>,
    frames: Arc<FramePipeline>,
}
impl MpvController {
    pub fn new(frames: Arc<FramePipeline>) -> Self {
        Self::with_candidates(frames, &library_candidates())
    }
    fn with_candidates(frames: Arc<FramePipeline>, paths: &[PathBuf]) -> Self {
        let api = Api::load(paths).map(|(api, _)| Arc::new(api));
        let mut snapshot = MpvSnapshot::default();
        if api.is_err() {
            snapshot.status = MpvStatus::Missing;
        }
        Self {
            api,
            player: Mutex::new(None),
            snapshot: Arc::new(Mutex::new(snapshot)),
            frames,
        }
    }
    pub fn is_missing(&self) -> bool {
        self.api.is_err()
    }
    pub fn unavailable_reason(&self) -> &str {
        self.api.as_ref().err().map(String::as_str).unwrap_or("")
    }
    pub fn snapshot(&self) -> MpvSnapshot {
        self.snapshot.lock().unwrap().clone()
    }
    pub fn take_error(&self) -> Option<String> {
        self.snapshot.lock().unwrap().error.take()
    }
    fn ensure_started(&self) -> Result<(), String> {
        let mut guard = self.player.lock().unwrap();
        if guard.is_none() {
            let api = self.api.as_ref().map_err(Clone::clone)?.clone();
            *guard = Some(Player::start(
                api,
                self.frames.clone(),
                self.snapshot.clone(),
            )?);
            super::diagnostics::record("mpv_embed", "", Instant::now(), None);
        }
        Ok(())
    }
    fn command(&self, value: Value) -> Result<(), String> {
        let guard = self.player.lock().unwrap();
        guard
            .as_ref()
            .ok_or_else(|| "mpv playback: client not initialized".to_owned())?
            .core
            .command(value)
    }
    pub fn load_media(
        &self,
        media_id: &str,
        url: &str,
        audio_url: Option<&str>,
        subtitle_url: Option<&str>,
        audio_only: bool,
        start_secs: Option<f64>,
    ) -> Result<(), String> {
        self.ensure_started()?;
        self.snapshot.lock().unwrap().error = None;
        self.set_video_enabled(!audio_only)?;
        self.frames.reset(media_id);
        let mut options = serde_json::Map::new();
        if let Some(audio) = audio_url.filter(|_| !audio_only) {
            options.insert("audio-file".into(), json!(audio));
        }
        options.insert("hr-seek".into(), json!("yes"));
        if let Some(subtitle) = subtitle_url {
            options.insert("sub-file".into(), json!(subtitle));
        }
        if let Some(start) = start_secs.filter(|v| *v > 0.5) {
            options.insert("start".into(), json!(format!("{start:.1}")));
        }
        // Named options work on both distro mpv and current mpv; the positional
        // loadfile argument layout changed in mpv 0.38. URLs stay structured.
        self.command(json!({"_name":"loadfile", "url":url, "flags":"replace", "options":options}))?;
        self.set_paused(false)
    }
    pub fn set_paused(&self, paused: bool) -> Result<(), String> {
        self.command(json!(["set_property", "pause", paused]))?;
        let mut s = self.snapshot.lock().unwrap();
        s.paused = paused;
        s.status = if paused {
            MpvStatus::Paused
        } else {
            MpvStatus::Playing
        };
        Ok(())
    }
    pub fn seek_absolute(&self, secs: f64) -> Result<(), String> {
        self.command(json!(["seek", secs.max(0.0), "absolute+exact"]))
    }
    pub fn seek_relative(&self, secs: f64) -> Result<(), String> {
        self.command(json!(["seek", secs, "relative"]))
    }
    pub fn set_volume(&self, value: f64) -> Result<(), String> {
        self.command(json!(["set_property", "volume", value.clamp(0.0, 100.0)]))
    }
    pub fn set_muted(&self, value: bool) -> Result<(), String> {
        self.command(json!(["set_property", "mute", value]))
    }
    pub fn set_speed(&self, value: f64) -> Result<(), String> {
        self.command(json!(["set_property", "speed", value.clamp(0.25, 4.0)]))
    }
    pub fn set_video_enabled(&self, value: bool) -> Result<(), String> {
        self.command(json!([
            "set_property",
            "vid",
            if value { "auto" } else { "no" }
        ]))?;
        if let Some(player) = self.player.lock().unwrap().as_ref() {
            player.video_enabled.store(value, Ordering::Release);
        }
        self.frames.ready.store(value, Ordering::Release);
        Ok(())
    }
    pub fn set_sub_visibility(&self, value: bool) -> Result<(), String> {
        self.command(json!(["set_property", "sub-visibility", value]))
    }
    pub fn set_subtitle(&self, url: Option<&str>) -> Result<(), String> {
        if let Some(url) = url {
            let _ = self.command(json!(["sub-remove"]));
            self.command(json!(["sub-add", url, "select"]))?;
        }
        self.set_sub_visibility(url.is_some())
    }
    pub fn frames(&self) -> Arc<FramePipeline> {
        self.frames.clone()
    }
    pub fn prepare_muted(&self) -> Result<(), String> {
        self.ensure_started()?;
        self.set_muted(true)
    }
    pub fn stop(&self) -> Result<(), String> {
        self.command(json!(["stop"]))?;
        self.frames.reset("");
        let mut s = self.snapshot.lock().unwrap();
        s.status = MpvStatus::Idle;
        s.position_secs = 0.0;
        Ok(())
    }
}

impl super::handover::StandbyPlayer for MpvController {
    fn snapshot(&self) -> MpvSnapshot {
        self.snapshot()
    }
    fn frame_serial(&self) -> u64 {
        if self.frames.has_frame() {
            self.frames.serial()
        } else {
            0
        }
    }
    fn synchronize(&self, position: f64, live: &MpvSnapshot) -> Result<(), String> {
        self.set_speed(live.speed)?;
        self.set_volume(live.volume)?;
        self.set_paused(live.paused)?;
        self.seek_absolute(position)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn absent_library_reports_diagnostics_without_external_fallback() {
        let p = Arc::new(FramePipeline::default());
        let c = MpvController::with_candidates(
            p.clone(),
            &[PathBuf::from("/nonexistent/blink-libmpv-test")],
        );
        assert!(c.is_missing());
        assert_eq!(c.snapshot().status, MpvStatus::Missing);
        let error = c
            .load_media(
                "clip",
                "https://example.invalid/video",
                None,
                None,
                false,
                None,
            )
            .unwrap_err();
        assert!(error.contains("libmpv software renderer could not be loaded"));
        assert!(error.contains("No external player will be opened"));
        assert_eq!(
            super::super::error::YoutubeError::new("video_play", &error).category,
            super::super::error::Category::MpvMissing
        );
        assert!(c.player.lock().unwrap().is_none());
        assert!(p.take_latest().is_none());
    }
    #[test]
    fn client_properties_keep_controls_and_progress_consistent() {
        let mut s = MpvSnapshot::default();
        s.status = MpvStatus::Playing;
        apply_property(&mut s, "time-pos", &json!(42.5));
        apply_property(&mut s, "duration", &json!(100.0));
        apply_property(&mut s, "pause", &json!(true));
        apply_property(&mut s, "volume", &json!(72.0));
        apply_property(&mut s, "mute", &json!(true));
        apply_property(&mut s, "speed", &json!(1.5));
        assert_eq!(s.status, MpvStatus::Paused);
        assert_eq!(
            (s.position_secs, s.duration_secs, s.volume, s.speed),
            (42.5, 100.0, 72.0, 1.5)
        );
        assert!(s.muted);
    }
    #[test]
    fn real_client_plays_audio_without_any_video_window() {
        if find_mpv_library().is_none() {
            return;
        }
        let path = std::env::temp_dir().join(format!("blink-libmpv-{}.wav", std::process::id()));
        let rate = 8000u32;
        let samples = rate * 4;
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + samples * 2).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&rate.to_le_bytes());
        wav.extend_from_slice(&(rate * 2).to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&(samples * 2).to_le_bytes());
        wav.resize(44 + samples as usize * 2, 0);
        std::fs::write(&path, wav).unwrap();
        let sub = path.with_extension("srt");
        std::fs::write(&sub, "1\n00:00:00,000 --> 00:00:04,000\nSubtitle smoke\n").unwrap();
        let p = Arc::new(FramePipeline::default());
        let c = MpvController::new(p.clone());
        c.load_media(
            "local",
            path.to_str().unwrap(),
            None,
            Some(sub.to_str().unwrap()),
            true,
            None,
        )
        .unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while c.snapshot().position_secs < 0.2 && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(50));
        }
        assert!(c.snapshot().position_secs > 0.2, "{:?}", c.snapshot());
        let deadline = Instant::now() + Duration::from_secs(2);
        while c.snapshot().subtitle_text.is_empty() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(c.snapshot().subtitle_text.trim(), "Subtitle smoke");
        c.set_subtitle(None).unwrap();
        c.set_subtitle(Some(sub.to_str().unwrap())).unwrap();
        c.set_paused(true).unwrap();
        c.set_volume(72.0).unwrap();
        c.set_muted(true).unwrap();
        c.set_speed(1.25).unwrap();
        c.seek_absolute(1.0).unwrap();
        assert!(p.take_latest().is_none());
        c.stop().unwrap();
        drop(c);
        std::fs::remove_file(path).unwrap();
        std::fs::remove_file(sub).unwrap();
    }
}
