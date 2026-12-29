// SPDX-License-Identifier: Apache-2.0
//! Only GUpload's visible, literal public config. No evaluation, tracking
//! requests, alternate scripts, protected responses or client assertions.
use super::{GUPLOAD, literal::{Entry, Layout}, page_scope, renditions};
use crate::{episode, web::{self, Result}};
use omnira_source_sdk::{capabilities::Failure, content::Track};
use serde::{Deserialize, de::IgnoredAny};

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct PublicConfig {
    video_url: String,
    video_id: Option<String>,
    #[serde(rename = "primaryColor")]
    _color: Option<String>,
    #[serde(rename = "posterUrl")]
    _poster: Option<String>,
    #[serde(rename = "videoOwnerId")]
    _owner: Option<u64>,
    #[serde(default, rename = "audioTracks")]
    _audio: [IgnoredAny; 0],
    #[serde(default, rename = "subtitleTracks")]
    _captions: [IgnoredAny; 0],
    #[serde(default, rename = "vastFallbackList")]
    _fallback: [IgnoredAny; 0],
}

fn config(key: &str, raw: &str, scope: episode::Coordinates) -> Result<Track> {
    if raw.len() > 65_536 {
        return Err(Failure::InvalidResponse);
    }
    let raw = raw.trim();
    let raw = raw.strip_suffix(';').unwrap_or(raw).trim_end();
    let object = raw.strip_prefix("const config").map(str::trim_start)
        .and_then(|v| v.strip_prefix('=')).map(str::trim_start)
        .filter(|v| v.starts_with('{') && v.ends_with('}')).ok_or(Failure::Unavailable)?;
    // Upstream declares the alternate track arrays without a media schema.
    // Do not discard, invent or auto-select an unknown alternate edition.
    let data: PublicConfig = serde_json::from_str(object).map_err(|_| Failure::InvalidResponse)?;
    if let Some(id) = data.video_id.as_deref()
        && key.rsplit('.').next() != Some(id)
    {
        return Err(Failure::Stale);
    }
    if !data.video_url.starts_with("https://") {
        return Err(Failure::Permission);
    }
    let player = renditions::Player {
        origin: GUPLOAD.origin, name: GUPLOAD.name, layout: Layout::Jw, scope,
    };
    let row = Entry::listed(&[("file", Some(data.video_url.as_str()))]);
    player.track(&row, false).ok_or(Failure::Unavailable)
}

pub(super) fn listed(key: &str, body: &str) -> Result<Vec<Track>> {
    let scope = page_scope(body)?;
    let selector = concat!(
        "script:not([src]):not([nonce]):not([hidden]):not([data-drm]):not([data-key])",
        ":not([data-headers]):not([data-cookie]):not([data-token]):not([data-license])"
    );
    let scripts = web::rows(body, selector, &[("", "")], 64)?;
    let mut options = scripts.iter().filter_map(|r| web::field(r, 0))
        .filter(|text| text.starts_with("const config") && text.contains("\"videoUrl\""));
    let script = options.next().ok_or(Failure::Unavailable)?;
    if options.next().is_some() {
        return Err(Failure::InvalidResponse);
    }
    Ok(vec![config(key, script, scope)?])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn video_id_and_scope_must_still_match_the_selected_config() {
        let key = "player1.e.p.River09";
        let script = r#"const config = {"videoId":"River09","videoUrl":"https://cdn.example.org/River.S2E3.1080p.mp4","subtitleTracks":[]};"#;
        let track = config(key, script, (Some(2), Some(3))).expect("matching public item");
        assert_eq!(track.label, "1080p");
        assert!(track.seekable && !track.cast && !track.download);
        assert!(matches!(config("player1.e.p.Other09", script, (None, None)), Err(Failure::Stale)));
        assert!(config(key, script, (None, Some(5))).is_err());
        assert!(config(key, &format!("{script} next();"), (None, None)).is_err());
    }
}
