//! Cover-only light for the 460 px music player. Cache by decoded artwork,
//! never by playback position: this is a one-time effect, not a frame filter.
use image::{Rgba, Rgba32FImage, RgbaImage, imageops};
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

const COVER: u32 = 460;
const GROW: u32 = 12;
const PAD: u32 = 96;
const SIDE: u32 = COVER + 2 * GROW;
const SIZE: u32 = SIDE + 2 * PAD;
const RADIUS: u32 = 60;

// Reference metric: weighted encoded channels, not linearized sRGB.
// The corner pixels belong to the band exactly once.
fn opacity(art: &RgbaImage) -> f32 {
    let sample = imageops::resize(art, 200, 200, imageops::FilterType::CatmullRom);
    let mut total = 0.0;
    for (x, y, p) in sample.enumerate_pixels() {
        if !(20..180).contains(&x) || !(20..180).contains(&y) {
            total += 0.2126 * f64::from(p[0]) + 0.7152 * f64::from(p[1]) + 0.0722 * f64::from(p[2]);
        }
    }
    let mean = total / ((200.0 * 200.0 - 160.0 * 160.0) * 255.0);
    (0.11 / mean.max(f64::EPSILON)).clamp(0.3, 0.8) as f32
}

fn render(art: &RgbaImage) -> RgbaImage {
    let gain = opacity(art);
    let scaled = imageops::resize(art, SIDE, SIDE, imageops::FilterType::CatmullRom);
    let mut layer = Rgba32FImage::new(SIZE, SIZE);
    for (x, y, p) in scaled.enumerate_pixels() {
        let dx = RADIUS.saturating_sub(x.min(SIDE - 1 - x));
        let dy = RADIUS.saturating_sub(y.min(SIDE - 1 - y));
        if dx * dx + dy * dy > RADIUS * RADIUS {
            continue;
        }
        let a = f32::from(p[3]) / 255.0;
        layer.put_pixel(
            x + PAD,
            y + PAD,
            Rgba([
                f32::from(p[0]) / 255.0 * a,
                f32::from(p[1]) / 255.0 * a,
                f32::from(p[2]) / 255.0 * a,
                a,
            ]),
        );
    }
    let blurred = imageops::fast_blur(&layer, 30.0);
    RgbaImage::from_fn(SIZE, SIZE, |x, y| {
        let [r, g, b, a] = blurred.get_pixel(x, y).0;
        let alpha = (255.0 * a * gain).round() as u8;
        if alpha == 0 {
            return Rgba([0; 4]);
        }
        let straight = |c: f32| (255.0 * c / a).round() as u8;
        Rgba([straight(r), straight(g), straight(b), alpha])
    })
}

/// A 676 × 676 straight RGBA image placed 108 px above/left of the cover.
/// Match the cover's centered crop when the source is not quite square.
pub fn cover_halo(cover: &Image) -> Option<Image> {
    let pixels = cover.to_rgba8()?;
    let (w, h) = (pixels.width(), pixels.height());
    let side = w.min(h);
    if side == 0 {
        return None;
    }
    let src = RgbaImage::from_raw(w, h, pixels.as_bytes().to_vec())?;
    let art = imageops::crop_imm(&src, (w - side) / 2, (h - side) / 2, side, side).to_image();
    let halo = render(&art);
    Some(Image::from_rgba8(
        SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(halo.as_raw(), SIZE, SIZE),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_edges_control_the_gain() {
        for (shade, expected) in [(0, 0.8), (85, 0.33), (255, 0.3)] {
            let art = RgbaImage::from_fn(200, 200, |x, y| {
                let v = if (20..180).contains(&x) && (20..180).contains(&y) {
                    255 - shade
                } else {
                    shade
                };
                Rgba([v, v, v, 255])
            });
            assert!((opacity(&art) - expected).abs() < 0.0001);
        }
    }

    #[test]
    fn outer_falloff_preserves_hue_without_an_opaque_plate() {
        let glow = render(&RgbaImage::from_pixel(32, 32, Rgba([80, 130, 200, 255])));
        assert_eq!(glow.dimensions(), (676, 676));
        let edge = glow.get_pixel(80, 338);
        assert!(edge[3] > 0 && edge[3] < glow.get_pixel(108, 338)[3]);
        assert_eq!(edge.0[..3], [80, 130, 200]);
        assert_eq!(glow.get_pixel(0, 338)[3], 0);
    }
}
