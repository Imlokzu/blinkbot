//! InnerTube data client backed by `rustypipe` with `yt-dlp -J` fallback.
//!
//! Handles YouTube (home/trending, category feeds, search, channel, playlist,
//! video details, comments, related, stream resolution, user subscriptions &
//! history) and YouTube Music (charts, new releases, search, album, playlist,
//! radio/up-next, lyrics).

use super::diagnostics;
use std::path::{Path, PathBuf};
use std::time::Instant;

use rustypipe::client::RustyPipe;
use rustypipe::model::richtext::ToPlaintext;
use rustypipe::model::{
    AlbumItem, ChannelItem, Comment, MusicPlaylistItem, PlaylistItem, Thumbnail, TrackItem,
    VideoItem,
};
use rustypipe::param::search_filter::{Feature, ItemType, Length, SearchFilter};

use super::cookies::{self, CookieStatus};
use super::types::{
    ChannelEntry, ChannelPageData, ChapterEntry, CommentEntry, FeedCategory, LyricsPayload,
    MusicSearchFilterKind, PlaylistEntry, ResolvedStream, VideoDetailsData, VideoItemData,
    VideoSearchFilter, YtmAlbumCard, YtmAlbumDetail, YtmTrack, f32_wrapper::F32Wrap,
    format_duration, format_subscribers,
};
use super::ytdlp;

fn pick_thumb(thumbs: &[Thumbnail], min_w: u32) -> String {
    let mut sorted: Vec<&Thumbnail> = thumbs.iter().collect();
    sorted.sort_by_key(|t| t.width);
    sorted
        .iter()
        .find(|t| t.width >= min_w)
        .or_else(|| sorted.last())
        .map(|t| t.url.clone())
        .unwrap_or_default()
}

fn map_video_item(v: &VideoItem) -> VideoItemData {
    let dur = v.duration.unwrap_or(0);
    let thumb_url = if v.thumbnail.is_empty() {
        format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", v.id)
    } else {
        pick_thumb(&v.thumbnail, 320)
    };
    let (channel_id, channel_name, avatar_url) = match &v.channel {
        Some(ch) => (ch.id.clone(), ch.name.clone(), pick_thumb(&ch.avatar, 48)),
        None => (String::new(), String::new(), String::new()),
    };
    VideoItemData {
        id: v.id.clone(),
        title: v.name.clone(),
        channel_id,
        channel_name,
        view_count: v.view_count,
        duration_secs: dur,
        duration_text: if v.is_live {
            "LIVE".to_owned()
        } else {
            format_duration(dur)
        },
        thumb_url,
        avatar_url,
        is_short: v.is_short,
        is_live: v.is_live,
        is_4k: false,
        watched_progress: F32Wrap(0.0),
    }
}

fn map_ytm_track(t: &TrackItem) -> YtmTrack {
    let dur = t.duration.unwrap_or(0);
    let artists = t
        .artists
        .iter()
        .map(|a| a.name.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let album = t.album.as_ref().map(|a| a.name.clone()).unwrap_or_default();
    let album_id = t.album.as_ref().map(|a| a.id.clone());
    let cover_url = if t.cover.is_empty() {
        format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", t.id)
    } else {
        pick_thumb(&t.cover, 128)
    };
    YtmTrack {
        id: t.id.clone(),
        title: t.name.clone(),
        artists,
        album,
        album_id,
        duration_secs: dur,
        duration_text: format_duration(dur),
        cover_url,
    }
}

fn map_ytm_album(a: &AlbumItem) -> YtmAlbumCard {
    let artists = a
        .artists
        .iter()
        .map(|x| x.name.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    YtmAlbumCard {
        id: a.id.clone(),
        title: a.name.clone(),
        subtitle: artists,
        year: a.year,
        cover_url: pick_thumb(&a.cover, 160),
        is_playlist: false,
    }
}

fn map_ytm_playlist(p: &MusicPlaylistItem) -> YtmAlbumCard {
    let subtitle = p
        .channel
        .as_ref()
        .map(|c| c.name.clone())
        .unwrap_or_default();
    YtmAlbumCard {
        id: p.id.clone(),
        title: p.name.clone(),
        subtitle,
        year: None,
        cover_url: pick_thumb(&p.thumbnail, 160),
        is_playlist: true,
    }
}

fn map_comment(c: &Comment) -> CommentEntry {
    let author = c
        .author
        .as_ref()
        .map(|a| a.name.clone())
        .unwrap_or_else(|| "User".to_owned());
    let initial = author
        .chars()
        .find(|ch| ch.is_alphanumeric())
        .map(|ch| ch.to_uppercase().to_string())
        .unwrap_or_else(|| "Y".to_owned());
    CommentEntry {
        id: c.id.clone(),
        author,
        author_initial: initial,
        body: c.text.to_plaintext(),
        likes: c.like_count.unwrap_or(0),
        published_text: c.publish_date_txt.clone(),
    }
}

/// InnerTube client wrapper holding `RustyPipe`, cookie status, and storage path.
#[derive(Clone)]
pub struct YoutubeClient {
    rp: RustyPipe,
    cookies_path: PathBuf,
    cookie_status: CookieStatus,
}

/// Resolves the "All" home feed without calling InnerTube's deprecated `FEtrending`
/// endpoint (which fails with HTTP 400 Invalid Argument): prefers the signed-in
/// subscription/home feed when non-empty and falls back to the curated home search.
async fn resolve_all_home_feed<FSub, FutSub, FHome, FutHome>(
    signed_in: bool,
    subscription_feed: FSub,
    home_feed: FHome,
) -> Result<Vec<VideoItemData>, String>
where
    FSub: FnOnce() -> FutSub,
    FutSub: std::future::Future<Output = Result<Vec<VideoItemData>, String>>,
    FHome: FnOnce() -> FutHome,
    FutHome: std::future::Future<Output = Result<Vec<VideoItemData>, String>>,
{
    if signed_in
        && let Ok(items) = subscription_feed().await
        && !items.is_empty()
    {
        return Ok(items);
    }
    home_feed().await
}

impl YoutubeClient {
    pub fn new(storage_dir: &Path) -> Result<Self, String> {
        let _ = std::fs::create_dir_all(storage_dir);
        let rp = RustyPipe::builder()
            .storage_dir(storage_dir)
            .build()
            .map_err(|e| format!("failed to init RustyPipe: {e}"))?;
        let cookies_path = cookies::default_cookies_path();
        Ok(Self {
            rp,
            cookies_path,
            cookie_status: CookieStatus::SignedOut {
                path: cookies::default_cookies_path(),
            },
        })
    }

    pub fn is_signed_in(&self) -> bool {
        matches!(self.cookie_status, CookieStatus::SignedIn { .. })
    }

    fn authentication_error(&self) -> String {
        match &self.cookie_status {
            CookieStatus::InvalidOrEmpty { reason, .. } => format!("cookies invalid - {reason}"),
            CookieStatus::SignedOut { .. } => "cookies missing: not signed in".to_owned(),
            CookieStatus::SignedIn { .. } => "YouTube sign-in required".to_owned(),
        }
    }

    /// Reloads `~/.config/blink/youtube/cookies.txt` into `RustyPipe` without logging secrets.
    pub async fn reload_cookies(&mut self) -> CookieStatus {
        let (status, loaded) = cookies::load_cookies_from(&self.cookies_path);
        match loaded {
            Some(c) => {
                if let Err(err) = self.rp.user_auth_set_cookie_txt(c.as_netscape_str()).await {
                    let _ = self.rp.user_auth_remove_cookie().await;
                    self.cookie_status = CookieStatus::InvalidOrEmpty {
                        path: self.cookies_path.clone(),
                        reason: format!("cookie rejected: {err}"),
                    };
                } else {
                    self.cookie_status = status;
                }
            }
            None => {
                let _ = self.rp.user_auth_remove_cookie().await;
                self.cookie_status = status;
            }
        }
        self.cookie_status.clone()
    }

    pub async fn sign_out(&mut self) -> CookieStatus {
        let _ = self.rp.user_auth_remove_cookie().await;
        self.cookie_status = CookieStatus::SignedOut {
            path: self.cookies_path.clone(),
        };
        self.cookie_status.clone()
    }

    pub async fn fetch_home_feed(
        &self,
        category: FeedCategory,
    ) -> Result<Vec<VideoItemData>, String> {
        let q = self.rp.query();
        match category {
            FeedCategory::All => {
                return resolve_all_home_feed(
                    self.is_signed_in(),
                    || async {
                        let feed = q
                            .clone()
                            .authenticated()
                            .subscription_feed()
                            .await
                            .map_err(|e| format!("InnerTube subscription feed: {e}"))?;
                        Ok(feed.items.iter().take(16).map(map_video_item).collect())
                    },
                    || self.search_videos_query("science documentary 4k", None),
                )
                .await;
            }
            FeedCategory::Subscriptions => {
                if self.is_signed_in()
                    && let Ok(feed) = q.clone().authenticated().subscription_feed().await
                    && !feed.items.is_empty()
                {
                    return Ok(feed.items.iter().take(16).map(map_video_item).collect());
                }
                return self
                    .search_videos_query("physics engineering documentary", None)
                    .await;
            }
            FeedCategory::Science => {
                return self
                    .search_videos_query("science physics astronomy documentary", None)
                    .await;
            }
            FeedCategory::Nature => {
                return self
                    .search_videos_query("nature mountains landscape 4k", None)
                    .await;
            }
            FeedCategory::Code => {
                return self
                    .search_videos_query("rust programming systems engineering", None)
                    .await;
            }
            FeedCategory::Music => {
                return self
                    .search_videos_query("ambient piano jazz live session", None)
                    .await;
            }
        }
    }

    async fn search_videos_query(
        &self,
        query: &str,
        filter: Option<&SearchFilter>,
    ) -> Result<Vec<VideoItemData>, String> {
        let q = self.rp.query();
        let started = Instant::now();
        let res = match filter {
            Some(f) => q.search_filter::<VideoItem, _>(query, f).await,
            None => q.search::<VideoItem, _>(query).await,
        };
        if let Err(e) = &res {
            diagnostics::record("innertube_search", "", started, Some(&e.to_string()));
        }
        match res {
            Ok(sr) if !sr.items.items.is_empty() => {
                Ok(sr.items.items.iter().take(16).map(map_video_item).collect())
            }
            Ok(_) | Err(_) => {
                let cookies = self.is_signed_in().then(|| self.cookies_path.clone());
                let q_owned = query.to_owned();
                tokio::task::spawn_blocking(move || {
                    ytdlp::search_videos(&q_owned, 12, cookies.as_deref())
                })
                .await
                .map_err(|e| format!("yt-dlp fallback failed: {e}"))?
            }
        }
    }

    /// Videos to show beside a video when InnerTube returns no recommendations:
    /// search by the title's first words, then by its channel, exactly the way
    /// YouTube fills its own "Up next" list.
    pub async fn related_videos(&self, title: &str, channel: &str) -> Vec<VideoItemData> {
        let words: Vec<&str> = title
            .split_whitespace()
            .filter(|w| w.chars().any(|c| c.is_alphanumeric()))
            .take(6)
            .collect();
        let query = words.join(" ");
        if !query.is_empty()
            && let Ok(items) =
                diagnostics::observe("related_search", "", self.search_videos_query(&query, None))
                    .await
            && !items.is_empty()
        {
            return items;
        }
        if !channel.is_empty()
            && let Ok(items) = diagnostics::observe(
                "related_search",
                "",
                self.search_videos_query(channel, None),
            )
            .await
        {
            return items;
        }
        Vec::new()
    }

    pub async fn search_video_tab(
        &self,
        query: &str,
        filter_kind: VideoSearchFilter,
    ) -> Result<(Vec<VideoItemData>, Vec<ChannelEntry>, Vec<PlaylistEntry>), String> {
        let query = query.trim();
        if query.is_empty() {
            return Ok((Vec::new(), Vec::new(), Vec::new()));
        }
        let q = self.rp.query();
        match filter_kind {
            VideoSearchFilter::Channels => {
                let res = q
                    .search_filter::<ChannelItem, _>(
                        query,
                        &SearchFilter::new().item_type(ItemType::Channel),
                    )
                    .await
                    .map_err(|e| format!("channel search failed: {e}"))?;
                let channels = res
                    .items
                    .items
                    .iter()
                    .take(12)
                    .map(|c| ChannelEntry {
                        id: c.id.clone(),
                        name: c.name.clone(),
                        avatar_url: pick_thumb(&c.avatar, 64),
                        subtitle: c
                            .subscriber_count
                            .map(format_subscribers)
                            .unwrap_or_else(|| c.short_description.clone()),
                        has_new: false,
                    })
                    .collect();
                Ok((Vec::new(), channels, Vec::new()))
            }
            VideoSearchFilter::Playlists => {
                let res = q
                    .search_filter::<PlaylistItem, _>(
                        query,
                        &SearchFilter::new().item_type(ItemType::Playlist),
                    )
                    .await
                    .map_err(|e| format!("playlist search failed: {e}"))?;
                let playlists = res
                    .items
                    .items
                    .iter()
                    .take(12)
                    .map(|p| PlaylistEntry {
                        id: p.id.clone(),
                        title: p.name.clone(),
                        subtitle: p
                            .channel
                            .as_ref()
                            .map(|c| c.name.clone())
                            .unwrap_or_default(),
                        video_count: p.video_count.unwrap_or(0),
                        thumb_url: pick_thumb(&p.thumbnail, 224),
                    })
                    .collect();
                Ok((Vec::new(), Vec::new(), playlists))
            }
            VideoSearchFilter::Over20Min => {
                let f = SearchFilter::new()
                    .item_type(ItemType::Video)
                    .length(Length::Long);
                let vids = self.search_videos_query(query, Some(&f)).await?;
                Ok((vids, Vec::new(), Vec::new()))
            }
            VideoSearchFilter::FourK => {
                let f = SearchFilter::new()
                    .item_type(ItemType::Video)
                    .feature(Feature::Is4k);
                let mut vids = self.search_videos_query(query, Some(&f)).await?;
                for v in &mut vids {
                    v.is_4k = true;
                }
                Ok((vids, Vec::new(), Vec::new()))
            }
            VideoSearchFilter::Videos => {
                let f = SearchFilter::new().item_type(ItemType::Video);
                let vids = self.search_videos_query(query, Some(&f)).await?;
                Ok((vids, Vec::new(), Vec::new()))
            }
        }
    }

    pub async fn fetch_video_details(&self, video_id: &str) -> Result<VideoDetailsData, String> {
        let q = self.rp.query();
        let d = q
            .video_details(video_id)
            .await
            .map_err(|e| format!("video_details({video_id}) failed: {e}"))?;
        let related: Vec<VideoItemData> = d
            .recommended
            .items
            .iter()
            .take(10)
            .map(map_video_item)
            .collect();
        let chapters: Vec<ChapterEntry> = d
            .chapters
            .iter()
            .map(|ch| ChapterEntry {
                title: ch.name.clone(),
                start_secs: ch.position,
                thumb_url: pick_thumb(&ch.thumbnail, 128),
            })
            .collect();
        // InnerTube's watch page carries no length: the caller keeps the one
        // from the card that opened the video (0 means unknown).
        let duration_secs = 0;
        Ok(VideoDetailsData {
            id: d.id.clone(),
            title: d.name.clone(),
            channel_id: d.channel.id.clone(),
            channel_name: d.channel.name.clone(),
            channel_avatar_url: pick_thumb(&d.channel.avatar, 64),
            subscriber_count: d.channel.subscriber_count,
            view_count: d.view_count,
            like_count: d.like_count,
            duration_secs,
            thumb_url: format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", d.id),
            description: d.description.to_plaintext(),
            chapters,
            related,
            top_comments_token: d.top_comments.ctoken,
            latest_comments_token: d.latest_comments.ctoken,
            visitor_data: d.visitor_data,
        })
    }

    pub async fn fetch_comments(
        &self,
        ctoken: &str,
        visitor_data: Option<&str>,
    ) -> Result<Vec<CommentEntry>, String> {
        let p = self
            .rp
            .query()
            .video_comments(ctoken, visitor_data)
            .await
            .map_err(|e| format!("video_comments failed: {e}"))?;
        Ok(p.items.iter().take(20).map(map_comment).collect())
    }

    /// Retry a bot-check failure once after a private browser-cookie refresh.
    pub async fn resolve_with_cookie_refresh(
        &mut self,
        video_id: &str,
        max_height: u32,
        audio_only: bool,
        browser: i32,
    ) -> Result<ResolvedStream, String> {
        let result = self.resolve_stream(video_id, max_height, audio_only).await;
        if result.as_ref().err().is_some_and(|e| {
            super::error::YoutubeError::new("video_play", e).category
                == super::error::Category::SignIn
        }) && browser != 3
        {
            let path = self.cookies_path.clone();
            let vid = video_id.to_owned();
            let started = Instant::now();
            let refreshed = tokio::task::spawn_blocking(move || {
                cookies::refresh_from_browser(&path, browser, &vid)
            })
            .await
            .map_err(|_| "cookie refresh task failed".to_owned())
            .and_then(|r| r);
            diagnostics::record(
                "cookie_refresh",
                video_id,
                started,
                refreshed.as_ref().err().map(String::as_str),
            );
            if refreshed.is_ok() {
                self.reload_cookies().await;
                return self.resolve_stream(video_id, max_height, audio_only).await;
            }
        }
        result
    }

    /// Resolves playable streams via `rustypipe::player`, falling back to `yt-dlp -J`.
    pub async fn resolve_stream(
        &self,
        video_id: &str,
        max_height: u32,
        audio_only: bool,
    ) -> Result<ResolvedStream, String> {
        let q = if self.is_signed_in() {
            self.rp.query().authenticated()
        } else {
            self.rp.query()
        };
        let started = Instant::now();
        let player = q.player(video_id).await;
        diagnostics::record(
            "innertube_player",
            video_id,
            started,
            player.as_ref().err().map(|e| e.to_string()).as_deref(),
        );
        if let Ok(p) = player {
            let sub_url = p
                .subtitles
                .iter()
                .find(|s| s.lang.starts_with("uk") && !s.auto_generated)
                .or_else(|| p.subtitles.iter().find(|s| s.lang.starts_with("uk")))
                .or_else(|| p.subtitles.iter().find(|s| s.lang.starts_with("en")))
                .map(|s| s.url.clone());
            let subtitle_tracks: Vec<_> = p
                .subtitles
                .iter()
                .map(|s| (s.lang.clone(), s.url.clone()))
                .collect();
            let title = p.details.name.unwrap_or_default();
            let dur = p.details.duration;

            let best_audio = p
                .audio_streams
                .iter()
                .filter(|s| s.drm_track_type.is_none())
                .max_by_key(|s| s.bitrate)
                .map(|s| s.url.clone());

            if audio_only {
                if let Some(a) = best_audio {
                    return Ok(ResolvedStream {
                        video_id: video_id.to_owned(),
                        video_url: None,
                        audio_url: Some(a),
                        subtitle_url: sub_url,
                        subtitle_tracks,
                        title,
                        duration_secs: dur,
                    });
                }
            } else {
                let muxed = p
                    .video_streams
                    .iter()
                    .filter(|s| s.drm_track_type.is_none() && s.height <= max_height)
                    .max_by_key(|s| s.height);
                let video = p
                    .video_only_streams
                    .iter()
                    .filter(|s| s.drm_track_type.is_none() && s.height <= max_height)
                    .max_by_key(|s| s.height);
                let split = video.is_some_and(|v| {
                    best_audio.is_some() && muxed.is_none_or(|m| v.height > m.height)
                });
                let url = if split {
                    video.map(|s| s.url.clone())
                } else {
                    muxed.map(|s| s.url.clone())
                };
                if let Some(url) = url {
                    return Ok(ResolvedStream {
                        video_id: video_id.to_owned(),
                        video_url: Some(url),
                        audio_url: if split { best_audio } else { None },
                        subtitle_url: sub_url,
                        subtitle_tracks,
                        title,
                        duration_secs: dur,
                    });
                }
            }
        }

        // Fallback to `yt-dlp -J`.
        let vid = video_id.to_owned();
        let cookies = self.is_signed_in().then(|| self.cookies_path.clone());
        tokio::task::spawn_blocking(move || {
            ytdlp::fetch_stream(&vid, max_height, audio_only, cookies.as_deref())
        })
        .await
        .map_err(|e| format!("yt-dlp join error: {e}"))?
    }

    pub async fn fetch_channel(&self, channel_id: &str) -> Result<ChannelPageData, String> {
        let q = self.rp.query();
        let ch = q
            .channel_videos(channel_id)
            .await
            .map_err(|e| format!("channel_videos({channel_id}) failed: {e}"))?;
        let playlists = match q.channel_playlists(channel_id).await {
            Ok(p) => p
                .content
                .items
                .iter()
                .take(8)
                .map(|pl| PlaylistEntry {
                    id: pl.id.clone(),
                    title: pl.name.clone(),
                    subtitle: format!("{} videos", pl.video_count.unwrap_or(0)),
                    video_count: pl.video_count.unwrap_or(0),
                    thumb_url: pick_thumb(&pl.thumbnail, 224),
                })
                .collect(),
            Err(e) => {
                diagnostics::record(
                    "channel_playlists",
                    channel_id,
                    Instant::now(),
                    Some(&e.to_string()),
                );
                Vec::new()
            }
        };
        Ok(ChannelPageData {
            id: ch.id,
            name: ch.name,
            handle: ch.handle,
            subscriber_count: ch.subscriber_count,
            video_count: ch.video_count,
            description: ch.description,
            avatar_url: pick_thumb(&ch.avatar, 96),
            banner_url: pick_thumb(&ch.banner, 480),
            videos: ch
                .content
                .items
                .iter()
                .take(12)
                .map(map_video_item)
                .collect(),
            playlists,
        })
    }

    pub async fn fetch_subscriptions(
        &self,
    ) -> Result<(Vec<ChannelEntry>, Vec<VideoItemData>), String> {
        if !self.is_signed_in() {
            return Err(self.authentication_error());
        }
        let q = self.rp.query().authenticated();
        let (subs_res, feed_res) = tokio::join!(q.subscriptions(), q.subscription_feed());
        let subs_res = subs_res.map_err(|e| format!("InnerTube subscriptions failed: {e}"))?;
        let feed_res = feed_res.map_err(|e| format!("InnerTube subscription feed failed: {e}"))?;
        let channels = Ok::<_, String>(subs_res)
            .map(|p| {
                p.items
                    .iter()
                    .take(12)
                    .map(|c| ChannelEntry {
                        id: c.id.clone(),
                        name: c.name.clone(),
                        avatar_url: pick_thumb(&c.avatar, 64),
                        subtitle: String::new(),
                        has_new: false,
                    })
                    .collect()
            })
            .unwrap_or_default();
        let videos = Ok::<_, String>(feed_res)
            .map(|p| p.items.iter().take(12).map(map_video_item).collect())
            .unwrap_or_default();
        Ok((channels, videos))
    }

    pub async fn fetch_library(&self) -> Result<(Vec<VideoItemData>, Vec<PlaylistEntry>), String> {
        if !self.is_signed_in() {
            return Err(self.authentication_error());
        }
        let q = self.rp.query().authenticated();
        let started = Instant::now();
        let (hist_res, wl_res, liked_res, saved_res) = tokio::join!(
            q.history(),
            q.watch_later(),
            q.liked_videos(),
            q.saved_playlists()
        );
        let failures: Vec<String> = [
            hist_res.as_ref().err(),
            wl_res.as_ref().err(),
            liked_res.as_ref().err(),
            saved_res.as_ref().err(),
        ]
        .into_iter()
        .flatten()
        .map(ToString::to_string)
        .collect();
        for error in &failures {
            diagnostics::record("library_part", "", started, Some(error));
        }
        if failures.len() == 4 {
            return Err(failures.join("; "));
        }
        let history = hist_res
            .map(|p| {
                p.items
                    .iter()
                    .take(10)
                    .map(|h| map_video_item(&h.item))
                    .collect()
            })
            .unwrap_or_default();

        let mut playlists = Vec::new();
        if let Ok(wl) = wl_res {
            playlists.push(PlaylistEntry {
                id: wl.id,
                title: "Watch later".to_owned(),
                subtitle: format!("{} videos", wl.video_count),
                video_count: wl.video_count,
                thumb_url: pick_thumb(&wl.thumbnail, 224),
            });
        }
        if let Ok(liked) = liked_res {
            playlists.push(PlaylistEntry {
                id: liked.id,
                title: "Liked".to_owned(),
                subtitle: format!("{} videos", liked.video_count),
                video_count: liked.video_count,
                thumb_url: pick_thumb(&liked.thumbnail, 224),
            });
        }
        if let Ok(saved) = saved_res {
            for pl in saved.items.iter().take(6) {
                playlists.push(PlaylistEntry {
                    id: pl.id.clone(),
                    title: pl.name.clone(),
                    subtitle: format!("{} videos", pl.video_count.unwrap_or(0)),
                    video_count: pl.video_count.unwrap_or(0),
                    thumb_url: pick_thumb(&pl.thumbnail, 224),
                });
            }
        }
        Ok((history, playlists))
    }

    // --- YouTube Music -------------------------------------------------------

    pub async fn fetch_ytm_home(&self) -> Result<(Vec<YtmTrack>, Vec<YtmAlbumCard>), String> {
        let q = self.rp.query();
        let started = Instant::now();
        let (charts_res, albums_res, videos_res) = tokio::join!(
            q.music_charts(None),
            q.music_new_albums(),
            q.music_new_videos()
        );
        let failures: Vec<String> = [
            charts_res.as_ref().err(),
            albums_res.as_ref().err(),
            videos_res.as_ref().err(),
        ]
        .into_iter()
        .flatten()
        .map(ToString::to_string)
        .collect();
        for error in &failures {
            diagnostics::record("music_home_part", "", started, Some(error));
        }
        let mut tracks = Vec::new();
        if let Ok(charts) = charts_res {
            for t in charts.top_tracks.iter().take(10) {
                tracks.push(map_ytm_track(t));
            }
            if tracks.is_empty()
                && let Some(pid) = charts.top_playlist_id
                && let Ok(pl) = q.music_playlist(&pid).await
            {
                for t in pl.tracks.items.iter().take(10) {
                    tracks.push(map_ytm_track(t));
                }
            }
        }
        if tracks.is_empty()
            && let Ok(vids) = videos_res
        {
            for t in vids.iter().take(10) {
                tracks.push(map_ytm_track(t));
            }
        }
        let albums: Vec<YtmAlbumCard> = albums_res
            .map(|albs| albs.iter().take(10).map(map_ytm_album).collect())
            .unwrap_or_default();
        if tracks.is_empty() && albums.is_empty() {
            return Err(if failures.is_empty() {
                "InnerTube: YouTube Music home returned no items".to_owned()
            } else {
                failures.join("; ")
            });
        }
        Ok((tracks, albums))
    }

    pub async fn search_ytm(
        &self,
        query: &str,
        filter: MusicSearchFilterKind,
    ) -> Result<(Vec<YtmTrack>, Vec<YtmAlbumCard>), String> {
        let q = self.rp.query();
        let query = query.trim();
        if query.is_empty() {
            return Ok((Vec::new(), Vec::new()));
        }
        match filter {
            MusicSearchFilterKind::Albums => {
                let res = q
                    .music_search_albums(query)
                    .await
                    .map_err(|e| format!("YTM album search failed: {e}"))?;
                let albums = res.items.items.iter().take(10).map(map_ytm_album).collect();
                Ok((Vec::new(), albums))
            }
            MusicSearchFilterKind::Playlists => {
                let res = q
                    .music_search_playlists(query, false)
                    .await
                    .map_err(|e| format!("YTM playlist search failed: {e}"))?;
                let playlists = res
                    .items
                    .items
                    .iter()
                    .take(10)
                    .map(map_ytm_playlist)
                    .collect();
                Ok((Vec::new(), playlists))
            }
            MusicSearchFilterKind::All
            | MusicSearchFilterKind::Songs
            | MusicSearchFilterKind::Artists => {
                let started = Instant::now();
                let (tracks_res, albums_res) =
                    tokio::join!(q.music_search_tracks(query), q.music_search_albums(query));
                if let Err(e) = &tracks_res {
                    diagnostics::record("music_search_tracks", "", started, Some(&e.to_string()));
                }
                if let Err(e) = &albums_res {
                    diagnostics::record("music_search_albums", "", started, Some(&e.to_string()));
                }
                if tracks_res.is_err() && albums_res.is_err() {
                    return Err(format!(
                        "InnerTube music search: {}; {}",
                        tracks_res.unwrap_err(),
                        albums_res.unwrap_err()
                    ));
                }
                let tracks = tracks_res
                    .map(|r| r.items.items.iter().take(12).map(map_ytm_track).collect())
                    .unwrap_or_default();
                let albums = albums_res
                    .map(|r| r.items.items.iter().take(8).map(map_ytm_album).collect())
                    .unwrap_or_default();
                Ok((tracks, albums))
            }
        }
    }

    pub async fn fetch_ytm_album(
        &self,
        id: &str,
        is_playlist: bool,
    ) -> Result<YtmAlbumDetail, String> {
        let q = self.rp.query();
        if is_playlist {
            let p = q
                .music_playlist(id)
                .await
                .map_err(|e| format!("music_playlist({id}) failed: {e}"))?;
            let sub = p
                .channel
                .map(|c| c.name)
                .unwrap_or_else(|| "Playlist".to_owned());
            return Ok(YtmAlbumDetail {
                id: p.id,
                title: p.name,
                subtitle: sub,
                cover_url: pick_thumb(&p.thumbnail, 224),
                tracks: p.tracks.items.iter().take(25).map(map_ytm_track).collect(),
            });
        }
        let a = q
            .music_album(id)
            .await
            .map_err(|e| format!("music_album({id}) failed: {e}"))?;
        let artists = a
            .artists
            .iter()
            .map(|x| x.name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let subtitle = match a.year {
            Some(y) if !artists.is_empty() => format!("{artists} · {y}"),
            Some(y) => y.to_string(),
            None => artists,
        };
        Ok(YtmAlbumDetail {
            id: a.id,
            title: a.name,
            subtitle,
            cover_url: pick_thumb(&a.cover, 224),
            tracks: a.tracks.iter().take(25).map(map_ytm_track).collect(),
        })
    }

    pub async fn fetch_ytm_radio(&self, video_id: &str) -> Result<Vec<YtmTrack>, String> {
        let q = self.rp.query();
        let radio = q
            .music_radio_track(video_id)
            .await
            .map_err(|e| format!("music_radio_track({video_id}) failed: {e}"))?;
        Ok(radio
            .items
            .iter()
            .filter(|t| t.id != video_id)
            .take(12)
            .map(map_ytm_track)
            .collect())
    }

    pub async fn fetch_ytm_plain_lyrics(&self, video_id: &str) -> Result<LyricsPayload, String> {
        let q = self.rp.query();
        let details = q
            .music_details(video_id)
            .await
            .map_err(|e| format!("InnerTube lyrics details: {e}"))?;
        let Some(lid) = details.lyrics_id else {
            return Ok(LyricsPayload::None);
        };
        let lyrics = q
            .music_lyrics(&lid)
            .await
            .map_err(|e| format!("InnerTube lyrics: {e}"))?;
        let lines: Vec<String> = lyrics
            .body
            .lines()
            .map(|l| l.trim().to_owned())
            .filter(|l| !l.is_empty())
            .collect();
        Ok(if lines.is_empty() {
            LyricsPayload::None
        } else {
            LyricsPayload::Plain {
                source: if lyrics.footer.trim().is_empty() {
                    "YouTube Music".to_owned()
                } else {
                    lyrics.footer
                },
                lines,
            }
        })
    }
}

/// Loads `VideoPrefs` from `~/.config/blink/youtube/video-settings.json`.
pub fn prefs_path() -> PathBuf {
    cookies::default_cookies_path()
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("video-settings.json")
}

pub fn load_prefs() -> super::types::VideoPrefs {
    let path = prefs_path();
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_prefs(prefs: &super::types::VideoPrefs) {
    let path = prefs_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(prefs) {
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, json).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_video(id: &str) -> VideoItemData {
        VideoItemData {
            id: id.to_owned(),
            title: format!("Video {id}"),
            channel_id: "UCtest".to_owned(),
            channel_name: "Test".to_owned(),
            view_count: Some(100),
            duration_secs: 60,
            duration_text: "1:00".to_owned(),
            thumb_url: String::new(),
            avatar_url: String::new(),
            is_short: false,
            is_live: false,
            is_4k: false,
            watched_progress: F32Wrap(0.0),
        }
    }

    #[test]
    fn all_feed_uses_subscription_feed_when_signed_in_and_falls_back_to_home() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let before_seq = diagnostics::sequence();

        rt.block_on(async {
            // Signed in with non-empty subscription feed returns it directly.
            let res = resolve_all_home_feed(
                true,
                || async { Ok(vec![sample_video("sub1")]) },
                || async { Ok(vec![sample_video("home1")]) },
            )
            .await
            .unwrap();
            assert_eq!(res.len(), 1);
            assert_eq!(res[0].id, "sub1");

            // Signed in with empty or failing subscription feed falls back to home feed.
            let res = resolve_all_home_feed(
                true,
                || async { Err("auth error".to_owned()) },
                || async { Ok(vec![sample_video("home2")]) },
            )
            .await
            .unwrap();
            assert_eq!(res[0].id, "home2");

            let res = resolve_all_home_feed(
                true,
                || async { Ok(Vec::new()) },
                || async { Ok(vec![sample_video("home3")]) },
            )
            .await
            .unwrap();
            assert_eq!(res[0].id, "home3");

            // Signed out skips subscription feed and resolves home feed directly.
            let res = resolve_all_home_feed(
                false,
                || async { panic!("must not query authenticated feed when signed out") },
                || async { Ok(vec![sample_video("home4")]) },
            )
            .await
            .unwrap();
            assert_eq!(res[0].id, "home4");
        });

        let trending_errors = diagnostics::recent()
            .into_iter()
            .any(|e| e.sequence > before_seq && e.operation == "innertube_trending");
        assert!(
            !trending_errors,
            "must not record innertube_trending errors"
        );
    }
}
