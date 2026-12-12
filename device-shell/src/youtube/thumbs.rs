//! Off-thread thumbnail / avatar / cover downloader, disk cache, and decoder.
//!
//! Files are cached under `~/.cache/blink/youtube/thumbs/` keyed by SHA-256 of
//! `(url, target_w, target_h)`. Images are decoded and resized off the UI thread
//! to `SharedPixelBuffer<Rgba8Pixel>` so the UI thread only wraps them in
//! `slint::Image::from_rgba8`.

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use image::imageops::FilterType;
use sha2::{Digest, Sha256};
use slint::{Rgba8Pixel, SharedPixelBuffer};

/// Returns `~/.cache/blink/youtube/thumbs` (or `$BLINK_YOUTUBE_CACHE/thumbs`).
pub fn default_thumbs_dir() -> PathBuf {
    cache_root().join("thumbs")
}

/// Returns `~/.cache/blink/youtube` (or `$BLINK_YOUTUBE_CACHE`).
pub fn cache_root() -> PathBuf {
    if let Ok(custom) = std::env::var("BLINK_YOUTUBE_CACHE")
        && !custom.trim().is_empty()
    {
        return PathBuf::from(custom);
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join(".cache/blink/youtube")
}

fn cache_key(url: &str, w: u32, h: u32) -> String {
    let mut hasher = Sha256::new();
    hasher.update(url.as_bytes());
    hasher.update(format!("|{w}x{h}").as_bytes());
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for b in digest {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

/// Decodes raw image bytes and resizes with aspect-fill crop to `(w, h)`.
pub fn decode_and_size(
    bytes: &[u8],
    w: u32,
    h: u32,
) -> Result<SharedPixelBuffer<Rgba8Pixel>, String> {
    let img = image::load_from_memory(bytes).map_err(|e| format!("image decode failed: {e}"))?;
    let resized = img.resize_to_fill(w.max(1), h.max(1), FilterType::Triangle);
    let rgba = resized.to_rgba8();
    let (rw, rh) = rgba.dimensions();
    let buf = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(rgba.as_raw(), rw, rh);
    Ok(buf)
}

/// Prepare a small monochrome glass map once, never blur in the render loop.
pub fn loading_backdrop(buf: &SharedPixelBuffer<Rgba8Pixel>) -> SharedPixelBuffer<Rgba8Pixel> {
    let source =
        image::RgbaImage::from_raw(buf.width(), buf.height(), buf.as_bytes().to_vec()).unwrap();
    let small = image::DynamicImage::ImageRgba8(source)
        .resize_to_fill(200, 120, FilterType::Triangle)
        .grayscale()
        .blur(7.0)
        .to_rgba8();
    SharedPixelBuffer::clone_from_slice(small.as_raw(), 200, 120)
}

/// Downloads (or loads from disk cache) and decodes an image off the UI thread.
pub async fn fetch_thumbnail_buffer(
    http: &reqwest::Client,
    cache_dir: &PathBuf,
    url: &str,
    target_w: u32,
    target_h: u32,
) -> Result<SharedPixelBuffer<Rgba8Pixel>, String> {
    if url.trim().is_empty() {
        return Err("empty thumbnail url".to_owned());
    }
    let _ = fs::create_dir_all(cache_dir);
    let key = cache_key(url, target_w, target_h);
    let raw_path = cache_dir.join(format!("{key}.img"));

    let bytes = if let Ok(cached) = fs::read(&raw_path)
        && !cached.is_empty()
    {
        cached
    } else {
        let resp = http
            .get(url)
            .timeout(Duration::from_secs(10))
            .send()
            .await
            .map_err(|e| format!("thumb request failed: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("thumb HTTP {}", resp.status()));
        }
        let data = resp
            .bytes()
            .await
            .map_err(|e| format!("thumb body failed: {e}"))?
            .to_vec();
        let tmp = cache_dir.join(format!("{key}.tmp"));
        if fs::write(&tmp, &data).is_ok() {
            let _ = fs::rename(&tmp, &raw_path);
        }
        data
    };

    let w = target_w;
    let h = target_h;
    tokio::task::spawn_blocking(move || decode_and_size(&bytes, w, h))
        .await
        .map_err(|e| format!("thumb decode task failed: {e}"))?
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgba};

    #[test]
    fn decodes_and_resizes_png_bytes() {
        let src: ImageBuffer<Rgba<u8>, Vec<u8>> =
            ImageBuffer::from_pixel(64, 64, Rgba([120, 180, 220, 255]));
        let mut cursor = std::io::Cursor::new(Vec::new());
        src.write_to(&mut cursor, image::ImageFormat::Png).unwrap();
        let buf = decode_and_size(&cursor.into_inner(), 32, 18).unwrap();
        assert_eq!(buf.width(), 32);
        assert_eq!(buf.height(), 18);
    }
}
