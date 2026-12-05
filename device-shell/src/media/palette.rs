//! Colour signature of a cover, for the ambient screen's background.
//!
//! Two or three colours are taken from the cover **once per track**, never per
//! frame: an 80 px JPEG decodes in about a millisecond, the sample is 24x24
//! pixels, and a Raspberry Pi 4B does that in the same second the track
//! changes. Pixels are bucketed by hue, the heaviest buckets win, and each
//! bucket's average becomes one gradient stop. `ui/screens/ambient.slint` mixes
//! the stops with the window's own dark ink, so the screen stays calm and the
//! text stays readable.

use std::borrow::Cow;

use slint::Color;

use super::Cover;

/// Three colours, dark first: one per gradient stop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub colors: [Color; 3],
}

/// What a cover with no colours (a grey picture, no cover at all) falls back
/// to: the backdrop's own ink, so the ambient screen still has depth.
pub const NEUTRAL: Palette = Palette {
    colors: [
        Color::from_rgb_u8(0x16, 0x18, 0x1c),
        Color::from_rgb_u8(0x22, 0x24, 0x2a),
        Color::from_rgb_u8(0x0d, 0x0e, 0x10),
    ],
};

/// Our bundled covers at the 80 px size (`ui/assets/music/cover-N-80.jpg`),
/// embedded so the Pi needs no files next to the binary.
const BUNDLED: [&[u8]; 8] = [
    include_bytes!("../../ui/assets/music/cover-1-80.jpg"),
    include_bytes!("../../ui/assets/music/cover-2-80.jpg"),
    include_bytes!("../../ui/assets/music/cover-3-80.jpg"),
    include_bytes!("../../ui/assets/music/cover-4-80.jpg"),
    include_bytes!("../../ui/assets/music/cover-5-80.jpg"),
    include_bytes!("../../ui/assets/music/cover-6-80.jpg"),
    include_bytes!("../../ui/assets/music/cover-7-80.jpg"),
    include_bytes!("../../ui/assets/music/cover-8-80.jpg"),
];

/// The colours of `cover`: the bundled file, or the file an MPRIS player
/// named (a file:// URL is already a path by the time it gets here).
pub fn of(cover: &Cover) -> Palette {
    let bytes: Cow<'_, [u8]> = match cover {
        Cover::None => return NEUTRAL,
        Cover::Bundled(id) => match usize::from(*id).checked_sub(1).and_then(|i| BUNDLED.get(i)) {
            Some(bytes) => Cow::Borrowed(bytes),
            None => return NEUTRAL,
        },
        Cover::File(path) => match std::fs::read(path) {
            Ok(bytes) => Cow::Owned(bytes),
            Err(_) => return NEUTRAL,
        },
    };
    match image::load_from_memory(&bytes) {
        Ok(img) => from_image(&img),
        Err(_) => NEUTRAL,
    }
}

/// The signature of a decoded image: the pure part, unit tested.
pub fn from_image(img: &image::DynamicImage) -> Palette {
    let small = img
        .resize_exact(24, 24, image::imageops::FilterType::Triangle)
        .to_rgba8();
    from_pixels(small.width(), small.height(), small.as_raw())
}

fn from_pixels(w: u32, h: u32, rgba: &[u8]) -> Palette {
    let mut buckets = [Bucket::default(); BUCKETS];
    let mut average = [0f64; 3];
    let mut n = 0f64;
    for i in 0..(w as usize * h as usize) {
        let px = &rgba[i * 4..i * 4 + 4];
        let (r, g, b, a) = (px[0], px[1], px[2], px[3]);
        if a < 200 {
            continue;
        }
        average[0] += f64::from(r);
        average[1] += f64::from(g);
        average[2] += f64::from(b);
        n += 1.0;
        let (hue, sat, val) = hue_sat(r, g, b);
        // Greys carry no hue, and near-black pixels carry no light.
        if sat < 0.12 || val < 0.06 {
            continue;
        }
        let bucket = &mut buckets[(hue / (360.0 / BUCKETS as f32)) as usize % BUCKETS];
        let weight = f64::from(sat * val);
        bucket.weight += weight;
        bucket.hue = hue;
        bucket.rgb[0] += f64::from(r) * weight;
        bucket.rgb[1] += f64::from(g) * weight;
        bucket.rgb[2] += f64::from(b) * weight;
    }

    let mut heaviest: Vec<Bucket> = buckets.iter().copied().filter(|b| b.weight > 0.0).collect();
    heaviest.sort_by(|a, b| b.weight.total_cmp(&a.weight));

    let mut colors: Vec<[u8; 3]> = Vec::with_capacity(3);
    for bucket in &heaviest {
        let color = bucket.color();
        // Three stops of the same hue read as one flat wash: skip it and
        // take the next colour the cover has.
        if colors.iter().any(|c| distance(*c, color) < 40) {
            continue;
        }
        colors.push(color);
        if colors.len() == 3 {
            break;
        }
    }

    // A grey or a nearly monochrome cover: build the depth out of its own
    // tone, so the gradient still reads as coming from the picture.
    let mean = if n > 0.0 {
        [
            (average[0] / n).round() as u8,
            (average[1] / n).round() as u8,
            (average[2] / n).round() as u8,
        ]
    } else {
        [0x16, 0x18, 0x1c]
    };
    let mut k = 1.0;
    while colors.len() < 3 {
        colors.push(scale(mean, k));
        k *= 0.6;
    }

    // A cover can be nearly white (a pastel sunset, a snow field). The
    // ambient screen's background must stay deep, or the white type on it is
    // unreadable: every stop is scaled down by the same factor, which keeps
    // the hues. Light mode then shows the same colours as a pastel wash.
    let brightest = colors.iter().map(|c| luminance(*c)).max().unwrap_or(0);
    if brightest > MAX_LUMA {
        let k = MAX_LUMA as f32 / brightest as f32;
        for c in &mut colors {
            *c = scale(*c, k);
        }
    }

    colors.sort_by_key(|c| luminance(*c));
    Palette {
        colors: [
            Color::from_rgb_u8(colors[0][0], colors[0][1], colors[0][2]),
            Color::from_rgb_u8(colors[1][0], colors[1][1], colors[1][2]),
            Color::from_rgb_u8(colors[2][0], colors[2][1], colors[2][2]),
        ],
    }
}

/// The brightest stop a palette may keep. Above it the ambient screen's
/// background would be too light for the white type that sits on it.
const MAX_LUMA: i32 = 92;

const BUCKETS: usize = 12;

#[derive(Clone, Copy, Default)]
struct Bucket {
    weight: f64,
    hue: f32,
    rgb: [f64; 3],
}

impl Bucket {
    fn color(&self) -> [u8; 3] {
        let n = self.weight.max(f64::EPSILON);
        [
            (self.rgb[0] / n).round().clamp(0.0, 255.0) as u8,
            (self.rgb[1] / n).round().clamp(0.0, 255.0) as u8,
            (self.rgb[2] / n).round().clamp(0.0, 255.0) as u8,
        ]
    }
}

/// Hue in degrees, saturation and value, 0..1 each.
fn hue_sat(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let (r, g, b) = (
        f32::from(r) / 255.0,
        f32::from(g) / 255.0,
        f32::from(b) / 255.0,
    );
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    if delta <= f32::EPSILON {
        return (0.0, 0.0, max);
    }
    let hue = if max == r {
        60.0 * (((g - b) / delta) % 6.0)
    } else if max == g {
        60.0 * ((b - r) / delta + 2.0)
    } else {
        60.0 * ((r - g) / delta + 4.0)
    };
    let hue = if hue < 0.0 { hue + 360.0 } else { hue };
    (hue, if max > 0.0 { delta / max } else { 0.0 }, max)
}

fn distance(a: [u8; 3], b: [u8; 3]) -> i32 {
    let d = |i: usize| i32::from(a[i]) - i32::from(b[i]);
    d(0).pow(2) + d(1).pow(2) + d(2).pow(2)
}

fn luminance(c: [u8; 3]) -> i32 {
    (2126 * i32::from(c[0]) + 7152 * i32::from(c[1]) + 722 * i32::from(c[2])) / 10_000
}

fn scale(c: [u8; 3], k: f32) -> [u8; 3] {
    [
        (f32::from(c[0]) * k).round().clamp(0.0, 255.0) as u8,
        (f32::from(c[1]) * k).round().clamp(0.0, 255.0) as u8,
        (f32::from(c[2]) * k).round().clamp(0.0, 255.0) as u8,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dominant(c: Color) -> usize {
        let (r, g, b) = (c.red(), c.green(), c.blue());
        if r >= g && r >= b {
            0
        } else if g >= b {
            1
        } else {
            2
        }
    }

    #[test]
    fn a_grey_cover_gives_three_greys() {
        let img = image::RgbImage::from_pixel(8, 8, image::Rgb([120, 120, 120]));
        let palette = from_image(&image::DynamicImage::ImageRgb8(img));
        for c in palette.colors {
            assert_eq!(
                (c.red(), c.green(), c.blue()),
                (c.red(), c.red(), c.red()),
                "{c:?}"
            );
        }
        // Dark first, so the gradient reads top to bottom.
        assert!(palette.colors[0].red() < palette.colors[1].red());
    }

    #[test]
    fn a_colourful_cover_keeps_its_hues() {
        let mut img = image::RgbImage::new(12, 12);
        for (x, y, px) in img.enumerate_pixels_mut() {
            *px = match (x < 6, y < 6) {
                (true, true) => image::Rgb([220, 40, 40]),
                (false, true) => image::Rgb([40, 190, 70]),
                (true, false) => image::Rgb([50, 70, 210]),
                (false, false) => image::Rgb([245, 245, 245]),
            };
        }
        let palette = from_image(&image::DynamicImage::ImageRgb8(img));
        let mut hues: Vec<usize> = palette.colors.iter().map(|c| dominant(*c)).collect();
        hues.sort_unstable();
        hues.dedup();
        assert_eq!(hues, vec![0, 1, 2], "{:?}", palette.colors);
    }

    #[test]
    fn a_pale_cover_is_deepened_for_the_type() {
        let img = image::RgbImage::from_pixel(8, 8, image::Rgb([246, 224, 236]));
        let palette = from_image(&image::DynamicImage::ImageRgb8(img));
        for c in palette.colors {
            assert!(
                luminance([c.red(), c.green(), c.blue()]) <= MAX_LUMA,
                "{c:?}"
            );
        }
    }

    #[test]
    fn no_cover_is_the_neutral_ink() {
        assert_eq!(of(&Cover::None), NEUTRAL);
        assert_eq!(of(&Cover::Bundled(0)), NEUTRAL);
        assert_eq!(of(&Cover::Bundled(9)), NEUTRAL);
        assert_eq!(of(&Cover::File("/nonexistent/cover.jpg".into())), NEUTRAL);
    }

    #[test]
    fn every_bundled_cover_has_a_signature() {
        for id in 1..=8u8 {
            let palette = of(&Cover::Bundled(id));
            assert_ne!(palette, NEUTRAL, "cover {id} decoded to the fallback");
            let tone = |c: slint::Color| {
                2126 * i32::from(c.red()) + 7152 * i32::from(c.green()) + 722 * i32::from(c.blue())
            };
            assert!(
                tone(palette.colors[0]) <= tone(palette.colors[1]),
                "cover {id} is not ordered dark first"
            );
        }
    }
}
