//! `mpv` playback controller over its Unix-socket JSON IPC protocol.
//!
//! Spawns `mpv --idle --no-terminal --input-ipc-server=<sock> ...` without
//! linking `libmpv`. When `mpv` is missing from the system (e.g. on a Mac dev
//! machine without `mpv` installed), it degrades cleanly into `MpvStatus::Missing`
//! while keeping the IPC framing and state logic unit-testable via a fake socket.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::types::MpvStatus;

/// Live snapshot of `mpv` playback observed over IPC.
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
        }
    }
}

/// Outbound command framed for mpv's JSON IPC (`\n`-terminated).
pub fn frame_command(request_id: u64, args: &[Value]) -> Vec<u8> {
    let payload = json!({
        "command": args,
        "request_id": request_id,
    });
    let mut line = serde_json::to_vec(&payload).unwrap_or_else(|_| b"{}".to_vec());
    line.push(b'\n');
    line
}

/// Applies one JSON line from mpv IPC to `snap`. Returns `Some(request_id)` if
/// the line was a command reply.
pub fn apply_ipc_line(line: &str, snap: &mut MpvSnapshot) -> Option<u64> {
    let v: Value = serde_json::from_str(line.trim()).ok()?;
    if let Some(req_id) = v.get("request_id").and_then(Value::as_u64) {
        if let Some(error) = v.get("error").and_then(Value::as_str) && error != "success" {
            snap.error = Some(format!("mpv IPC command failed: {error}"));
            snap.status = MpvStatus::Idle;
        }
        return Some(req_id);
    }
    if v.get("event").and_then(Value::as_str) == Some("property-change") {
        let name = v.get("name").and_then(Value::as_str).unwrap_or("");
        let data = &v["data"];
        match name {
            "time-pos" => {
                if let Some(pos) = data.as_f64() {
                    snap.position_secs = pos.max(0.0);
                }
            }
            "duration" => {
                if let Some(dur) = data.as_f64() {
                    snap.duration_secs = dur.max(0.0);
                }
            }
            "pause" => {
                if let Some(p) = data.as_bool() {
                    snap.paused = p;
                    if snap.status != MpvStatus::Missing && snap.status != MpvStatus::Idle {
                        snap.status = if p {
                            MpvStatus::Paused
                        } else {
                            MpvStatus::Playing
                        };
                    }
                }
            }
            "volume" => {
                if let Some(vol) = data.as_f64() {
                    snap.volume = vol.clamp(0.0, 100.0);
                }
            }
            "mute" => {
                if let Some(m) = data.as_bool() {
                    snap.muted = m;
                }
            }
            "speed" => {
                if let Some(sp) = data.as_f64() {
                    snap.speed = sp.clamp(0.25, 4.0);
                }
            }
            "demuxer-cache-duration" => {
                if let Some(b) = data.as_f64() {
                    snap.buffered_secs = b.max(0.0);
                }
            }
            "eof-reached" => {
                if let Some(eof) = data.as_bool() {
                    snap.eof_reached = eof;
                }
            }
            _ => {}
        }
    } else if v.get("event").and_then(Value::as_str) == Some("start-file") {
        snap.eof_reached = false;
        snap.error = None;
        snap.status = if snap.paused {
            MpvStatus::Paused
        } else {
            MpvStatus::Playing
        };
    } else if v.get("event").and_then(Value::as_str) == Some("end-file") {
        let reason = v.get("reason").and_then(Value::as_str).unwrap_or("");
        if reason == "error" {
            snap.status = MpvStatus::Idle;
            snap.error = Some(format!("mpv playback failed: {}", v.get("file_error").and_then(Value::as_str).unwrap_or("unknown media error")));
        } else if reason == "eof" {
            snap.eof_reached = true;
            snap.status = MpvStatus::Paused;
        }
    }
    None
}

/// Locates `mpv` on PATH or standard Homebrew/Linux locations.
pub fn find_mpv_binary() -> Option<PathBuf> {
    let candidates = [
        "/opt/homebrew/bin/mpv",
        "/usr/local/bin/mpv",
        "/usr/bin/mpv",
    ];
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join("mpv");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    for c in candidates {
        let p = PathBuf::from(c);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

pub struct MpvController {
    socket_path: PathBuf,
    writer: Mutex<Option<UnixStream>>,
    child: Mutex<Option<Child>>,
    snapshot: Arc<Mutex<MpvSnapshot>>,
    next_req_id: AtomicU64,
    shutdown: Arc<AtomicBool>,
    binary: Option<PathBuf>,
}

impl MpvController {
    pub fn new(socket_path: PathBuf) -> Self {
        let binary = find_mpv_binary();
        let mut snap = MpvSnapshot::default();
        if binary.is_none() {
            snap.status = MpvStatus::Missing;
        }
        Self {
            socket_path,
            writer: Mutex::new(None),
            child: Mutex::new(None),
            snapshot: Arc::new(Mutex::new(snap)),
            next_req_id: AtomicU64::new(1),
            shutdown: Arc::new(AtomicBool::new(false)),
            binary,
        }
    }

    /// Connects directly to an already-listening IPC socket (used in unit tests).
    #[cfg(test)]
    pub fn connect_existing_socket(socket_path: PathBuf) -> Result<Self, String> {
        let stream = UnixStream::connect(&socket_path)
            .map_err(|e| format!("connect {}: {e}", socket_path.display()))?;
        let reader_stream = stream
            .try_clone()
            .map_err(|e| format!("clone stream: {e}"))?;
        let snapshot = Arc::new(Mutex::new(MpvSnapshot::default()));
        let shutdown = Arc::new(AtomicBool::new(false));
        spawn_reader_thread(reader_stream, Arc::clone(&snapshot), Arc::clone(&shutdown));

        Ok(Self {
            socket_path,
            writer: Mutex::new(Some(stream)),
            child: Mutex::new(None),
            snapshot,
            next_req_id: AtomicU64::new(1),
            shutdown,
            binary: Some(PathBuf::from("fake-mpv")),
        })
    }

    pub fn is_missing(&self) -> bool {
        self.binary.is_none()
    }

    pub fn snapshot(&self) -> MpvSnapshot {
        self.snapshot.lock().map(|s| s.clone()).unwrap_or_default()
    }

    pub fn take_error(&self) -> Option<String> {
        self.snapshot.lock().ok().and_then(|mut s| s.error.take())
    }

    /// Ensures the `mpv` process is running and IPC socket is connected.
    pub fn ensure_started(&self, audio_only: bool) -> Result<(), String> {
        if self.writer.lock().map(|g| g.is_some()).unwrap_or(false) {
            return Ok(());
        }
        let Some(ref bin) = self.binary else {
            if let Ok(mut s) = self.snapshot.lock() {
                s.status = MpvStatus::Missing;
            }
            return Err("mpv missing".to_owned());
        };

        if let Some(parent) = self.socket_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::remove_file(&self.socket_path);

        let ytdl_fmt = if audio_only {
            "bestaudio/best"
        } else {
            "bestvideo[height<=720]+bestaudio/best[height<=720]/best"
        };

        let mut cmd = Command::new(bin);
        cmd.arg("--idle")
            .arg("--no-terminal")
            .arg("--force-window=no")
            .arg("--keep-open=yes")
            .arg(format!("--input-ipc-server={}", self.socket_path.display()))
            .arg(format!("--ytdl-format={ytdl_fmt}"))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if audio_only {
            cmd.arg("--vid=no");
        }

        let child = cmd
            .spawn()
            .map_err(|e| format!("failed to spawn mpv: {e}"))?;
        if let Ok(mut guard) = self.child.lock() {
            *guard = Some(child);
        }

        let deadline = Instant::now() + Duration::from_secs(3);
        let stream = loop {
            if let Ok(s) = UnixStream::connect(&self.socket_path) {
                break s;
            }
            if Instant::now() >= deadline {
                return Err("timed out waiting for mpv IPC socket".to_owned());
            }
            thread::sleep(Duration::from_millis(25));
        };

        let reader_stream = stream
            .try_clone()
            .map_err(|e| format!("clone mpv socket: {e}"))?;
        if let Ok(mut guard) = self.writer.lock() {
            *guard = Some(stream);
        }
        spawn_reader_thread(
            reader_stream,
            Arc::clone(&self.snapshot),
            Arc::clone(&self.shutdown),
        );

        // Observe playback properties so the UI updates reactively.
        for (idx, prop) in [
            "time-pos",
            "duration",
            "pause",
            "volume",
            "mute",
            "speed",
            "demuxer-cache-duration",
            "eof-reached",
        ]
        .iter()
        .enumerate()
        {
            let _ = self.send_command(&[
                json!("observe_property"),
                json!(idx + 1),
                json!(prop),
            ]);
        }
        Ok(())
    }

    pub fn send_command(&self, args: &[Value]) -> Result<u64, String> {
        let req_id = self.next_req_id.fetch_add(1, Ordering::Relaxed);
        let framed = frame_command(req_id, args);
        let mut guard = self
            .writer
            .lock()
            .map_err(|_| "mpv writer lock poisoned".to_owned())?;
        let write_res = {
            let Some(stream) = guard.as_mut() else {
                return Err("mpv not connected".to_owned());
            };
            stream.write_all(&framed).and_then(|_| stream.flush())
        };
        if let Err(e) = write_res {
            let _ = guard.take();
            return Err(format!("mpv IPC write failed: {e}"));
        }
        Ok(req_id)
    }

    pub fn load_media(
        &self,
        url: &str,
        audio_url: Option<&str>,
        audio_only: bool,
        start_secs: Option<f64>,
    ) -> Result<(), String> {
        self.ensure_started(audio_only)?;
        if let Ok(mut snap) = self.snapshot.lock() { snap.error = None; }
        self.set_video_enabled(!audio_only)?;
        if let Some(a_url) = audio_url
            && !audio_only
        {
            let mut opts: HashMap<&str, Value> = HashMap::new();
            opts.insert("audio-file", json!(a_url));
            if let Some(s) = start_secs
                && s > 0.5
            {
                opts.insert("start", json!(format!("{s:.1}")));
            }
            self.send_command(&[json!("loadfile"), json!(url), json!("replace"), json!(opts)])?;
        } else {
            if let Some(s) = start_secs
                && s > 0.5
            {
                let mut opts: HashMap<&str, Value> = HashMap::new();
                opts.insert("start", json!(format!("{s:.1}")));
                self.send_command(&[json!("loadfile"), json!(url), json!("replace"), json!(opts)])?;
            } else {
                self.send_command(&[json!("loadfile"), json!(url), json!("replace")])?;
            }
        }
        self.set_paused(false)?;
        Ok(())
    }

    pub fn set_paused(&self, paused: bool) -> Result<(), String> {
        self.send_command(&[json!("set_property"), json!("pause"), json!(paused)])?;
        if let Ok(mut s) = self.snapshot.lock() {
            s.paused = paused;
            if s.status != MpvStatus::Missing {
                s.status = if paused {
                    MpvStatus::Paused
                } else {
                    MpvStatus::Playing
                };
            }
        }
        Ok(())
    }

    pub fn seek_absolute(&self, secs: f64) -> Result<(), String> {
        let clamped = secs.max(0.0);
        self.send_command(&[json!("seek"), json!(clamped), json!("absolute")])?;
        if let Ok(mut s) = self.snapshot.lock() {
            s.position_secs = clamped;
        }
        Ok(())
    }

    pub fn seek_relative(&self, delta_secs: f64) -> Result<(), String> {
        self.send_command(&[json!("seek"), json!(delta_secs), json!("relative")])?;
        Ok(())
    }

    pub fn set_volume(&self, volume_0_100: f64) -> Result<(), String> {
        let v = volume_0_100.clamp(0.0, 100.0);
        self.send_command(&[json!("set_property"), json!("volume"), json!(v)])?;
        if let Ok(mut s) = self.snapshot.lock() {
            s.volume = v;
        }
        Ok(())
    }

    pub fn set_muted(&self, muted: bool) -> Result<(), String> {
        self.send_command(&[json!("set_property"), json!("mute"), json!(muted)])?;
        if let Ok(mut s) = self.snapshot.lock() {
            s.muted = muted;
        }
        Ok(())
    }

    pub fn set_speed(&self, speed: f64) -> Result<(), String> {
        let sp = speed.clamp(0.25, 4.0);
        self.send_command(&[json!("set_property"), json!("speed"), json!(sp)])?;
        if let Ok(mut s) = self.snapshot.lock() {
            s.speed = sp;
        }
        Ok(())
    }

    pub fn set_video_enabled(&self, enabled: bool) -> Result<(), String> {
        let val = if enabled { json!("auto") } else { json!("no") };
        self.send_command(&[json!("set_property"), json!("vid"), val])?;
        Ok(())
    }

    pub fn set_sub_visibility(&self, visible: bool) -> Result<(), String> {
        self.send_command(&[json!("set_property"), json!("sub-visibility"), json!(visible)])?;
        Ok(())
    }

    pub fn stop(&self) -> Result<(), String> {
        self.send_command(&[json!("stop")])?;
        if let Ok(mut s) = self.snapshot.lock()
            && s.status != MpvStatus::Missing
        {
            s.status = MpvStatus::Idle;
            s.position_secs = 0.0;
        }
        Ok(())
    }
}

impl Drop for MpvController {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Relaxed);
        let _ = self.send_command(&[json!("quit")]);
        if let Ok(mut guard) = self.child.lock()
            && let Some(mut child) = guard.take()
        {
            let _ = child.kill();
            let _ = child.wait();
        }
        let _ = std::fs::remove_file(&self.socket_path);
    }
}

fn spawn_reader_thread(
    stream: UnixStream,
    snapshot: Arc<Mutex<MpvSnapshot>>,
    shutdown: Arc<AtomicBool>,
) {
    thread::Builder::new()
        .name("mpv-ipc-reader".into())
        .spawn(move || {
            let reader = BufReader::new(stream);
            for line in reader.lines() {
                if shutdown.load(Ordering::Relaxed) {
                    break;
                }
                let Ok(line) = line else { break };
                if let Ok(mut snap) = snapshot.lock() {
                    apply_ipc_line(&line, &mut snap);
                }
            }
            if !shutdown.load(Ordering::Relaxed) && let Ok(mut snap) = snapshot.lock() {
                snap.status = MpvStatus::Idle;
                snap.error = Some("mpv IPC disconnected".to_owned());
            }
        })
        .ok();
}

/// Ensures our IPC socket path lives in a user-owned runtime or cache directory.
pub fn default_socket_path() -> PathBuf {
    let base = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join(format!("blink-mpv-{}.sock", std::process::id()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixListener;

    #[test]
    fn frames_and_parses_mpv_ipc_messages() {
        let framed = frame_command(7, &[json!("seek"), json!(42.5), json!("absolute")]);
        let s = std::str::from_utf8(&framed).unwrap();
        assert!(s.ends_with('\n'));
        let parsed: Value = serde_json::from_str(s.trim()).unwrap();
        assert_eq!(parsed["request_id"], 7);
        assert_eq!(parsed["command"][0], "seek");
        assert_eq!(parsed["command"][1], 42.5);

        let mut snap = MpvSnapshot::default();
        assert_eq!(
            apply_ipc_line(r#"{"event":"start-file"}"#, &mut snap),
            None
        );
        assert_eq!(snap.status, MpvStatus::Playing);
        assert_eq!(
            apply_ipc_line(r#"{"event":"property-change","name":"time-pos","data":123.4}"#, &mut snap),
            None
        );
        assert!((snap.position_secs - 123.4).abs() < 1e-6);
        assert_eq!(
            apply_ipc_line(r#"{"event":"property-change","name":"pause","data":true}"#, &mut snap),
            None
        );
        assert_eq!(snap.status, MpvStatus::Paused);
        assert_eq!(
            apply_ipc_line(r#"{"request_id":7,"error":"success"}"#, &mut snap),
            Some(7)
        );
    }

    #[test]
    fn retains_mpv_command_and_playback_errors() {
        let mut snap = MpvSnapshot::default();
        assert_eq!(apply_ipc_line(r#"{"request_id":2,"error":"loading failed"}"#, &mut snap), Some(2));
        assert_eq!(snap.error.as_deref(), Some("mpv IPC command failed: loading failed"));
        apply_ipc_line(r#"{"event":"start-file"}"#, &mut snap);
        assert!(snap.error.is_none());
        apply_ipc_line(r#"{"event":"end-file","reason":"error","file_error":"unrecognized file format"}"#, &mut snap);
        assert_eq!(snap.status, MpvStatus::Idle);
        assert_eq!(snap.error.as_deref(), Some("mpv playback failed: unrecognized file format"));
    }

    #[test]
    fn roundtrips_commands_against_fake_unix_socket() {
        let sock = std::env::temp_dir().join(format!("blink_fake_mpv_{}.sock", std::process::id()));
        let _ = std::fs::remove_file(&sock);
        let listener = UnixListener::bind(&sock).unwrap();

        let server_handle = thread::spawn(move || {
            let (mut conn, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(conn.try_clone().unwrap());
            let mut received = Vec::new();
            for _ in 0..3 {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                let val: Value = serde_json::from_str(line.trim()).unwrap();
                received.push(val);
                let reply = format!(
                    "{{\"request_id\":{},\"error\":\"success\"}}\n",
                    received.last().unwrap()["request_id"]
                );
                conn.write_all(reply.as_bytes()).unwrap();
            }
            conn.write_all(b"{\"event\":\"property-change\",\"name\":\"duration\",\"data\":321.0}\n")
                .unwrap();
            conn.write_all(b"{\"event\":\"property-change\",\"name\":\"time-pos\",\"data\":45.5}\n")
                .unwrap();
            conn.flush().unwrap();
            thread::sleep(Duration::from_millis(80));
            received
        });

        let ctrl = MpvController::connect_existing_socket(sock.clone()).unwrap();
        ctrl.set_paused(true).unwrap();
        ctrl.seek_absolute(45.5).unwrap();
        ctrl.set_volume(72.0).unwrap();

        let received = server_handle.join().unwrap();
        assert_eq!(received[0]["command"], json!(["set_property", "pause", true]));
        assert_eq!(received[1]["command"], json!(["seek", 45.5, "absolute"]));
        assert_eq!(received[2]["command"], json!(["set_property", "volume", 72.0]));

        // Allow reader thread a moment to apply the pushed property-change events.
        thread::sleep(Duration::from_millis(40));
        let snap = ctrl.snapshot();
        assert!((snap.duration_secs - 321.0).abs() < 1e-6);
        assert!((snap.position_secs - 45.5).abs() < 1e-6);

        let _ = std::fs::remove_file(&sock);
    }

    #[test]
    fn missing_binary_degrades_gracefully() {
        let mut ctrl = MpvController::new(PathBuf::from("/tmp/nonexistent-mpv.sock"));
        ctrl.binary = None;
        ctrl.snapshot.lock().unwrap().status = MpvStatus::Missing;
        assert!(ctrl.is_missing());
        assert_eq!(ctrl.snapshot().status, MpvStatus::Missing);
        let err = ctrl.load_media("https://example.com/v.mp4", None, false, None).unwrap_err();
        assert!(err.contains("mpv missing"));
    }

    /// The real `mpv` over its JSON IPC socket: load a short local clip, play
    /// it and see the position move. Skipped where mpv is not installed.
    #[test]
    fn plays_local_media_with_real_mpv() {
        if find_mpv_binary().is_none() {
            eprintln!("mpv not installed: skipping the real playback test");
            return;
        }
        let dir = std::env::temp_dir();
        let clip = dir.join(format!("blink-mpv-test-{}.wav", std::process::id()));
        let sock = dir.join(format!("blink-mpv-test-{}.sock", std::process::id()));
        write_test_tone(&clip, 6);

        let ctrl = MpvController::new(sock.clone());
        ctrl.load_media(&clip.display().to_string(), None, false, None)
            .expect("mpv should load the local clip");
        thread::sleep(Duration::from_millis(900));
        ctrl.set_paused(false).expect("mpv should play");
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut moved = 0.0;
        while Instant::now() < deadline {
            thread::sleep(Duration::from_millis(250));
            let snap = ctrl.snapshot();
            moved = snap.position_secs;
            if moved > 0.2 {
                break;
            }
        }
        ctrl.stop().ok();
        let _ = std::fs::remove_file(&clip);
        let _ = std::fs::remove_file(&sock);
        assert!(
            moved > 0.2,
            "mpv position stayed at {moved}: IPC or playback is broken"
        );
    }

    fn write_test_tone(path: &std::path::Path, secs: u32) {
        // A canonical 8 kHz mono 16-bit PCM WAV, so no encoder is needed.
        let rate = 8_000u32;
        let samples = rate * secs;
        let mut out = Vec::with_capacity(44 + (samples * 2) as usize);
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&(36 + samples * 2).to_le_bytes());
        out.extend_from_slice(b"WAVEfmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&rate.to_le_bytes());
        out.extend_from_slice(&(rate * 2).to_le_bytes());
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&16u16.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&(samples * 2).to_le_bytes());
        for i in 0..samples {
            let t = i as f32 / rate as f32;
            let v = (t * 440.0 * std::f32::consts::TAU).sin();
            out.extend_from_slice(&((v * 0.1 * f32::from(i16::MAX)) as i16).to_le_bytes());
        }
        std::fs::write(path, out).unwrap();
    }
}
