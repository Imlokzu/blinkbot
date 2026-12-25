use super::quick::Quick;
pub fn show(ui: &crate::System, screen: &Quick) {
    let f = screen.frame();
    ui.set_quick_state(crate::QuickFrame {
        panel: f.panel as f32,
        volume: f.volume as f32,
        brightness: f.brightness as f32,
        grow_v: f.grow_v as f32,
        grow_b: f.grow_b as f32,
        wifi: f.wifi,
        dnd: f.dnd,
        pop_w: f.pop_w as f32,
        pop_d: f.pop_d as f32,
        eye_w: f.eye_w as f32,
        eye_h: f.eye_h as f32,
        gaze: f.gaze as f32,
        clock: f.clock.into(),
    });
}
