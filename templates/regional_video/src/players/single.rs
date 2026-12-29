// SPDX-License-Identifier: Apache-2.0
//! A single public media file. Only a literal value from the named site's
//! visible player is accepted. There is no expression evaluator or URL scan.
use super::{PUBLIC_SCRIPT, Player, SEEN, VIDS, declarations, literal::{Entry, Layout}, page_scope, renditions};
use crate::{episode, web::{self, Result}};
use omnira_source_sdk::{capabilities::Failure, content::Track};
use serde::Deserialize;

pub(super) fn video(site: Player, url: &str, scope: episode::Coordinates) -> Result<Track> {
    if !url.starts_with("https://") {
        return Err(Failure::Permission);
    }
    let model = renditions::Player {
        origin: site.origin, name: site.name, layout: Layout::Jw, scope, fallback_height: None,
    };
    let row = Entry::listed(&[("file", Some(url))]);
    model.track(&row, false).ok_or(Failure::Unavailable)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    id: String,
    src: String,
}

fn seen(key: &str, text: &str, scope: episode::Coordinates) -> Result<Track> {
    if text.len() > 8192 {
        return Err(Failure::InvalidResponse);
    }
    let config: Config = serde_json::from_str(text).map_err(|_| Failure::InvalidResponse)?;
    if key.rsplit('.').next() != Some(config.id.as_str()) {
        return Err(Failure::Stale);
    }
    video(SEEN, &config.src, scope)
}

fn vids(text: &str, scope: episode::Coordinates) -> Result<Track> {
    if text.len() > 4096 {
        return Err(Failure::InvalidResponse);
    }
    let (name, literal) = text.trim().strip_suffix(';').and_then(|v| v.split_once('='))
        .ok_or(Failure::Unavailable)?;
    if name.trim() != "const url" {
        return Err(Failure::Unavailable);
    }
    let quoted = literal.trim().strip_prefix('"').and_then(|s| s.strip_suffix('"'))
        .ok_or(Failure::Unavailable)?;
    // Only JSON-style escaped slashes, not expressions or encoded values.
    let url = quoted.replace("\\/", "/");
    if url.contains(['\\', '"', '\'', '$', '<', '>']) {
        return Err(Failure::Unavailable);
    }
    video(VIDS, &url, scope)
}

pub(super) fn listed(site: Player, key: &str, body: &str) -> Result<Vec<Track>> {
    let scope = page_scope(body)?;
    let file = if site == SEEN {
        let selector = format!("{PUBLIC_SCRIPT}#pl-cfg");
        let configs = web::rows(body, &selector, &[("", "")], 2)?;
        let text = match configs.as_slice() {
            [] => return Err(Failure::Unavailable),
            [row] => web::field(row, 0).ok_or(Failure::InvalidResponse)?,
            _ => return Err(Failure::InvalidResponse),
        };
        seen(key, text, scope)?
    } else if site == VIDS {
        let scripts = declarations(body)?;
        let mut values = scripts.iter().filter_map(|r| web::field(r, 0))
            .filter(|s| s.split_once('=').is_some_and(|(name, _)| name.trim() == "const url"));
        let value = values.next().ok_or(Failure::Unavailable)?;
        if values.next().is_some() {
            return Err(Failure::InvalidResponse);
        }
        vids(value, scope)?
    } else {
        return Err(Failure::Permission);
    };
    Ok(vec![file])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seen_config_keeps_item_identity_and_rejects_unsupported_fields() {
        let key = "player1.e.p.River09";
        let scope = (None, None);
        let body = r#"{"id":"River09","src":"https://media.example.org/720p.mp4"}"#;
        let track = seen(key, body, scope).expect("one public item");
        assert_eq!(track.label, "720p");
        assert!(!track.cast && !track.download && track.seekable);
        assert!(matches!(seen("player1.e.p.Other09", body, scope), Err(Failure::Stale)));
        assert!(seen(key, &body.replace('}', ",\"locked\":true}"), scope).is_err());
    }

    #[test]
    fn vids_allows_escaped_slashes_but_never_expression_evaluation() {
        let scope = (None, None);
        let text = r#"const url = "https:\/\/media.example.org\/1080p.m3u8";"#;
        assert!(vids(text, scope).expect("public playlist").adaptive);
        for value in [
            r#"const other = "https://media.example.org/start.mp4";"#,
            r#"const url = "https://media.example.org/" + "start.mp4";"#,
            r#"const url = "https://media.example.org/start.mp4"; next();"#,
            r#"const url = "https://media.example.org/start.mp4?part=1";"#,
        ] {
            assert!(vids(value, scope).is_err());
        }
    }
}
