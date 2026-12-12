//! The launcher's saved layout: `~/.config/blink/launcher.json` and the
//! owner's wallpapers in `~/.config/blink/wallpapers/`.
//!
//! Home's edit mode (`ui/launcher.slint`) changes the `Launcher` global.
//! Done writes the file, Cancel puts back the layout that was there when
//! the long press started, and the file is read at start, so the launcher
//! the owner arranged is still there after a restart.
//!
//! The JSON is written here and read back with the keys written here, so a
//! file the owner edited by hand keeps loading as long as it has the same
//! shape; anything else in it is ignored rather than fatal. A missing or
//! broken file falls back to the defaults in `ui/launcher.slint`.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use slint::{ComponentHandle, Model, ModelRc, VecModel};

use crate::{AppWindow, ClockOptions, HomeWidget, Launcher, Theme};

/// The row's card widths, matching `ui/screens/home.slint`: a wide card is
/// 288 px, the face 80 px, everything else 144 px, with 12 px gaps.
const WIDE_W: f32 = 288.0;
const FACE_W: f32 = 80.0;
const CARD_W: f32 = 144.0;
const GAP: f32 = 12.0;
/// How many clock faces `ui/clock.slint` draws (styles 0..=19); a saved
/// style outside that range falls back to the nearest one.
const CLOCK_STYLES: i32 = 20;
/// Version 3 replaces faces in place. Keeping this table explicit prevents a
/// later picker reorder from silently changing the owner's saved choice.
const LEGACY_CLOCK_REPLACEMENTS: [i32; 12] = [
    0,  // Metal -> Glass Edge Metal
    1,  // Thin -> Quiet AOD / Ledger
    2,  // Bold -> Monument
    3,  // Segmented
    4,  // Analog -> Big Numeral Analog
    5,  // Italic -> Transit
    6,  // Stacked -> Overlap
    7,  // Station
    8,  // Duo -> Outline Duo
    9,  // Dots -> Dots Grid
    10, // Flip
    11, // Swiss
];

fn migrate_clock(clock: i32, version: i32) -> i32 {
    let slot = clock.clamp(0, if version < 3 { 11 } else { CLOCK_STYLES - 1 });
    if version < 3 {
        LEGACY_CLOCK_REPLACEMENTS[slot as usize]
    } else {
        slot
    }
}
/// The row runs 24 px in from each side of the content area.
const ROW_MARGIN: f32 = 48.0;

/// What the file holds: the clock style, the background, and the row.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    clock: i32,
    colors: [i32; 20],
    variants: [i32; 20],
    /// The dark mode's wallpaper (`background` in the file, as before).
    background: i32,
    /// The light mode's wallpaper (`background_light`, since version 2).
    background_light: i32,
    widgets: Vec<(i32, bool)>,
}

/// Wallpapers `ui/launcher.slint` knows: 0..=8 scenes and the owner's own,
/// 9..=13 the photos.
const BACKGROUNDS: i32 = 14;
/// The photo defaults: ridges at night, mist by day.
const DARK_DEFAULT: i32 = 9;
const LIGHT_DEFAULT: i32 = 12;

impl Default for Layout {
    /// The same defaults as `ui/launcher.slint`, so a missing file and an
    /// empty one look the same.
    fn default() -> Self {
        Self {
            clock: 0,
            colors: [0; 20],
            variants: [0; 20],
            background: DARK_DEFAULT,
            background_light: LIGHT_DEFAULT,
            widgets: vec![(0, true), (1, false), (3, false)],
        }
    }
}

pub fn config_dir() -> Option<PathBuf> {
    // Tests run the real app wiring: they must neither load the owner's own
    // launcher (a fourth widget moves every card the tests tap) nor write it.
    if cfg!(test) {
        return None;
    }
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .map(|dir| dir.join("blink"))
}

fn layout_path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join("launcher.json"))
}

fn wallpaper_dir() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join("wallpapers"))
}

fn card_w(kind: i32, wide: bool) -> f32 {
    if wide {
        WIDE_W
    } else if kind == 4 {
        FACE_W
    } else {
        CARD_W
    }
}

fn row_w(widgets: &[(i32, bool)]) -> f32 {
    let cards: f32 = widgets
        .iter()
        .map(|(kind, wide)| card_w(*kind, *wide))
        .sum();
    let gaps = GAP * (widgets.len().saturating_sub(1)) as f32;
    cards + gaps
}

/// Whether `widgets` still fits the content area next to the dock.
fn fits(widgets: &[(i32, bool)], content_w: f32) -> bool {
    row_w(widgets) <= content_w - ROW_MARGIN
}

/// The layout as it is on screen now.
fn current(ui: &AppWindow) -> Layout {
    let launcher = ui.global::<Launcher<'_>>();
    let model = launcher.get_widgets();
    let widgets = (0..model.row_count())
        .filter_map(|i| model.row_data(i))
        .map(|w| (w.kind, w.wide))
        .collect();
    Layout {
        clock: launcher.get_clock_style().clamp(0, CLOCK_STYLES - 1),
        colors: std::array::from_fn(|i| {
            ui.global::<ClockOptions<'_>>()
                .get_colors()
                .row_data(i)
                .unwrap_or(0)
                .clamp(0, 7)
        }),
        variants: std::array::from_fn(|i| {
            ui.global::<ClockOptions<'_>>()
                .get_variants()
                .row_data(i)
                .unwrap_or(0)
                .clamp(0, 1)
        }),
        background: launcher.get_background(),
        background_light: launcher.get_background_light(),
        widgets,
    }
}

/// Puts a layout on screen (start, or Cancel).
fn apply(ui: &AppWindow, layout: &Layout) {
    let launcher = ui.global::<Launcher<'_>>();
    launcher.set_clock_style(layout.clock.clamp(0, CLOCK_STYLES - 1));
    ui.global::<ClockOptions<'_>>()
        .set_colors(ModelRc::new(VecModel::from(layout.colors.to_vec())));
    ui.global::<ClockOptions<'_>>()
        .set_variants(ModelRc::new(VecModel::from(layout.variants.to_vec())));
    launcher.set_background(layout.background.clamp(0, BACKGROUNDS - 1));
    launcher.set_background_light(layout.background_light.clamp(0, BACKGROUNDS - 1));
    let widgets: Vec<HomeWidget> = layout
        .widgets
        .iter()
        .take(6)
        .map(|(kind, wide)| HomeWidget {
            kind: *kind,
            wide: *wide && *kind != 4,
        })
        .collect();
    launcher.set_widgets(ModelRc::new(VecModel::from(widgets)));
    launcher.set_selected(-1);
}

fn number_after(text: &str, key: &str) -> Option<i32> {
    let at = text.find(&format!("\"{key}\""))?;
    let rest = &text[at + key.len() + 2..];
    let rest = &rest[rest.find(':')? + 1..];
    let start = rest.find(|c: char| c == '-' || c.is_ascii_digit())?;
    let end = rest[start..]
        .find(|c: char| !(c == '-' || c.is_ascii_digit()))
        .map_or(rest.len(), |end| start + end);
    rest[start..end].parse().ok()
}

fn bool_after(text: &str, key: &str) -> bool {
    let Some(at) = text.find(&format!("\"{key}\"")) else {
        return false;
    };
    let rest = &text[at + key.len() + 2..];
    let rest = &rest[rest.find(':').map_or(0, |colon| colon + 1)..];
    rest.trim_start().starts_with("true")
}

fn widgets_after(text: &str) -> Vec<(i32, bool)> {
    let Some(at) = text.find("\"widgets\"") else {
        return Vec::new();
    };
    let rest = &text[at..];
    let Some(open) = rest.find('[') else {
        return Vec::new();
    };
    let Some(close) = rest[open..].find(']') else {
        return Vec::new();
    };
    let body = &rest[open + 1..open + close];
    let mut widgets = Vec::new();
    for object in body.split('{').skip(1) {
        let object = object.split('}').next().unwrap_or("");
        if let Some(kind) = number_after(object, "kind")
            && (0..7).contains(&kind)
        {
            widgets.push((kind, bool_after(object, "wide")));
        }
    }
    widgets
}

/// Version 4 stores one option per stable slot. Missing/invalid entries alone
/// default; a truncated array must not discard another face's valid choice.
fn options_after(text: &str, key: &str, max: i32) -> [i32; 20] {
    let mut options = [0; 20];
    let value = serde_json::from_str::<serde_json::Value>(text).ok();
    if let Some(values) = value
        .as_ref()
        .and_then(|v| v.get(key))
        .and_then(|v| v.as_array())
    {
        for (out, value) in options.iter_mut().zip(values) {
            *out = value.as_i64().unwrap_or(0).clamp(0, i64::from(max)) as i32;
        }
    }
    options
}

/// Reads a layout file; anything unreadable falls back to the defaults.
pub fn parse(text: &str) -> Layout {
    let defaults = Layout::default();
    let widgets = widgets_after(text);
    // A version 1 file has one background for both modes. Its 0 (the
    // mountains) was only ever the old default, so it moves to the new photo
    // default; any other choice the owner made is kept for the dark mode.
    let version = number_after(text, "version").unwrap_or(1);
    let background = match number_after(text, "background") {
        Some(0) if version < 2 => defaults.background,
        Some(b) => b.clamp(0, BACKGROUNDS - 1),
        None => defaults.background,
    };
    Layout {
        clock: number_after(text, "clock")
            .map_or(defaults.clock, |clock| migrate_clock(clock, version)),
        colors: if version >= 4 {
            options_after(text, "clock_colors", 7)
        } else {
            defaults.colors
        },
        variants: if version >= 4 {
            options_after(text, "clock_variants", 1)
        } else {
            defaults.variants
        },
        background,
        background_light: number_after(text, "background_light")
            .map_or(defaults.background_light, |b| b.clamp(0, BACKGROUNDS - 1)),
        widgets: if widgets.is_empty() {
            defaults.widgets
        } else {
            widgets
        },
    }
}

pub fn render(layout: &Layout) -> String {
    let mut out = String::from("{\n  \"version\": 5,\n");
    out.push_str(&format!("  \"clock\": {},\n", layout.clock));
    out.push_str(&format!("  \"clock_colors\": {:?},\n", layout.colors));
    out.push_str(&format!("  \"clock_variants\": {:?},\n", layout.variants));
    out.push_str(&format!("  \"background\": {},\n", layout.background));
    out.push_str(&format!(
        "  \"background_light\": {},\n",
        layout.background_light
    ));
    out.push_str("  \"widgets\": [\n");
    for (i, (kind, wide)) in layout.widgets.iter().enumerate() {
        out.push_str(&format!(
            "    {{ \"kind\": {kind}, \"wide\": {wide} }}{}\n",
            if i + 1 == layout.widgets.len() {
                ""
            } else {
                ","
            }
        ));
    }
    out.push_str("  ]\n}\n");
    out
}

fn save(path: &Path, layout: &Layout) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, render(layout))
}

/// The owner's own background: the first image in the wallpapers folder, so
/// dropping one file there is all it takes.
fn load_wallpaper(ui: &AppWindow) {
    let Some(dir) = wallpaper_dir() else { return };
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return;
    };
    let mut candidates: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| {
            matches!(
                path.extension()
                    .and_then(|ext| ext.to_str())
                    .map(|ext| ext.to_ascii_lowercase())
                    .as_deref(),
                Some("png" | "jpg" | "jpeg" | "webp")
            )
        })
        .collect();
    candidates.sort();
    let Some(path) = candidates.into_iter().next() else {
        return;
    };
    if let Ok(image) = slint::Image::load_from_path(&path) {
        let launcher = ui.global::<Launcher<'_>>();
        launcher.set_own_wallpaper(image);
        if let Ok(decoded) = image::open(&path) {
            let base = crate::media::palette::from_image(&decoded, true).colors[2];
            let pastel = |v: u8| (f32::from(v) * 0.35 + 255.0 * 0.65).round() as u8;
            let darken = |v: u8| (f32::from(v) * 0.7).round() as u8;
            let options = ui.global::<ClockOptions<'_>>();
            options.set_own_dark(slint::Color::from_rgb_u8(
                pastel(base.red()),
                pastel(base.green()),
                pastel(base.blue()),
            ));
            options.set_own_light(slint::Color::from_rgb_u8(
                darken(base.red()),
                darken(base.green()),
                darken(base.blue()),
            ));
        }
        let name = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("Own");
        launcher.set_own_name(slint::SharedString::from(name));
    }
}

/// Loads the saved layout, then wires Done / Cancel and the row's edits.
pub fn wire(ui: &AppWindow) {
    let saved = layout_path()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .map(|text| parse(&text))
        .unwrap_or_default();
    apply(ui, &saved);
    load_wallpaper(ui);
    // What Cancel returns to: the layout that was on screen when the edit
    // began, i.e. the last saved one.
    let snapshot = Rc::new(RefCell::new(saved));

    let launcher = ui.global::<Launcher<'_>>();

    {
        let ui_weak = ui.as_weak();
        let snapshot = Rc::clone(&snapshot);
        launcher.on_done(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let layout = current(&ui);
            if let Some(path) = layout_path() {
                let _ = save(&path, &layout);
            }
            *snapshot.borrow_mut() = layout;
            ui.global::<Launcher<'_>>().set_editing(false);
        });
    }

    {
        let ui_weak = ui.as_weak();
        let snapshot = Rc::clone(&snapshot);
        launcher.on_cancel(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            apply(&ui, &snapshot.borrow());
            ui.global::<Launcher<'_>>().set_editing(false);
        });
    }

    {
        let ui_weak = ui.as_weak();
        launcher.on_add_widget(move |kind| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let launcher = ui.global::<Launcher<'_>>();
            let model = launcher.get_widgets();
            let mut widgets: Vec<(i32, bool)> = (0..model.row_count())
                .filter_map(|i| model.row_data(i))
                .map(|w| (w.kind, w.wide))
                .collect();
            // One of each kind, and only what still fits the row.
            if widgets.iter().any(|(k, _)| *k == kind) || widgets.len() >= 6 {
                return;
            }
            widgets.push((kind, false));
            let content_w = ui.global::<Theme<'_>>().get_content_w();
            if !fits(&widgets, content_w) {
                return;
            }
            let picked = widgets.len() as i32 - 1;
            let items: Vec<HomeWidget> = widgets
                .iter()
                .map(|(kind, wide)| HomeWidget {
                    kind: *kind,
                    wide: *wide,
                })
                .collect();
            launcher.set_widgets(ModelRc::new(VecModel::from(items)));
            launcher.set_selected(picked);
        });
    }

    {
        let ui_weak = ui.as_weak();
        launcher.on_remove_widget(move |index| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let launcher = ui.global::<Launcher<'_>>();
            let model = launcher.get_widgets();
            let mut widgets: Vec<(i32, bool)> = (0..model.row_count())
                .filter_map(|i| model.row_data(i))
                .map(|w| (w.kind, w.wide))
                .collect();
            let index = index.max(0) as usize;
            if index >= widgets.len() {
                return;
            }
            widgets.remove(index);
            let items: Vec<HomeWidget> = widgets
                .iter()
                .map(|(kind, wide)| HomeWidget {
                    kind: *kind,
                    wide: *wide,
                })
                .collect();
            launcher.set_widgets(ModelRc::new(VecModel::from(items)));
            launcher.set_selected((index as i32).clamp(-1, widgets.len() as i32 - 1));
        });
    }

    {
        let ui_weak = ui.as_weak();
        launcher.on_move_widget(move |from, to| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let launcher = ui.global::<Launcher<'_>>();
            let model = launcher.get_widgets();
            let mut widgets: Vec<(i32, bool)> = (0..model.row_count())
                .filter_map(|i| model.row_data(i))
                .map(|w| (w.kind, w.wide))
                .collect();
            let (from, to) = (from.max(0) as usize, to.max(0) as usize);
            if from >= widgets.len() || to >= widgets.len() || from == to {
                return;
            }
            let moved = widgets.remove(from);
            widgets.insert(to, moved);
            let items: Vec<HomeWidget> = widgets
                .iter()
                .map(|(kind, wide)| HomeWidget {
                    kind: *kind,
                    wide: *wide,
                })
                .collect();
            launcher.set_widgets(ModelRc::new(VecModel::from(items)));
            launcher.set_selected(to as i32);
        });
    }

    {
        let ui_weak = ui.as_weak();
        launcher.on_toggle_wide(move |index| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let launcher = ui.global::<Launcher<'_>>();
            let model = launcher.get_widgets();
            let mut widgets: Vec<(i32, bool)> = (0..model.row_count())
                .filter_map(|i| model.row_data(i))
                .map(|w| (w.kind, w.wide))
                .collect();
            let index = index.max(0) as usize;
            // The face is never wide: an 80 px capsule has no room for it.
            if index >= widgets.len() || widgets[index].0 == 4 {
                return;
            }
            // One wide card at a time, and only when the row still fits.
            let make_wide = !widgets[index].1;
            let mut next = widgets.clone();
            if make_wide {
                for widget in &mut next {
                    widget.1 = false;
                }
            }
            next[index].1 = make_wide;
            let content_w = ui.global::<Theme<'_>>().get_content_w();
            if !fits(&next, content_w) {
                return;
            }
            widgets = next;
            let items: Vec<HomeWidget> = widgets
                .iter()
                .map(|(kind, wide)| HomeWidget {
                    kind: *kind,
                    wide: *wide,
                })
                .collect();
            launcher.set_widgets(ModelRc::new(VecModel::from(items)));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_clock_choices_migrate_to_their_replacements_and_stay_saved() {
        // An old selection must not drift to its neighbor, including unchanged faces.
        for version in [1, 2, 3, 4] {
            for old in 0..12 {
                let saved = format!(
                    r#"{{"version":{version},"clock":{old},"background":10,"background_light":13,"widgets":[{{"kind":2,"wide":false}}]}}"#
                );
                let migrated = parse(&saved);
                assert_eq!(migrated.clock, old, "version {version}, slot {old}");
                assert_eq!((migrated.background, migrated.background_light), (10, 13));
                assert_eq!(migrated.widgets, vec![(2, false)]);
                let written = render(&migrated);
                assert_eq!(number_after(&written, "version"), Some(5));
                assert_eq!(parse(&written), migrated);
            }
        }
    }

    #[test]
    fn version_four_options_are_padded_without_changing_existing_faces() {
        let old = parse(
            r#"{"version":4,"clock":11,"clock_colors":[1,2,3,4,5,6,7,1,2,3,4,5],"clock_variants":[1,1,1,1,1,1,1,1,1,1,1,1]}"#,
        );
        assert_eq!(&old.colors[..12], &[1, 2, 3, 4, 5, 6, 7, 1, 2, 3, 4, 5]);
        assert_eq!(&old.colors[12..], &[0; 8]);
        assert_eq!(&old.variants[12..], &[0; 8]);
        assert_eq!(parse(&render(&old)), old);
        for slot in 12..20 {
            let mut layout = old.clone();
            layout.clock = slot;
            layout.colors[slot as usize] = 5;
            layout.variants[slot as usize] = 1;
            assert_eq!(parse(&render(&layout)), layout);
        }
    }

    #[test]
    fn appended_slots_survive_save_load_and_reach_the_ui() {
        // Match the walkthrough tests: the generated scene needs more stack
        // than the test harness's default two megabytes.
        std::thread::Builder::new()
            .stack_size(16 * 1024 * 1024)
            .spawn(check_appended_slots)
            .expect("spawn UI test")
            .join()
            .expect("appended slot UI test failed");
    }

    fn check_appended_slots() {
        i_slint_backend_testing::init_no_event_loop();
        let ui = AppWindow::new().expect("AppWindow::new failed");
        let path =
            std::env::temp_dir().join(format!("blink-clock-slots-{}.json", std::process::id()));
        assert_eq!(ui.global::<Launcher<'_>>().get_clock_styles(), CLOCK_STYLES);
        for slot in 12..20 {
            // Select through the same global as the picker, then exercise the
            // actual persistence boundary rather than only render/parse.
            ui.global::<Launcher<'_>>().set_clock_style(slot);
            let selected = current(&ui);
            save(&path, &selected).expect("save appended clock slot");
            let loaded = parse(&std::fs::read_to_string(&path).expect("read saved layout"));
            ui.global::<Launcher<'_>>().set_clock_style(0);
            apply(&ui, &loaded);
            assert_eq!(loaded, selected);
            assert_eq!(ui.global::<Launcher<'_>>().get_clock_style(), slot);
        }
        std::fs::remove_file(path).expect("remove test layout");
    }

    #[test]
    fn defaults_match_the_slint_global() {
        let layout = Layout::default();
        assert_eq!(layout.clock, 0);
        assert_eq!(layout.background, 9, "dark: the ridges photo");
        assert_eq!(layout.background_light, 12, "light: the mist photo");
        assert_eq!(layout.widgets, vec![(0, true), (1, false), (3, false)]);
        assert!(
            fits(&layout.widgets, 744.0),
            "the default row fits the dock"
        );
    }

    #[test]
    fn a_wide_card_leaves_room_for_three_smalls() {
        let widgets = vec![(0, true), (1, false), (2, false), (4, false)];
        assert!(fits(&widgets, 744.0), "{}", row_w(&widgets));
        let widgets = vec![(1, false), (2, false), (3, false), (4, false)];
        assert!(fits(&widgets, 744.0), "{}", row_w(&widgets));
        let widgets = vec![(0, true), (1, false), (2, false), (3, false), (5, false)];
        assert!(!fits(&widgets, 744.0), "five cards must not fit");
    }

    #[test]
    fn a_written_layout_reads_back() {
        let layout = Layout {
            clock: 10,
            colors: [3, 1, 2, 7, 5, 4, 6, 0, 2, 1, 7, 3, 6, 5, 4, 3, 2, 1, 7, 6],
            variants: [0, 0, 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 1, 0, 1, 0, 1, 0],
            background: 0,
            background_light: 13,
            widgets: vec![(0, true), (2, false), (5, false)],
        };
        assert_eq!(parse(&render(&layout)), layout);
    }

    #[test]
    fn a_broken_file_falls_back_to_the_defaults() {
        assert_eq!(parse(""), Layout::default());
        assert_eq!(parse("{ not json at all"), Layout::default());
        // Out-of-range values are clamped, not fatal.
        let parsed =
            parse("{ \"clock\": 99, \"background\": -4, \"widgets\": [ { \"kind\": 2 } ] }");
        assert_eq!(parsed.clock, 11);
        assert_eq!(parsed.background, 0);
        assert_eq!(parsed.widgets, vec![(2, false)]);
    }

    #[test]
    fn a_version_1_file_gets_the_photo_wallpapers() {
        // The old default (the mountains) moves to the new photo defaults...
        let old = parse("{ \"version\": 1, \"clock\": 3, \"background\": 0, \"widgets\": [] }");
        assert_eq!(
            (old.background, old.background_light),
            (DARK_DEFAULT, LIGHT_DEFAULT)
        );
        assert_eq!(old.clock, 3);
        // ...but a scene the owner chose stays theirs for the dark mode.
        let chosen = parse("{ \"version\": 1, \"background\": 6, \"widgets\": [] }");
        assert_eq!(
            (chosen.background, chosen.background_light),
            (6, LIGHT_DEFAULT)
        );
    }

    #[test]
    fn partial_and_invalid_face_options_are_isolated_and_legacy_is_neutral() {
        let parsed = parse(
            r#"{"version":4,"clock":4,"clock_colors":[3,99,-8,"bad",7],"clock_variants":[1,9,-2,null,1]}"#,
        );
        assert_eq!(
            parsed.colors,
            [3, 7, 0, 0, 7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
        );
        assert_eq!(
            parsed.variants,
            [1, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
        );
        assert_eq!(parse(&render(&parsed)), parsed);
        let legacy = parse(r#"{"version":3,"clock":3,"clock_colors":[6]}"#);
        assert_eq!(legacy.colors, [0; 20]);
        assert_eq!(legacy.variants, [0; 20]);
    }
}
