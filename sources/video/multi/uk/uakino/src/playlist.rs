// SPDX-License-Identifier: GPL-3.0-only
use europe_video::{Fail, Result, decode, https};
use omnira_regional_video::{
    media,
    web::{Row, field},
};
use omnira_source_sdk::content::Track;
use serde_json::Value;
use std::collections::BTreeMap;

#[path = "../../../../../../extractors/uk_csst/src/playerjs.rs"]
mod playerjs;

pub fn body(raw: &str, id: &str) -> Result<String> {
    match raw.trim_start().as_bytes().first() {
        Some(b'<') => Ok(raw.to_owned()),
        Some(b'{') => {
            let reply: Value = decode(raw)?;
            if reply.get("news_id").is_some_and(|v| {
                v.as_str() != Some(id) && v.as_u64().is_none_or(|n| n.to_string() != id)
            }) {
                return Err(Fail::Stale);
            }
            if ["locked", "premium", "drm", "expired", "headers"]
                .iter()
                .any(|&k| !reply[k].is_null() && reply[k] != false)
            {
                return Err(Fail::Permission);
            }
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

fn stream(raw: &str, name: &str, quality: Option<u32>) -> Option<Track> {
    let valid = https(raw)?;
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
        quality.or_else(|| media::quality(name)),
        None,
        None,
        media::label(&host)?,
    )
}

pub fn choices(row: &Row) -> Result<Vec<Track>> {
    for value in [field(row, 0), field(row, 2)].into_iter().flatten() {
        if !playerjs::public_label(value) {
            return Ok(Vec::new());
        }
    }
    let Some(files) = field(row, 1) else {
        return Ok(Vec::new());
    };
    let voice = field(row, 2).unwrap_or("Uakino");
    Ok(playerjs::items(files, 16)?
        .into_iter()
        .filter_map(|(label, url)| stream(&url, voice, playerjs::height(label)))
        .collect())
}

// Only literal files on the original movie page. No fetched player scripts
// or decoding of opaque values, even when there is no clear alternative.
pub fn film(html: &str) -> Result<Vec<Track>> {
    let mut items = BTreeMap::<String, Track>::new();
    let mut captions = None;
    for script in html.split("<script").skip(1).take(96) {
        let Some((attrs, script)) = script.split_once('>') else {
            continue;
        };
        let Some((script, _)) = script.split_once("</script>") else {
            continue;
        };
        if attrs
            .to_ascii_lowercase()
            .split_whitespace()
            .any(|s| s == "src" || s.starts_with("src="))
            || script.len() > 64 * 1024
            || !script.contains("file")
        {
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
        let Some((files, subs)) = playerjs::sources(script)? else {
            continue;
        };
        let mut usable = false;
        for (label, url) in playerjs::items(files, 16)? {
            let Some(track) = stream(&url, label, playerjs::height(label)) else {
                continue;
            };
            if items
                .get(&track.key)
                .is_some_and(|other| other.url != track.url)
            {
                return Err(Fail::InvalidResponse);
            }
            usable = true;
            items.insert(track.key.clone(), track);
            if items.len() > 16 {
                return Err(Fail::InvalidResponse);
            }
        }
        // Never attach one player's subtitles to a different player.
        if usable {
            captions = Some(match captions {
                None => subs,
                Some(previous) if previous == subs => subs,
                Some(_) => "",
            });
        }
    }
    let mut tracks: Vec<_> = items.into_values().collect();
    if let Some(raw) = captions {
        for (label, url) in playerjs::items(raw, 16)? {
            if let Some(track) = playerjs::caption(label, &url)
                && !tracks.iter().any(|t| t.key == track.key)
            {
                tracks.push(track);
            }
        }
    }
    Ok(tracks)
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
        assert!(stream("https://example.org/player/123", "UA", None).is_none());
        assert!(stream("http://example.org/video.m3u8", "UA", None).is_none());
        assert!(body(r#"{"success":false,"response":"<p>Removed</p>"}"#, "1").is_err());
    }
}
