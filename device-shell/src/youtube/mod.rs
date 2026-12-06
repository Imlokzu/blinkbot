//! YouTube + YouTube Music service running network, decoding, and `mpv` IPC
//! off the Slint UI thread.

pub mod client;
pub mod cookies;
pub mod lyrics;
pub mod mpv;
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
    AppWindow, ChapterItemModel, CommentItemModel, LyricLineModel, MusicAlbumModel, MusicState,
    MusicTrackModel, PlaylistItemModel, SettingsState, SponsorMarkerModel, VideoCardModel,
    VideoState, ChannelItemModel,
};

use client::YoutubeClient;
use cookies::CookieStatus;
use lyrics::LyricsCache;
use mpv::MpvController;
use ryd::RydClient;
use sponsorblock::SponsorBlockClient;
use types::{
    ChannelEntry, ChannelPageData, ChapterEntry, CommentEntry, FeedCategory, LyricsPayload,
    MpvStatus, PlaylistEntry, SponsorSegment, VideoDetailsData, VideoItemData, VideoPrefs,
    VideoSearchFilter, VoteCounts, YtmAlbumCard, YtmTrack, MusicSearchFilterKind,
    format_compact_count, format_duration, format_subscribers, format_views,
};

/// Commands sent from the UI thread to the background YouTube/mpv worker.
#[derive(Debug)]
enum Cmd {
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
    LoadShorts,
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
    MpvSubVisibility(bool),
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

/// Wires YouTube + YouTube Music backends and `mpv` IPC into `AppWindow`.
pub fn wire(ui: &AppWindow) -> YoutubeHandle {
    let prefs = client::load_prefs();
    let shared = Arc::new(Mutex::new(SharedState::new(prefs.clone())));

    // Sync initial preferences to Slint globals.
    {
        let vs = ui.global::<VideoState<'_>>();
        vs.set_sponsorblock_on(prefs.sponsorblock_enabled);
        vs.set_show_dislikes(prefs.show_dislikes);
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
                    eprintln!("youtube: failed to build tokio runtime: {e}");
                    return;
                }
            };
            rt.block_on(worker_loop(
                rx,
                tx_worker,
                ui_weak,
                shared_worker,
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
    }
}

fn wire_video_callbacks(
    ui: &AppWindow,
    tx: &mpsc::Sender<Cmd>,
    shared: &Arc<Mutex<SharedState>>,
) {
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
                vs.set_current_channel(channel.clone());
                vs.set_duration_secs(secs.max(1));
                vs.set_progress(0.0);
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
        vs.on_load_shorts(move || {
            let _ = tx.send(Cmd::LoadShorts);
        });
    }
    {
        let tx = tx.clone();
        let ui_weak = ui.as_weak();
        vs.on_player_toggle_play(move || {
            if let Some(ui) = ui_weak.upgrade() {
                let playing = ui.global::<VideoState<'_>>().get_playing();
                let _ = tx.send(Cmd::MpvPause(!playing));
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
                let vid = vs.get_current_vid().to_string();
                let audio_only = vs.get_audio_only();
                let start = Some(f64::from(vs.get_progress()) * f64::from(vs.get_duration_secs()));
                let _ = tx.send(Cmd::PlayCurrentVideo {
                    vid,
                    quality_idx: q_idx,
                    audio_only,
                    start_secs: start,
                });
            }
        });
    }
    {
        let tx = tx.clone();
        vs.on_player_set_subtitles(move |sub_idx| {
            let _ = tx.send(Cmd::MpvSubVisibility(sub_idx != 3));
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

fn wire_music_callbacks(
    ui: &AppWindow,
    tx: &mpsc::Sender<Cmd>,
    shared: &Arc<Mutex<SharedState>>,
) {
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
    }
}

async fn worker_loop(
    rx: mpsc::Receiver<Cmd>,
    _tx_self: mpsc::Sender<Cmd>,
    ui_weak: Weak<AppWindow>,
    shared: Arc<Mutex<SharedState>>,
) {
    let cache_dir = thumbs::cache_root();
    let thumbs_dir = thumbs::default_thumbs_dir();
    let rp_storage = cache_dir.join("rustypipe");
    let http = reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (Linux; Android 12) AppleWebKit/537.36")
        .build()
        .unwrap_or_else(|_| reqwest::Client::new());

    let mut yt = match YoutubeClient::new(&rp_storage) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("youtube: client init error: {e}");
            return;
        }
    };
    let mut sb = SponsorBlockClient::new(http.clone());
    let mut ryd_client = RydClient::new(http.clone());
    let mut lyrics_cache = LyricsCache::new(http.clone());
    let mpv = MpvController::new(mpv::default_socket_path());

    // Report initial mpv availability. The detail (which binary was looked for,
    // where) belongs in the log, never on the screen: the person sees plain
    // words and a way to try again.
    {
        let missing = mpv.is_missing();
        if missing {
            eprintln!(
                "youtube: mpv not found (looked for `mpv` in PATH, /usr/bin, /usr/local/bin, \
                 /opt/homebrew/bin; IPC socket {})",
                mpv::default_socket_path().display()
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

    while let Ok(cmd) = rx.recv() {
        match cmd {
            Cmd::ReloadCookies => {
                let status = yt.reload_cookies().await;
                let signed_in = matches!(status, CookieStatus::SignedIn { .. });
                let status_label = match &status {
                    CookieStatus::SignedIn { cookie_count, .. } => {
                        format!("Signed in ({cookie_count} cookies)")
                    }
                    CookieStatus::InvalidOrEmpty { reason, .. } => reason.clone(),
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
                let _ = ui_weak.upgrade_in_event_loop(|ui| {
                    ui.global::<VideoState<'_>>().set_feed_loading(true);
                });
                match yt.fetch_home_feed(cat).await {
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
                            vs.set_feed_status(SharedString::from(err.as_str()));
                        });
                    }
                }
            }
            Cmd::SearchVideo { query, filter } => {
                let _ = ui_weak.upgrade_in_event_loop(|ui| {
                    ui.global::<VideoState<'_>>().set_search_loading(true);
                });
                match yt.search_video_tab(&query, filter).await {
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
                    yt.fetch_video_details(&vid),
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

                let details_ok = details_res.is_ok();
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
                    related = yt
                        .related_videos(&details.title, &details.channel_name)
                        .await;
                }
                let up_next_failed = related.is_empty();
                eprintln!(
                    "youtube: open {vid}: details {details_ok}, related {} (+{} from search), \
                     likes {:?}, ryd {:?}",
                    details.related.len(),
                    related.len(),
                    details.like_count,
                    votes_opt.map(|v| (v.likes, v.dislikes)),
                );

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
                let max_h = match quality_idx {
                    1 => 720,
                    2 => 480,
                    3 => 360,
                    _ => 1080,
                };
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
                    });
                    continue;
                }
                match yt.resolve_stream(&vid, max_h, audio_only).await {
                    Ok(stream) => {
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
                            match mpv.load_media(url, audio, audio_only, start_secs) {
                                Ok(()) => {
                                    let dur = stream.duration_secs;
                                    let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                                        let vs = ui.global::<VideoState<'_>>();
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
                                    eprintln!("youtube: mpv refused {vid}: {e}");
                                    let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                                        let vs = ui.global::<VideoState<'_>>();
                                        vs.set_playing(false);
                                        vs.set_mpv_status_text(SharedString::from(e.as_str()));
                                        vs.set_playback_failed(true);
                                        vs.set_playback_needs_mpv(false);
                                    });
                                }
                            }
                        }
                    }
                    Err(e) => {
                        eprintln!("youtube: stream {vid} could not be resolved: {e}");
                        let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                            let vs = ui.global::<VideoState<'_>>();
                            vs.set_playing(false);
                            vs.set_mpv_status_text(SharedString::from(e.as_str()));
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
                if let Ok(ch) = yt.fetch_channel(&cid).await {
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
                    let _ = ui_weak.upgrade_in_event_loop(|ui| {
                        ui.global::<VideoState<'_>>().set_comments_loading(false);
                    });
                    continue;
                };
                let _ = ui_weak.upgrade_in_event_loop(|ui| {
                    ui.global::<VideoState<'_>>().set_comments_loading(true);
                });
                if let Ok(comments) = yt.fetch_comments(&tok, visitor_data.as_deref()).await {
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
                match yt.fetch_subscriptions().await {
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
                if let Ok((mut remote_hist, playlists)) = yt.fetch_library().await {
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
            Cmd::LoadShorts => {
                if let Ok(shorts) = yt.fetch_shorts().await {
                    let s_ui = shorts.clone();
                    let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                        ui.global::<VideoState<'_>>()
                            .set_shorts_items(build_video_card_model(&s_ui));
                    });
                    spawn_video_list_images(
                        &http,
                        &thumbs_dir,
                        &img_cache,
                        &ui_weak,
                        &shorts,
                        ImageTargetList::Shorts,
                    );
                }
            }
            Cmd::FetchYtmHome => {
                let _ = ui_weak.upgrade_in_event_loop(|ui| {
                    ui.global::<MusicState<'_>>().set_ytm_loading(true);
                });
                match yt.fetch_ytm_home().await {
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
                            ms.set_ytm_status(SharedString::from(err.as_str()));
                        });
                    }
                }
            }
            Cmd::SearchYtm { query, filter } => {
                let _ = ui_weak.upgrade_in_event_loop(|ui| {
                    ui.global::<MusicState<'_>>().set_ytm_loading(true);
                });
                if let Ok((tracks, albums)) = yt.search_ytm(&query, filter).await {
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
                if let Ok(detail) = yt.fetch_ytm_album(&id, is_playlist).await {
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

                // Fetch audio stream, radio queue, and lyrics concurrently.
                let (stream_res, radio_res, lyrics_payload) = tokio::join!(
                    yt.resolve_stream(&track.id, 360, true),
                    yt.fetch_ytm_radio(&track.id),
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

                if mpv.is_missing() {
                    let _ = ui_weak.upgrade_in_event_loop(|ui| {
                        let ms = ui.global::<MusicState<'_>>();
                        ms.set_mpv_missing(true);
                        ms.set_playing(false);
                    });
                } else if let Ok(stream) = stream_res
                    && let Some(audio_url) = stream.audio_url.as_deref()
                {
                    if mpv.load_media(audio_url, None, true, None).is_ok() {
                        let dur = stream.duration_secs;
                        let _ = ui_weak.upgrade_in_event_loop(move |ui| {
                            let ms = ui.global::<MusicState<'_>>();
                            ms.set_playing(true);
                            ms.set_mpv_missing(false);
                            if dur > 0 {
                                ms.set_duration_secs(dur as i32);
                                ms.set_duration_text(SharedString::from(format_duration(dur)));
                            }
                        });
                    }
                }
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
                if !mpv.is_missing() {
                    let _ = mpv.set_paused(paused);
                }
            }
            Cmd::MpvSeekAbs(secs) => {
                if !mpv.is_missing() {
                    let _ = mpv.seek_absolute(secs);
                }
            }
            Cmd::MpvSeekRel(delta) => {
                if !mpv.is_missing() {
                    let _ = mpv.seek_relative(delta);
                }
            }
            Cmd::MpvVolume(vol) => {
                if !mpv.is_missing() {
                    let _ = mpv.set_volume(vol);
                }
            }
            Cmd::MpvMute(m) => {
                if !mpv.is_missing() {
                    let _ = mpv.set_muted(m);
                }
            }
            Cmd::MpvSpeed(sp) => {
                if !mpv.is_missing() {
                    let _ = mpv.set_speed(sp);
                }
            }
            Cmd::MpvAudioOnly(ao) => {
                if !mpv.is_missing() {
                    let _ = mpv.set_video_enabled(!ao);
                }
            }
            Cmd::MpvSubVisibility(vis) => {
                if !mpv.is_missing() {
                    let _ = mpv.set_sub_visibility(vis);
                }
            }
            Cmd::MpvStop => {
                if !mpv.is_missing() {
                    let _ = mpv.stop();
                }
            }
            Cmd::PollMpv => {
                if last_mpv_poll.elapsed() < Duration::from_millis(200) {
                    continue;
                }
                last_mpv_poll = Instant::now();
                let snap = mpv.snapshot();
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
                let buffered = ((snap.position_secs + snap.buffered_secs) / dur).clamp(0.0, 1.0) as f32;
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
                        if snap.duration_secs > 1.0 {
                            vs.set_duration_secs(snap.duration_secs.round() as i32);
                            vs.set_progress(progress);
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
    }
}

async fn fetch_track_lyrics(
    yt: &YoutubeClient,
    cache: &mut LyricsCache,
    track: &YtmTrack,
) -> LyricsPayload {
    if let Some(hit) = cache.get_cached(&track.id) {
        return hit;
    }
    let payload = match cache
        .fetch_lrclib(&track.title, &track.artists, track.duration_secs)
        .await
    {
        Some(p) => p,
        None => yt.fetch_ytm_plain_lyrics(&track.id).await,
    };
    cache.put_cached(&track.id, payload.clone());
    payload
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
            let meta = if it.channel_name.is_empty() {
                String::new()
            } else {
                match it.view_count {
                    Some(v) if v > 0 => {
                        format!("{} · {}", it.channel_name, format_views(v))
                    }
                    _ => it.channel_name.clone(),
                }
            };
            VideoCardModel {
                vid: SharedString::from(it.id.as_str()),
                cid: SharedString::from(it.channel_id.as_str()),
                title: SharedString::from(it.title.as_str()),
                channel: SharedString::from(it.channel_name.as_str()),
                meta: SharedString::from(meta.as_str()),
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
        parts.push(format!("{} відео", format_compact_count(vids)));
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
    Shorts,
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
        let _ = ui_weak.upgrade_in_event_loop(move |ui| {
            let img = Image::from_rgba8(buf);
            let vs = ui.global::<VideoState<'_>>();
            match slot {
                ImageSlotKind::VideoThumb => {
                    if vs.get_current_vid().as_str() == id {
                        vs.set_current_thumb(img);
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
                        ImageTargetList::Shorts => vs.get_shorts_items(),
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
                        ImageTargetList::Shorts => vs.get_shorts_items(),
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
