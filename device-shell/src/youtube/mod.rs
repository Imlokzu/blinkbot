//! YouTube + YouTube Music service with in-process libmpv software rendering
//! off the Slint UI thread.

pub mod client;
pub mod cookies;
pub mod diagnostics;
pub mod error;
mod frames;
mod handover;
pub mod lyrics;
pub mod mpv;
mod mpv_native;
pub mod ryd;
pub mod sponsorblock;
pub mod thumbs;
pub mod types;
pub mod ytdlp;

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use slint::{
    ComponentHandle, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, Timer,
    TimerMode, VecModel, Weak,
};

use crate::{
    AppWindow, ChannelItemModel, ChapterItemModel, CommentItemModel, LyricLineModel,
    MusicAlbumModel, MusicState, MusicTrackModel, PlaylistItemModel, Route, SettingsState, Shell,
    SponsorMarkerModel, VideoCardModel, VideoState, YoutubeDiagnostics, YoutubeIssueModel,
};

use client::YoutubeClient;
use cookies::CookieStatus;
use lyrics::LyricsCache;
use mpv::MpvController;
use ryd::RydClient;
use sponsorblock::SponsorBlockClient;
use types::{
    ChannelEntry, ChannelPageData, ChapterEntry, CommentEntry, FeedCategory, LyricsPayload,
    MpvStatus, MusicSearchFilterKind, PlaylistEntry, SponsorSegment, VideoDetailsData,
    VideoItemData, VideoPrefs, VideoSearchFilter, VoteCounts, YtmAlbumCard, YtmTrack,
    format_compact_count, format_duration, format_subscribers, format_video_count, format_views,
};

/// Commands sent from the UI thread to the background YouTube/mpv worker.
#[derive(Clone, Debug)]
enum Cmd {
    Retry(usize),
    RefreshDiagnostics,
    ReloadCookies,
    SignOutCookies,
    UpdatePrefs(VideoPrefs),
    FetchHomeFeed(FeedCategory),
    SearchVideo {
        query: String,
        filter: VideoSearchFilter,
    },
    OpenVideo {
        vid: String,
        title: String,
        channel: String,
        secs: u32,
        thumb_url: String,
    },
    PlayCurrentVideo {
        vid: String,
        quality_idx: i32,
        audio_only: bool,
        start_secs: Option<f64>,
    },
    SwitchQuality {
        vid: String,
        quality_idx: i32,
    },
    SwitchResolved {
        generation: u64,
        result: Result<types::ResolvedStream, String>,
    },
    CancelSwitch,
    OpenChannel {
        cid: String,
    },
    LoadComments {
        sort_idx: i32,
        ctoken: Option<String>,
        visitor_data: Option<String>,
    },
    LoadSubscriptions,
    LoadLibrary,
    FetchYtmHome,
    SearchYtm {
        query: String,
        filter: MusicSearchFilterKind,
    },
    OpenYtmAlbum {
        id: String,
        is_playlist: bool,
    },
    PlayYtmTrack {
        track: YtmTrack,
    },
    LoadLyrics {
        vid: String,
        title: String,
        artist: String,
        duration_secs: u32,
    },
    MpvPause(bool),
    MpvSeekAbs(f64),
    MpvSeekRel(f64),
    MpvVolume(f64),
    MpvMute(bool),
    MpvSpeed(f64),
    MpvAudioOnly(bool),
    MpvSubtitles(i32),
    MpvStop,
    PollMpv,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ImageSlotKind {
    VideoThumb,
    VideoAvatar,
    ChannelBanner,
    MusicCover,
}

impl Cmd {
    fn dispatchable(&self, media_ready: bool) -> bool {
        media_ready
            || !matches!(
                self,
                Self::MpvPause(_)
                    | Self::MpvSeekAbs(_)
                    | Self::MpvSeekRel(_)
                    | Self::MpvVolume(_)
                    | Self::MpvMute(_)
                    | Self::MpvSpeed(_)
                    | Self::MpvAudioOnly(_)
                    | Self::MpvSubtitles(_)
                    | Self::MpvStop
                    | Self::PollMpv
            )
    }
    fn ui_operation(&self) -> Option<(usize, &'static str)> {
        Some(match self {
            Self::FetchHomeFeed(_) => (0, "video_home"),
            Self::SearchVideo { .. } => (1, "video_search"),
            Self::OpenVideo { .. } => (2, "video_details"),
            Self::PlayCurrentVideo { .. } => (3, "video_play"),
            Self::OpenChannel { .. } => (4, "video_channel"),
            Self::LoadComments { .. } => (5, "video_comments"),
            Self::LoadSubscriptions => (6, "video_subscriptions"),
            Self::LoadLibrary => (7, "video_library"),
            Self::FetchYtmHome => (9, "music_home"),
            Self::SearchYtm { .. } => (10, "music_search"),
            Self::OpenYtmAlbum { .. } => (11, "music_album"),
            Self::PlayYtmTrack { .. } => (12, "music_play"),
            Self::LoadLyrics { .. } => (13, "lyrics"),
            _ => return None,
        })
    }
}

/// Shared non-UI state guarded for quick coordination between UI callbacks and worker.
struct SharedState {
    prefs: VideoPrefs,
    current_details: Option<VideoDetailsData>,
    current_segments: Vec<SponsorSegment>,
    skipped_uuids: HashSet<String>,
    last_skip_notice: Option<String>,
    current_vid: String,
    current_duration_secs: u32,
    watch_progress: HashMap<String, f32>,
    local_history: Vec<VideoItemData>,
    active_media_is_music: bool,
    ytm_queue: Vec<YtmTrack>,
    ytm_queue_idx: usize,
}

impl SharedState {
    fn new(prefs: VideoPrefs) -> Self {
        Self {
            prefs,
            current_details: None,
            current_segments: Vec::new(),
            skipped_uuids: HashSet::new(),
            last_skip_notice: None,
            current_vid: String::new(),
            current_duration_secs: 0,
            watch_progress: HashMap::new(),
            local_history: Vec::new(),
            active_media_is_music: false,
            ytm_queue: Vec::new(),
            ytm_queue_idx: 0,
        }
    }
}

/// Keeps the background worker and UI timers alive for the lifetime of `AppWindow`.
pub struct YoutubeHandle {
    tx: mpsc::Sender<Cmd>,
    _poll_timer: Timer,
    _frame_timer: Timer,
}

impl YoutubeHandle {
    #[allow(dead_code)]
    pub fn fetch_home_feed(&self, category: FeedCategory) {
        let _ = self.tx.send(Cmd::FetchHomeFeed(category));
    }

    #[allow(dead_code)]
    pub fn shutdown(&self) {
        let _ = self.tx.send(Cmd::MpvStop);
    }
}

/// Wires YouTube + YouTube Music backends and embedded libmpv into `AppWindow`.
pub fn wire(ui: &AppWindow) -> YoutubeHandle {
    let prefs = client::load_prefs();
    let shared = Arc::new(Mutex::new(SharedState::new(prefs.clone())));

    // Sync initial preferences to Slint globals.
    {
        let vs = ui.global::<VideoState<'_>>();
        vs.set_sponsorblock_on(prefs.sponsorblock_enabled);
        vs.set_show_dislikes(prefs.show_dislikes);
        vs.set_cookie_browser(prefs.cookie_browser);
        let ss = ui.global::<SettingsState<'_>>();
        ss.set_skip_segments(prefs.sponsorblock_enabled);
        ss.set_skip_cats((prefs.skip_categories.len() as i32).clamp(2, 5));
        ss.set_announce_skip(prefs.announce_skip);
        ss.set_show_dislikes(prefs.show_dislikes);
        ss.set_proxy_thumbs(prefs.proxy_thumbs);
        ss.set_yt_cookies_path(SharedString::from(
            cookies::default_cookies_path().display().to_string(),
        ));
    }

    let (tx, rx) = mpsc::channel::<Cmd>();
    let ui_weak = ui.as_weak();
    let frames = Arc::new(Mutex::new(Arc::new(frames::FramePipeline::default())));
    let worker_frames = frames.clone();
    let frame_timer = Timer::default();
    {
        let ui_weak = ui.as_weak();
        let mut generation = 0;
        let tx = tx.clone();
        let mut was_playback = false;
        frame_timer.start(TimerMode::Repeated, frames::FRAME_INTERVAL, move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let route = ui.global::<Shell<'_>>().get_route();
            let playback = matches!(
                route,
                Route::VideoWatch | Route::VideoPlayer | Route::VideoSettings
            );
            if was_playback && !playback {
                let _ = tx.send(Cmd::CancelSwitch);
            }
            was_playback = playback;
            let frames = frames.lock().unwrap().clone();
            let vs = ui.global::<VideoState<'_>>();
            let watch = ui.global::<Shell<'_>>().get_route() == Route::VideoWatch;
            frames.request_size(if watch { 400 } else { 800 }, if watch { 225 } else { 480 });
            let (current, media) = frames.source();
            if current != generation
                || media.as_ref() != vs.get_current_vid().as_str()
                || vs.get_audio_only()
                || !frames.ready.load(std::sync::atomic::Ordering::Acquire)
            {
                vs.set_has_video_frame(false);
                if current != generation {
                    vs.set_video_frame(Image::default());
                }
                generation = current;
            }
            if let Some(frame) = frames.take_latest() {
                if frame.generation == current
                    && frame.media.as_ref() == vs.get_current_vid().as_str()
                    && !vs.get_audio_only()
                {
                    if !vs.get_has_video_frame() {
                        diagnostics::record(
                            "mpv_frame",
                            frame.media.as_ref(),
                            Instant::now(),
                            None,
                        );
                    }
                    vs.set_video_frame(Image::from_rgba8(frame.pixels.clone()));
                    vs.set_has_video_frame(true);
                    vs.set_loading(false);
                }
                frames.recycle(frame);
            }
        });
    }
    let shared_worker = Arc::clone(&shared);
    let tx_worker = tx.clone();

    // Background worker thread with tokio runtime.
    let _ = thread::Builder::new()
        .name("youtube-worker".into())
        .spawn(move || {
            let rt = match tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
            {
                Ok(r) => r,
                Err(e) => {
                    let reason = format!("YouTube runtime initialization failed: {e}");
                    diagnostics::record("video_home", "", Instant::now(), Some(&reason));
                    diagnostics::record("music_home", "", Instant::now(), Some(&reason));
                    publish_outcome(&ui_weak, Some((0, "video_home")), 0);
                    publish_outcome(&ui_weak, Some((9, "music_home")), 0);
                    return;
                }
            };
            rt.block_on(worker_loop(
                rx,
                tx_worker,
                ui_weak,
                shared_worker,
                worker_frames,
            ));
        });

    // Poll mpv status/progress every 250 ms when active playback is underway.
    let poll_timer = Timer::default();
    {
        let tx_poll = tx.clone();
        let shared_poll = Arc::clone(&shared);
        poll_timer.start(TimerMode::Repeated, Duration::from_millis(250), move || {
            let active = shared_poll
                .lock()
                .map(|s| !s.current_vid.is_empty())
                .unwrap_or(false);
            if active {
                let _ = tx_poll.send(Cmd::PollMpv);
            }
        });
    }

    let dg = ui.global::<YoutubeDiagnostics<'_>>();
    dg.set_issues(ModelRc::new(VecModel::from(vec![
        YoutubeIssueModel::default(
        );
        14
    ])));
    {
        let tx = tx.clone();
        dg.on_retry(move |idx| {
            if idx >= 0 {
                let _ = tx.send(Cmd::Retry(idx as usize));
            }
        });
    }
    {
        let tx = tx.clone();
        dg.on_refresh(move || {
            let _ = tx.send(Cmd::RefreshDiagnostics);
        });
    }
    let _ = tx.send(Cmd::RefreshDiagnostics);
    wire_video_callbacks(ui, &tx, &shared);
    wire_music_callbacks(ui, &tx, &shared);
    wire_settings_callbacks(ui, &tx, &shared);

    // Initial cookie check + home feed load (skipped in unit tests so tests stay offline/fast).
    let auto_fetch = !cfg!(test) && std::env::var_os("BLINK_NO_AUTO_FETCH").is_none();
    if auto_fetch {
        let _ = tx.send(Cmd::ReloadCookies);
        let _ = tx.send(Cmd::FetchHomeFeed(FeedCategory::All));
        // The music screens open on live YouTube Music: load its Continue and
        // Mixes rows at start, so no sample catalog shows on first sight.
        let _ = tx.send(Cmd::FetchYtmHome);
        let _ = tx.send(Cmd::PollMpv);
    }

    YoutubeHandle {
        tx,
        _poll_timer: poll_timer,
        _frame_timer: frame_timer,
    }
}

fn wire_video_callbacks(ui: &AppWindow, tx: &mpsc::Sender<Cmd>, shared: &Arc<Mutex<SharedState>>) {
    let vs = ui.global::<VideoState<'_>>();

    {
        let tx = tx.clone();
        vs.on_request_feed(move |chip| {
            let _ = tx.send(Cmd::FetchHomeFeed(FeedCategory::from_index(chip)));
        });
    }
    {
        let tx = tx.clone();
        vs.on_request_search(move |query, filter| {
            let _ = tx.send(Cmd::SearchVideo {
                query: query.to_string(),
                filter: VideoSearchFilter::from_index(filter),
            });
        });
    }
    {
        let tx = tx.clone();
        let ui_weak = ui.as_weak();
        vs.on_open_video(move |vid, _cid, title, channel, secs, thumb_url| {
            if let Some(ui) = ui_weak.upgrade() {
                let vs = ui.global::<VideoState<'_>>();
                vs.set_current_vid(vid.clone());
                vs.set_current_title(title.clone());
                vs.set_loading(true);
                vs.set_buffering(false);
                vs.set_switching_quality(false);
                vs.set_current_channel(channel.clone());
                vs.set_duration_secs(secs.max(1));
                vs.set_progress(0.0);
                vs.set_playing(false);
                vs.set_buffered(0.0);
                vs.set_subtitle_text(SharedString::default());
                vs.set_has_video_frame(false);
                vs.set_has_current_thumb(false);
            }
            let _ = tx.send(Cmd::OpenVideo {
                vid: vid.to_string(),
                title: title.to_string(),
                channel: channel.to_string(),
                secs: secs.max(0) as u32,
                thumb_url: thumb_url.to_string(),
            });
        });
    }
    {
        let tx = tx.clone();
        let ui_weak = ui.as_weak();
        let shared = Arc::clone(shared);
        vs.on_play_current(move |audio_only| {
            let Some(ui) = ui_weak.upgrade() else { return };
            let vs = ui.global::<VideoState<'_>>();
            let vid = vs.get_current_vid().to_string();
            let q_idx = vs.get_quality_idx();
            let start = if vs.get_progress() > 0.02 && vs.get_progress() < 0.96 {
                Some(f64::from(vs.get_progress()) * f64::from(vs.get_duration_secs()))
            } else {
                None
            };
            if let Ok(mut s) = shared.lock() {
                s.active_media_is_music = false;
                s.current_vid = vid.clone();
                s.current_duration_secs = vs.get_duration_secs().max(0) as u32;
            }
            let _ = tx.send(Cmd::PlayCurrentVideo {
                vid,
                quality_idx: q_idx,
                audio_only,
                start_secs: start,
            });
        });
    }
    {
        let tx = tx.clone();
        vs.on_open_channel(move |cid, _name| {
            let _ = tx.send(Cmd::OpenChannel {
                cid: cid.to_string(),
            });
        });
    }
    {
        let tx = tx.clone();
        let shared = Arc::clone(shared);
        vs.on_load_comments(move |sort_idx| {
            let (ctoken, visitor) = shared
                .lock()
                .ok()
                .and_then(|s| {
                    s.current_details.as_ref().map(|d| {
                        let tok = if sort_idx == 1 {
                            d.latest_comments_token.clone()
                        } else {
                            d.top_comments_token.clone()
                        };
                        (tok, d.visitor_data.clone())
                    })
                })
                .unwrap_or((None, None));
            let _ = tx.send(Cmd::LoadComments {
                sort_idx,
                ctoken,
                visitor_data: visitor,
            });
        });
    }
    {
        let tx = tx.clone();
        vs.on_load_subscriptions(move || {
            let _ = tx.send(Cmd::LoadSubscriptions);
        });
    }
    {
        let tx = tx.clone();
        vs.on_load_library(move || {
            let _ = tx.send(Cmd::LoadLibrary);
        });
    }
    {
        let tx = tx.clone();
        let ui_weak = ui.as_weak();
        vs.on_player_toggle_play(move || {
            if let Some(ui) = ui_weak.upgrade() {
                let playing = ui.global::<VideoState<'_>>().get_playing();
                // VideoState invokes this before flipping its local playing flag.
                let _ = tx.send(Cmd::MpvPause(playing));
            }
        });
    }
    {
        let tx = tx.clone();
        let ui_weak = ui.as_weak();
        vs.on_player_seek_abs(move |p| {
            if let Some(ui) = ui_weak.upgrade() {
                let dur = f64::from(ui.global::<VideoState<'_>>().get_duration_secs().max(1));
                let _ = tx.send(Cmd::MpvSeekAbs(f64::from(p.clamp(0.0, 1.0)) * dur));
            }
        });
    }
    {
        let tx = tx.clone();
        vs.on_player_seek_rel(move |delta| {
            let _ = tx.send(Cmd::MpvSeekRel(f64::from(delta)));
        });
    }
    {
        let tx = tx.clone();
        vs.on_player_set_muted(move |muted| {
            let _ = tx.send(Cmd::MpvMute(muted));
        });
    }
    {
        let tx = tx.clone();
        vs.on_player_set_speed(move |idx| {
            let speed = match idx {
                0 => 0.75,
                2 => 1.25,
                3 => 1.5,
                4 => 2.0,
                _ => 1.0,
            };
            let _ = tx.send(Cmd::MpvSpeed(speed));
        });
    }
    {
        let tx = tx.clone();
        let ui_weak = ui.as_weak();
        vs.on_player_set_quality(move |q_idx| {
            if let Some(ui) = ui_weak.upgrade() {
                let vs = ui.global::<VideoState<'_>>();
                if vs.get_audio_only() {
                    return;
                }
                vs.set_switching_quality(true);
                vs.set_quality_unavailable(false);
                let _ = tx.send(Cmd::SwitchQuality {
                    vid: vs.get_current_vid().to_string(),
                    quality_idx: q_idx,
                });
            }
        });
    }
    {
        let tx = tx.clone();
        vs.on_player_set_subtitles(move |sub_idx| {
            let _ = tx.send(Cmd::MpvSubtitles(sub_idx));
        });
    }
    {
        let tx = tx.clone();
        vs.on_player_set_audio_only(move |audio_only| {
            let _ = tx.send(Cmd::MpvAudioOnly(audio_only));
        });
    }
    {
        let tx = tx.clone();
        let ui_weak = ui.as_weak();
        let shared = Arc::clone(shared);
        vs.on_player_skip_active_segment(move || {
            let Some(ui) = ui_weak.upgrade() else { return };
            let vs = ui.global::<VideoState<'_>>();
            let pos = f64::from(vs.get_progress()) * f64::from(vs.get_duration_secs().max(1));
            let target = shared.lock().ok().and_then(|mut s| {
                let seg = sponsorblock::segment_at(pos, &s.current_segments).cloned();
                if let Some(seg) = seg {
                    if !seg.uuid.is_empty() {
                        s.skipped_uuids.insert(seg.uuid.clone());
                    }
                    Some(seg.end)
                } else {
                    None
                }
            });
            if let Some(end_secs) = target {
                let dur = f64::from(vs.get_duration_secs().max(1));
                vs.set_progress((end_secs / dur) as f32);
                vs.set_sponsor_can_manual_skip(false);
                let _ = tx.send(Cmd::MpvSeekAbs(end_secs));
            }
        });
    }
    {
        let tx = tx.clone();
        let ui_weak = ui.as_weak();
        let shared = Arc::clone(shared);
        vs.on_player_next(move || {
            let next_vid = shared.lock().ok().and_then(|s| {
                s.current_details
                    .as_ref()
                    .and_then(|d| d.related.first().cloned())
            });
            if let Some(item) = next_vid
                && let Some(ui) = ui_weak.upgrade()
            {
                let vs = ui.global::<VideoState<'_>>();
                vs.set_current_vid(SharedString::from(item.id.as_str()));
                vs.set_current_title(SharedString::from(item.title.as_str()));
                vs.set_current_channel(SharedString::from(item.channel_name.as_str()));
                vs.set_duration_secs(item.duration_secs.max(1) as i32);
                vs.set_progress(0.0);
                let q_idx = vs.get_quality_idx();
                let audio_only = vs.get_audio_only();
                let _ = tx.send(Cmd::OpenVideo {
                    vid: item.id.clone(),
                    title: item.title.clone(),
                    channel: item.channel_name.clone(),
                    secs: item.duration_secs,
                    thumb_url: item.thumb_url.clone(),
                });
                let _ = tx.send(Cmd::PlayCurrentVideo {
                    vid: item.id,
                    quality_idx: q_idx,
                    audio_only,
                    start_secs: None,
                });
            }
        });
    }
    {
        let tx = tx.clone();
        let ui_weak = ui.as_weak();
        vs.on_prefs_changed(move || {
            if let Some(ui) = ui_weak.upgrade() {
                let prefs = read_prefs_from_ui(&ui);
                let _ = tx.send(Cmd::UpdatePrefs(prefs));
            }
        });
    }
    {
        let ui_weak = ui.as_weak();
        vs.on_pop_search_char(move || {
            if let Some(ui) = ui_weak.upgrade() {
                let vs = ui.global::<VideoState<'_>>();
                let mut q = vs.get_search_query().to_string();
                q.pop();
                vs.set_search_query(SharedString::from(q.as_str()));
            }
        });
    }
}

fn wire_music_callbacks(ui: &AppWindow, tx: &mpsc::Sender<Cmd>, shared: &Arc<Mutex<SharedState>>) {
    let ms = ui.global::<MusicState<'_>>();
    {
        let tx = tx.clone();
        ms.on_toggle_yt_source(move |enabled| {
            if enabled {
                let _ = tx.send(Cmd::FetchYtmHome);
            }
        });
    }
    {
        let tx = tx.clone();
        ms.on_search_ytm(move |query, filter| {
            let _ = tx.send(Cmd::SearchYtm {
                query: query.to_string(),
                filter: MusicSearchFilterKind::from_index(filter),
            });
        });
    }
    {
        let tx = tx.clone();
        let shared = Arc::clone(shared);
        ms.on_open_ytm_album(move |id, is_playlist, _title, _sub, _cover| {
            let _ = &shared;
            let _ = tx.send(Cmd::OpenYtmAlbum {
                id: id.to_string(),
                is_playlist,
            });
        });
    }
    {
        let tx = tx.clone();
        let ui_weak = ui.as_weak();
        ms.on_play_ytm_track(move |id, title, artists, album, secs, cover_url| {
            if let Some(ui) = ui_weak.upgrade() {
                let m = ui.global::<MusicState<'_>>();
                m.set_yt_source(true);
                m.set_current_track_id(id.clone());
                m.set_track_title(title.clone());
                m.set_track_artist(artists.clone());
                m.set_track_album(album.clone());
                m.set_duration_secs(secs.max(0));
                m.set_duration_text(SharedString::from(if secs > 0 {
                    format_duration(secs as u32)
                } else {
                    String::new()
                }));
                m.set_elapsed_secs(0.0);
                m.set_elapsed_text(SharedString::from("0:00"));
                m.set_progress(0.0);
                m.set_playing(true);
            }
            let _ = tx.send(Cmd::PlayYtmTrack {
                track: YtmTrack {
                    id: id.to_string(),
                    title: title.to_string(),
                    artists: artists.to_string(),
                    album: album.to_string(),
                    album_id: None,
                    duration_secs: secs.max(0) as u32,
                    duration_text: if secs > 0 {
                        format_duration(secs as u32)
                    } else {
                        String::new()
                    },
                    cover_url: cover_url.to_string(),
                },
            });
        });
    }
    {
        let tx = tx.clone();
        let ui_weak = ui.as_weak();
        ms.on_playback_toggle(move || {
            if let Some(ui) = ui_weak.upgrade() {
                let m = ui.global::<MusicState<'_>>();
                if m.get_yt_source() {
                    let _ = tx.send(Cmd::MpvPause(!m.get_playing()));
                }
            }
        });
    }
    {
        let tx = tx.clone();
        let ui_weak = ui.as_weak();
        ms.on_playback_seek(move |p| {
            if let Some(ui) = ui_weak.upgrade() {
                let m = ui.global::<MusicState<'_>>();
                if m.get_yt_source() {
                    let dur = f64::from(m.get_duration_secs().max(1));
                    let _ = tx.send(Cmd::MpvSeekAbs(f64::from(p.clamp(0.0, 1.0)) * dur));
                }
            }
        });
    }
    {
        let tx = tx.clone();
        let ui_weak = ui.as_weak();
        ms.on_playback_volume(move |v| {
            if let Some(ui) = ui_weak.upgrade()
                && ui.global::<MusicState<'_>>().get_yt_source()
            {
                let _ = tx.send(Cmd::MpvVolume(f64::from(v.clamp(0.0, 1.0)) * 100.0));
            }
        });
    }
    {
        let tx = tx.clone();
        let shared = Arc::clone(shared);
        let ui_weak = ui.as_weak();
        ms.on_playback_step(move |delta| {
            let next_track = shared.lock().ok().and_then(|mut s| {
                if s.ytm_queue.is_empty() {
                    return None;
                }
                let len = s.ytm_queue.len() as isize;
                let next = (s.ytm_queue_idx as isize + delta as isize).rem_euclid(len) as usize;
                s.ytm_queue_idx = next;
                s.ytm_queue.get(next).cloned()
            });
            if let Some(track) = next_track {
                if let Some(ui) = ui_weak.upgrade() {
                    let m = ui.global::<MusicState<'_>>();
                    m.set_current_track_id(SharedString::from(track.id.as_str()));
                    m.set_track_title(SharedString::from(track.title.as_str()));
                    m.set_track_artist(SharedString::from(track.artists.as_str()));
                    m.set_track_album(SharedString::from(track.album.as_str()));
                    m.set_duration_secs(track.duration_secs.max(0) as i32);
                    m.set_duration_text(SharedString::from(track.duration_text.as_str()));
                    m.set_elapsed_secs(0.0);
                    m.set_progress(0.0);
                    m.set_playing(true);
                }
                let _ = tx.send(Cmd::PlayYtmTrack { track });
            }
        });
    }
    {
        let tx = tx.clone();
        ms.on_load_lyrics(move |vid, title, artist, secs| {
            let _ = tx.send(Cmd::LoadLyrics {
                vid: vid.to_string(),
                title: title.to_string(),
                artist: artist.to_string(),
                duration_secs: secs.max(0) as u32,
            });
        });
    }
    {
        let ui_weak = ui.as_weak();
        ms.on_pop_search_char(move || {
            if let Some(ui) = ui_weak.upgrade() {
                let ms = ui.global::<MusicState<'_>>();
                let mut q = ms.get_ytm_search_query().to_string();
                q.pop();
                ms.set_ytm_search_query(SharedString::from(q.as_str()));
            }
        });
    }
}

fn wire_settings_callbacks(
    ui: &AppWindow,
    tx: &mpsc::Sender<Cmd>,
    _shared: &Arc<Mutex<SharedState>>,
) {
    let ss = ui.global::<SettingsState<'_>>();
    {
        let tx = tx.clone();
        ss.on_reload_yt_cookies(move || {
            let _ = tx.send(Cmd::ReloadCookies);
        });
    }
    {
        let tx = tx.clone();
        ss.on_sign_out_yt(move || {
            let _ = tx.send(Cmd::SignOutCookies);
        });
    }
    {
        let tx = tx.clone();
        let ui_weak = ui.as_weak();
        ss.on_video_prefs_changed(move || {
            if let Some(ui) = ui_weak.upgrade() {
                let prefs = read_prefs_from_ui(&ui);
                let _ = tx.send(Cmd::UpdatePrefs(prefs));
            }
        });
    }
}

fn read_prefs_from_ui(ui: &AppWindow) -> VideoPrefs {
    let ss = ui.global::<SettingsState<'_>>();
    let vs = ui.global::<VideoState<'_>>();
    // VideoSettingsScreen toggles `VideoState.sponsorblock-on`, while SettingsVideoPane
    // toggles both. Sync from whichever changed.
    let sb = ss.get_skip_segments() && vs.get_sponsorblock_on();
    VideoPrefs {
        sponsorblock_enabled: sb,
        skip_categories: sponsorblock::categories_for_preset(ss.get_skip_cats()),
        announce_skip: ss.get_announce_skip(),
        show_dislikes: ss.get_show_dislikes(),
        proxy_thumbs: ss.get_proxy_thumbs(),
        cookie_browser: vs.get_cookie_browser(),
    }
}

async fn worker_loop(
    rx: mpsc::Receiver<Cmd>,
    _tx_self: mpsc::Sender<Cmd>,
    ui_weak: Weak<AppWindow>,
    shared: Arc<Mutex<SharedState>>,
    surface: Arc<Mutex<Arc<frames::FramePipeline>>>,
) {
    let cache_dir = thumbs::cache_root();
    let thumbs_dir = thumbs::default_thumbs_dir();
    let rp_storage = cache_dir.join("rustypipe");
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .user_agent("Mozilla/5.0 (Linux; Android 12) AppleWebKit/537.36")
        .build()
        .unwrap_or_else(|_| reqwest::Client::new());

    let mut yt = match YoutubeClient::new(&rp_storage) {
        Ok(c) => c,
        Err(e) => {
            diagnostics::record("video_home", "", Instant::now(), Some(&e));
            diagnostics::record("music_home", "", Instant::now(), Some(&e));
            publish_outcome(&ui_weak, Some((0, "video_home")), 0);
            publish_outcome(&ui_weak, Some((9, "music_home")), 0);
            return;
        }
    };
    let mut sb = SponsorBlockClient::new(http.clone());
    let mut ryd_client = RydClient::new(http.clone());
    let mut lyrics_cache = LyricsCache::new(http.clone());
    let mut mpv = MpvController::new(surface.lock().unwrap().clone());
    let mut pending: Option<handover::Handover<MpvController>> = None;
    let mut resolving: Option<tokio::task::JoinHandle<()>> = None;
    let active_feed_gen = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let mut feed_task: Option<tokio::task::JoinHandle<()>> = None;
    let mut switch_generation = 0u64;
    let mut active_quality = 0;
    let mut requested_quality = 0;
    let mut active_has_video = false;

    // libmpv is a runtime dependency. Report the existing dependency category
    // rather than launching a window-producing external player.
    {
        let missing = mpv.is_missing();
        if missing {
            diagnostics::record(
                "mpv_probe",
                "",
                Instant::now(),
                Some(mpv.unavailable_reason()),
            );
        }
        let _ = ui_weak.upgrade_in_event_loop(move |ui| {
            ui.global::<VideoState<'_>>().set_mpv_missing(missing);
            ui.global::<MusicState<'_>>().set_mpv_missing(missing);
            if missing {
                ui.global::<VideoState<'_>>()
                    .set_mpv_status_text(SharedString::from("mpv missing"));
            }
        });
    }

    let img_cache: Arc<std::sync::Mutex<HashMap<String, SharedPixelBuffer<Rgba8Pixel>>>> =
        Arc::new(std::sync::Mutex::new(HashMap::new()));
    let mut last_mpv_poll = Instant::now();
    let mut media_ready = false;
    let mut subtitle_tracks = Vec::new();
    let mut subtitle_idx = 0;
    let mut playback_speed = 1.0;

    let mut retry_commands: HashMap<usize, Cmd> = HashMap::new();
    while let Ok(cmd) = rx.recv() {
        let cmd = if let Cmd::Retry(idx) = cmd {
            // A user may have replaced the cookie file since the failed request.
            // Reload on an explicit retry; never retry requests automatically.
            let _ = tokio::time::timeout(Duration::from_secs(15), yt.reload_cookies()).await;
            match retry_commands.get(&idx) {
                Some(cmd) => cmd.clone(),
                None => continue,
            }
        } else {
            cmd
        };
        if let Cmd::MpvSpeed(speed) = &cmd {
            playback_speed = *speed;
        }
        if let Cmd::MpvSubtitles(idx) = &cmd {
            subtitle_idx = *idx;
        }
        // A failed resolve must never dispatch queued transport/settings to mpv.
        if !cmd.dispatchable(media_ready) {
            continue;
        }
        let ui_operation = cmd.ui_operation();
        let playback_operation = if shared
            .lock()
            .map(|s| s.active_media_is_music)
            .unwrap_or(false)
        {
            (12, "music_play")
        } else {
            (3, "video_play")
        };
        if let Some((idx, _)) = ui_operation {
            retry_commands.insert(idx, cmd.clone());
        }
        let started = Instant::now();
        let previous = diagnostics::sequence();
        match cmd {
            Cmd::CancelSwitch => {
                let was_switching = resolving.is_some() || pending.is_some();
                switch_generation += 1;
                if let Some(task) = resolving.take() {
                    task.abort();
                }
                pending = None;
                let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                    let state = ui.global::<VideoState<'_>>();
                    state.set_switching_quality(false);
                    if was_switching {
                        state.set_quality_idx(active_quality);
                    }
                });
            }
            Cmd::SwitchQuality { vid, quality_idx } => {
                if !media_ready {
                    let _ = ui_weak.upgrade_in_event_loop(|ui| {
                        ui.global::<VideoState<'_>>().set_switching_quality(false)
                    });
                    continue;
                }
                switch_generation += 1;
                if let Some(task) = resolving.take() {
                    task.abort();
                }
                pending = None;
                requested_quality = quality_idx;
                let generation = switch_generation;
                let tx = _tx_self.clone();
                let resolver = yt.clone();
                resolving = Some(tokio::spawn(async move {
                    let result = diagnostics::observe(
                        "video_switch_resolve",
                        &vid,
                        resolver.resolve_stream(
                            &vid,
                            if quality_idx == 3 { 360 } else { 480 },
                            false,
                        ),
                    )
                    .await;
                    let _ = tx.send(Cmd::SwitchResolved { generation, result });
                }));
            }
            Cmd::SwitchResolved { generation, result } => {
                if generation != switch_generation {
                    continue;
                }
                resolving = None;
                let result = result.and_then(|stream| {
                    let candidate_frames = Arc::new(frames::FramePipeline::default());
                    let size = mpv.frames().size();
                    candidate_frames.request_size(size.0, size.1);
                    let candidate = MpvController::new(candidate_frames);
                    candidate.prepare_muted()?;
                    let live = mpv.snapshot();
                    let vid = shared.lock().unwrap().current_vid.clone();
                    let url = stream
                        .video_url
                        .as_deref()
                        .ok_or_else(|| "No playable quality".to_owned())?;
                    let subtitle = selected_subtitle(&stream.subtitle_tracks, subtitle_idx);
                    candidate.load_media(
                        &vid,
                        url,
                        stream.audio_url.as_deref(),
                        subtitle.as_deref(),
                        false,
                        Some(live.position_secs + if live.paused { 0.0 } else { live.speed * 0.6 }),
                    )?;
                    candidate.set_speed(live.speed)?;
                    subtitle_tracks = stream.subtitle_tracks;
                    Ok(handover::Handover::new(candidate))
                });
                match result {
                    Ok(player) => pending = Some(player),
                    Err(error) => {
                        diagnostics::record("video_switch", "", started, Some(&error));
                        switch_failed(&ui_weak, active_quality);
                    }
                }
            }
            Cmd::Retry(_) => unreachable!(),
            Cmd::RefreshDiagnostics => {
                refresh_diagnostics(&ui_weak);
            }
            Cmd::ReloadCookies => {
                let status = tokio::time::timeout(Duration::from_secs(15), yt.reload_cookies())
                    .await
                    .unwrap_or_else(|_| CookieStatus::InvalidOrEmpty {
                        path: cookies::default_cookies_path(),
                        reason: "cookies reload timed out".into(),
                    });
                let cookie_error = match &status {
                    CookieStatus::SignedIn { .. } => None,
                    CookieStatus::InvalidOrEmpty { reason, .. } => {
                        Some(format!("cookies invalid - {reason}"))
                    }
                    CookieStatus::SignedOut { .. } => {
                        Some("cookies missing: not connected".to_owned())
                    }
                };
                diagnostics::record("cookies", "", started, cookie_error.as_deref());
                let signed_in = matches!(status, CookieStatus::SignedIn { .. });
                let status_label = match &status {
                    CookieStatus::SignedIn { cookie_count, .. } => {
                        format!("Signed in ({cookie_count} cookies)")
                    }
                    CookieStatus::InvalidOrEmpty { reason, .. } => diagnostics::redact(reason, 120),
                    CookieStatus::SignedOut { .. } => "Not connected".to_owned(),
                };
                let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                    let ss = ui.global::<SettingsState<'_>>();
                    ss.set_yt_connected(signed_in);
                    ss.set_ytm_connected(signed_in);
                    ss.set_yt_cookies_status(SharedString::from(status_label.as_str()));
                    let vs = ui.global::<VideoState<'_>>();
                    vs.set_subs_signed_in(signed_in);
                    vs.set_library_signed_in(signed_in);
                });
            }
            Cmd::SignOutCookies => {
                yt.sign_out().await;
                let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                    let ss = ui.global::<SettingsState<'_>>();
                    ss.set_yt_connected(false);
                    ss.set_ytm_connected(false);
                    ss.set_yt_cookies_status(SharedString::from("Signed out"));
                    let vs = ui.global::<VideoState<'_>>();
                    vs.set_subs_signed_in(false);
                    vs.set_library_signed_in(false);
                });
            }
            Cmd::UpdatePrefs(prefs) => {
                client::save_prefs(&prefs);
                if let Ok(mut s) = shared.lock() {
                    s.prefs = prefs.clone();
                }
                let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                    let vs = ui.global::<VideoState<'_>>();
                    vs.set_sponsorblock_on(prefs.sponsorblock_enabled);
                    vs.set_show_dislikes(prefs.show_dislikes);
                });
            }
            Cmd::FetchHomeFeed(cat) => {
                let generation =
                    active_feed_gen.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
                if let Some(prev_task) = feed_task.take() {
                    prev_task.abort();
                }
                let _ = ui_weak.upgrade_in_event_loop(|ui| {
                    ui.global::<VideoState<'_>>().set_feed_loading(true);
                });
                feed_task = Some(spawn_home_feed_task(
                    cat,
                    yt.clone(),
                    http.clone(),
                    thumbs_dir.clone(),
                    Arc::clone(&img_cache),
                    ui_weak.clone(),
                    Arc::clone(&shared),
                    Arc::clone(&active_feed_gen),
                    generation,
                ));
            }
            Cmd::SearchVideo { query, filter } => {
                let _ = ui_weak.upgrade_in_event_loop(|ui| {
                    ui.global::<VideoState<'_>>().set_search_loading(true);
                });
                match diagnostics::observe("video_search", "", yt.search_video_tab(&query, filter))
                    .await
                {
                    Ok((mut videos, channels, playlists)) => {
                        attach_watch_progress(&shared, &mut videos);
                        let v_ui = videos.clone();
                        let c_ui = channels.clone();
                        let p_ui = playlists.clone();
                        let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                            let vs = ui.global::<VideoState<'_>>();
                            vs.set_search_loading(false);
                            vs.set_search_videos(build_video_card_model(&v_ui));
                            vs.set_search_channels(build_channel_model(&c_ui));
                            vs.set_search_playlists(build_playlist_model(&p_ui));
                        });
                        spawn_video_list_images(
                            &http,
                            &thumbs_dir,
                            &img_cache,
                            &ui_weak,
                            &videos,
                            ImageTargetList::SearchVideos,
                        );
                        spawn_channel_avatars(
                            &http,
                            &thumbs_dir,
                            &img_cache,
                            &ui_weak,
                            &channels,
                            ChannelTargetList::SearchChannels,
                        );
                        spawn_playlist_thumbs(
                            &http,
                            &thumbs_dir,
                            &img_cache,
                            &ui_weak,
                            &playlists,
                            PlaylistTargetList::SearchPlaylists,
                        );
                    }
                    Err(_) => {
                        let _ = ui_weak.upgrade_in_event_loop(|ui| {
                            ui.global::<VideoState<'_>>().set_search_loading(false);
                        });
                    }
                }
            }
            Cmd::OpenVideo {
                vid,
                title,
                channel,
                secs,
                thumb_url,
            } => {
                switch_generation += 1;
                if let Some(task) = resolving.take() {
                    task.abort();
                }
                pending = None;
                if media_ready {
                    let _ = mpv.stop();
                }
                media_ready = false;
                if let Ok(mut s) = shared.lock() {
                    s.current_vid = vid.clone();
                    s.current_duration_secs = secs;
                    s.current_segments.clear();
                    s.skipped_uuids.clear();
                    s.last_skip_notice = None;
                }
                let prefs = shared.lock().map(|s| s.prefs.clone()).unwrap_or_default();

                // The Up Next column shows its spinner only while this runs.
                let _ = ui_weak.upgrade_in_event_loop(|ui| {
                    let vs = ui.global::<VideoState<'_>>();
                    vs.set_up_next_loading(true);
                    vs.set_up_next_failed(false);
                    vs.set_playback_failed(false);
                    let issues = ui.global::<YoutubeDiagnostics<'_>>().get_issues();
                    if issues.row_count() > 3 {
                        issues.set_row_data(3, YoutubeIssueModel::default());
                    }
                });

                // Kick off thumbnail download for watch hero immediately.
                let t_url = if thumb_url.is_empty() {
                    format!("https://i.ytimg.com/vi/{vid}/hqdefault.jpg")
                } else {
                    thumb_url
                };
                spawn_single_image(
                    http.clone(),
                    thumbs_dir.clone(),
                    Arc::clone(&img_cache),
                    ui_weak.clone(),
                    t_url,
                    400,
                    225,
                    ImageSlotKind::VideoThumb,
                    vid.clone(),
                );

                let (details_res, segments, votes_opt) = tokio::join!(
                    diagnostics::observe("video_details", &vid, yt.fetch_video_details(&vid)),
                    async {
                        if prefs.sponsorblock_enabled {
                            sb.fetch_segments(&vid, &prefs.skip_categories).await
                        } else {
                            Vec::new()
                        }
                    },
                    async {
                        if prefs.show_dislikes {
                            Some(ryd_client.fetch_votes(&vid).await)
                        } else {
                            None
                        }
                    }
                );

                let details = match details_res {
                    Ok(mut d) => {
                        if d.duration_secs == 0 {
                            d.duration_secs = secs;
                        }
                        d
                    }
                    Err(_) => VideoDetailsData {
                        id: vid.clone(),
                        title: title.clone(),
                        channel_id: String::new(),
                        channel_name: channel.clone(),
                        channel_avatar_url: String::new(),
                        subscriber_count: None,
                        view_count: 0,
                        like_count: None,
                        duration_secs: secs,
                        thumb_url: format!("https://i.ytimg.com/vi/{vid}/hqdefault.jpg"),
                        description: String::new(),
                        chapters: Vec::new(),
                        related: Vec::new(),
                        top_comments_token: None,
                        latest_comments_token: None,
                        visitor_data: None,
                    },
                };

                // InnerTube sometimes sends a watch page without recommendations
                // (age-restricted, bot checks). Fill Up Next the way YouTube
                // does: search by the title, then by the channel.
                let mut related = details.related.clone();
                if related.is_empty() {
                    related = tokio::time::timeout(
                        Duration::from_secs(35),
                        yt.related_videos(&details.title, &details.channel_name),
                    )
                    .await
                    .unwrap_or_default();
                }
                let up_next_failed = related.is_empty();
                diagnostics::record("video_open", &vid, started, None);

                if let Ok(mut s) = shared.lock() {
                    s.current_details = Some(details.clone());
                    s.current_segments = segments.clone();
                    let watched_prog = *s.watch_progress.get(&details.id).unwrap_or(&0.0);
                    s.local_history.retain(|x| x.id != details.id);
                    s.local_history.insert(
                        0,
                        VideoItemData {
                            id: details.id.clone(),
                            title: details.title.clone(),
                            channel_id: details.channel_id.clone(),
                            channel_name: details.channel_name.clone(),
                            view_count: Some(details.view_count),
                            duration_secs: details.duration_secs,
                            duration_text: format_duration(details.duration_secs),
                            thumb_url: details.thumb_url.clone(),
                            avatar_url: details.channel_avatar_url.clone(),
                            is_short: false,
                            is_live: false,
                            is_4k: false,
                            watched_progress: types::f32_wrapper::F32Wrap(watched_prog),
                        },
                    );
                    if s.local_history.len() > 16 {
                        s.local_history.truncate(16);
                    }
                }

                let eff_dur = details.duration_secs.max(1);
                let likes_label = resolve_likes_label(details.like_count, votes_opt);
                let dislikes_label = match votes_opt {
                    Some(v) => ryd::format_vote_label(v.dislikes),
                    None => String::new(),
                };
                let has_likes = !likes_label.is_empty();
                let has_dislikes = !dislikes_label.is_empty();
                let d_ui = details.clone();
                let related_ui = related.clone();
                let seg_count = segments.len() as i32;
                let segs_ui = segments.clone();

                let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                    let vs = ui.global::<VideoState<'_>>();
                    vs.set_current_vid(SharedString::from(d_ui.id.as_str()));
                    vs.set_current_title(SharedString::from(d_ui.title.as_str()));
                    vs.set_current_channel(SharedString::from(d_ui.channel_name.as_str()));
                    vs.set_current_cid(SharedString::from(d_ui.channel_id.as_str()));
                    vs.set_current_views_text(SharedString::from(format_views(d_ui.view_count)));
                    vs.set_current_subs_text(SharedString::from(
                        d_ui.subscriber_count
                            .map(format_subscribers)
                            .unwrap_or_default()
                            .as_str(),
                    ));
                    vs.set_current_description(SharedString::from(d_ui.description.as_str()));
                    if d_ui.duration_secs > 0 {
                        vs.set_duration_secs(d_ui.duration_secs as i32);
                    }
                    vs.set_likes_text(SharedString::from(likes_label.as_str()));
                    vs.set_dislikes_text(SharedString::from(dislikes_label.as_str()));
                    vs.set_has_likes(has_likes);
                    vs.set_has_dislikes(has_dislikes);
                    vs.set_up_next(build_video_card_model(&related_ui));
                    vs.set_up_next_loading(false);
                    vs.set_up_next_failed(up_next_failed);
                    vs.set_chapters(build_chapters_model(&d_ui.chapters));
                    vs.set_sponsor_markers(build_sponsor_markers(&segs_ui, eff_dur));
                    vs.set_sponsor_skipped_count(seg_count);
                    if seg_count > 0 {
                        vs.set_sponsor_chip_text(SharedString::from(format!(
                            "{seg_count} skip segments"
                        )));
                        vs.set_sponsor_chip_visible(true);
                    } else {
                        vs.set_sponsor_chip_visible(false);
                    }
                });

                if !details.channel_avatar_url.is_empty() {
                    spawn_single_image(
                        http.clone(),
                        thumbs_dir.clone(),
                        Arc::clone(&img_cache),
                        ui_weak.clone(),
                        details.channel_avatar_url.clone(),
                        64,
                        64,
                        ImageSlotKind::VideoAvatar,
                        details.channel_id.clone(),
                    );
                }
                spawn_video_list_images(
                    &http,
                    &thumbs_dir,
                    &img_cache,
                    &ui_weak,
                    &related,
                    ImageTargetList::UpNext,
                );
            }
            Cmd::PlayCurrentVideo {
                vid,
                quality_idx,
                audio_only,
                start_secs,
            } => {
                switch_generation += 1;
                if let Some(task) = resolving.take() {
                    task.abort();
                }
                pending = None;
                active_quality = quality_idx;
                let _ = ui_weak.upgrade_in_event_loop(|ui| {
                    let vs = ui.global::<VideoState<'_>>();
                    vs.set_loading(true);
                    vs.set_switching_quality(false);
                });
                // Replace the previous source before resolving; an Err must not
                // leave old audio playing or let its snapshot overwrite new UI.
                if media_ready {
                    let _ = mpv.stop();
                }
                media_ready = false;
                let max_h = match quality_idx {
                    3 => 360,
                    _ => 480,
                }; // 800×480 panel
                let browser = shared.lock().map(|s| s.prefs.cookie_browser).unwrap_or(3);
                if mpv.is_missing() {
                    // Say it in the screen's own words and keep the button
                    // usable: the next try reports again if mpv is still absent.
                    let _ = ui_weak.upgrade_in_event_loop(|ui| {
                        let vs = ui.global::<VideoState<'_>>();
                        vs.set_mpv_missing(true);
                        vs.set_mpv_status_text(SharedString::from("mpv missing"));
                        vs.set_playing(false);
                        vs.set_playback_failed(true);
                        vs.set_playback_needs_mpv(true);
                        vs.set_loading(false);
                    });
                    diagnostics::record(
                        "video_play",
                        &vid,
                        started,
                        Some(mpv.unavailable_reason()),
                    );
                    publish_outcome(&ui_weak, ui_operation, previous);
                    continue;
                }
                match diagnostics::observe(
                    "video_play",
                    &vid,
                    yt.resolve_with_cookie_refresh(&vid, max_h, audio_only, browser),
                )
                .await
                {
                    Ok(stream) => {
                        subtitle_tracks = stream.subtitle_tracks.clone();
                        let subtitle =
                            selected_subtitle(&subtitle_tracks, subtitle_idx).or_else(|| {
                                if subtitle_idx != 3 {
                                    stream.subtitle_url.clone()
                                } else {
                                    None
                                }
                            });
                        let primary = if audio_only {
                            stream.audio_url.as_deref()
                        } else {
                            stream.video_url.as_deref()
                        };
                        if let Some(url) = primary {
                            let audio = if audio_only {
                                None
                            } else {
                                stream.audio_url.as_deref()
                            };
                            match mpv.load_media(
                                &vid,
                                url,
                                audio,
                                subtitle.as_deref(),
                                audio_only,
                                start_secs,
                            ) {
                                Ok(()) => {
                                    media_ready = true;
                                    active_has_video = !audio_only;
                                    let _ = mpv.set_speed(playback_speed);
                                    let _ = mpv.set_muted(false);
                                    let _ = mpv.set_sub_visibility(subtitle_idx != 3);
                                    let dur = stream.duration_secs;
                                    let captions_available = subtitle.is_some();
                                    let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                                        let vs = ui.global::<VideoState<'_>>();
                                        vs.set_captions_on(captions_available);
                                        vs.set_playing(true);
                                        vs.set_mpv_missing(false);
                                        vs.set_mpv_status_text(SharedString::from(""));
                                        vs.set_playback_failed(false);
                                        vs.set_playback_needs_mpv(false);
                                        if dur > 0 {
                                            vs.set_duration_secs(dur as i32);
                                        }
                                    });
                                }
                                Err(e) => {
                                    let e = format!("mpv IPC: {e}");
                                    diagnostics::record("video_play", &vid, started, Some(&e));
                                    let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                                        let vs = ui.global::<VideoState<'_>>();
                                        vs.set_playing(false);
                                        vs.set_mpv_status_text(SharedString::from(
                                            diagnostics::redact(&e, 240),
                                        ));
                                        vs.set_playback_failed(true);
                                        vs.set_playback_needs_mpv(false);
                                    });
                                }
                            }
                        } else {
                            diagnostics::record(
                                "video_play",
                                &vid,
                                started,
                                Some("InnerTube / yt-dlp returned no playable stream"),
                            );
                            let _ = ui_weak.upgrade_in_event_loop(|ui| {
                                ui.global::<VideoState<'_>>().set_playing(false);
                                ui.global::<VideoState<'_>>().set_playback_failed(true);
                            });
                        }
                    }
                    Err(e) => {
                        let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                            let vs = ui.global::<VideoState<'_>>();
                            vs.set_playing(false);
                            vs.set_mpv_status_text(SharedString::from(diagnostics::redact(
                                &e, 240,
                            )));
                            vs.set_playback_failed(true);
                            vs.set_playback_needs_mpv(false);
                        });
                    }
                }
            }
            Cmd::OpenChannel { cid } => {
                if cid.is_empty() {
                    continue;
                }
                let _ = ui_weak.upgrade_in_event_loop(|ui| {
                    // Drop the previous channel's page so its banner and
                    // videos never sit under the new channel's name.
                    let vs = ui.global::<VideoState<'_>>();
                    vs.set_has_channel_banner(false);
                    vs.set_has_channel_avatar(false);
                    vs.set_channel_videos(ModelRc::default());
                    vs.set_channel_playlists(ModelRc::default());
                    vs.set_channel_loading(true);
                });
                let fetched =
                    diagnostics::observe("video_channel", &cid, yt.fetch_channel(&cid)).await;
                let _ = ui_weak.upgrade_in_event_loop(|ui| {
                    ui.global::<VideoState<'_>>().set_channel_loading(false);
                });
                if let Ok(ch) = fetched {
                    let ch_ui = ch.clone();
                    let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                        apply_channel_to_ui(&ui, &ch_ui);
                    });
                    if !ch.avatar_url.is_empty() {
                        spawn_single_image(
                            http.clone(),
                            thumbs_dir.clone(),
                            Arc::clone(&img_cache),
                            ui_weak.clone(),
                            ch.avatar_url.clone(),
                            96,
                            96,
                            ImageSlotKind::VideoAvatar,
                            ch.id.clone(),
                        );
                    }
                    if !ch.banner_url.is_empty() {
                        spawn_single_image(
                            http.clone(),
                            thumbs_dir.clone(),
                            Arc::clone(&img_cache),
                            ui_weak.clone(),
                            ch.banner_url.clone(),
                            800,
                            132,
                            ImageSlotKind::ChannelBanner,
                            ch.id.clone(),
                        );
                    }
                    spawn_video_list_images(
                        &http,
                        &thumbs_dir,
                        &img_cache,
                        &ui_weak,
                        &ch.videos,
                        ImageTargetList::ChannelVideos,
                    );
                    spawn_playlist_thumbs(
                        &http,
                        &thumbs_dir,
                        &img_cache,
                        &ui_weak,
                        &ch.playlists,
                        PlaylistTargetList::ChannelPlaylists,
                    );
                }
            }
            Cmd::LoadComments {
                sort_idx,
                ctoken,
                visitor_data,
            } => {
                let Some(tok) = ctoken else {
                    diagnostics::record("video_comments", "", started, None);
                    publish_outcome(&ui_weak, ui_operation, previous);
                    let _ = ui_weak.upgrade_in_event_loop(|ui| {
                        ui.global::<VideoState<'_>>().set_comments_loading(false);
                    });
                    continue;
                };
                let _ = ui_weak.upgrade_in_event_loop(|ui| {
                    ui.global::<VideoState<'_>>().set_comments_loading(true);
                });
                if let Ok(comments) = diagnostics::observe(
                    "video_comments",
                    "",
                    yt.fetch_comments(&tok, visitor_data.as_deref()),
                )
                .await
                {
                    let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                        let vs = ui.global::<VideoState<'_>>();
                        vs.set_comments_loading(false);
                        let model = build_comment_model(&comments);
                        if sort_idx == 1 {
                            vs.set_comments_newest(model);
                        } else {
                            vs.set_comments_top(model);
                        }
                    });
                } else {
                    let _ = ui_weak.upgrade_in_event_loop(|ui| {
                        ui.global::<VideoState<'_>>().set_comments_loading(false);
                    });
                }
            }
            Cmd::LoadSubscriptions => {
                let _ = ui_weak.upgrade_in_event_loop(|ui| {
                    ui.global::<VideoState<'_>>().set_subs_loading(true);
                });
                match diagnostics::observe("video_subscriptions", "", yt.fetch_subscriptions())
                    .await
                {
                    Ok((channels, mut videos)) => {
                        attach_watch_progress(&shared, &mut videos);
                        let c_ui = channels.clone();
                        let v_ui = videos.clone();
                        let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                            let vs = ui.global::<VideoState<'_>>();
                            vs.set_subs_loading(false);
                            vs.set_subs_signed_in(true);
                            vs.set_subs_channels(build_channel_model(&c_ui));
                            vs.set_subs_videos(build_video_card_model(&v_ui));
                        });
                        spawn_channel_avatars(
                            &http,
                            &thumbs_dir,
                            &img_cache,
                            &ui_weak,
                            &channels,
                            ChannelTargetList::SubsChannels,
                        );
                        spawn_video_list_images(
                            &http,
                            &thumbs_dir,
                            &img_cache,
                            &ui_weak,
                            &videos,
                            ImageTargetList::SubsVideos,
                        );
                    }
                    Err(_) => {
                        let signed = yt.is_signed_in();
                        let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                            let vs = ui.global::<VideoState<'_>>();
                            vs.set_subs_loading(false);
                            vs.set_subs_signed_in(signed);
                        });
                    }
                }
            }
            Cmd::LoadLibrary => {
                let local_hist = shared
                    .lock()
                    .map(|s| s.local_history.clone())
                    .unwrap_or_default();
                let signed = yt.is_signed_in();
                if let Ok((mut remote_hist, playlists)) =
                    diagnostics::observe("video_library", "", yt.fetch_library()).await
                {
                    let mut combined = local_hist;
                    for item in remote_hist.drain(..) {
                        if !combined.iter().any(|x| x.id == item.id) {
                            combined.push(item);
                        }
                    }
                    attach_watch_progress(&shared, &mut combined);
                    let h_ui = combined.clone();
                    let p_ui = playlists.clone();
                    let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                        let vs = ui.global::<VideoState<'_>>();
                        vs.set_library_signed_in(true);
                        vs.set_library_continue(build_video_card_model(&h_ui));
                        vs.set_library_playlists(build_playlist_model(&p_ui));
                    });
                    spawn_video_list_images(
                        &http,
                        &thumbs_dir,
                        &img_cache,
                        &ui_weak,
                        &combined,
                        ImageTargetList::LibraryContinue,
                    );
                    spawn_playlist_thumbs(
                        &http,
                        &thumbs_dir,
                        &img_cache,
                        &ui_weak,
                        &playlists,
                        PlaylistTargetList::LibraryPlaylists,
                    );
                } else {
                    let mut hist = local_hist;
                    attach_watch_progress(&shared, &mut hist);
                    let h_ui = hist.clone();
                    let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                        let vs = ui.global::<VideoState<'_>>();
                        vs.set_library_signed_in(signed);
                        if !h_ui.is_empty() {
                            vs.set_library_continue(build_video_card_model(&h_ui));
                        }
                    });
                    spawn_video_list_images(
                        &http,
                        &thumbs_dir,
                        &img_cache,
                        &ui_weak,
                        &hist,
                        ImageTargetList::LibraryContinue,
                    );
                }
            }
            Cmd::FetchYtmHome => {
                let _ = ui_weak.upgrade_in_event_loop(|ui| {
                    ui.global::<MusicState<'_>>().set_ytm_loading(true);
                });
                match diagnostics::observe("music_home", "", yt.fetch_ytm_home()).await {
                    Ok((tracks, albums)) => {
                        if let Ok(mut s) = shared.lock()
                            && s.ytm_queue.is_empty()
                        {
                            s.ytm_queue = tracks.clone();
                        }
                        let t_ui = tracks.clone();
                        let a_ui = albums.clone();
                        let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                            let ms = ui.global::<MusicState<'_>>();
                            ms.set_ytm_loading(false);
                            ms.set_ytm_status(SharedString::from(""));
                            ms.set_ytm_continue(build_ytm_track_model(&t_ui));
                            ms.set_ytm_mixes(build_ytm_album_model(&a_ui));
                            if ms.get_queue_tracks().row_count() == 0 {
                                ms.set_queue_tracks(build_ytm_track_model(&t_ui));
                            }
                        });
                        spawn_ytm_track_covers(
                            &http,
                            &thumbs_dir,
                            &img_cache,
                            &ui_weak,
                            &tracks,
                            YtmTrackTarget::Continue,
                        );
                        spawn_ytm_album_covers(
                            &http,
                            &thumbs_dir,
                            &img_cache,
                            &ui_weak,
                            &albums,
                            YtmAlbumTarget::Mixes,
                        );
                    }
                    Err(err) => {
                        let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                            let ms = ui.global::<MusicState<'_>>();
                            ms.set_ytm_loading(false);
                            ms.set_ytm_status(SharedString::from(diagnostics::redact(&err, 180)));
                        });
                    }
                }
            }
            Cmd::SearchYtm { query, filter } => {
                let _ = ui_weak.upgrade_in_event_loop(|ui| {
                    ui.global::<MusicState<'_>>().set_ytm_loading(true);
                });
                if let Ok((tracks, albums)) =
                    diagnostics::observe("music_search", "", yt.search_ytm(&query, filter)).await
                {
                    let t_ui = tracks.clone();
                    let a_ui = albums.clone();
                    let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                        let ms = ui.global::<MusicState<'_>>();
                        ms.set_ytm_loading(false);
                        ms.set_ytm_search_tracks(build_ytm_track_model(&t_ui));
                        ms.set_ytm_search_albums(build_ytm_album_model(&a_ui));
                    });
                    spawn_ytm_track_covers(
                        &http,
                        &thumbs_dir,
                        &img_cache,
                        &ui_weak,
                        &tracks,
                        YtmTrackTarget::SearchTracks,
                    );
                    spawn_ytm_album_covers(
                        &http,
                        &thumbs_dir,
                        &img_cache,
                        &ui_weak,
                        &albums,
                        YtmAlbumTarget::SearchAlbums,
                    );
                } else {
                    let _ = ui_weak.upgrade_in_event_loop(|ui| {
                        ui.global::<MusicState<'_>>().set_ytm_loading(false);
                    });
                }
            }
            Cmd::OpenYtmAlbum { id, is_playlist } => {
                if let Ok(detail) =
                    diagnostics::observe("music_album", &id, yt.fetch_ytm_album(&id, is_playlist))
                        .await
                {
                    if let Ok(mut s) = shared.lock() {
                        s.ytm_queue = detail.tracks.clone();
                        s.ytm_queue_idx = 0;
                    }
                    let d_ui = detail.clone();
                    let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                        let ms = ui.global::<MusicState<'_>>();
                        ms.set_album_title(SharedString::from(d_ui.title.as_str()));
                        ms.set_album_subtitle(SharedString::from(d_ui.subtitle.as_str()));
                        ms.set_album_tracks(build_ytm_track_model(&d_ui.tracks));
                        ms.set_queue_tracks(build_ytm_track_model(&d_ui.tracks));
                    });
                    if !detail.cover_url.is_empty() {
                        spawn_single_image(
                            http.clone(),
                            thumbs_dir.clone(),
                            Arc::clone(&img_cache),
                            ui_weak.clone(),
                            detail.cover_url.clone(),
                            224,
                            224,
                            ImageSlotKind::MusicCover,
                            detail.id.clone(),
                        );
                    }
                }
            }
            Cmd::PlayYtmTrack { track } => {
                media_ready = false;
                if let Ok(mut s) = shared.lock() {
                    s.active_media_is_music = true;
                    s.current_vid = track.id.clone();
                    s.current_duration_secs = track.duration_secs;
                    if let Some(pos) = s.ytm_queue.iter().position(|t| t.id == track.id) {
                        s.ytm_queue_idx = pos;
                    }
                }
                if !track.cover_url.is_empty() {
                    spawn_single_image(
                        http.clone(),
                        thumbs_dir.clone(),
                        Arc::clone(&img_cache),
                        ui_weak.clone(),
                        track.cover_url.clone(),
                        300,
                        300,
                        ImageSlotKind::MusicCover,
                        track.id.clone(),
                    );
                }

                if mpv.is_missing() {
                    diagnostics::record(
                        "music_play",
                        &track.id,
                        started,
                        Some(mpv.unavailable_reason()),
                    );
                    let _ = ui_weak.upgrade_in_event_loop(|ui| {
                        let ms = ui.global::<MusicState<'_>>();
                        ms.set_playing(false);
                        ms.set_mpv_missing(true);
                    });
                    publish_outcome(&ui_weak, ui_operation, previous);
                    continue;
                }
                // Fetch audio stream, radio queue, and lyrics concurrently.
                let (stream_res, radio_res, lyrics_payload) = tokio::join!(
                    diagnostics::observe(
                        "music_play",
                        &track.id,
                        yt.resolve_stream(&track.id, 360, true)
                    ),
                    diagnostics::observe("music_radio", &track.id, yt.fetch_ytm_radio(&track.id)),
                    fetch_track_lyrics(&yt, &mut lyrics_cache, &track)
                );

                if let Ok(radio) = radio_res
                    && !radio.is_empty()
                {
                    let mut full_q = vec![track.clone()];
                    full_q.extend(radio.clone());
                    if let Ok(mut s) = shared.lock() {
                        s.ytm_queue = full_q.clone();
                        s.ytm_queue_idx = 0;
                    }
                    let q_ui = full_q.clone();
                    let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                        ui.global::<MusicState<'_>>()
                            .set_queue_tracks(build_ytm_track_model(&q_ui));
                    });
                    spawn_ytm_track_covers(
                        &http,
                        &thumbs_dir,
                        &img_cache,
                        &ui_weak,
                        &full_q,
                        YtmTrackTarget::QueueTracks,
                    );
                }

                let lyr_ui = lyrics_payload.clone();
                let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                    apply_lyrics_to_ui(&ui, &lyr_ui);
                });

                let playback = if mpv.is_missing() {
                    Err(mpv.unavailable_reason().to_owned())
                } else {
                    stream_res.and_then(|stream| {
                        let url = stream.audio_url.as_deref().ok_or_else(|| {
                            "InnerTube / yt-dlp returned no audio stream".to_owned()
                        })?;
                        mpv.load_media(&track.id, url, None, None, true, None)
                            .map_err(|e| format!("mpv playback: {e}"))?;
                        media_ready = true;
                        Ok(stream.duration_secs)
                    })
                };
                diagnostics::record(
                    "music_play",
                    &track.id,
                    started,
                    playback.as_ref().err().map(String::as_str),
                );
                let missing = mpv.is_missing();
                let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                    let ms = ui.global::<MusicState<'_>>();
                    ms.set_playing(playback.is_ok());
                    ms.set_mpv_missing(missing);
                    if let Ok(dur) = playback
                        && dur > 0
                    {
                        ms.set_duration_secs(dur as i32);
                        ms.set_duration_text(SharedString::from(format_duration(dur)));
                    }
                });
            }
            Cmd::LoadLyrics {
                vid,
                title,
                artist,
                duration_secs,
            } => {
                let track = YtmTrack {
                    id: vid,
                    title,
                    artists: artist,
                    album: String::new(),
                    album_id: None,
                    duration_secs,
                    duration_text: format_duration(duration_secs),
                    cover_url: String::new(),
                };
                let payload = fetch_track_lyrics(&yt, &mut lyrics_cache, &track).await;
                let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                    apply_lyrics_to_ui(&ui, &payload);
                });
            }
            Cmd::MpvPause(paused) => {
                let result = if mpv.is_missing() {
                    Err("mpv missing".to_owned())
                } else {
                    mpv.set_paused(paused)
                };
                let error = result.err().map(|e| format!("mpv IPC: {e}"));
                let vid = shared
                    .lock()
                    .map(|s| s.current_vid.clone())
                    .unwrap_or_default();
                diagnostics::record(playback_operation.1, &vid, started, error.as_deref());
                publish_outcome(&ui_weak, Some(playback_operation), previous);
            }
            Cmd::MpvSeekAbs(secs) => {
                let result = if mpv.is_missing() {
                    Err("mpv missing".to_owned())
                } else {
                    mpv.seek_absolute(secs)
                };
                let error = result.err().map(|e| format!("mpv IPC: {e}"));
                let vid = shared
                    .lock()
                    .map(|s| s.current_vid.clone())
                    .unwrap_or_default();
                diagnostics::record(playback_operation.1, &vid, started, error.as_deref());
                publish_outcome(&ui_weak, Some(playback_operation), previous);
            }
            Cmd::MpvSeekRel(delta) => {
                let result = if mpv.is_missing() {
                    Err("mpv missing".to_owned())
                } else {
                    mpv.seek_relative(delta)
                };
                let error = result.err().map(|e| format!("mpv IPC: {e}"));
                let vid = shared
                    .lock()
                    .map(|s| s.current_vid.clone())
                    .unwrap_or_default();
                diagnostics::record(playback_operation.1, &vid, started, error.as_deref());
                publish_outcome(&ui_weak, Some(playback_operation), previous);
            }
            Cmd::MpvVolume(vol) => {
                let result = if mpv.is_missing() {
                    Err("mpv missing".to_owned())
                } else {
                    mpv.set_volume(vol)
                };
                let error = result.err().map(|e| format!("mpv IPC: {e}"));
                let vid = shared
                    .lock()
                    .map(|s| s.current_vid.clone())
                    .unwrap_or_default();
                diagnostics::record(playback_operation.1, &vid, started, error.as_deref());
                publish_outcome(&ui_weak, Some(playback_operation), previous);
            }
            Cmd::MpvMute(m) => {
                let result = if mpv.is_missing() {
                    Err("mpv missing".to_owned())
                } else {
                    mpv.set_muted(m)
                };
                let error = result.err().map(|e| format!("mpv IPC: {e}"));
                let vid = shared
                    .lock()
                    .map(|s| s.current_vid.clone())
                    .unwrap_or_default();
                diagnostics::record(playback_operation.1, &vid, started, error.as_deref());
                publish_outcome(&ui_weak, Some(playback_operation), previous);
            }
            Cmd::MpvSpeed(sp) => {
                playback_speed = sp;
                if let Some(p) = &pending {
                    let _ = p.player.set_speed(sp);
                }
                let result = if mpv.is_missing() {
                    Err("mpv missing".to_owned())
                } else {
                    mpv.set_speed(sp)
                };
                let error = result.err().map(|e| format!("mpv IPC: {e}"));
                let vid = shared
                    .lock()
                    .map(|s| s.current_vid.clone())
                    .unwrap_or_default();
                diagnostics::record(playback_operation.1, &vid, started, error.as_deref());
                publish_outcome(&ui_weak, Some(playback_operation), previous);
            }
            Cmd::MpvAudioOnly(ao) => {
                switch_generation += 1;
                if let Some(task) = resolving.take() {
                    task.abort();
                }
                pending = None;
                let _ = ui_weak.upgrade_in_event_loop(|ui| {
                    ui.global::<VideoState<'_>>().set_switching_quality(false)
                });
                if !ao && !active_has_video {
                    let vid = shared.lock().unwrap().current_vid.clone();
                    let _ = _tx_self.send(Cmd::SwitchQuality {
                        vid,
                        quality_idx: active_quality,
                    });
                    let _ = ui_weak.upgrade_in_event_loop(|ui| {
                        ui.global::<VideoState<'_>>().set_switching_quality(true)
                    });
                    continue;
                }
                let result = if mpv.is_missing() {
                    Err("mpv missing".to_owned())
                } else {
                    mpv.set_video_enabled(!ao)
                };
                let error = result.err().map(|e| format!("mpv IPC: {e}"));
                let vid = shared
                    .lock()
                    .map(|s| s.current_vid.clone())
                    .unwrap_or_default();
                diagnostics::record(playback_operation.1, &vid, started, error.as_deref());
                publish_outcome(&ui_weak, Some(playback_operation), previous);
            }
            Cmd::MpvSubtitles(idx) => {
                subtitle_idx = idx;
                let url = selected_subtitle(&subtitle_tracks, idx);
                if let Some(p) = &pending {
                    let _ = p.player.set_subtitle(url.as_deref());
                }
                let result = mpv.set_subtitle(url.as_deref());
                if result.is_ok() {
                    let enabled = url.is_some();
                    let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                        ui.global::<VideoState<'_>>().set_captions_on(enabled);
                    });
                }
                let error = result.err().map(|e| format!("mpv IPC: {e}"));
                let vid = shared
                    .lock()
                    .map(|s| s.current_vid.clone())
                    .unwrap_or_default();
                diagnostics::record(playback_operation.1, &vid, started, error.as_deref());
                publish_outcome(&ui_weak, Some(playback_operation), previous);
            }
            Cmd::MpvStop => {
                switch_generation += 1;
                if let Some(task) = resolving.take() {
                    task.abort();
                }
                pending = None;
                let result = if mpv.is_missing() {
                    Err("mpv missing".to_owned())
                } else {
                    mpv.stop()
                };
                let error = result.err().map(|e| format!("mpv IPC: {e}"));
                let vid = shared
                    .lock()
                    .map(|s| s.current_vid.clone())
                    .unwrap_or_default();
                diagnostics::record(playback_operation.1, &vid, started, error.as_deref());
                publish_outcome(&ui_weak, Some(playback_operation), previous);
            }
            Cmd::PollMpv => {
                if last_mpv_poll.elapsed() < Duration::from_millis(200) {
                    continue;
                }
                last_mpv_poll = Instant::now();
                if !media_ready {
                    continue;
                }
                if let Some(standby) = pending.take() {
                    let size = mpv.frames().size();
                    standby.player.frames().request_size(size.0, size.1);
                    match standby.poll(&mpv.snapshot()) {
                        handover::Progress::Waiting(p) => pending = Some(p),
                        handover::Progress::Failed(error) => {
                            diagnostics::record("video_switch", "", started, Some(&error));
                            switch_failed(&ui_weak, active_quality);
                        }
                        handover::Progress::Ready(next) => {
                            let live = mpv.snapshot();
                            let _ = mpv.set_muted(true);
                            if let Err(error) = next.set_muted(live.muted) {
                                let _ = mpv.set_muted(live.muted);
                                diagnostics::record("video_switch", "", started, Some(&error));
                                switch_failed(&ui_weak, active_quality);
                            } else {
                                *surface.lock().unwrap() = next.frames();
                                let old = std::mem::replace(&mut mpv, next);
                                thread::spawn(move || {
                                    let _ = old.stop();
                                    drop(old);
                                });
                                active_quality = requested_quality;
                                active_has_video = true;
                                eprintln!(
                                    "player_switch position={:.3} new={:.3} quality={} elapsed_ms={}",
                                    live.position_secs,
                                    mpv.snapshot().position_secs,
                                    active_quality,
                                    started.elapsed().as_millis()
                                );
                                diagnostics::record("video_switch", "", started, None);
                                let _ = ui_weak.upgrade_in_event_loop(|ui| {
                                    ui.global::<VideoState<'_>>().set_switching_quality(false)
                                });
                            }
                        }
                    }
                }
                let snap = mpv.snapshot();
                if let Some(error) = mpv.take_error() {
                    let vid = shared
                        .lock()
                        .map(|s| s.current_vid.clone())
                        .unwrap_or_default();
                    diagnostics::record(playback_operation.1, &vid, started, Some(&error));
                    publish_outcome(&ui_weak, Some(playback_operation), previous);
                    let _ = ui_weak.upgrade_in_event_loop(|ui| {
                        ui.global::<VideoState<'_>>().set_playing(false);
                        ui.global::<MusicState<'_>>().set_playing(false);
                    });
                }
                if snap.status == MpvStatus::Missing {
                    continue;
                }
                let (is_music, vid, segs, sb_on, announce, skipped_set) = {
                    let s = shared.lock().unwrap();
                    (
                        s.active_media_is_music,
                        s.current_vid.clone(),
                        s.current_segments.clone(),
                        s.prefs.sponsorblock_enabled,
                        s.prefs.announce_skip,
                        s.skipped_uuids.clone(),
                    )
                };

                if !is_music
                    && sb_on
                    && media_ready
                    && snap.status == MpvStatus::Playing
                    && !snap.paused
                    && let Some((target_end, seg)) =
                        sponsorblock::check_auto_skip(snap.position_secs, &segs, &skipped_set)
                {
                    if let Ok(mut s) = shared.lock() {
                        if !seg.uuid.is_empty() {
                            s.skipped_uuids.insert(seg.uuid.clone());
                        }
                        s.last_skip_notice = Some(seg.category.clone());
                    }
                    let _ = mpv.seek_absolute(target_end);
                    let cat_label = sponsorblock::category_label(&seg.category).to_owned();
                    let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                        let vs = ui.global::<VideoState<'_>>();
                        if announce {
                            vs.set_sponsor_chip_text(SharedString::from(format!(
                                "Skipped {cat_label}"
                            )));
                            vs.set_sponsor_chip_visible(true);
                        }
                    });
                }

                let manual_seg = if !is_music && !sb_on {
                    sponsorblock::segment_at(snap.position_secs, &segs)
                        .map(|s| sponsorblock::category_label(&s.category).to_owned())
                } else {
                    None
                };

                let dur = snap.duration_secs.max(1.0);
                let progress = (snap.position_secs / dur).clamp(0.0, 1.0) as f32;
                let buffered =
                    ((snap.position_secs + snap.buffered_secs) / dur).clamp(0.0, 1.0) as f32;
                if !vid.is_empty()
                    && let Ok(mut s) = shared.lock()
                {
                    s.watch_progress.insert(vid, progress);
                }

                let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                    if is_music {
                        let ms = ui.global::<MusicState<'_>>();
                        if snap.duration_secs > 1.0 {
                            ms.set_duration_secs(snap.duration_secs.round() as i32);
                            ms.set_duration_text(SharedString::from(format_duration(
                                snap.duration_secs.round() as u32,
                            )));
                            ms.set_elapsed_secs(snap.position_secs as f32);
                            ms.set_elapsed_text(SharedString::from(format_duration(
                                snap.position_secs.round() as u32,
                            )));
                            ms.set_progress(progress);
                            let lines = ms.get_ytm_lyrics();
                            let count = lines.row_count();
                            if count > 0 {
                                if ms.get_ytm_lyrics_synced() {
                                    let pos = snap.position_secs as f32;
                                    let mut idx = 0;
                                    for i in 0..count {
                                        if let Some(row) = lines.row_data(i)
                                            && row.time_secs <= pos
                                        {
                                            idx = i;
                                        }
                                    }
                                    ms.set_ytm_lyric_active(idx as i32);
                                } else {
                                    let idx = ((progress * count as f32) as usize)
                                        .min(count.saturating_sub(1));
                                    ms.set_ytm_lyric_active(idx as i32);
                                }
                            }
                        }
                        ms.set_playing(snap.status == MpvStatus::Playing);
                    } else {
                        let vs = ui.global::<VideoState<'_>>();
                        if vs.get_audio_only() || snap.error.is_some() {
                            vs.set_loading(false);
                        }
                        vs.set_buffering(snap.buffering || snap.seeking);
                        vs.set_subtitle_text(SharedString::from(snap.subtitle_text.as_str()));
                        if snap.duration_secs > 1.0 {
                            vs.set_duration_secs(snap.duration_secs.round() as i32);
                            if !vs.get_scrubbing() {
                                vs.set_progress(progress);
                            }
                            vs.set_buffered(buffered);
                        }
                        vs.set_playing(snap.status == MpvStatus::Playing);
                        if let Some(label) = manual_seg {
                            vs.set_sponsor_can_manual_skip(true);
                            vs.set_sponsor_chip_text(SharedString::from(format!("Skip {label}")));
                            vs.set_sponsor_chip_visible(true);
                        } else {
                            vs.set_sponsor_can_manual_skip(false);
                        }
                    }
                });
            }
        }
        publish_outcome(&ui_weak, ui_operation, previous);
    }
}

fn spawn_home_feed_task(
    cat: FeedCategory,
    yt: YoutubeClient,
    http: reqwest::Client,
    thumbs_dir: std::path::PathBuf,
    img_cache: Arc<std::sync::Mutex<HashMap<String, SharedPixelBuffer<Rgba8Pixel>>>>,
    ui_weak: Weak<AppWindow>,
    shared: Arc<Mutex<SharedState>>,
    active_gen: Arc<std::sync::atomic::AtomicU64>,
    generation: u64,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let previous = diagnostics::sequence();
        let res = diagnostics::observe("video_home", "", yt.fetch_home_feed(cat)).await;
        if active_gen.load(std::sync::atomic::Ordering::SeqCst) != generation {
            return;
        }
        match res {
            Ok(mut items) => {
                attach_watch_progress(&shared, &mut items);
                let items_for_ui = items.clone();
                let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                    let vs = ui.global::<VideoState<'_>>();
                    vs.set_feed_loading(false);
                    vs.set_feed_status(SharedString::from(""));
                    vs.set_feed_items(build_video_card_model(&items_for_ui));
                });
                spawn_video_list_images(
                    &http,
                    &thumbs_dir,
                    &img_cache,
                    &ui_weak,
                    &items,
                    ImageTargetList::Feed,
                );
            }
            Err(err) => {
                let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                    let vs = ui.global::<VideoState<'_>>();
                    vs.set_feed_loading(false);
                    vs.set_feed_status(SharedString::from(diagnostics::redact(&err, 180)));
                });
            }
        }
        publish_outcome(&ui_weak, Some((0, "video_home")), previous);
    })
}

fn switch_failed(ui: &Weak<AppWindow>, quality: i32) {
    let _ = ui.upgrade_in_event_loop(move |ui| {
        let vs = ui.global::<VideoState<'_>>();
        vs.set_switching_quality(false);
        vs.set_quality_idx(quality);
        vs.set_quality_unavailable(true);
    });
}

fn selected_subtitle(tracks: &[(String, String)], idx: i32) -> Option<String> {
    if idx == 3 {
        return None;
    }
    let lang = if idx == 2 { "en" } else { "uk" };
    let native = tracks.iter().find(|(l, _)| l.starts_with(lang));
    let selected = native.or_else(|| {
        if idx == 0 {
            tracks.iter().find(|(l, _)| l.starts_with("en"))
        } else {
            None
        }
    })?;
    let mut url = reqwest::Url::parse(&selected.1).ok()?;
    // Both InnerTube and yt-dlp expose timedtext; request a format libmpv reads.
    let pairs: Vec<_> = url
        .query_pairs()
        .filter(|(k, _)| k != "fmt")
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    url.set_query(None);
    url.query_pairs_mut()
        .extend_pairs(pairs)
        .append_pair("fmt", "vtt");
    Some(url.into())
}

fn publish_outcome(ui: &Weak<AppWindow>, operation: Option<(usize, &'static str)>, previous: u64) {
    if diagnostics::sequence() == previous {
        return;
    }
    let events = diagnostics::recent();
    let outcome = operation.and_then(|(idx, name)| {
        events
            .iter()
            .rev()
            .find(|e| e.operation == name && e.sequence > previous)
            .map(|e| {
                let auxiliary: &[&str] = match name {
                    "video_details" => &["ryd", "sponsorblock", "related_search"],
                    "video_channel" => &["channel_playlists"],
                    "video_library" => &["library_part"],
                    "music_home" => &["music_home_part"],
                    "music_search" => &["music_search_tracks", "music_search_albums"],
                    _ => &[],
                };
                let outcome = if e.result == "ok" {
                    events
                        .iter()
                        .rev()
                        .find(|aux| {
                            aux.sequence > previous
                                && aux.result == "error"
                                && auxiliary.contains(&aux.operation.as_str())
                        })
                        .unwrap_or(e)
                } else {
                    e
                };
                (idx, outcome.clone())
            })
    });
    let labels: Vec<SharedString> = events
        .iter()
        .rev()
        .map(|e| {
            SharedString::from(format!(
                "{} · {} · {} · {}",
                e.timestamp.get(11..19).unwrap_or(&e.timestamp),
                e.category,
                e.operation,
                diagnostics::redact(&e.detail, 80)
            ))
        })
        .collect();
    let _ = ui.upgrade_in_event_loop(move |ui| {
        ui.global::<YoutubeDiagnostics<'_>>()
            .set_events(ModelRc::new(VecModel::from(labels)));
        if let Some((idx, event)) = outcome {
            let issues = ui.global::<YoutubeDiagnostics<'_>>().get_issues();
            if idx < issues.row_count() {
                issues.set_row_data(
                    idx,
                    YoutubeIssueModel {
                        category: if event.result == "error" {
                            event.category.into()
                        } else {
                            SharedString::default()
                        },
                        detail: event.detail.into(),
                        sequence: event.sequence.min(i32::MAX as u64) as i32,
                    },
                );
            }
            // A deadline is terminal, never an endless loading indicator.
            let vs = ui.global::<VideoState<'_>>();
            match idx {
                0 => vs.set_feed_loading(false),
                1 => vs.set_search_loading(false),
                2 => vs.set_up_next_loading(false),
                5 => vs.set_comments_loading(false),
                6 => vs.set_subs_loading(false),
                9 | 10 => ui.global::<MusicState<'_>>().set_ytm_loading(false),
                _ => (),
            }
        }
    });
}

fn refresh_diagnostics(ui: &Weak<AppWindow>) {
    let cookies_present = cookies::default_cookies_path().is_file();
    let mpv_path = mpv::find_mpv_library();
    let ytdlp_found = ytdlp::find_ytdlp_binary().is_some();
    let started = Instant::now();
    let version_result = ytdlp::version();
    diagnostics::record(
        "ytdlp_probe",
        "",
        started,
        version_result.as_ref().err().map(String::as_str),
    );
    let version = version_result.unwrap_or_else(|e| diagnostics::redact(&e, 100));
    let _ = ui.upgrade_in_event_loop(move |ui| {
        let dg = ui.global::<YoutubeDiagnostics<'_>>();
        dg.set_cookies_present(cookies_present);
        dg.set_mpv_found(mpv_path.is_some());
        dg.set_mpv_path(
            mpv_path
                .map(|p| p.display().to_string())
                .unwrap_or_default()
                .into(),
        );
        dg.set_ytdlp_found(ytdlp_found);
        dg.set_ytdlp_version(version.into());
    });
}

async fn fetch_track_lyrics(
    yt: &YoutubeClient,
    cache: &mut LyricsCache,
    track: &YtmTrack,
) -> LyricsPayload {
    let started = Instant::now();
    if let Some(hit) = cache.get_cached(&track.id) {
        diagnostics::record(
            "lyrics",
            &track.id,
            started,
            matches!(hit, LyricsPayload::None).then_some("lyrics not found (cached)"),
        );
        return hit;
    }
    let result = tokio::time::timeout(Duration::from_secs(20), async {
        match cache
            .fetch_lrclib(&track.title, &track.artists, track.duration_secs)
            .await
        {
            Some(p) => Ok(p),
            None => yt.fetch_ytm_plain_lyrics(&track.id).await,
        }
    })
    .await
    .unwrap_or_else(|_| Err("lyrics request timed out".to_owned()));
    let error = match &result {
        Err(e) => Some(e.as_str()),
        Ok(LyricsPayload::None) => Some("lyrics not found"),
        _ => None,
    };
    diagnostics::record("lyrics", &track.id, started, error);
    if let Ok(payload) = &result {
        cache.put_cached(&track.id, payload.clone());
    }
    result.unwrap_or(LyricsPayload::None)
}

fn resolve_likes_label(yt_likes: Option<u32>, ryd_votes: Option<VoteCounts>) -> String {
    if let Some(n) = yt_likes {
        return format_compact_count(u64::from(n));
    }
    if let Some(v) = ryd_votes {
        return ryd::format_vote_label(v.likes);
    }
    // Unknown: the screen shows the icon without a count, never an em dash.
    String::new()
}

fn attach_watch_progress(shared: &Arc<Mutex<SharedState>>, items: &mut [VideoItemData]) {
    if let Ok(s) = shared.lock() {
        for it in items {
            if let Some(&p) = s.watch_progress.get(&it.id) {
                it.watched_progress = types::f32_wrapper::F32Wrap(p);
            }
        }
    }
}

fn build_video_card_model(items: &[VideoItemData]) -> ModelRc<VideoCardModel> {
    let rows: Vec<VideoCardModel> = items
        .iter()
        .map(|it| {
            // A card without a channel says nothing about views: a bare count
            // is not a card (design review 2).
            let meta = it.channel_name.clone();
            let views = if it.channel_name.is_empty() {
                String::new()
            } else {
                it.view_count.map(format_views).unwrap_or_default()
            };
            VideoCardModel {
                vid: SharedString::from(it.id.as_str()),
                cid: SharedString::from(it.channel_id.as_str()),
                title: SharedString::from(it.title.as_str()),
                channel: SharedString::from(it.channel_name.as_str()),
                meta: SharedString::from(meta.as_str()),
                views: SharedString::from(views.as_str()),
                duration: SharedString::from(it.duration_text.as_str()),
                duration_secs: it.duration_secs as i32,
                thumb: Image::default(),
                has_thumb: false,
                avatar: Image::default(),
                has_avatar: false,
                progress: it.watched_progress.0,
                is_4k: it.is_4k,
                is_long: it.duration_secs >= 20 * 60,
                thumb_url: SharedString::from(it.thumb_url.as_str()),
                avatar_url: SharedString::from(it.avatar_url.as_str()),
            }
        })
        .collect();
    ModelRc::new(VecModel::from(rows))
}

fn build_channel_model(items: &[ChannelEntry]) -> ModelRc<ChannelItemModel> {
    let rows: Vec<ChannelItemModel> = items
        .iter()
        .map(|c| ChannelItemModel {
            cid: SharedString::from(c.id.as_str()),
            name: SharedString::from(c.name.as_str()),
            subtitle: SharedString::from(c.subtitle.as_str()),
            avatar: Image::default(),
            has_avatar: false,
            has_new: c.has_new,
        })
        .collect();
    ModelRc::new(VecModel::from(rows))
}

fn build_playlist_model(items: &[PlaylistEntry]) -> ModelRc<PlaylistItemModel> {
    let rows: Vec<PlaylistItemModel> = items
        .iter()
        .map(|p| PlaylistItemModel {
            pid: SharedString::from(p.id.as_str()),
            title: SharedString::from(p.title.as_str()),
            subtitle: SharedString::from(p.subtitle.as_str()),
            count_text: SharedString::from(format!("{} videos", p.video_count)),
            thumb: Image::default(),
            has_thumb: false,
        })
        .collect();
    ModelRc::new(VecModel::from(rows))
}

fn build_comment_model(items: &[CommentEntry]) -> ModelRc<CommentItemModel> {
    let rows: Vec<CommentItemModel> = items
        .iter()
        .map(|c| CommentItemModel {
            id: SharedString::from(c.id.as_str()),
            author: SharedString::from(c.author.as_str()),
            initial: SharedString::from(c.author_initial.as_str()),
            body: SharedString::from(c.body.as_str()),
            likes: c.likes as i32,
            published: SharedString::from(c.published_text.as_str()),
            liked: false,
        })
        .collect();
    ModelRc::new(VecModel::from(rows))
}

fn build_chapters_model(items: &[ChapterEntry]) -> ModelRc<ChapterItemModel> {
    let rows: Vec<ChapterItemModel> = items
        .iter()
        .map(|ch| ChapterItemModel {
            title: SharedString::from(ch.title.as_str()),
            time_text: SharedString::from(format_duration(ch.start_secs)),
            start_secs: ch.start_secs as i32,
            thumb: Image::default(),
            has_thumb: false,
        })
        .collect();
    ModelRc::new(VecModel::from(rows))
}

fn build_sponsor_markers(
    segments: &[SponsorSegment],
    duration_secs: u32,
) -> ModelRc<SponsorMarkerModel> {
    let dur = f64::from(duration_secs.max(1));
    let rows: Vec<SponsorMarkerModel> = segments
        .iter()
        .map(|s| {
            let start = (s.start / dur).clamp(0.0, 1.0) as f32;
            let end = (s.end / dur).clamp(start as f64, 1.0) as f32;
            SponsorMarkerModel {
                start_frac: start,
                width_frac: (end - start).max(0.01),
                category: SharedString::from(s.category.as_str()),
            }
        })
        .collect();
    ModelRc::new(VecModel::from(rows))
}

fn build_ytm_track_model(items: &[YtmTrack]) -> ModelRc<MusicTrackModel> {
    let rows: Vec<MusicTrackModel> = items
        .iter()
        .enumerate()
        .map(|(i, t)| MusicTrackModel {
            id: SharedString::from(t.id.as_str()),
            title: SharedString::from(t.title.as_str()),
            artists: SharedString::from(t.artists.as_str()),
            album: SharedString::from(t.album.as_str()),
            album_id: SharedString::from(t.album_id.as_deref().unwrap_or("")),
            duration_text: SharedString::from(t.duration_text.as_str()),
            duration_secs: t.duration_secs as i32,
            cover: Image::default(),
            has_cover: false,
            cover_id: ((i % 8) + 1) as i32,
            cover_url: SharedString::from(t.cover_url.as_str()),
        })
        .collect();
    ModelRc::new(VecModel::from(rows))
}

fn build_ytm_album_model(items: &[YtmAlbumCard]) -> ModelRc<MusicAlbumModel> {
    let rows: Vec<MusicAlbumModel> = items
        .iter()
        .enumerate()
        .map(|(i, a)| MusicAlbumModel {
            id: SharedString::from(a.id.as_str()),
            title: SharedString::from(a.title.as_str()),
            subtitle: SharedString::from(a.subtitle.as_str()),
            cover: Image::default(),
            has_cover: false,
            cover_id: ((i % 8) + 1) as i32,
            cover_url: SharedString::from(a.cover_url.as_str()),
            is_playlist: a.is_playlist,
        })
        .collect();
    ModelRc::new(VecModel::from(rows))
}

fn apply_channel_to_ui(ui: &AppWindow, ch: &ChannelPageData) {
    let vs = ui.global::<VideoState<'_>>();
    vs.set_channel_id(SharedString::from(ch.id.as_str()));
    vs.set_channel_name(SharedString::from(ch.name.as_str()));
    let mut parts = Vec::new();
    if let Some(subs) = ch.subscriber_count {
        parts.push(format_subscribers(subs));
    }
    if let Some(vids) = ch.video_count {
        parts.push(format_video_count(vids));
    }
    vs.set_channel_sub_text(SharedString::from(parts.join(" · ")));
    vs.set_channel_description(SharedString::from(ch.description.as_str()));
    vs.set_channel_videos(build_video_card_model(&ch.videos));
    vs.set_channel_playlists(build_playlist_model(&ch.playlists));
}

fn apply_lyrics_to_ui(ui: &AppWindow, payload: &LyricsPayload) {
    let ms = ui.global::<MusicState<'_>>();
    ms.set_ytm_lyric_active(0);
    match payload {
        LyricsPayload::Synced { source, lines } => {
            let rows: Vec<LyricLineModel> = lines
                .iter()
                .map(|l| LyricLineModel {
                    time_secs: l.time_secs,
                    text: SharedString::from(l.text.as_str()),
                })
                .collect();
            ms.set_ytm_lyrics(ModelRc::new(VecModel::from(rows)));
            ms.set_ytm_lyrics_synced(true);
            ms.set_ytm_lyrics_source(SharedString::from(source.as_str()));
        }
        LyricsPayload::Plain { source, lines } => {
            let rows: Vec<LyricLineModel> = lines
                .iter()
                .map(|l| LyricLineModel {
                    time_secs: 0.0,
                    text: SharedString::from(l.as_str()),
                })
                .collect();
            ms.set_ytm_lyrics(ModelRc::new(VecModel::from(rows)));
            ms.set_ytm_lyrics_synced(false);
            ms.set_ytm_lyrics_source(SharedString::from(source.as_str()));
        }
        LyricsPayload::None => {
            ms.set_ytm_lyrics(ModelRc::new(VecModel::<LyricLineModel>::default()));
            ms.set_ytm_lyrics_synced(false);
            ms.set_ytm_lyrics_source(SharedString::from(""));
        }
    }
}

#[derive(Clone, Copy)]
enum ImageTargetList {
    Feed,
    SearchVideos,
    UpNext,
    ChannelVideos,
    SubsVideos,
    LibraryContinue,
}

#[derive(Clone, Copy)]
enum ChannelTargetList {
    SearchChannels,
    SubsChannels,
}

#[derive(Clone, Copy)]
enum PlaylistTargetList {
    SearchPlaylists,
    ChannelPlaylists,
    LibraryPlaylists,
}

#[derive(Clone, Copy)]
enum YtmTrackTarget {
    Continue,
    SearchTracks,
    QueueTracks,
}

#[derive(Clone, Copy)]
enum YtmAlbumTarget {
    Mixes,
    SearchAlbums,
}

fn spawn_single_image(
    http: reqwest::Client,
    thumbs_dir: std::path::PathBuf,
    cache: Arc<std::sync::Mutex<HashMap<String, SharedPixelBuffer<Rgba8Pixel>>>>,
    ui_weak: Weak<AppWindow>,
    url: String,
    w: u32,
    h: u32,
    slot: ImageSlotKind,
    id: String,
) {
    tokio::spawn(async move {
        let buf = get_or_fetch_buf(&http, &thumbs_dir, &cache, &url, w, h).await;
        let Ok(buf) = buf else { return };
        let blurred = if slot == ImageSlotKind::VideoThumb {
            Some(thumbs::loading_backdrop(&buf))
        } else {
            None
        };
        let _ = ui_weak.upgrade_in_event_loop(move |ui| {
            let img = Image::from_rgba8(buf);
            let vs = ui.global::<VideoState<'_>>();
            match slot {
                ImageSlotKind::VideoThumb => {
                    if vs.get_current_vid().as_str() == id {
                        vs.set_current_thumb(img);
                        if let Some(blurred) = blurred {
                            vs.set_loading_thumb(Image::from_rgba8(blurred));
                        }
                        vs.set_has_current_thumb(true);
                    }
                }
                ImageSlotKind::VideoAvatar => {
                    if vs.get_current_cid().as_str() == id {
                        vs.set_current_avatar(img.clone());
                        vs.set_has_current_avatar(true);
                    }
                    if vs.get_channel_id().as_str() == id {
                        vs.set_channel_avatar(img);
                        vs.set_has_channel_avatar(true);
                    }
                }
                ImageSlotKind::ChannelBanner => {
                    if vs.get_channel_id().as_str() == id {
                        vs.set_channel_banner(img);
                        vs.set_has_channel_banner(true);
                    }
                }
                ImageSlotKind::MusicCover => {
                    let ms = ui.global::<MusicState<'_>>();
                    if ms.get_current_track_id().as_str() == id {
                        ms.set_current_cover(img.clone());
                        ms.set_has_current_cover(true);
                    }
                    ms.set_album_cover(img);
                    ms.set_has_album_cover(true);
                }
            }
        });
    });
}

fn spawn_video_list_images(
    http: &reqwest::Client,
    thumbs_dir: &std::path::PathBuf,
    cache: &Arc<std::sync::Mutex<HashMap<String, SharedPixelBuffer<Rgba8Pixel>>>>,
    ui_weak: &Weak<AppWindow>,
    items: &[VideoItemData],
    target: ImageTargetList,
) {
    for (idx, item) in items.iter().enumerate() {
        if !item.thumb_url.is_empty() {
            let http = http.clone();
            let dir = thumbs_dir.clone();
            let cache = Arc::clone(cache);
            let ui_weak = ui_weak.clone();
            let url = item.thumb_url.clone();
            let vid = item.id.clone();
            tokio::spawn(async move {
                let Ok(buf) = get_or_fetch_buf(&http, &dir, &cache, &url, 360, 202).await else {
                    return;
                };
                let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                    let vs = ui.global::<VideoState<'_>>();
                    let model = match target {
                        ImageTargetList::Feed => vs.get_feed_items(),
                        ImageTargetList::SearchVideos => vs.get_search_videos(),
                        ImageTargetList::UpNext => vs.get_up_next(),
                        ImageTargetList::ChannelVideos => vs.get_channel_videos(),
                        ImageTargetList::SubsVideos => vs.get_subs_videos(),
                        ImageTargetList::LibraryContinue => vs.get_library_continue(),
                    };
                    if let Some(mut row) = model.row_data(idx)
                        && row.vid.as_str() == vid
                    {
                        row.thumb = Image::from_rgba8(buf);
                        row.has_thumb = true;
                        model.set_row_data(idx, row);
                    }
                });
            });
        }
        if !item.avatar_url.is_empty() {
            let http = http.clone();
            let dir = thumbs_dir.clone();
            let cache = Arc::clone(cache);
            let ui_weak = ui_weak.clone();
            let url = item.avatar_url.clone();
            let vid = item.id.clone();
            tokio::spawn(async move {
                let Ok(buf) = get_or_fetch_buf(&http, &dir, &cache, &url, 64, 64).await else {
                    return;
                };
                let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                    let vs = ui.global::<VideoState<'_>>();
                    let model = match target {
                        ImageTargetList::Feed => vs.get_feed_items(),
                        ImageTargetList::SearchVideos => vs.get_search_videos(),
                        ImageTargetList::UpNext => vs.get_up_next(),
                        ImageTargetList::ChannelVideos => vs.get_channel_videos(),
                        ImageTargetList::SubsVideos => vs.get_subs_videos(),
                        ImageTargetList::LibraryContinue => vs.get_library_continue(),
                    };
                    if let Some(mut row) = model.row_data(idx)
                        && row.vid.as_str() == vid
                    {
                        row.avatar = Image::from_rgba8(buf);
                        row.has_avatar = true;
                        model.set_row_data(idx, row);
                    }
                });
            });
        }
    }
}

fn spawn_channel_avatars(
    http: &reqwest::Client,
    thumbs_dir: &std::path::PathBuf,
    cache: &Arc<std::sync::Mutex<HashMap<String, SharedPixelBuffer<Rgba8Pixel>>>>,
    ui_weak: &Weak<AppWindow>,
    channels: &[ChannelEntry],
    target: ChannelTargetList,
) {
    for (idx, ch) in channels.iter().enumerate() {
        if ch.avatar_url.is_empty() {
            continue;
        }
        let http = http.clone();
        let dir = thumbs_dir.clone();
        let cache = Arc::clone(cache);
        let ui_weak = ui_weak.clone();
        let url = ch.avatar_url.clone();
        let cid = ch.id.clone();
        tokio::spawn(async move {
            let Ok(buf) = get_or_fetch_buf(&http, &dir, &cache, &url, 64, 64).await else {
                return;
            };
            let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                let vs = ui.global::<VideoState<'_>>();
                let model = match target {
                    ChannelTargetList::SearchChannels => vs.get_search_channels(),
                    ChannelTargetList::SubsChannels => vs.get_subs_channels(),
                };
                if let Some(mut row) = model.row_data(idx)
                    && row.cid.as_str() == cid
                {
                    row.avatar = Image::from_rgba8(buf);
                    row.has_avatar = true;
                    model.set_row_data(idx, row);
                }
            });
        });
    }
}

fn spawn_playlist_thumbs(
    http: &reqwest::Client,
    thumbs_dir: &std::path::PathBuf,
    cache: &Arc<std::sync::Mutex<HashMap<String, SharedPixelBuffer<Rgba8Pixel>>>>,
    ui_weak: &Weak<AppWindow>,
    playlists: &[PlaylistEntry],
    target: PlaylistTargetList,
) {
    for (idx, pl) in playlists.iter().enumerate() {
        if pl.thumb_url.is_empty() {
            continue;
        }
        let http = http.clone();
        let dir = thumbs_dir.clone();
        let cache = Arc::clone(cache);
        let ui_weak = ui_weak.clone();
        let url = pl.thumb_url.clone();
        let pid = pl.id.clone();
        tokio::spawn(async move {
            let Ok(buf) = get_or_fetch_buf(&http, &dir, &cache, &url, 224, 126).await else {
                return;
            };
            let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                let vs = ui.global::<VideoState<'_>>();
                let model = match target {
                    PlaylistTargetList::SearchPlaylists => vs.get_search_playlists(),
                    PlaylistTargetList::ChannelPlaylists => vs.get_channel_playlists(),
                    PlaylistTargetList::LibraryPlaylists => vs.get_library_playlists(),
                };
                if let Some(mut row) = model.row_data(idx)
                    && row.pid.as_str() == pid
                {
                    row.thumb = Image::from_rgba8(buf);
                    row.has_thumb = true;
                    model.set_row_data(idx, row);
                }
            });
        });
    }
}

fn spawn_ytm_track_covers(
    http: &reqwest::Client,
    thumbs_dir: &std::path::PathBuf,
    cache: &Arc<std::sync::Mutex<HashMap<String, SharedPixelBuffer<Rgba8Pixel>>>>,
    ui_weak: &Weak<AppWindow>,
    tracks: &[YtmTrack],
    target: YtmTrackTarget,
) {
    for (idx, tr) in tracks.iter().enumerate() {
        if tr.cover_url.is_empty() {
            continue;
        }
        let http = http.clone();
        let dir = thumbs_dir.clone();
        let cache = Arc::clone(cache);
        let ui_weak = ui_weak.clone();
        let url = tr.cover_url.clone();
        let id = tr.id.clone();
        tokio::spawn(async move {
            let Ok(buf) = get_or_fetch_buf(&http, &dir, &cache, &url, 128, 128).await else {
                return;
            };
            let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                let ms = ui.global::<MusicState<'_>>();
                let model = match target {
                    YtmTrackTarget::Continue => ms.get_ytm_continue(),
                    YtmTrackTarget::SearchTracks => ms.get_ytm_search_tracks(),
                    YtmTrackTarget::QueueTracks => ms.get_queue_tracks(),
                };
                if let Some(mut row) = model.row_data(idx)
                    && row.id.as_str() == id
                {
                    row.cover = Image::from_rgba8(buf);
                    row.has_cover = true;
                    model.set_row_data(idx, row);
                }
            });
        });
    }
}

fn spawn_ytm_album_covers(
    http: &reqwest::Client,
    thumbs_dir: &std::path::PathBuf,
    cache: &Arc<std::sync::Mutex<HashMap<String, SharedPixelBuffer<Rgba8Pixel>>>>,
    ui_weak: &Weak<AppWindow>,
    albums: &[YtmAlbumCard],
    target: YtmAlbumTarget,
) {
    for (idx, alb) in albums.iter().enumerate() {
        if alb.cover_url.is_empty() {
            continue;
        }
        let http = http.clone();
        let dir = thumbs_dir.clone();
        let cache = Arc::clone(cache);
        let ui_weak = ui_weak.clone();
        let url = alb.cover_url.clone();
        let id = alb.id.clone();
        tokio::spawn(async move {
            let Ok(buf) = get_or_fetch_buf(&http, &dir, &cache, &url, 128, 128).await else {
                return;
            };
            let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                let ms = ui.global::<MusicState<'_>>();
                let model = match target {
                    YtmAlbumTarget::Mixes => ms.get_ytm_mixes(),
                    YtmAlbumTarget::SearchAlbums => ms.get_ytm_search_albums(),
                };
                if let Some(mut row) = model.row_data(idx)
                    && row.id.as_str() == id
                {
                    row.cover = Image::from_rgba8(buf);
                    row.has_cover = true;
                    model.set_row_data(idx, row);
                }
            });
        });
    }
}

async fn get_or_fetch_buf(
    http: &reqwest::Client,
    thumbs_dir: &std::path::PathBuf,
    cache: &Arc<std::sync::Mutex<HashMap<String, SharedPixelBuffer<Rgba8Pixel>>>>,
    url: &str,
    w: u32,
    h: u32,
) -> Result<SharedPixelBuffer<Rgba8Pixel>, String> {
    let key = format!("{url}|{w}x{h}");
    if let Ok(guard) = cache.lock()
        && let Some(buf) = guard.get(&key)
    {
        return Ok(buf.clone());
    }
    let buf = thumbs::fetch_thumbnail_buffer(http, thumbs_dir, url, w, h).await?;
    if let Ok(mut guard) = cache.lock() {
        if guard.len() >= 64
            && let Some(first) = guard.keys().next().cloned()
        {
            guard.remove(&first);
        }
        guard.insert(key, buf.clone());
    }
    Ok(buf)
}

#[cfg(test)]
mod diagnostics_ui_tests {
    use super::*;

    #[test]
    fn unresolved_playback_blocks_all_transport_commands() {
        let commands = [
            Cmd::MpvPause(false),
            Cmd::MpvSeekAbs(10.0),
            Cmd::MpvSeekRel(10.0),
            Cmd::MpvSubtitles(0),
            Cmd::MpvSpeed(1.25),
            Cmd::MpvAudioOnly(false),
            Cmd::MpvStop,
            Cmd::PollMpv,
        ];
        for cmd in commands {
            assert!(
                !cmd.dispatchable(false),
                "must not reach the player after resolve Err: {cmd:?}"
            );
            assert!(cmd.dispatchable(true));
        }
    }

    #[test]
    fn subtitles_prefer_uk_then_en_and_off_never_loads_a_track() {
        let tracks = vec![
            (
                "en".into(),
                "https://www.youtube.com/api/timedtext?lang=en&fmt=json3".into(),
            ),
            (
                "uk".into(),
                "https://www.youtube.com/api/timedtext?lang=uk".into(),
            ),
        ];
        assert!(selected_subtitle(&tracks, 0).unwrap().contains("lang=uk"));
        assert!(
            selected_subtitle(&tracks[..1], 0)
                .unwrap()
                .contains("lang=en")
        );
        assert!(selected_subtitle(&tracks, 2).unwrap().contains("lang=en"));
        assert!(selected_subtitle(&tracks, 0).unwrap().contains("fmt=vtt"));
        assert_eq!(selected_subtitle(&tracks, 3), None);
        let translated = vec![(
            "uk".into(),
            "https://www.youtube.com/api/timedtext?lang=en&tlang=uk&fmt=json3".into(),
        )];
        assert!(
            selected_subtitle(&translated, 1)
                .unwrap()
                .contains("tlang=uk")
        );
        let prefs: VideoPrefs = serde_json::from_str(r#"{"cookie_browser":3}"#).unwrap();
        assert_eq!(prefs.cookie_browser, 3);
        assert!(prefs.sponsorblock_enabled);
    }

    #[test]
    fn inline_playback_and_catalog_show_the_latest_real_failure() {
        // AppWindow construction uses the same stack budget as the walk tests.
        std::thread::Builder::new()
            .stack_size(16 * 1024 * 1024)
            .spawn(|| {
                i_slint_backend_testing::init_no_event_loop();
                let ui = AppWindow::new().unwrap();
                let video = ui.global::<VideoState<'_>>();
                for (x, zone) in [
                    (0.0, -1),
                    (245.0, -1),
                    (246.0, 0),
                    (490.0, 0),
                    (491.0, 1),
                    (735.0, 1),
                ] {
                    assert_eq!(video.invoke_tap_zone(x), zone);
                }
                let picks = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
                let picked = picks.clone();
                video.on_player_set_subtitles(move |idx| picked.borrow_mut().push(idx));
                video.invoke_select_subtitles(2);
                assert!(video.get_captions_on());
                video.invoke_toggle_captions();
                assert_eq!(video.get_subtitle_idx(), 3);
                assert!(!video.get_captions_on());
                video.invoke_toggle_captions();
                assert_eq!(video.get_subtitle_idx(), 2);
                assert_eq!(*picks.borrow(), vec![2, 3, 2]);
                ui.global::<Shell<'_>>().set_route(Route::VideoPlayer);
                ui.set_push_x(0.0);
                video.set_hud_visible(true);
                ui.invoke_tapped(620.0, 52.0);
                assert!(
                    !video.get_captions_on(),
                    "tap must hit the drawn caption button"
                );
                video.set_duration_secs(200);
                video.set_progress(0.5);
                ui.invoke_tapped(228.0, 212.0);
                assert!(
                    (video.get_progress() - 0.45).abs() < 0.001,
                    "rewind target must seek ten seconds, not toggle playback"
                );
                ui.invoke_tapped(507.0, 267.0);
                assert!(
                    (video.get_progress() - 0.5).abs() < 0.001,
                    "forward target must include its bottom-right edge"
                );
                ui.invoke_tapped(368.0, 410.0);
                assert!(
                    (video.get_progress() - 0.5).abs() < 0.001,
                    "timeline midpoint must match the 736 px player"
                );
                let destination = std::rc::Rc::new(std::cell::Cell::new(Route::None));
                let captured = destination.clone();
                ui.global::<crate::Navigator<'_>>()
                    .on_go(move |route| captured.set(route));
                ui.invoke_tapped(748.0, 52.0);
                assert_eq!(
                    destination.get(),
                    Route::None,
                    "dock must not activate player settings"
                );
                ui.invoke_tapped(684.0, 52.0);
                assert_eq!(destination.get(), Route::VideoSettings);
                ui.global::<Shell<'_>>().set_route(Route::VideoSettings);
                ui.invoke_tapped(576.0, 176.0);
                ui.invoke_tapped(576.0, 232.0);
                assert_eq!(video.get_speed_idx(), 2);
                ui.invoke_tapped(576.0, 120.0);
                ui.invoke_tapped(576.0, 290.0);
                assert_eq!(video.get_quality_idx(), 3);
                ui.invoke_tapped(576.0, 288.0);
                assert!(!video.get_sponsorblock_on());
                ui.invoke_tapped(576.0, 344.0);
                ui.invoke_tapped(576.0, 290.0);
                assert_eq!(read_prefs_from_ui(&ui).cookie_browser, 3);
                let state = ui.global::<YoutubeDiagnostics<'_>>();
                state.set_issues(ModelRc::new(VecModel::from(vec![
                    YoutubeIssueModel::default(
                    );
                    14
                ])));
                let issues = state.get_issues();
                issues.set_row_data(
                    12,
                    YoutubeIssueModel {
                        category: "mpv_ipc".into(),
                        detail: "mpv IPC disconnected".into(),
                        sequence: 1,
                    },
                );
                assert_eq!(state.invoke_newer(12, 9), 12);
                issues.set_row_data(
                    10,
                    YoutubeIssueModel {
                        category: "network".into(),
                        detail: "DNS lookup failed".into(),
                        sequence: 2,
                    },
                );
                assert_eq!(state.invoke_newer(12, 10), 10);
                issues.set_row_data(
                    12,
                    YoutubeIssueModel {
                        category: "sign_in".into(),
                        detail: "Sign in to confirm you're not a bot".into(),
                        sequence: 3,
                    },
                );
                assert_eq!(state.invoke_newer(12, 10), 12);
                issues.set_row_data(12, YoutubeIssueModel::default());
                assert_eq!(state.invoke_newer(12, 10), 10);
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn home_feed_task_is_non_blocking_and_cancels_stale_generation() {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        let dir = std::env::temp_dir().join(format!("blink-yt-feed-gen-{}", std::process::id()));
        let yt = YoutubeClient::new(&dir).unwrap();
        let http = reqwest::Client::new();
        let cache = Arc::new(Mutex::new(HashMap::new()));
        let shared = Arc::new(Mutex::new(SharedState::new(VideoPrefs::default())));
        let active_gen = Arc::new(std::sync::atomic::AtomicU64::new(1));

        rt.block_on(async {
            // Spawning returns immediately without waiting for network resolution.
            let start = Instant::now();
            let handle = spawn_home_feed_task(
                FeedCategory::All,
                yt,
                http,
                dir.clone(),
                cache,
                Weak::default(),
                shared,
                Arc::clone(&active_gen),
                1,
            );
            assert!(start.elapsed() < Duration::from_millis(50));
            // Supersede generation 1 before it finishes and abort cleanly.
            active_gen.store(2, std::sync::atomic::Ordering::SeqCst);
            handle.abort();
            let _ = handle.await;
        });
        let _ = std::fs::remove_dir_all(dir);
    }
}
