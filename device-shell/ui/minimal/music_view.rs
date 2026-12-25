use super::music::Music;
use slint::{Model, ModelRc, VecModel};

fn sync<T: Clone + PartialEq + 'static>(
    current: ModelRc<T>,
    install: impl FnOnce(ModelRc<T>),
    rows: impl Iterator<Item = T>,
) {
    let Some(model) = current.as_any().downcast_ref::<VecModel<T>>() else {
        install(ModelRc::new(VecModel::from(rows.collect::<Vec<_>>())));
        return;
    };
    let mut count = 0;
    for (i, row) in rows.enumerate() {
        if i >= model.row_count() {
            model.push(row);
        } else if model.row_data(i).as_ref() != Some(&row) {
            model.set_row_data(i, row);
        }
        count += 1;
    }
    while model.row_count() > count {
        model.remove(model.row_count() - 1);
    }
}

pub fn show(ui: &crate::System, screen: &Music) {
    let f = screen.frame();
    ui.set_music_state(crate::MusicFrame {
        playing: f.playing,
        look: f.look,
        big: f.big as f32,
        controls: f.controls as f32,
        held: f.held as f32,
        floating: f.floating as f32,
        main: f.main as f32,
        compact: f.compact as f32,
        wide: f.wide as f32,
        buttons: f.buttons as f32,
        picker: f.picker as f32,
        progress: f.progress as f32,
        progress_y: f.progress_y as f32,
        progress_w: f.progress_w as f32,
        progress_h: f.progress_h as f32,
        fill: f.fill as f32,
        elapsed: f.elapsed.into(),
        remaining: f.remaining.into(),
        duration: f.duration.into(),
        title: f.title.into(),
        artist: f.artist.into(),
        caption: f.caption.into(),
        credit: f.credit.into(),
        red: f.red,
        green: f.green,
        blue: f.blue,
        arc: f.arc.into(),
    });
    sync(
        ui.get_music_digits(),
        |m| ui.set_music_digits(m),
        f.digits.into_iter().map(slint::SharedString::from),
    );
    sync(
        ui.get_music_art(),
        |m| ui.set_music_art(m),
        f.art.into_iter().map(|r| crate::MusicArt {
            art: r.art,
            cx: r.cx as f32,
            cy: r.cy as f32,
            size: r.size as f32,
            roundness: r.roundness as f32,
            ball: r.ball as f32,
            angle: r.angle as f32,
            alpha: r.alpha as f32,
            record: r.record,
            sleeve: r.sleeve,
            label: r.label,
            shade: r.shade,
            ring: r.ring,
        }),
    );
    sync(
        ui.get_music_wave(),
        |m| ui.set_music_wave(m),
        f.wave.into_iter().map(|r| crate::MusicWave {
            left: r.left as f32,
            cy: r.cy as f32,
            extent: r.extent as f32,
            alpha: r.alpha as f32,
            red: r.red,
            green: r.green,
            blue: r.blue,
        }),
    );
    sync(
        ui.get_music_words(),
        |m| ui.set_music_words(m),
        f.words.into_iter().map(|r| crate::MusicWords {
            title: r.title.into(),
            first: r.first.into(),
            second: r.second.into(),
            artist: r.artist.into(),
            alpha: r.alpha as f32,
            dx: r.dx as f32,
            dy: r.dy as f32,
        }),
    );
    sync(
        ui.get_music_keys(),
        |m| ui.set_music_keys(m),
        f.keys.into_iter().map(|r| crate::MusicKey {
            kind: r.kind,
            cx: r.cx as f32,
            cy: r.cy as f32,
            scale: r.scale as f32,
            alpha: r.alpha as f32,
        }),
    );
}
