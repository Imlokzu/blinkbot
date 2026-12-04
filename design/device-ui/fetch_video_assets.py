"""Fetch real YouTube data for the video client prototypes.

Searches YouTube with its Creative Commons filter and saves the metadata the
search listing returns (title, channel, views, duration, date, description),
plus the thumbnails and channel avatars the prototypes draw. Full per-video
extraction is not used: YouTube asks anonymous clients to sign in for it,
and we do not hand yt-dlp anyone's browser cookies. Like and subscriber
counts are therefore not available, and the prototypes don't invent them.

Usage:
    python3 design/device-ui/fetch_video_assets.py

Output:
    assets/video/videos.json   metadata (committed)
    assets/video/CREDITS.md    Creative Commons attribution (committed)
    assets/video/img/          thumbnails, avatars, banners (not committed)

Uses yt-dlp from the Virtual Bot virtualenv. Downloaded files are data only:
they are converted to JPEG with macOS `sips` and never executed.
"""

from __future__ import annotations

import json
import subprocess
from datetime import datetime, timezone
import sys
import urllib.request
from pathlib import Path
from urllib.parse import quote_plus

HERE = Path(__file__).resolve().parent
REPO = HERE.parent.parent
YTDLP = REPO / "Virtual Bot/.venv/bin/yt-dlp"
OUT = HERE / "assets/video"
IMG = OUT / "img"
# YouTube's search filter for Creative Commons licensed videos.
CC_FILTER = "EgIwAQ%3D%3D"
# Uploads that carry a CC label but look like re-uploads of broadcaster
# programmes, so the licence is doubtful. Never use them.
EXCLUDE = {"ukFWxCp9TiA"}
# (query, how many videos to keep). The fusion channel query gives the channel
# page enough real uploads; "shorts" queries keep only clips up to 60 s.
QUERIES = [
    ("fusion energy explained", 2), ("improbable matter nuclear fusion", 4),
    ("carpathian mountains 4k", 2), ("rust programming tutorial", 2),
    ("raspberry pi robot", 2), ("how memory works lecture", 2), ("jazz piano relaxing", 2),
    ("ukrainian cooking", 2), ("lviv walking tour", 2), ("space telescope documentary", 2),
    ("home espresso coffee", 2),
]
SHORT_QUERIES = [("cooking shorts", 2), ("city walk shorts", 1)]


def ytdlp_json(url: str, *extra: str) -> dict:
    cmd = [str(YTDLP), "--no-update", "-J", "--no-warnings", *extra, url]
    run = subprocess.run(cmd, capture_output=True, text=True, timeout=180)
    if run.returncode:
        raise RuntimeError(run.stderr.strip()[-300:])
    return json.loads(run.stdout)


def download_jpeg(url: str, dest: Path) -> None:
    """Download an image and re-encode it as JPEG (handles WebP sources)."""
    raw = dest.with_suffix(".download")
    req = urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0"})
    with urllib.request.urlopen(req, timeout=30) as resp:
        raw.write_bytes(resp.read())
    subprocess.run(["sips", "-s", "format", "jpeg", str(raw), "--out", str(dest)],
                   check=True, capture_output=True)
    raw.unlink()


def best_thumb(info: dict, vertical: bool = False) -> str:
    vid = info["id"]
    names = ("oar2", "oardefault", "hqdefault") if vertical else ("maxresdefault", "hq720", "hqdefault")
    for name in names:
        url = f"https://i.ytimg.com/vi/{vid}/{name}.jpg"
        try:
            with urllib.request.urlopen(urllib.request.Request(url, method="HEAD"), timeout=15):
                return url
        except Exception:
            continue
    return info["thumbnail"]


def channel_images(channel_id: str) -> dict:
    """Pick the avatar (largest square) and banner (widest) from the channel page."""
    info = ytdlp_json(f"https://www.youtube.com/channel/{channel_id}", "--flat-playlist",
                      "--playlist-items", "0")
    squares, wides = [], []
    for th in info.get("thumbnails") or []:
        w, h = th.get("width") or 0, th.get("height") or 0
        if w and h and abs(w - h) <= 2:
            squares.append((w, th["url"]))
        elif w and h and w / h > 3:
            wides.append((w, th["url"]))
    found = {}
    if squares:
        found["avatar"] = max(squares)[1]
    if wides:
        found["banner"] = max(wides)[1]
    return found


def write_credits(videos: list[dict]) -> None:
    """Creative Commons attribution for every video whose thumbnail we use."""
    lines = ["# Video credits", "",
             "Thumbnails in the device UI prototypes come from these YouTube videos,",
             "found with YouTube's Creative Commons search filter. Channel avatars and",
             "banners belong to their channels and are used only to show the layout.", ""]
    for v in videos:
        lines.append(f"- [{v['title']}]({v['url']}) by {v['channel']}, {v['licence']}")
    (OUT / "CREDITS.md").write_text("\n".join(lines) + "\n")


def main() -> int:
    IMG.mkdir(parents=True, exist_ok=True)
    videos, channels, seen = [], {}, set()
    jobs = [(q, n, False) for q, n in QUERIES] + [(q, n, True) for q, n in SHORT_QUERIES]
    for query, per_query, shorts in jobs:
        url = (f"https://www.youtube.com/results?search_query={quote_plus(query)}"
               f"&sp={CC_FILTER}")
        try:
            listing = ytdlp_json(url, "--flat-playlist", "--playlist-items", "1-12")
        except Exception as err:  # one failed query should not stop the rest
            print(f"search failed: {query}: {err}", file=sys.stderr)
            continue
        kept = 0
        for entry in listing.get("entries") or []:
            if kept >= per_query or entry.get("id") in seen or entry.get("id") in EXCLUDE:
                continue
            is_short = 0 < (entry.get("duration") or 0) <= 60
            if is_short != shorts:
                continue
            info = entry
            seen.add(info["id"])
            kept += 1
            download_jpeg(best_thumb(info, vertical=shorts), IMG / f"thumb-{info['id']}.jpg")
            stamp = info.get("timestamp") or info.get("release_timestamp")
            videos.append({
                "id": info["id"], "title": info.get("title"), "channel": info.get("channel"),
                "channel_id": info.get("channel_id"), "views": info.get("view_count"),
                "duration": info.get("duration"),
                "upload_date": datetime.fromtimestamp(stamp, timezone.utc).strftime("%Y-%m-%d")
                if stamp else None,
                "description": (info.get("description") or "")[:300],
                "licence": "Creative Commons (YouTube search filter)",
                "url": f"https://www.youtube.com/watch?v={info['id']}", "query": query,
                "short": shorts,
            })
            print(f"kept {info['id']}  {info.get('channel')}  {info.get('title')[:60]}")
    for video in videos:
        cid = video["channel_id"]
        if not cid or cid in channels:
            continue
        try:
            imgs = channel_images(cid)
        except Exception as err:
            print(f"channel failed: {cid}: {err}", file=sys.stderr)
            imgs = {}
        entry = {"name": video["channel"]}
        for key in ("avatar", "banner"):
            if imgs.get(key):
                try:
                    download_jpeg(imgs[key], IMG / f"{key}-{cid}.jpg")
                    entry[key] = f"img/{key}-{cid}.jpg"
                except Exception as err:
                    print(f"{key} failed: {cid}: {err}", file=sys.stderr)
        channels[cid] = entry
    (OUT / "videos.json").write_text(json.dumps({"videos": videos, "channels": channels},
                                                ensure_ascii=False, indent=1))
    write_credits(videos)
    print(f"{len(videos)} videos, {len(channels)} channels")
    return 0 if videos else 1


if __name__ == "__main__":
    sys.exit(main())
