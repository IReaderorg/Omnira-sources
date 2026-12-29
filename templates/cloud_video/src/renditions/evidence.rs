// SPDX-License-Identifier: GPL-3.0-or-later
//! Evidence accepted from direct media callbacks, never from query strings.
use super::{Value, format_hint};

pub(super) fn preview(raw: &str) -> bool {
    raw.split(|c: char| !c.is_ascii_alphanumeric())
        .any(|s| s.eq_ignore_ascii_case("trailer") || s.eq_ignore_ascii_case("preview"))
}

pub(super) fn handler(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(stem, ext)| {
        !stem.is_empty()
            && !stem.contains('.')
            && matches!(
                ext.to_ascii_lowercase().as_str(),
                "php" | "aspx" | "ashx" | "cgi" | "do" | "jsp"
            )
    })
}

pub(super) fn public_file(row: &Value, url: &str, caption: bool) -> bool {
    let Some((_, tail)) = url.strip_prefix("https://").and_then(|u| u.split_once('/')) else {
        return false;
    };
    let (path, query) = tail.split_once('?').unwrap_or((tail, ""));
    if path.is_empty() || preview(path) || !url.is_ascii() || url.contains(['{', '}']) {
        return false;
    }
    for piece in path.split('/') {
        let part = piece.to_ascii_lowercase();
        if matches!(
            part.as_str(),
            "." | ".." | "login" | "embed" | "iframe" | "proxy" | "redirect"
        ) || part.contains("%2e")
            || part.contains("%5c")
        {
            return false;
        }
    }
    if query.split('&').any(|pair| {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        key.contains('%')
            || matches!(
                key.to_ascii_lowercase().as_str(),
                "headers"
                    | "cookie"
                    | "authorization"
                    | "password"
                    | "api_key"
                    | "referer"
                    | "referrer"
                    | "target"
                    | "redirect"
                    | "redirect_uri"
                    | "proxy"
                    | "url"
            )
            || value.starts_with("//")
            || value.contains("://")
    }) {
        return false;
    }
    // Standalone audio cannot be a provider's primary video. A declared
    // audio/mpegurl playlist stays intact with its in-band audio groups.
    for field in ["kind", "type", "role"] {
        let Some(value) = row[field].as_str() else {
            continue;
        };
        match value.trim().to_ascii_lowercase().as_str() {
            "audio" | "html" | "embed" | "json" | "iframe" | "external" | "redirect"
            | "torrent" => return false,
            "video" if caption => return false,
            "caption" | "captions" | "subtitle" | "subtitles" if !caption => return false,
            _ => {}
        }
    }
    true
}

pub(super) fn declared(row: &Value, caption: bool) -> Option<Option<&'static str>> {
    let mut result = None;
    for key in ["format", "mimeType", "contentType", "type"] {
        let raw = &row[key];
        if raw.is_null() {
            continue;
        }
        let text = raw.as_str()?.trim();
        if text.is_empty() || text.eq_ignore_ascii_case("application/octet-stream") {
            continue;
        }
        let Some(hint) = format_hint(text, caption) else {
            // A role is not evidence of a file format. An explicit MIME,
            // contradictory media kind or unsupported codec is not a hint
            // we can safely ignore.
            if key == "type" && !text.contains('/') && format_hint(text, !caption).is_none() {
                continue;
            }
            return None;
        };
        if result.is_some_and(|previous| previous != hint) {
            return None;
        }
        result = Some(hint);
    }
    match row["isM3U8"] {
        Value::Null => {}
        Value::Bool(true) if !caption && result.is_none_or(|hint| hint == "hls") => {
            result = Some("hls");
        }
        Value::Bool(false) if result != Some("hls") => {}
        _ => return None,
    }
    Some(result)
}

pub(super) fn expiry(row: &Value) -> Option<Option<u64>> {
    let mut end = None;
    for key in ["expiresAt", "expires_at"] {
        if row[key].is_null() {
            continue;
        }
        let time = row[key]
            .as_u64()
            .filter(|n| (1..=253_402_300_799).contains(n))?;
        end = Some(end.map_or(time, |old: u64| old.min(time)));
    }
    Some(end)
}
