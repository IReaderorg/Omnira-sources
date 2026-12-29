// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared validation for the public BigBull JSON feeds. Grants and delivery
//! rights are always decided outside the returned data.
use film_controls::coordinate::excluded;
use omnira_regional_video::web::{self, Result};
use omnira_source_sdk::capabilities::Failure;
use serde_json::Value;

pub fn parse(raw: &str) -> Result<Value> {
    serde_json::from_str(raw).map_err(|_| Failure::InvalidResponse)
}

pub fn public(row: &Value) -> bool {
    row.is_object()
        && [
            "adult",
            "is_adult",
            "is_short",
            "is_private",
            "is_premium",
            "hentai",
            "locked",
            "premium",
            "requiresLogin",
            "requires_subscription",
            "isTrailer",
            "drm",
            "headers",
            "referer",
            "license",
            "access_token",
            "cookie",
            "isEncrypted",
            "proxy",
        ]
        .iter()
        .all(|key| row[*key].is_null() || row[*key] == false || row[*key] == 0)
        && [
            "baslik",
            "turler",
            "ad",
            "player",
            "slug",
            "anime_name",
            "anime_link",
            "title",
            "genres",
        ]
        .iter()
        .all(|key| {
            row[*key].as_str().is_none_or(|s| {
                !excluded(s)
                    && !s.to_ascii_lowercase().contains("hentai")
                    && !s.to_ascii_lowercase().contains("fragman")
            })
        })
}

pub fn slug(raw: &str) -> Option<&str> {
    (raw.len() <= 85
        && !raw.is_empty()
        && raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        && !excluded(raw)
        && web::route(raw).is_ok())
    .then_some(raw)
}

pub fn name(s: &str) -> Option<&str> {
    let s = s.trim();
    (!s.is_empty()
        && s.len() <= 512
        && !s.contains("://")
        && !s.chars().any(char::is_control)
        && !excluded(s))
    .then_some(s)
}

pub fn expiry(row: &Value) -> Option<Option<u64>> {
    let mut limit = None;
    for key in ["expires_at", "expiresAt"] {
        if !row[key].is_null() {
            let end = row[key]
                .as_u64()
                .filter(|n| (1..=253_402_300_799).contains(n))?;
            limit = Some(limit.map_or(end, |n: u64| n.min(end)));
        }
    }
    Some(limit)
}
