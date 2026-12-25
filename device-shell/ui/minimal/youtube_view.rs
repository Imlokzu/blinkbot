use super::youtube::Youtube;
use slint::{Model, ModelRc, VecModel};
fn sync<T: Clone + PartialEq + 'static>(
    model: ModelRc<T>,
    rows: impl Iterator<Item = T>,
    install: impl FnOnce(ModelRc<T>),
) {
    if let Some(data) = model.as_any().downcast_ref::<VecModel<T>>() {
        let mut len = 0;
        for (i, row) in rows.enumerate() {
            if i >= data.row_count() {
                data.push(row);
            } else if data.row_data(i).as_ref() != Some(&row) {
                data.set_row_data(i, row);
            }
            len += 1;
        }
        while data.row_count() > len {
            data.remove(data.row_count() - 1);
        }
    } else {
        install(ModelRc::new(VecModel::from(rows.collect::<Vec<_>>())));
    }
}

pub fn show(ui: &crate::System, screen: &Youtube) {
    let f = screen.frame();
    ui.set_youtube_state(crate::YoutubeFrame {
        grow: f.grow as f32,
        page: f.page as f32,
        bar: f.bar as f32,
        held: f.held as f32,
        knock: f.knock as f32,
        press: f.press as f32,
        dark: f.dark as f32,
        pan: f.pan as f32,
        position: f.position as f32,
        progress: f.progress as f32,
        film: f.film,
        pick: f.pick,
        shot: f.shot,
        preview: f.preview,
        subtitle: f.subtitle,
        playing: f.playing,
        title: f.title.into(),
        caption: f.caption.into(),
    });
    sync(
        ui.get_youtube_films(),
        f.films.into_iter().map(|r| crate::YoutubeFilm {
            title: r.title.into(),
            by: r.by.into(),
            duration: r.duration.into(),
            progress: r.progress as f32,
            picture: r.picture,
        }),
        |m| ui.set_youtube_films(m),
    );
    sync(
        ui.get_youtube_rows(),
        f.rows.into_iter().map(|r| crate::YoutubeRow {
            y: r.y as f32,
            size: r.size as f32,
            alpha: r.alpha as f32,
            secondary: r.secondary as f32,
            category: r.category,
            option: r.option,
            right: r.right,
            active: r.active,
        }),
        |m| ui.set_youtube_rows(m),
    );
    sync(
        ui.get_youtube_elapsed(),
        f.elapsed.into_iter().map(|r| r.into()),
        |m| ui.set_youtube_elapsed(m),
    );
    sync(
        ui.get_youtube_duration(),
        f.duration.into_iter().map(|r| r.into()),
        |m| ui.set_youtube_duration(m),
    );
}
