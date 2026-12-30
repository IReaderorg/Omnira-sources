// SPDX-License-Identifier: GPL-3.0-or-later
//! Literal published media fields only. No JS evaluation or player requests.
use crate::{archive::preview, direct};
use omnira_source_sdk::capabilities::Failure;
use serde_json::Value;

#[derive(Default)]
pub struct Player<'a> {
    pub base: Option<&'a str>,
    pub hosts: &'a [&'a str],
    pub extension: Option<&'a str>,
    pub content_only: bool,
    pub prefer_hls: bool,
}

pub fn literals(html: &str) -> String {
    html.replace("\\u002F", "/")
        .replace("\\u002f", "/")
        .replace("\\/", "/")
        .replace("&quot;", "\"")
        .replace("&amp;", "&")
}

fn restricted(body: &str) -> bool {
    let compact: String = body
        .chars()
        .filter(|c| !c.is_ascii_whitespace() && !matches!(c, '"' | '\''))
        .map(|c| c.to_ascii_lowercase())
        .collect();
    [
        "isaccessibleforfree:false",
        "ispaid:true",
        "requireslogin:true",
        "requiresauth:true",
        "drm:true",
        "ispremium:true",
        "ispreview:true",
        "licenseurl:",
        "keysystem:",
        "widevine.alpha",
        "data-drm=true",
        "data-premium=true",
        "data-requires-login=true",
    ]
    .iter()
    .any(|s| compact.contains(s))
}

// Only a complete property or attribute name may qualify a URL.
fn field(prefix: &str) -> &str {
    let prefix = prefix.trim_end();
    let Some(name) = prefix.strip_suffix([':', '=']) else {
        return "";
    };
    name.trim_end()
        .trim_end_matches(['"', '\''])
        .rsplit(|ch: char| !ch.is_ascii_alphanumeric() && !matches!(ch, '_' | '-' | '$'))
        .next()
        .unwrap_or_default()
}

fn asset(track: &Value) -> Option<&str> {
    let url = track["url"]
        .as_str()?
        .split('?')
        .next()?
        .strip_suffix(".mp4")?;
    // MinikaGO publishes both name-720p.mp4 and name_720p_800k.mp4.
    let (before, last) = url.rsplit_once(['-', '_'])?;
    let (stem, res) = if let Some(rate) = last.strip_suffix('k') {
        if rate.parse::<u32>().ok()? == 0 {
            return None;
        }
        before.rsplit_once(['-', '_'])?
    } else {
        (before, last)
    };
    let height = res.strip_suffix('p')?;
    ((3..=4).contains(&height.len()) && height.parse::<u32>().ok()? > 0 && !stem.ends_with('/'))
        .then_some(stem)
}

pub fn public_video(html: &str, player: Player<'_>) -> Result<Vec<Value>, Failure> {
    let body = literals(html);
    if restricted(&body) {
        return Err(Failure::Permission);
    }
    let mut tracks = Vec::new();
    let mut best = 0;
    for (pos, _) in body.match_indices(['"', '\'']) {
        let text = &body[pos + 1..];
        let key = field(&body[body.ceil_char_boundary(pos.saturating_sub(64))..pos]);
        let declared = key == "contentUrl";
        if (player.content_only && !declared)
            || !(text.starts_with("https://") || player.base.is_some() && declared)
        {
            continue;
        }
        let Some(end) = text[..text.floor_char_boundary(text.len().min(4097))]
            .find(['"', '\'', ' ', '\n', '\r', '\t', '<', '>', '\\'])
            .filter(|n| *n <= 4096)
        else {
            continue;
        };
        let link = &text[..end];
        let path = link.split('?').next().unwrap_or_default();
        let hls = path.ends_with(".m3u8");
        if (!hls && !path.ends_with(".mp4"))
            || player.extension.is_some_and(|ext| !path.ends_with(ext))
            || preview(path)
            || path.contains("/ads/")
            || path.contains("/reklam/")
        {
            continue;
        }
        let url = if link.starts_with("https://") {
            link.to_owned()
        } else {
            if link.starts_with("//") || link.contains(':') {
                continue;
            }
            let Some(root) = player.base else { continue };
            format!("{root}/{}", link.trim_start_matches('/'))
        };
        let Some((host, _)) = url.strip_prefix("https://").and_then(|s| s.split_once('/')) else {
            continue;
        };
        if !player.hosts.is_empty() && !player.hosts.contains(&host) {
            continue;
        }
        let Some(track) = direct::stream(&url) else {
            continue;
        };
        // A player HLS field outranks SEO metadata. Limit unqualified
        // fallbacks to a unique asset, never pick a random recommendation.
        let rank = if player.prefer_hls && hls && key == "hls" {
            4
        } else if player.prefer_hls && hls && (declared || key == "src") {
            3
        } else if declared {
            2
        } else if hls && player.prefer_hls {
            1
        } else {
            0
        };
        if rank < best {
            continue;
        }
        if rank > best {
            tracks.clear();
            best = rank;
        }
        if !tracks.contains(&track) {
            tracks.push(track);
        }
        if tracks.len() > 32 {
            return Err(Failure::InvalidResponse);
        }
    }
    if tracks.len() > 1
        && player.hosts.is_empty()
        && !asset(&tracks[0]).is_some_and(|stem| tracks.iter().all(|v| asset(v) == Some(stem)))
    {
        return Err(Failure::Unavailable);
    }
    if tracks.is_empty() && player.content_only {
        return Err(Failure::Unavailable);
    }
    Ok(tracks)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_hosts_and_declared_fields() {
        let body = r#"<video src="https://cdn.example.test/trailer.mp4"></video>
        {"contentUrl":"S11\/HLS_VOD\/index.m3u8?width=1&amp;height=2"}
        <source src="https://cdn.example.test.evil.test/other.mp4">"#;
        let found = public_video(
            body,
            Player {
                base: Some("https://cdn.example.test"),
                hosts: &["cdn.example.test"],
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(
            found[0]["url"],
            "https://cdn.example.test/S11/HLS_VOD/index.m3u8?width=1&height=2"
        );
    }
    #[test]
    fn ignores_insecure_and_unrelated_or_locked_tracks() {
        let html = r#"<video src="http://cdn.example.test/file.mp4" data-path="https://cdn.example.test.evil.test/file.mp4"></video>"#;
        assert!(
            public_video(
                html,
                Player {
                    hosts: &["cdn.example.test"],
                    ..Default::default()
                }
            )
            .unwrap()
            .is_empty()
        );
        assert!(
            public_video(
                r#"{"isPremium":true,"file":"https://media.example.test/v.mp4"}"#,
                Player::default(),
            )
            .is_err()
        );
        assert!(public_video(r#"{"file":"https://media.example.test/a.mp4","other":"https://media.example.test/b.mp4"}"#,Player::default()).is_err());
    }

    #[test]
    fn only_exact_fields_and_unambiguous_renditions() {
        let declared = Player {
            content_only: true,
            ..Default::default()
        };
        assert!(
            public_video(
                r#"{"othercontentUrl":"https://video.example.test/1.mp4"}"#,
                declared
            )
            .is_err()
        );
        for raw in [r#"{"drm":true}"#, "{isPaid : true}", "data-premium='true'"] {
            assert!(restricted(raw));
        }
        let html = r#"<video src="https://video.example.test/a_720p.mp4"></video>
                    <video src="https://video.example.test/b_1080p.mp4"></video>"#;
        assert!(public_video(html, Player::default()).is_err());
        assert_eq!(
            public_video(&html.replace("/b_", "/a_"), Player::default())
                .unwrap()
                .len(),
            2
        );
    }
}
