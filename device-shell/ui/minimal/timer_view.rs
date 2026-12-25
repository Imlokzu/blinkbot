use super::timer::{Phase, Timer};
use slint::{Model, ModelRc, SharedString, VecModel};

pub fn show(ui: &crate::System, timer: &Timer) {
    let seconds = timer.seconds();
    let (minutes, rest) = (seconds / 60 % 60, seconds % 60);
    let text = if seconds >= 3600 {
        format!("{}:{minutes:02}:{rest:02}", seconds / 3600)
    } else {
        format!("{minutes:02}:{rest:02}")
    };
    let digits: Vec<SharedString> = text.chars().map(|c| c.to_string().into()).collect();
    if !ui.get_timer_digits().iter().eq(digits.iter().cloned()) {
        ui.set_timer_digits(ModelRc::new(VecModel::from(digits)));
    }
    let lifts = ui.get_timer_lifts();
    if lifts.row_count() != timer.ribs.lift.len() {
        let rows: Vec<f32> = timer.ribs.lift.iter().map(|r| r.x as f32).collect();
        ui.set_timer_lifts(ModelRc::new(VecModel::from(rows)));
    } else {
        for (i, rib) in timer.ribs.lift.iter().enumerate() {
            let value = rib.x as f32;
            if lifts.row_data(i) != Some(value) {
                lifts.set_row_data(i, value);
            }
        }
    }
    let held = timer.phase == Phase::Pulling;
    let head = if held { timer.ribs.head.x } else { timer.lit.x };
    ui.set_timer_state(crate::TimerFrame {
        face: timer.face.x as f32,
        grip: timer.grip.x as f32,
        head: head.clamp(0.0, (timer.ribs.lift.len() - 1) as f64) as f32,
        lit: timer.lit.x as f32,
        dim: timer.dim.x as f32,
        controls: timer.controls.x as f32,
        held,
        paused: timer.phase == Phase::Paused,
        active: seconds > 0,
        finished: timer.phase == Phase::Finished,
        hint: !timer.touched,
    });
}
