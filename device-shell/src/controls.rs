//! Shared Control Center layout and transactional customization.
//! Device values stay in Device / SettingsState / Media; this file owns only tiles.
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use serde::{Deserialize, Serialize};
use slint::{ComponentHandle, Model, ModelRc, VecModel};

use crate::{AppWindow, ControlCell, Controls};

const COLS: usize = 5;
const ROWS: usize = 3;
const KINDS: i32 = 9;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Layout {
    version: u32,
    tiles: Vec<i32>,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            version: 1,
            tiles: (0..KINDS).collect(),
        }
    }
}

fn span(kind: i32) -> (usize, usize) {
    match kind {
        0 => (2, 2),
        1 | 2 => (1, 2),
        _ => (1, 1),
    }
}

// Backtrack on the fifteen-cell board rather than allowing first-fit holes to
// push a tall tile below the screen after reordering. There are only nine tiles.
fn place(tiles: &[i32], index: usize, occupied: u16, cells: &mut Vec<ControlCell>) -> bool {
    if index == tiles.len() {
        return true;
    }
    let (w, h) = span(tiles[index]);
    for row in 0..=ROWS - h {
        for col in 0..=COLS - w {
            let mut mask = 0u16;
            for y in row..row + h {
                for x in col..col + w {
                    mask |= 1 << (y * COLS + x);
                }
            }
            if occupied & mask != 0 {
                continue;
            }
            cells.push(ControlCell {
                kind: tiles[index],
                column: col as i32,
                row: row as i32,
                columns: w as i32,
                rows: h as i32,
            });
            if place(tiles, index + 1, occupied | mask, cells) {
                return true;
            }
            cells.pop();
        }
    }
    false
}

fn presentation(tiles: &[i32], show_media: bool) -> Vec<ControlCell> {
    let kinds: Vec<_> = tiles
        .iter()
        .copied()
        .filter(|kind| show_media || *kind != 0)
        .collect();
    let mut cells = Vec::with_capacity(kinds.len());
    place(&kinds, 0, 0, &mut cells);
    cells
}

fn parse(text: &str) -> Layout {
    let Ok(mut layout) = serde_json::from_str::<Layout>(text) else {
        return Layout::default();
    };
    if layout.version != 1 {
        return Layout::default();
    }
    let mut seen = 0u16;
    layout.tiles.retain(|kind| {
        if !(0..KINDS).contains(kind) || seen & (1 << kind) != 0 {
            return false;
        }
        seen |= 1 << kind;
        true
    });
    layout
}

fn path() -> Option<PathBuf> {
    crate::launcher::config_dir().map(|dir| dir.join("controls.json"))
}

fn save(path: &Path, layout: &Layout) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let temporary = path.with_extension("json.tmp");
    let text = serde_json::to_vec_pretty(layout)?;
    std::fs::write(&temporary, text)?;
    if let Err(error) = std::fs::rename(&temporary, path) {
        let _ = std::fs::remove_file(&temporary);
        return Err(error);
    }
    Ok(())
}

fn current(ui: &AppWindow) -> Layout {
    Layout {
        version: 1,
        tiles: ui
            .global::<Controls<'_>>()
            .get_tiles()
            .iter()
            .map(|tile| tile.kind)
            .collect(),
    }
}

fn apply(ui: &AppWindow, layout: &Layout) {
    let mut cells = Vec::with_capacity(layout.tiles.len());
    if !place(&layout.tiles, 0, 0, &mut cells) {
        return;
    }
    ui.global::<Controls<'_>>()
        .set_tiles(ModelRc::new(VecModel::from(cells)));
    ui.global::<Controls<'_>>()
        .set_included(ModelRc::new(VecModel::from(
            (0..KINDS)
                .map(|kind| layout.tiles.contains(&kind))
                .collect::<Vec<_>>(),
        )));
}

pub fn wire(ui: &AppWindow) {
    let saved = path()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .map(|text| parse(&text))
        .unwrap_or_default();
    apply(ui, &saved);
    let snapshot = Rc::new(RefCell::new(saved));
    let controls = ui.global::<Controls<'_>>();
    controls.on_presentation(|tiles, show_media| {
        let kinds: Vec<_> = tiles.iter().map(|tile| tile.kind).collect();
        ModelRc::new(VecModel::from(presentation(&kinds, show_media)))
    });
    controls.on_hit_test(|tiles, x, y| {
        tiles
            .iter()
            .position(|tile| {
                let left = tile.column as f32 * 112.0;
                let top = tile.row as f32 * 112.0;
                x >= left
                    && x < left + tile.columns as f32 * 112.0 - 12.0
                    && y >= top
                    && y < top + tile.rows as f32 * 112.0 - 12.0
            })
            .map_or(-1, |index| index as i32)
    });
    {
        let weak = ui.as_weak();
        let snapshot = Rc::clone(&snapshot);
        controls.on_begin(move || {
            let Some(ui) = weak.upgrade() else { return };
            if ui.global::<Controls<'_>>().get_editing() {
                return;
            }
            *snapshot.borrow_mut() = current(&ui);
            ui.global::<Controls<'_>>().set_error(false);
            ui.global::<Controls<'_>>().set_editing(true);
        });
    }
    {
        let weak = ui.as_weak();
        let snapshot = Rc::clone(&snapshot);
        controls.on_done(move || {
            let Some(ui) = weak.upgrade() else { return };
            if !ui.global::<Controls<'_>>().get_editing() {
                return;
            }
            let layout = current(&ui);
            if let Some(path) = path() {
                if let Err(error) = save(&path, &layout) {
                    eprintln!("device-shell: could not save controls: {error}");
                    ui.global::<Controls<'_>>().set_error(true);
                    return;
                }
            }
            *snapshot.borrow_mut() = layout;
            ui.global::<Controls<'_>>().set_editing(false);
            ui.global::<Controls<'_>>().set_tray(false);
        });
    }
    {
        let weak = ui.as_weak();
        controls.on_cancel(move || {
            let Some(ui) = weak.upgrade() else { return };
            apply(&ui, &snapshot.borrow());
            let controls = ui.global::<Controls<'_>>();
            controls.set_editing(false);
            controls.set_tray(false);
            controls.set_error(false);
        });
    }
    {
        let weak = ui.as_weak();
        controls.on_remove(move |index| {
            let Some(ui) = weak.upgrade() else { return };
            if !ui.global::<Controls<'_>>().get_editing() {
                return;
            }
            let mut layout = current(&ui);
            if index < 0 || index as usize >= layout.tiles.len() {
                return;
            }
            layout.tiles.remove(index as usize);
            apply(&ui, &layout);
        });
    }
    {
        let weak = ui.as_weak();
        controls.on_add(move |kind| {
            let Some(ui) = weak.upgrade() else { return };
            if !ui.global::<Controls<'_>>().get_editing() {
                return;
            }
            let mut layout = current(&ui);
            if !(0..KINDS).contains(&kind) || layout.tiles.contains(&kind) {
                return;
            }
            layout.tiles.push(kind);
            apply(&ui, &layout);
            ui.global::<Controls<'_>>().set_tray(false);
        });
    }
    {
        let weak = ui.as_weak();
        controls.on_reorder(move |from, to| {
            let Some(ui) = weak.upgrade() else { return };
            if !ui.global::<Controls<'_>>().get_editing() {
                return;
            }
            let mut layout = current(&ui);
            if from < 0
                || to < 0
                || from as usize >= layout.tiles.len()
                || to as usize >= layout.tiles.len()
                || from == to
            {
                return;
            }
            let tile = layout.tiles.remove(from as usize);
            layout.tiles.insert(to as usize, tile);
            apply(&ui, &layout);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_presentation_hides_media_without_changing_saved_order() {
        let layout = Layout::default();
        let idle = presentation(&layout.tiles, false);
        assert_eq!(idle.len(), 8);
        assert!(idle.iter().all(|cell| cell.kind != 0));
        assert_eq!((idle[0].column, idle[0].row), (0, 0));
        let active = presentation(&layout.tiles, true);
        assert_eq!(active.len(), 9);
        assert_eq!(active[0].kind, 0);
        assert_eq!(layout.tiles, (0..KINDS).collect::<Vec<_>>());
        assert!(presentation(&[], false).is_empty());
        assert!(presentation(&[0], false).is_empty());
    }

    #[test]
    fn persistence_roundtrip_and_invalid_files() {
        let dir = std::env::temp_dir().join(format!("blink-controls-{}", std::process::id()));
        let path = dir.join("controls.json");
        let layout = Layout {
            version: 1,
            tiles: vec![3, 0, 8, 2],
        };
        save(&path, &layout).unwrap();
        assert_eq!(parse(&std::fs::read_to_string(&path).unwrap()), layout);
        assert!(!path.with_extension("json.tmp").exists());
        assert_eq!(parse("broken"), Layout::default());
        assert_eq!(parse(r#"{"version":2,"tiles":[]}"#), Layout::default());
        assert_eq!(
            parse(r#"{"version":1,"tiles":[3,3,99,-1,0]}"#).tiles,
            vec![3, 0]
        );
        assert!(parse(r#"{"version":1,"tiles":[]}"#).tiles.is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn every_tile_order_fits_without_overlap() {
        fn permutations(tiles: &mut [i32], index: usize) {
            if index == tiles.len() {
                let mut cells = Vec::new();
                assert!(place(tiles, 0, 0, &mut cells), "{tiles:?}");
                return;
            }
            for next in index..tiles.len() {
                tiles.swap(index, next);
                permutations(tiles, index + 1);
                tiles.swap(index, next);
            }
        }
        // Toggle kinds share geometry: permutations of the three large tiles
        // and six identical 1x1 tiles cover every distinct packing order.
        fn orders(prefix: &mut Vec<i32>, remaining: &mut [usize; 4]) {
            if prefix.len() == 9 {
                assert!(place(prefix, 0, 0, &mut Vec::new()), "{prefix:?}");
                return;
            }
            for kind in 0..4 {
                if remaining[kind] == 0 {
                    continue;
                }
                remaining[kind] -= 1;
                prefix.push(kind as i32);
                orders(prefix, remaining);
                prefix.pop();
                remaining[kind] += 1;
            }
        }
        orders(&mut Vec::new(), &mut [1, 1, 1, 6]);
        permutations(&mut [0, 1, 2, 3], 0);
    }
}
