//! Return YouTube Dislike client (`https://returnyoutubedislikeapi.com/votes?videoId=`).
//!
//! Respects the public ~100 req/min rate limit, caches per video ID, and treats
//! HTTP 404 as unknown (`None`) rather than zero.

use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

use serde::Deserialize;

use super::types::{VoteCounts, format_compact_count};

const API_URL: &str = "https://returnyoutubedislikeapi.com/votes";
const CACHE_TTL: Duration = Duration::from_secs(3600);
const CACHE_MAX: usize = 250;
/// Stay comfortably below the 100 req/min RYD limit.
const MAX_REQ_PER_MIN: usize = 90;

#[derive(Debug, Deserialize)]
struct RydResponse {
    likes: Option<u64>,
    dislikes: Option<u64>,
    rating: Option<f64>,
}

/// Parses an RYD HTTP status + body into `VoteCounts`.
/// 404 or missing fields produce `None` (unknown), never `0`.
pub fn parse_ryd_response(status_code: u16, body: &str) -> Option<VoteCounts> {
    if status_code == 404 {
        return Some(VoteCounts {
            likes: None,
            dislikes: None,
            rating: None,
        });
    }
    if !(200..300).contains(&status_code) {
        return None;
    }
    let parsed: RydResponse = serde_json::from_str(body).ok()?;
    Some(VoteCounts {
        likes: parsed.likes,
        dislikes: parsed.dislikes,
        rating: parsed
            .rating
            .map(|r| (r.clamp(0.0, 5.0) * 20.0).round() as u32),
    })
}

/// Formats an optional count; empty when unknown (e.g. 404), so the screen
/// shows the icon alone rather than an em dash standing in for a number.
pub fn format_vote_label(count: Option<u64>) -> String {
    match count {
        Some(n) => format_compact_count(n),
        None => String::new(),
    }
}

/// Sliding-window rate limiter enforcing `<= max_per_window` calls per `window`.
pub struct RateLimiter {
    window: Duration,
    max_per_window: usize,
    hits: VecDeque<Instant>,
}

impl RateLimiter {
    pub fn new(max_per_window: usize, window: Duration) -> Self {
        Self {
            window,
            max_per_window,
            hits: VecDeque::new(),
        }
    }

    pub fn try_acquire(&mut self, now: Instant) -> bool {
        while let Some(&front) = self.hits.front() {
            if now.saturating_duration_since(front) >= self.window {
                self.hits.pop_front();
            } else {
                break;
            }
        }
        if self.hits.len() >= self.max_per_window {
            return false;
        }
        self.hits.push_back(now);
        true
    }
}

pub struct RydClient {
    http: reqwest::Client,
    cache: HashMap<String, (Instant, VoteCounts)>,
    limiter: RateLimiter,
}

impl RydClient {
    pub fn new(http: reqwest::Client) -> Self {
        Self {
            http,
            cache: HashMap::new(),
            limiter: RateLimiter::new(MAX_REQ_PER_MIN, Duration::from_secs(60)),
        }
    }

    pub async fn fetch_votes(&mut self, video_id: &str) -> VoteCounts {
        let vid = video_id.trim();
        if vid.is_empty() {
            return VoteCounts {
                likes: None,
                dislikes: None,
                rating: None,
            };
        }
        if let Some((ts, cached)) = self.cache.get(vid)
            && ts.elapsed() < CACHE_TTL
        {
            return *cached;
        }
        if !self.limiter.try_acquire(Instant::now()) {
            return VoteCounts {
                likes: None,
                dislikes: None,
                rating: None,
            };
        }

        let started = Instant::now();
        let resp = self
            .http
            .get(API_URL)
            .query(&[("videoId", vid)])
            .timeout(Duration::from_secs(6))
            .send()
            .await;

        let counts = match resp {
            Ok(r) => {
                let status = r.status().as_u16();
                let body = match r.text().await {
                    Ok(body) => body,
                    Err(e) => {
                        super::diagnostics::record("ryd", vid, started, Some(&e.to_string()));
                        return VoteCounts {
                            likes: None,
                            dislikes: None,
                            rating: None,
                        };
                    }
                };
                match parse_ryd_response(status, &body) {
                    Some(v) => v,
                    None => {
                        super::diagnostics::record(
                            "ryd",
                            vid,
                            started,
                            Some(&format!(
                                "RYD HTTP {status}: invalid or unsuccessful response"
                            )),
                        );
                        return VoteCounts {
                            likes: None,
                            dislikes: None,
                            rating: None,
                        };
                    }
                }
            }
            Err(e) => {
                super::diagnostics::record("ryd", vid, started, Some(&e.to_string()));
                return VoteCounts {
                    likes: None,
                    dislikes: None,
                    rating: None,
                };
            }
        };

        super::diagnostics::record("ryd", vid, started, None);
        if self.cache.len() >= CACHE_MAX
            && let Some(oldest) = self
                .cache
                .iter()
                .min_by_key(|(_, (ts, _))| *ts)
                .map(|(k, _)| k.clone())
        {
            self.cache.remove(&oldest);
        }
        self.cache.insert(vid.to_owned(), (Instant::now(), counts));
        counts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ryd_404_means_unknown_not_zero() {
        let parsed = parse_ryd_response(404, "").unwrap();
        assert_eq!(parsed.likes, None);
        assert_eq!(parsed.dislikes, None);
        assert_eq!(format_vote_label(parsed.dislikes), "");
    }

    #[test]
    fn ryd_200_parses_counts() {
        let json = r#"{"id":"abc","likes":12400,"dislikes":310,"rating":4.88}"#;
        let parsed = parse_ryd_response(200, json).unwrap();
        assert_eq!(parsed.likes, Some(12_400));
        assert_eq!(parsed.dislikes, Some(310));
        assert_eq!(format_vote_label(parsed.likes), "12 тис.");
        assert_eq!(format_vote_label(parsed.dislikes), "310");
    }

    #[test]
    fn rate_limiter_enforces_minute_budget() {
        let start = Instant::now();
        let mut limiter = RateLimiter::new(3, Duration::from_secs(60));
        assert!(limiter.try_acquire(start));
        assert!(limiter.try_acquire(start + Duration::from_secs(1)));
        assert!(limiter.try_acquire(start + Duration::from_secs(2)));
        assert!(!limiter.try_acquire(start + Duration::from_secs(30)));
        assert!(limiter.try_acquire(start + Duration::from_secs(61)));
    }
}
