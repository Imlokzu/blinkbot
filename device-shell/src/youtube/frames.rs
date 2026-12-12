//! Bounded latest-frame mailbox and reusable RGBA surfaces, independent of mpv.
use slint::{Rgba8Pixel, SharedPixelBuffer};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

pub const FRAME_INTERVAL: std::time::Duration = std::time::Duration::from_nanos(1_000_000_000 / 30);
pub type Pixels = SharedPixelBuffer<Rgba8Pixel>;

pub fn capped_size(width: u32, height: u32) -> (u32, u32) {
    let scale = (854.0 / width.max(1) as f64)
        .min(480.0 / height.max(1) as f64)
        .min(1.0);
    (
        ((width as f64 * scale).round() as u32).clamp(1, 854),
        ((height as f64 * scale).round() as u32).clamp(1, 480),
    )
}

pub struct Frame {
    pub generation: u64,
    pub media: Arc<str>,
    pub pixels: Pixels,
}
struct State {
    generation: u64,
    media: Arc<str>,
    size: (u32, u32),
    pool: VecDeque<Pixels>,
    latest: Option<Frame>,
}
pub struct FramePipeline {
    state: Mutex<State>,
    size: AtomicU64,
    pub ready: AtomicBool,
    serial: AtomicU64,
}
impl Default for FramePipeline {
    fn default() -> Self {
        Self {
            state: Mutex::new(State {
                generation: 0,
                media: Arc::from(""),
                size: (0, 0),
                pool: VecDeque::with_capacity(3),
                latest: None,
            }),
            size: AtomicU64::new((800u64 << 32) | 480),
            ready: AtomicBool::new(false),
            serial: AtomicU64::new(0),
        }
    }
}
impl FramePipeline {
    pub fn request_size(&self, width: u32, height: u32) {
        let (w, h) = capped_size(width, height);
        self.size
            .store((u64::from(w) << 32) | u64::from(h), Ordering::Relaxed);
    }
    pub fn size(&self) -> (u32, u32) {
        let size = self.size.load(Ordering::Relaxed);
        ((size >> 32) as u32, size as u32)
    }
    pub fn reset(&self, media: &str) {
        self.ready.store(false, Ordering::Release);
        self.serial.store(0, Ordering::Release);
        let mut s = self.state.lock().unwrap();
        s.generation += 1;
        s.media = Arc::from(media);
        if let Some(frame) = s.latest.take() {
            s.pool.push_back(frame.pixels);
        }
    }
    pub fn source(&self) -> (u64, Arc<str>) {
        let s = self.state.lock().unwrap();
        (s.generation, s.media.clone())
    }
    /// Only size transitions allocate. The queue rotates three surfaces so the
    /// renderer never mutates the image currently held by Slint's scene/cache.
    pub fn acquire(&self) -> Option<Frame> {
        let mut s = self.state.lock().unwrap();
        let size = self.size();
        if s.size != size {
            s.latest = None;
            s.pool.clear();
            for _ in 0..3 {
                s.pool.push_back(Pixels::new(size.0, size.1));
            }
            s.size = size;
        }
        let pixels = s.pool.pop_front()?;
        Some(Frame {
            generation: s.generation,
            media: s.media.clone(),
            pixels,
        })
    }
    /// RGB0 is the portable SW API format. Its fourth byte is undefined, not
    /// alpha: make it opaque before exposing it to Slint (including black bars).
    pub fn copy_rgb0(frame: &mut Frame, rgb0: &[u32]) {
        assert_eq!(frame.pixels.as_slice().len(), rgb0.len());
        for (dst, src) in frame.pixels.make_mut_slice().iter_mut().zip(rgb0) {
            let bytes = src.to_ne_bytes();
            *dst = Rgba8Pixel::new(bytes[0], bytes[1], bytes[2], 255);
        }
    }
    pub fn submit(&self, frame: Frame) {
        let mut s = self.state.lock().unwrap();
        if frame.generation != s.generation || !self.ready.load(Ordering::Acquire) {
            if (frame.pixels.width(), frame.pixels.height()) == s.size {
                s.pool.push_back(frame.pixels);
            }
            return;
        }
        self.serial.fetch_add(1, Ordering::Release);
        if let Some(old) = s.latest.replace(frame) {
            s.pool.push_back(old.pixels);
        }
    }
    pub fn take_latest(&self) -> Option<Frame> {
        self.state.lock().unwrap().latest.take()
    }
    pub fn serial(&self) -> u64 {
        self.serial.load(Ordering::Acquire)
    }
    pub fn has_frame(&self) -> bool {
        self.state.lock().unwrap().latest.is_some()
    }
    pub fn recycle(&self, frame: Frame) {
        let mut s = self.state.lock().unwrap();
        if (frame.pixels.width(), frame.pixels.height()) == s.size {
            s.pool.push_back(frame.pixels);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fake_frames_keep_color_opaque_bars_and_latest_only() {
        let p = FramePipeline::default();
        p.request_size(2, 1);
        p.reset("video-a");
        p.ready.store(true, Ordering::Release);
        let mut first = p.acquire().unwrap();
        FramePipeline::copy_rgb0(&mut first, &[u32::from_ne_bytes([255, 2, 3, 0]), 0]);
        p.submit(first);
        let first = p.take_latest().unwrap();
        assert_eq!(first.pixels.as_bytes(), &[255, 2, 3, 255, 0, 0, 0, 255]);
        p.recycle(first);
        for red in [10, 20, 30] {
            let mut frame = p.acquire().unwrap();
            FramePipeline::copy_rgb0(&mut frame, &[u32::from_ne_bytes([red, 0, 0, 99]); 2]);
            p.submit(frame);
        }
        let latest = p.take_latest().unwrap();
        assert_eq!(latest.pixels.as_bytes()[0], 30);
        assert!(p.take_latest().is_none());
        assert_eq!(latest.media.as_ref(), "video-a");
    }
    #[test]
    fn replaced_media_and_audio_only_cannot_publish_stale_video() {
        let p = FramePipeline::default();
        p.request_size(2, 2);
        p.reset("old");
        p.ready.store(true, Ordering::Release);
        let stale = p.acquire().unwrap();
        p.reset("new");
        p.ready.store(true, Ordering::Release);
        p.submit(stale);
        assert!(p.take_latest().is_none());
        let audio = p.acquire().unwrap();
        p.ready.store(false, Ordering::Release);
        p.submit(audio);
        assert!(p.take_latest().is_none());
    }
    #[test]
    fn caps_surface_and_reuses_allocations_after_delivery() {
        assert_eq!(capped_size(1920, 1080), (853, 480));
        assert_eq!(capped_size(0, 0), (1, 1));
        let p = FramePipeline::default();
        p.request_size(3, 2);
        p.reset("clip");
        p.ready.store(true, Ordering::Release);
        let mut addresses = std::collections::HashSet::new();
        for _ in 0..30 {
            let mut f = p.acquire().unwrap();
            FramePipeline::copy_rgb0(&mut f, &[0; 6]);
            addresses.insert(f.pixels.as_bytes().as_ptr() as usize);
            p.submit(f);
            p.recycle(p.take_latest().unwrap());
        }
        assert_eq!(addresses.len(), 3);
        p.request_size(4, 2);
        let resized = p.acquire().unwrap();
        assert_eq!((resized.pixels.width(), resized.pixels.height()), (4, 2));
    }
}
