// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared by CineStream, BingeCloud and Otakutsu. These checks authorize
//! no network access and do not load the CineStream dispatcher.
use super::registered;
use omnira_source_sdk::capabilities::Failure;
use serde_json::Value;

pub(super) fn coordinate(raw: &str) -> Option<u32> {
    if !(1..=6).contains(&raw.len()) || !raw.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    raw.parse().ok().filter(|n| *n != 0)
}

/// Apply the same access restrictions to listings, selectors and returned
/// assets before deciding whether to offer a player or a direct rendition.
pub(super) fn public(row: &Value) -> bool {
    row.is_object()
        && crate::renditions::direct(row)
        && row.get("success").is_none_or(|ok| ok == true)
        && row["behaviorHints"]
            .get("notWebReady")
            .is_none_or(|v| v == false)
        && [
            "error",
            "locked",
            "premium",
            "requiresLogin",
            "vipLocked",
            "token",
            "authorization",
            "embed",
            "external",
            "auth",
            "referrer",
            "cookie",
            "password",
            "challenge",
            "protected",
        ]
        .iter()
        .all(|key| row[*key].is_null() || row[*key] == false)
}

/// Match the registered player before treating the path as media. An
/// unsupported edition or malformed asset on this host is not a file.
pub(super) fn player_origin(url: &str) -> bool {
    let relay = omnira_regional_video::players::MODIPLAY;
    registered::public_player_origin(url)
        || url
            .strip_prefix(relay.origin)
            .is_some_and(|p| p.starts_with('/'))
}

/// CSX CineStreamUtils.kt loadSourceNameExtractor reserves these families.
/// A match here alone never authorizes a service or a direct file.
pub(super) fn named_page(url: &str) -> bool {
    let Some((host, _)) = url.strip_prefix("https://").and_then(|s| s.split_once('/')) else {
        return false;
    };
    host.split('.').any(|part| {
        matches!(
            part,
            "hubcloud"
                | "vcloud"
                | "gdflix"
                | "gdlink"
                | "fastdlserver"
                | "linksmod"
                | "hubdrive"
                | "gofile"
                | "driveleech"
                | "driveseed"
                | "howblogs"
        )
    })
}

/// The host owns expiry decisions. A selected reply must never extend the
/// listing's deadline or drop a malformed explicit restriction.
pub(crate) fn deadline(rows: &[&Value]) -> Result<Option<u64>, Failure> {
    let mut until = None;
    for row in rows {
        for key in ["expiresAt", "expires_at"] {
            if row[key].is_null() {
                continue;
            }
            let value = row[key]
                .as_u64()
                .filter(|s| (1..=253_402_300_799).contains(s))
                .ok_or(Failure::InvalidResponse)?;
            until = Some(until.map_or(value, |old: u64| old.min(value)));
        }
    }
    Ok(until)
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
            || number.and_then(coordinate) != episode
            || fields.peek().is_some_and(|next| {
                next.bytes().all(|b| b.is_ascii_digit()) || next.eq_ignore_ascii_case("to")
            })
        {
            return false;
        }
    }
    true
}

// AniZone supplies an absolute episode, with no TV season crosswalk.
// A generic player file can inherit that episode, a conflicting one cannot.
pub(super) fn episode_media(url: &str, episode: u32) -> bool {
    if player_origin(url) || named_page(url) {
        return false;
    }
    let file = url
        .split('?')
        .next()
        .unwrap_or_default()
        .rsplit('/')
        .next()
        .unwrap_or_default();
    let stem = file.rsplit_once('.').map_or(file, |(name, _)| name);
    stem.eq_ignore_ascii_case("episode") || same_episode(file, Some(episode))
}
