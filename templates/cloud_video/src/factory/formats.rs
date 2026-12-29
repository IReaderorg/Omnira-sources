// SPDX-License-Identifier: GPL-3.0-or-later
//! The public URL path and explicit MIME field are independent evidence.
//! Query text, extensions in a hostname and a player's HTML label are not
//! evidence of a media type.

fn suffix(url: &str) -> Option<&str> {
    url.split('?')
        .next()?
        .rsplit('/')
        .next()?
        .rsplit_once('.')
        .map(|(_, ext)| ext)
}

pub fn file_format(url: &str) -> Option<&'static str> {
    match suffix(url)?.to_ascii_lowercase().as_str() {
        "m3u8" => Some("hls"),
        "mp4" => Some("mp4"),
        "webm" => Some("webm"),
        "vtt" | "webvtt" => Some("vtt"),
        "srt" => Some("srt"),
        _ => None,
    }
}

/// Match public video and sidecar formats used by on-demand broadcasts.
/// A clear response and an approved origin are still required. An HLS
/// master can use a handler URL. Never replace it with a child playlist
/// just because the child advertises a higher vertical resolution.
pub fn media_format(url: &str, declared: &str) -> Option<&'static str> {
    if declared.len() > 128 || declared.contains(char::is_control) {
        return None;
    }
    let path = file_format(url);
    let mime = declared.split(';').next()?.trim().to_ascii_lowercase();
    let kind = match mime.as_str() {
        "" => return path,
        "hls"
        | "application/vnd.apple.mpegurl"
        | "application/x-mpegurl"
        | "application/mpegurl"
        | "audio/mpegurl"
        | "audio/x-mpegurl" => "hls",
        "mp4" | "video/mp4" => "mp4",
        "webm" | "video/webm" => "webm",
        "vtt" | "webvtt" | "text/vtt" => "vtt",
        "srt" | "text/srt" | "text/x-srt" | "application/x-subrip" => "srt",
        _ => return None,
    };
    if suffix(url).is_some_and(|ext| {
        matches!(
            ext.to_ascii_lowercase().as_str(),
            "html" | "htm" | "json" | "zip" | "mpd" | "m4s" | "ts" | "mp3" | "m4a" | "aac"
        )
    }) {
        return None;
    }
    path.is_none_or(|hint| hint == kind).then_some(kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retain_master_and_reject_conflicting_or_misleading_hints() {
        assert_eq!(
            media_format(
                "https://video.example/auto",
                "application/vnd.apple.mpegurl"
            ),
            Some("hls")
        );
        assert_eq!(
            media_format("https://video.example/master.m3u8", "audio/mpegurl"),
            Some("hls")
        );
        assert_eq!(
            media_format("https://video.example/movie.webm", ""),
            Some("webm")
        );
        assert_eq!(
            media_format("https://video.example/caption", "text/vtt; charset=utf-8"),
            Some("vtt")
        );
        assert!(media_format("https://video.example/movie.mp4", "text/vtt").is_none());
        assert!(media_format("https://video.example/sub.webvtt", "video/mp4").is_none());
        assert!(media_format("https://video.example/embed?path=movie.mp4", "").is_none());
        assert!(media_format("https://video.example/player.html", "hls").is_none());
        assert!(media_format("https://video.example/part.ts", "hls").is_none());
    }
}
