// SPDX-License-Identifier: GPL-3.0-or-later
use omnira_regional_video::web;

pub fn player_key(origin: &str, raw: &str) -> Option<String> {
    let path = raw.strip_prefix(origin)?.strip_prefix('/')?;
    web::route(path).ok()?;
    let (mode, slug) = if let Some(slug) = path.strip_prefix("embed/") {
        ("e", slug)
    } else if let Some(slug) = path.strip_suffix(".html") {
        ("h", slug)
    } else {
        ("p", path)
    };
    ((1..=128).contains(&slug.len())
        && slug
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-')))
    .then(|| format!("{mode}.{slug}"))
}
