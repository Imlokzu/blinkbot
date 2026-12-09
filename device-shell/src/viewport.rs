//! Window-to-canvas geometry, shared by the CLI driver and resize tests.
pub const DESIGN_HEIGHT: f32 = 480.0;

pub fn canvas_point(x: f32, y: f32, window_height: f32) -> (f32, f32) {
    let scale = window_height / DESIGN_HEIGHT;
    (x / scale, y / scale)
}

pub fn parse_size(value: &str) -> Result<(u32, u32), String> {
    let (width, height) = value.split_once('x').ok_or("expected WIDTHxHEIGHT")?;
    let width: u32 = width.parse().map_err(|_| "invalid window width")?;
    let height: u32 = height.parse().map_err(|_| "invalid window height")?;
    if !(640..=7680).contains(&width) || !(360..=4320).contains(&height) {
        return Err("window size must be between 640x360 and 7680x4320".into());
    }
    Ok((width, height))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canvas_conversion_preserves_edges_and_slider_positions() {
        assert_eq!(canvas_point(28.0, 240.0, 480.0), (28.0, 240.0));
        assert_eq!(canvas_point(42.0, 360.0, 720.0), (28.0, 240.0));
        assert_eq!(canvas_point(600.0, 630.0, 720.0), (400.0, 420.0));
        let (width, height) = canvas_point(1280.0, 720.0, 720.0);
        assert!((width - 853.3333).abs() < 0.001);
        assert_eq!(height, DESIGN_HEIGHT);
    }

    #[test]
    fn sizes_are_explicit_and_bounded() {
        assert_eq!(parse_size("1280x720"), Ok((1280, 720)));
        for bad in ["0x0", "1280", "1280x", "-1x720", "999999x720"] {
            assert!(parse_size(bad).is_err(), "{bad}");
        }
    }
}
