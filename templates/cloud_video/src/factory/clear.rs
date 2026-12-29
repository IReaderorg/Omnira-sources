// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared final handling for direct, public video callbacks. Only the SDK
//! is needed here so both broadcast templates can use this implementation.
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Track},
};
use std::collections::BTreeSet;

#[path = "alternatives.rs"]
mod alternatives;
pub use alternatives::Alternatives;
#[path = "formats.rs"]
mod formats;
pub use formats::{file_format, media_format};

const LIMIT: usize = 64;

fn valid_text(s: &str, max: usize) -> bool {
    !s.trim().is_empty() && s.len() <= max && !s.contains(char::is_control)
}

/// Preserve a published quality even when it is only a vertical resolution.
/// The host accepts either both dimensions or neither. Never guess an aspect
/// ratio, round an expiry or convert an unrecognized stream into a video.
pub fn normalize(track: &mut Track) -> Result<(), Failure> {
    if !matches!(track.kind.as_str(), "video" | "subtitle")
        || track.url.as_deref().is_none_or(|url| {
            !url.starts_with("https://")
                || url.len() > 4096
                || url.contains(char::is_control)
                || url.contains(char::is_whitespace)
        })
        || track.deferred_key.is_some()
        || track.cast
        || track.download
    {
        return Err(Failure::Permission);
    }
    if !valid_text(&track.key, 256)
        || !valid_text(&track.label, 256)
        || track.key.contains("//")
        || track.key.split('/').any(|part| matches!(part, "." | ".."))
        || track.expires_at.is_some_and(|time| time > 253_402_300_799)
        || track.format.as_deref().is_some_and(|s| !valid_text(s, 64))
        || track
            .edition
            .as_deref()
            .is_some_and(|s| !valid_text(s, 256))
        || track.server.as_deref().is_some_and(|s| !valid_text(s, 256))
        || track.language.as_deref().is_some_and(|lang| {
            lang.len() > 64
                || lang
                    .split(['-', '_'])
                    .any(|part| part.is_empty() || !part.bytes().all(|b| b.is_ascii_alphanumeric()))
        })
    {
        return Err(Failure::InvalidResponse);
    }
    let url = track.url.as_deref().ok_or(Failure::InvalidResponse)?;
    let declared = track.format.as_deref().unwrap_or_default();
    if let Some(kind) = media_format(url, declared) {
        if matches!(kind, "srt" | "vtt") != (track.kind == "subtitle") {
            return Err(Failure::InvalidResponse);
        }
        track.format = Some(kind.into());
    } else if file_format(url).is_some()
        || matches!(declared, "mp4" | "webm" | "hls" | "srt" | "vtt")
    {
        return Err(Failure::InvalidResponse);
    }
    // The stream may be sound even when an optional metadata field is
    // unusable. Retain its original URL, rights, edition and expiry.
    if track
        .codec
        .as_deref()
        .is_some_and(|codec| !valid_text(codec, 64))
    {
        track.codec = None;
    }
    if track.bitrate == Some(0) {
        track.bitrate = None;
    }
    if !matches!(
        (track.width, track.height),
        (Some(1..=65536), Some(1..=65536)) | (None, None)
    ) {
        if track.kind == "video"
            && let Some(h @ 1..=65536) = track.height
        {
            let quality = format!("{h}p");
            let label = format!("{} · {quality}", track.label);
            if !track.label.to_ascii_lowercase().contains(&quality) && label.len() <= 256 {
                track.label = label;
            }
        }
        track.width = None;
        track.height = None;
    }
    if track.kind == "video" && track.format.as_deref() == Some("hls") {
        // Keep the original master, including alternate audio groups and
        // in-manifest captions. Never synthesize standalone audio URLs.
        track.adaptive = true;
    }
    Ok(())
}

/// Apply only to the successful direct response, never to an error,
/// extractor handoff or mixed extractor menu. Keep independent approved
/// callbacks even when one optional rendition or caption is malformed.
/// The host performs the actual URL, expiry and grant checks.
pub fn retain_direct(page: &mut Page, acceptable: impl Fn(&str) -> bool) -> Result<(), Failure> {
    let [part] = page.work.parts.as_mut_slice() else {
        return Err(Failure::InvalidResponse);
    };
    if part.segments.is_empty() || part.segments.len() > 3 {
        return Err(Failure::InvalidResponse);
    }
    let mut keys = BTreeSet::new();
    let mut tracks = 0usize;
    for segment in &mut part.segments {
        if segment.kind != "video" || segment.tracks.len() > 1024 {
            return Err(Failure::InvalidResponse);
        }
        let mut set = Alternatives::default();
        for track in std::mem::take(&mut segment.tracks) {
            if track.key == segment.key || track.key == part.key {
                return Err(Failure::InvalidResponse);
            }
            set.offer(track, None, &acceptable)?;
        }
        if set.has_video() {
            segment.tracks = set.into_tracks();
            if segment
                .tracks
                .iter()
                .any(|row| !keys.insert(row.key.clone()))
            {
                return Err(Failure::InvalidResponse);
            }
        }
        tracks += segment.tracks.len();
    }
    part.segments.retain(|segment| !segment.tracks.is_empty());
    if part.segments.is_empty() {
        return Err(Failure::Unavailable);
    }
    if tracks > LIMIT {
        return Err(Failure::InvalidResponse);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use omnira_source_sdk::templates::media::{Edition, subtitle};

    #[test]
    fn one_bad_caption_does_not_remove_the_master_and_its_audio() {
        let edition = Edition::series();
        let mut master = Track::file(
            "master",
            "video",
            "Original",
            "https://media.example/playlist.m3u8".into(),
        );
        master.format = Some("hls".into());
        master.height = Some(720);
        master.expires_at = Some(2_400_000_000);
        let captions = subtitle(
            "cc",
            "de",
            "vtt",
            "https://captions.example/item.vtt".into(),
        );
        let wrong = subtitle("bad", "de", "vtt", "http://other.example/bad.vtt".into());
        let segment = edition.segment("renditions", vec![master, wrong, captions]);
        let part = edition.part("selection", "Field", vec![segment]);
        let mut page: Page = edition.work("field", "Field", vec![part]).into();
        retain_direct(&mut page, |url| url.starts_with("https://")).unwrap();
        let tracks = &page.work.parts[0].segments[0].tracks;
        assert_eq!(tracks.len(), 2);
        assert!(tracks[0].adaptive);
        assert_eq!(tracks[0].label, "Original · 720p");
        assert_eq!((tracks[0].width, tracks[0].height), (None, None));
        assert_eq!(tracks[0].expires_at, Some(2_400_000_000));
        assert_eq!(tracks[1].language.as_deref(), Some("de"));
    }
}
