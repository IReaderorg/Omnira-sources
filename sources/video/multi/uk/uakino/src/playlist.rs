// SPDX-License-Identifier: GPL-3.0-only
use europe_video::{Fail, Result, decode, https};
use omnira_regional_video::{
    media,
    web::{Row, field},
};
use omnira_source_sdk::content::Track;
use serde_json::Value;
use std::collections::BTreeMap;

pub fn body(raw: &str) -> Result<String> {
    match raw.trim_start().as_bytes().first() {
        Some(b'<') => Ok(raw.to_owned()),
        Some(b'{') => {
            let reply: Value = decode(raw)?;
            if reply["success"] != true {
                return Err(Fail::Unavailable);
            }
            reply["response"]
                .as_str()
                .map(str::to_owned)
                .ok_or(Fail::InvalidResponse)
        }
        _ => Err(Fail::InvalidResponse),
    }
}

fn stream(raw: &str, name: &str) -> Option<Track> {
    let raw = raw.trim();
    let url = if raw.starts_with("//") {
        format!("https:{raw}")
    } else {
        raw.to_owned()
    };
    let valid = https(&url)?;
    let host = valid
        .strip_prefix("https://")?
        .split_once('/')?
        .0
        .replace('.', "_");
    let ext = valid.split('?').next()?.rsplit_once('.')?.1;
    if !matches!(ext, "m3u8" | "mp4") {
        return None;
    }
    let server = media::label(name).unwrap_or("Uakino");
    media::video(
        valid,
        None,
        server,
        media::quality(name),
        None,
        None,
        media::label(&host)?,
    )
}

pub fn choice(row: &Row) -> Option<Track> {
    for value in [field(row, 0), field(row, 2)].into_iter().flatten() {
        let lower = value.to_lowercase();
        if lower.contains("трейлер") || lower.contains("trailer") {
            return None;
        }
    }
    stream(field(row, 1)?, field(row, 2).unwrap_or("Uakino"))
}

// Only literal files on the original movie page. No fetched player scripts
// or decoding of opaque values, even when there is no clear alternative.
pub fn film(html: &str) -> Result<Vec<Track>> {
    let mut items = BTreeMap::<String, Track>::new();
    for script in html.split("<script").skip(1).take(96) {
        let Some((attrs, script)) = script.split_once('>') else {
            continue;
        };
        let Some((script, _)) = script.split_once("</script>") else {
            continue;
        };
        if attrs.contains("src=") || script.len() > 64 * 1024 || !script.contains("file") {
            continue;
        }
        let lower = script.to_lowercase();
        if [
            "trailer",
            "трейлер",
            "overroll",
            "preroll",
            "drm",
            "license",
            "encrypted",
        ]
        .iter()
        .any(|marker| lower.contains(marker))
        {
            continue;
        }
        for (offset, _) in script.match_indices("file").take(32) {
            if !script[..offset].trim_end().ends_with(['{', ',']) {
                continue;
            }
            let Some(raw) = script[offset + 4..].trim_start().strip_prefix(':') else {
                continue;
            };
            let raw = raw.trim_start();
            let Some(quote @ ('\'' | '"')) = raw.chars().next() else {
                continue;
            };
            let Some((value, tail)) = raw[1..].split_once(quote) else {
                continue;
            };
            if !tail.trim_start().starts_with([',', '}']) {
                continue;
            }
            for entry in value.split(',').take(16) {
                let item = entry.trim();
                let (label, url) = item
                    .strip_prefix('[')
                    .and_then(|s| s.split_once(']'))
                    .unwrap_or(("Uakino", item));
                let Some(track) = stream(url, label) else {
                    continue;
                };
                if items
                    .get(&track.key)
                    .is_some_and(|other| other.url != track.url)
                {
                    return Err(Fail::InvalidResponse);
                }
                items.insert(track.key.clone(), track);
                if items.len() > 16 {
                    return Err(Fail::InvalidResponse);
                }
            }
        }
    }
    Ok(items.into_values().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clear_alternates_only() {
        let html = r#"<script>player({file: "[720p]https://edge.example.org/a.mp4,[1080p]https://edge.example.org/b.mp4"});</script>
            <script>trailer({file:"https://edge.example.org/t.m3u8"});</script>
            <script>player({file:'opaque'});</script>"#;
        assert_eq!(
            film(html)
                .expect("read the two clear film renditions")
                .len(),
            2
        );
        assert!(stream("https://example.org/player/123", "UA").is_none());
        assert!(stream("http://example.org/video.m3u8", "UA").is_none());
        assert!(body(r#"{"success":false,"response":"<p>Removed</p>"}"#).is_err());
    }
}
