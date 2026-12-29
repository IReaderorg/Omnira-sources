// SPDX-License-Identifier: GPL-3.0-or-later
//! Common checks for the direct anime callbacks. These functions do not
//! perform I/O. The player must still review the selected media origin.
use crate::renditions;
use omnira_source_sdk::capabilities::Failure;
use serde_json::Value;
use std::hash::{DefaultHasher, Hasher};

pub(super) fn positive(raw: &str) -> Option<u32> {
    if !(1..=10).contains(&raw.len())
        || raw.starts_with('0')
        || !raw.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    raw.parse::<u32>().ok().filter(|v| *v <= i32::MAX as u32)
}

pub(super) fn number(v: &Value) -> Option<u32> {
    v.as_str()
        .and_then(positive)
        .or_else(|| u32::try_from(v.as_u64()?).ok())
}

pub(super) fn code(s: &str) -> Option<&str> {
    (
        (1..=40).contains(&s.len())
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    ).then_some(s)
}

pub(super) fn clear(row: &Value) -> bool {
    row.is_object()
        && renditions::direct(row)
        && [
            "proxy",
            "proxied",
            "isProxied",
            "isEncrypted",
            "drmProtected",
            "requiresAuth",
            "isPremium",
            "subscriptionRequired",
            "loginRequired",
            "isLocked",
            "needsLogin",
            "requiresSubscription",
            "isPaid",
            "isDrm",
            "requiresProxy",
            "error",
        ]
        .iter()
        .all(|k| matches!(row[*k], Value::Null | Value::Bool(false)))
}

// CSX labels subtitle and audio editions separately. Do not infer an
// audio language from the absence of a dub tag or a subtitle language.
pub(super) fn edition(s: &str) -> Option<&'static str> {
    match s.trim().to_ascii_lowercase().as_str() {
        "dub" | "dubbed" => Some("dub"),
        "sub" | "subbed" => Some("sub"),
        "hsub" | "h-sub" => Some("hsub"),
        "dual audio" | "dual-audio" => Some("dual"),
        _ => None,
    }
}

pub(super) fn language(s: &str) -> Option<&str> {
    let s = s.trim();
    match s.to_ascii_lowercase().as_str() {
        "english" => Some("en"),
        "japanese" => Some("ja"),
        "arabic" => Some("ar"),
        "spanish" => Some("es"),
        "french" => Some("fr"),
        "german" => Some("de"),
        "hindi" => Some("hi"),
        "portuguese" => Some("pt"),
        "chinese" => Some("zh"),
        "korean" => Some("ko"),
        _ => {
            let mut parts = s.split('-');
            let primary = parts.next()?;
            ((2..=3).contains(&primary.len())
                && primary.bytes().all(|b| b.is_ascii_alphabetic())
                && s.len() <= 24
                && parts.all(|part| (2..=8).contains(&part.len())
                    && part.bytes().all(|b| b.is_ascii_alphanumeric())))
                .then_some(s)
        }
    }
}

pub(super) fn episode(id: &str) -> Result<Option<u32>, Failure> {
    let raw = id.strip_prefix("kitsu:").ok_or(Failure::InvalidResponse)?;
    let work = raw.split(':').next().unwrap_or_default();
    if !(1..=12).contains(&work.len())
        || !work.bytes().all(|b| b.is_ascii_digit())
        || work.starts_with('0')
    {
        return Err(Failure::InvalidResponse);
    }
    if raw == work {
        return Ok(None);
    }
    let number = super::kitsu_episode(id).ok_or(Failure::InvalidResponse)?;
    if !raw.ends_with(&format!(":{number}")) {
        return Err(Failure::InvalidResponse);
    }
    Ok(Some(number))
}

// Reject a carrier page, a proxy, or an alternate URL smuggled in a query.
// The shared rendition owner checks the extension, format, expiry and rights.
// Mirror identity is independent of row order and transient query strings.
pub(super) fn media_id(url: &str) -> Option<u64> {
    let origin = renditions::candidate(url)?;
    let (file, query) = url.split_once('?').unwrap_or((url, ""));
    let path = file.strip_prefix(origin)?.strip_prefix('/')?;
    let lower = path.to_ascii_lowercase();
    if !url.is_ascii()
        || url.contains(['"', '<', '>', '{', '}'])
        || super::anizone::preview(path)
        || lower.split('/').any(|p| {
            matches!(
                p,
                "" | "." | ".." | "embed" | "proxy" | "redirect" | "player" | "iframe"
            )
        })
        || ["%2f", "%5c", "%2e", "%25"]
            .iter()
            .any(|s| lower.contains(s))
        || query.split('&').any(|pair| {
            let (field, value) = pair.split_once('=').unwrap_or((pair, ""));
            field.contains('%')
                || matches!(
                    field.to_ascii_lowercase().as_str(),
                    "url"
                        | "target"
                        | "redirect"
                        | "redirect_uri"
                        | "proxy"
                        | "referer"
                        | "headers"
                        | "cookie"
                        | "authorization"
                        | "password"
                        | "api_key"
                )
                || value.starts_with("//")
                || value.contains("://")
                || value.to_ascii_lowercase().contains("%2f%2f")
                || value.contains("%25")
        })
    {
        return None;
    }
    let mut id = DefaultHasher::new();
    id.write(file.as_bytes());
    Some(id.finish())
}

// Reject conflicting explicit coordinates, decimal specials and ranges.
pub(super) fn same_episode(s: &str, episode: Option<u32>) -> bool {
    let mut fields = s
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .peekable();
    while let Some(token) = fields.next() {
        let word = token.to_ascii_lowercase();
        if let Some((season, n)) = word.strip_prefix('s').and_then(|t| t.split_once('e'))
            && !season.is_empty()
            && season.bytes().all(|b| b.is_ascii_digit())
            && !n.is_empty()
            && n.as_bytes()[0].is_ascii_digit()
        {
            // An absolute episode cannot by itself identify a TV season.
            return false;
        }
        if word == "season"
            || word
                .strip_prefix('s')
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        {
            return false;
        }
        let Some(suffix) = word
            .strip_prefix("episode")
            .or_else(|| word.strip_prefix("ep"))
            .or_else(|| {
                word.strip_prefix('e')
                    .filter(|v| v.starts_with(|c: char| c.is_ascii_digit()))
            })
        else {
            continue;
        };
        let number = if suffix.is_empty() {
            fields.next()
        } else if suffix.as_bytes()[0].is_ascii_digit() {
            Some(suffix)
        } else {
            continue;
        };
        if episode.is_none()
            || number.and_then(super::coordinate) != episode
            || fields.peek().is_some_and(|next| {
                next.bytes().all(|b| b.is_ascii_digit()) || next.eq_ignore_ascii_case("to")
            })
        {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selected_kitsu_type_and_absolute_coordinate_are_not_inferred() {
        assert_eq!(episode("kitsu:12").unwrap(), None);
        assert_eq!(episode("kitsu:12:9").unwrap(), Some(9));
        for bad in [
            "kitsu:0:1",
            "kitsu:1:0",
            "kitsu:1:02",
            "kitsu:1:2:3",
            "tt12:1:2",
            "12",
        ] {
            assert!(episode(bad).is_err());
        }
    }

    #[test]
    fn release_labels_do_not_override_the_selected_episode() {
        for ok in [
            "EP02.720p",
            "Episode 02 720p",
            "episode-002.mp4",
            "River 1080p",
        ] {
            assert!(same_episode(ok, Some(2)));
        }
        for bad in [
            "Episode 2.5",
            "E20",
            "Episode 2-3.mp4",
            "Season 2 Episode 2",
            "S1E02",
            "EP02 to 04",
        ] {
            assert!(!same_episode(bad, Some(2)));
        }
        assert!(!same_episode("Episode 2", None));
    }

    #[test]
    fn refreshed_queries_keep_the_same_file_but_not_another_mirror() {
        let id = media_id("https://media.example.org/file.mp4?v=1").unwrap();
        assert_eq!(media_id("https://media.example.org/file.mp4?v=2"), Some(id));
        assert_ne!(media_id("https://backup.example.org/file.mp4"), Some(id));
        for bad in [
            "https://media.example.org/proxy/file.mp4",
            "https://media.example.org/video.mp4?url=https%3A%2F%2Felsewhere.example.org",
            "https://media.example.org/trailer/file.mp4",
            "https://media.example.org/../other.mp4",
            "https://127.0.0.1/file.mp4",
            "https://user@media.example.org/file.mp4",
            "http://media.example.org/file.mp4",
        ] {
            assert!(media_id(bad).is_none());
        }
    }
}
