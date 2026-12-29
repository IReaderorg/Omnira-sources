// SPDX-License-Identifier: Apache-2.0
//! Independent handling of AnimeDay's finite public quality list. A row
//! with unsupported metadata is ineligible. A protected response, a
//! second list or a response for another episode cannot supply a player.
use crate::{mediafire, services};
use omnira_regional_video::{episode, media, players::cloud_worker as site, web::Result};
use omnira_source_sdk::{capabilities::Failure, content::Track};
use serde::{Deserialize, de::IgnoredAny};
use std::{collections::BTreeSet, hash::{DefaultHasher, Hasher}};

#[derive(Deserialize)]
#[serde(untagged)]
enum Document {
    Flat(Vec<Slot>),
    Wrapped(Wrapped),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Wrapped {
    #[serde(rename = "availableQualities", alias = "sources", alias = "links",
        alias = "downloads", alias = "data")]
    items: Vec<Slot>,
    #[serde(default)]
    protected: bool,
    #[serde(default)]
    premium: bool,
    #[serde(default)]
    drm: bool,
    #[serde(default, rename = "requiresLogin")]
    login: bool,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Slot {
    Item(Item),
    Unsupported(IgnoredAny),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Item {
    #[serde(alias = "file", alias = "link")]
    url: String,
    quality: Option<Hint>,
    label: Option<String>,
    name: Option<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Hint {
    Name(String),
    Height(u32),
}

fn public(text: &str) -> bool {
    !text.contains("18+") && !text.to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric()).any(|part| {
            matches!(part, "password" | "private" | "login" | "premium" | "drm" | "adult" | "xxx"
                | "nsfw" | "token" | "auth" | "signed" | "session" | "key" | "licensed"
                | "encrypted" | "locked" | "protected" | "account" | "subscription" | "trailer"
                | "preview" | "sample" | "teaser" | "promo")
        })
}

fn id(url: &str) -> String {
    let mut fingerprint = DefaultHasher::new();
    fingerprint.write(url.as_bytes());
    format!("{:016x}", fingerprint.finish())
}

fn quality(text: &str) -> Option<u32> {
    media::quality(text).or_else(|| {
        text.trim().parse::<u32>().ok()
            .filter(|v| matches!(v, 144 | 240 | 360 | 480 | 540 | 576 | 720 | 1080 | 1440 | 2160))
    })
}

fn service(url: &str) -> Option<Track> {
    if services::public_player_origin(url) {
        return services::public_player(url);
    }
    // The only named file service in the upstream recursion with a
    // supported public single-file contract. Never fetch it here.
    let key = mediafire::asset(url)?;
    let mut offer = Track::extracted(&format!("mf-{}", id(url)), "video",
        mediafire::LABEL, mediafire::SERVICE, &key).ok()?;
    offer.seekable = true;
    offer.server = Some(mediafire::LABEL.into());
    Some(offer)
}

fn offered(row: Item) -> Option<(Track, String)> {
    let url = row.url.as_str();
    if url.len() > 2048 || !url.starts_with("https://") || !public(url)
        || url.contains(['?', '#', '%', '@', '\\'])
        || url.chars().any(|c| c.is_control() || c.is_whitespace())
        || url.split('/').any(|p| matches!(p, "." | ".."))
    {
        return None;
    }
    let hint = match row.quality {
        Some(Hint::Height(n)) => format!("{n}p"),
        Some(Hint::Name(v)) => v,
        None => String::new(),
    };
    let description = [hint.as_str(), row.label.as_deref().unwrap_or_default(),
        row.name.as_deref().unwrap_or_default()];
    if !description.iter().all(|v| v.len() <= 256 && public(v) && !v.chars().any(char::is_control)) {
        return None;
    }
    let mut text = description.join(" ");
    if services::public_player_origin(url) || url.starts_with(mediafire::BASE) {
        let mut option = service(url)?;
        if let Some(asset) = mediafire::asset(url)
            && let Some(name) = mediafire::selected(&asset).ok()?.name
        {
            text.push(' ');
            text.push_str(name);
        }
        media::describe_choice(&mut option, &text, "Multi Audio");
        return Some((option, text));
    }
    // An arbitrary worker endpoint, remote PHP chain, or embed is never
    // a video. Only a literal, typed, direct file can reach the host.
    let host = url.strip_prefix("https://")?.split_once('/')?.0;
    if host.ends_with(".workers.dev") || host == "workers.dev" {
        return None;
    }
    let filename = episode::filename(url);
    let mut heights = description.into_iter().chain([filename]).filter_map(quality);
    let height = heights.next();
    if heights.any(|v| Some(v) != height) {
        return None;
    }
    text.push(' ');
    text.push_str(filename);
    let (lang, multiple) = media::audio_hint(&text);
    let mut track = media::video(url, None, site::LABEL, height, None, lang, &id(url))?;
    track.seekable = true;
    if multiple && lang.is_none() {
        track.edition = Some("Multi Audio".into());
    }
    Some((track, text))
}

pub fn choices(body: &str) -> Result<Vec<Track>> {
    if body.len() > 128 * 1024 {
        return Err(Failure::InvalidResponse);
    }
    let rows = match serde_json::from_str(body).map_err(|_| Failure::InvalidResponse)? {
        Document::Flat(v) => v,
        Document::Wrapped(v) if v.protected || v.premium || v.drm || v.login => {
            return Err(Failure::Permission);
        }
        Document::Wrapped(v) => v.items,
    };
    if rows.len() > 64 {
        return Err(Failure::InvalidResponse);
    }
    let mut result = Vec::new();
    let mut seen = BTreeSet::new();
    let mut scope = (None, None);
    for row in rows {
        let Slot::Item(row) = row else { continue };
        let Some((track, label)) = offered(row) else { continue };
        let Some(_) = episode::explicit(&label) else { continue };
        scope = episode::include(scope, &label).ok_or(Failure::Stale)?;
        let Some(key) = track.deferred_key.as_ref().or(track.url.as_ref()) else { continue };
        if seen.insert(key.clone()) {
            result.push(track);
        }
    }
    if result.is_empty() {
        return Err(Failure::Unavailable);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn immutable_item_and_quality_identifiers_preserve_distinct_mirrors() {
        let data = r#"{"availableQualities":[
            {"url":"https://a.example.org/river.S01E02.mp4","quality":"720p Hindi"},
            {"url":"https://b.example.org/river.S01E02.mp4","quality":720},
            {"file":"https://a.example.org/river.S01E02.mp4"},
            {"link":"https://c.example.org/river.mp4","headers":{}},
            {"url":"https://www.mediafire.com/file/Quiet009","label":"480p"}
        ]}"#;
        let selected = choices(data).expect("two clear files and an independently reviewed host");
        assert_eq!(selected.len(), 3);
        assert_ne!(selected[0].key, selected[1].key);
        assert_eq!(selected[0].language.as_deref(), Some("hi"));
        assert_eq!(selected[1].label, "720p");
        assert!(selected[2].url.is_none());
        assert_eq!(selected[2].deferred_key.as_deref(),
            Some("extract/org.omnira.en.mediafirepublic/mf1.Quiet009"));
        assert!(selected.iter().all(|v| !v.download && !v.cast));
    }

    #[test]
    fn no_ambiguous_response_protected_object_or_proxy() {
        for input in [
            r#"{"links":[],"sources":[]}"#,
            r#"{"links":[{"url":"https://cdn.example.org/river.mp4"}],"requiresLogin":true}"#,
            r#"[{"url":"https://cdn.example.org/river.mp4","file":"https://other.example.org/r.mp4"}]"#,
            r#"[{"url":"https://cdn.example.org/private.mp4"}]"#,
            r#"[{"url":"https://cdn.example.org/river.mp4?extra=1"}]"#,
            r#"[{"file":"https://other.workers.dev/river.mp4"}]"#,
            r#"[{"url":"https://a.example.org/S02E07.mp4"},{"url":"https://b.example.org/S02E08.mp4"}]"#,
        ] {
            assert!(choices(input).is_err());
        }
    }
}
