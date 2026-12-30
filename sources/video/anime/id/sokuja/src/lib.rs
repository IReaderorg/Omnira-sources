// SPDX-License-Identifier: Apache-2.0
//! Independent public-page implementation for Cs-Karma/Sokuja.
//! Upstream attribution and scope are recorded in MIGRATIONS.md#regional-video-drafts.
use omnira_regional_video::media;
use omnira_regional_video::{
    Guest,
    web::{self, Episode, Hosted, Result, Web},
};
use omnira_regional_video::{players, routing};
use omnira_source_sdk::{
    capabilities::Failure,
    protocol::{BookDetails, BookPage},
};
use omnira_source_sdk::{
    content::{Page, Request, Track},
    templates::media::Edition,
};
use serde_json::Value;
use std::collections::BTreeSet;

struct Registration;
impl Web for Registration {
    const ID: &'static str = "org.omnira.id.sokuja";
    const KEY: &'static str = "sokuja";
    const NAME: &'static str = "Sokuja";
    const LANG: &'static str = "id";
    const BASE: &'static str = "https://x7.sokuja.uk";
    const INFO: &'static str =
        "Jelajahi anime dan pilih episode dengan sumber video langsung yang tersedia.";

    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("movies", "Film"),
        ("latest", "Semua"),
        ("ongoing", "Sedang Tayang"),
        ("completed", "Tamat"),
    ];
    fn list(section: &str, n: u32) -> Result<BookPage> {
        let filter = match section {
            "movies" => "type=movie",
            "latest" => "order=update",
            "ongoing" => "order=update&status=ongoing",
            "completed" => "status=completed&order=update",
            _ => return Err(Failure::Unsupported),
        };
        cards(&format!("{}/anime/?{filter}&page={n}", Self::BASE), n)
    }
    fn search(q: &str, n: u32) -> Result<BookPage> {
        let url = web::query(&format!("{}/", Self::BASE), "s", q)?;
        cards(&format!("{url}&page={n}"), n)
    }
    fn kind(path: &str) -> Result<&'static str> {
        if matches!(
            path.split('/').next(),
            Some("api" | "genre" | "cast" | "search")
        ) || path == "anime/"
        {
            return Err(Failure::InvalidResponse);
        }
        Ok("anime")
    }
    fn playable(path: &str) -> bool {
        Self::kind(path).is_ok() && !path.ends_with(".json")
    }
    fn details(path: &str, html: &str) -> Result<BookDetails> {
        let mut details = web::info::<Self>(
            path,
            html,
            &[
                ("h1", ""),
                ("div.prose p", ""),
                ("div.flex-shrink-0 img", "data-src"),
                ("meta[property='og:title']", "content"),
                ("div.flex-shrink-0 img", "src"),
            ],
            Some("a[href^='/genre/']"),
        )?;
        let scripts = web::rows(
            html,
            "script[type='application/ld+json']:not([src])",
            &[("", "")],
            16,
        )?;
        let posters: BTreeSet<_> = scripts
            .iter()
            .filter_map(|row| {
                let data: Value = serde_json::from_str(web::field(row, 0)?).ok()?;
                artwork(path, &details.title, &data)
            })
            .collect();
        if posters.len() == 1 {
            details.cover_url = posters.into_iter().next();
        }
        Ok(details)
    }
    fn episodes(_: &str, html: &str) -> Result<Vec<Episode>> {
        let mut entries = episodes_in(html)?;
        if entries.is_empty() {
            let links = web::rows(
                html,
                "div.space-y-1 a[href]",
                &[("", "href"), ("", "")],
                512,
            )?;
            if let [row] = links.as_slice()
                && let Some(url) = web::field(row, 0)
                && let Some(title) = web::field(row, 1)
                && let Some(ep) = web::episode::<Self>(url, title, None)
            {
                entries.push(ep);
            }
        }
        Ok(entries)
    }
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    fn selection(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        if edition.work_kind != "anime" {
            return Err(Failure::Permission);
        }
        let html = web::fetch::<Self>(&format!("{}/{target}", Self::BASE))?;
        let id = selected_id(&html)?;
        let page = web::fetch::<Self>(&format!("{}/api/video-mirrors/?e={id}", Self::BASE))?;
        routing::selected(req, edition, Self::NAME, mirrors(&page, id)?)
    }
}
fn artwork(path: &str, title: &str, data: &Value) -> Option<String> {
    let name = data["name"].as_str();
    let url = data["url"].as_str();
    if name.is_none() && url.is_none()
        || name.is_some_and(|v| v.trim() != title)
        || url.is_some_and(|v| web::path::<Registration>(v) != Some(path))
    {
        return None;
    }
    let image = &data["image"];
    let image = image
        .as_array()
        .map_or(image, |images| images.first().unwrap_or(&Value::Null));
    let src = image.as_str().or_else(|| image["url"].as_str())?;
    web::item::<Registration>(path, title, Some(src))?.cover_url
}

fn cards(url: &str, n: u32) -> Result<BookPage> {
    let html = web::fetch::<Registration>(url)?;
    let next = !web::rows(
        &html,
        &format!("a[rel=next], a[href$='page={}']", n + 1),
        &[("", "href")],
        16,
    )?
    .is_empty();
    web::catalog::<Registration>(
        &html,
        "div.grid a.group",
        &[
            ("", "href"),
            ("h3", ""),
            ("img", "data-src"),
            ("img", "alt"),
            ("img", "src"),
        ],
        next,
    )
}

// Read only the public list followed by its published count. Do not execute
// scripts or use recommendation arrays as an episode list.
fn episodes_in(html: &str) -> Result<Vec<Episode>> {
    let mut found = None;
    // A literal JSON array may contain spaces, line breaks or escaped slashes.
    // The page also embeds a JSON-escaped copy in the serialized application state.
    for (key, count, escaped) in [
        (r#""episodes""#, r#""episodesTotal""#, false),
        (r#"\"episodes\""#, r#"\"episodesTotal\""#, true),
    ] {
        for suffix in html.split(key).skip(1).take(32) {
            let Some(section) = suffix
                .trim_start()
                .strip_prefix(':')
                .map(str::trim_start)
                .filter(|s| s.starts_with('['))
            else {
                continue;
            };
            let Some((raw, _)) = section.split_once(count) else {
                continue;
            };
            let Some(data) = raw
                .trim_end()
                .strip_suffix(',')
                .map(str::trim_end)
                .filter(|v| v.ends_with(']'))
            else {
                continue;
            };
            if data.len() > 192 * 1024 {
                return Err(Failure::InvalidResponse);
            }
            let decoded;
            let data = if escaped {
                decoded = serde_json::from_str::<String>(&format!("\"{data}\""))
                    .map_err(|_| Failure::InvalidResponse)?;
                decoded.as_str()
            } else {
                data
            };
            let entries: Vec<Value> =
                serde_json::from_str(data).map_err(|_| Failure::InvalidResponse)?;
            if entries.len() > 512 {
                return Err(Failure::InvalidResponse);
            }
            if found
                .replace(entries)
                .is_some_and(|prev| Some(&prev) != found.as_ref())
            {
                return Err(Failure::Stale);
            }
        }
    }
    let Some(episodes) = found else {
        return Ok(vec![]);
    };
    let denied: BTreeSet<_> = episodes
        .iter()
        .filter(|ep| !public(ep))
        .filter_map(|ep| ep["slug"].as_str())
        .collect();
    let mut choices = vec![];
    let mut seen = BTreeSet::new();
    for ep in &episodes {
        let Some(slug) = ep["slug"]
            .as_str()
            .filter(|s| !s.is_empty() && !s.contains('/'))
        else {
            continue;
        };
        if denied.contains(slug) || !seen.insert(slug.to_owned()) {
            continue;
        }
        let value = &ep["episodeNumber"];
        let label = if let Some(n) = value.as_str() {
            n.to_owned()
        } else if value.is_number() {
            value.to_string()
        } else {
            continue;
        };
        if !label
            .parse::<f64>()
            .is_ok_and(|n| n.is_finite() && (0.0..1_000_000.0).contains(&n))
        {
            continue;
        }
        if let Some(item) = web::episode::<Registration>(
            &format!("{slug}/"),
            &format!("Episode {label}"),
            label.parse().ok(),
        ) {
            choices.push(item);
        }
    }
    if choices.is_empty() && !episodes.is_empty() {
        return Err(Failure::Unavailable);
    }
    choices.reverse();
    Ok(choices)
}
fn selected_id(html: &str) -> Result<u64> {
    players::page_scope(html)?;
    const DENIED: &str = "[hidden],.locked,[data-requires-login],[data-requires-auth],[data-locked],[data-premium],[data-private],[data-drm],[data-token]";
    let scripts = web::rows(
        html,
        &format!("script:not([src]):not({DENIED}):not(:is({DENIED}) *)"),
        &[("", "")],
        128,
    )?;
    let mut id = None;
    for script in &scripts {
        let Some(text) = web::field(script, 0).filter(|s| s.contains("episodeId")) else {
            continue;
        };
        if let Ok(data) = serde_json::from_str::<Value>(text)
            && data.get("episodeId").is_some()
            && !public(&data)
        {
            return Err(Failure::Unavailable);
        }
        let next = match episode_id(text) {
            Err(Failure::Unavailable) => continue,
            other => other?,
        };
        if id.replace(next).is_some_and(|prev| prev != next) {
            return Err(Failure::Stale);
        }
    }
    id.ok_or(Failure::Unavailable)
}

fn episode_id(html: &str) -> Result<u64> {
    let mut result = None;
    for (index, _) in html.match_indices("episodeId") {
        if html[..index]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_alphanumeric() || c == '_')
        {
            continue;
        }
        let suffix = &html[index + "episodeId".len()..];
        let Some(value) = suffix
            .trim_start_matches(['\\', '"', '\'', ' '])
            .strip_prefix([':', '='])
        else {
            continue;
        };
        let value = value.trim_start_matches(['\\', '"', '\'', ' ']);
        let digits = value
            .split(|c: char| !c.is_ascii_digit())
            .next()
            .unwrap_or_default();
        if !(3..=15).contains(&digits.len())
            || digits.starts_with('0')
            || value[digits.len()..]
                .starts_with(|c: char| c.is_alphanumeric() || matches!(c, '_' | '.' | '-'))
        {
            continue;
        }
        let id = digits.parse().map_err(|_| Failure::InvalidResponse)?;
        if result.replace(id).is_some_and(|old| old != id) {
            return Err(Failure::Stale);
        }
    }
    result.ok_or(Failure::Unavailable)
}
fn public(row: &Value) -> bool {
    row.as_object().is_some_and(|fields| {
        fields
            .iter()
            .all(|(key, value)| match key.to_ascii_lowercase().as_str() {
                "isdrm" | "drm" | "locked" | "islocked" | "proxy" | "encrypted" | "isencrypted"
                | "premium" | "ispremium" | "requireslogin" | "requiresauth" | "protected"
                | "private" | "trailer" | "preview" | "ispreview" | "istrailer" | "paid"
                | "disabled" => value.is_null() || value == false,
                "headers" | "requestheaders" | "proxyheaders" | "cookie" | "cookies"
                | "license" | "licenseurl" | "referer" | "referrer" | "authorization" | "token"
                | "key" | "password" => value.is_null(),
                _ => true,
            })
    })
}

fn belongs(row: &Value, id: u64) -> bool {
    row.get("episodeId")
        .is_none_or(|v| v.as_u64() == Some(id) || v.as_str() == Some(&id.to_string()))
}

fn language(raw: &str) -> Option<&str> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "indonesia" | "indonesian" | "bahasa indonesia" => Some("id"),
        "japanese" => Some("ja"),
        "english" => Some("en"),
        _ => media::language(raw)
            .filter(|s| s.len() == 2 && s.bytes().all(|c| c.is_ascii_alphabetic())),
    }
}

fn height(row: &Value, url: &str) -> Option<u32> {
    let raw = &row["quality"];
    raw.as_str()
        .and_then(media::quality)
        .or_else(|| {
            let n = raw.as_u64().or_else(|| raw.as_str()?.parse().ok())?;
            media::quality(&format!("{n}p"))
        })
        .or_else(|| media::quality(omnira_regional_video::episode::filename(url)))
}

fn clear_url(url: &str) -> bool {
    !url.contains(['?', '#', '%'])
        && !url.split('/').any(|s| matches!(s, "." | ".."))
        && omnira_regional_video::players::public_hint(url)
}

fn mirrors(raw: &str, id: u64) -> Result<Vec<Track>> {
    let body: Value = serde_json::from_str(raw).map_err(|_| Failure::InvalidResponse)?;
    if !belongs(&body, id) {
        return Err(Failure::Stale);
    }
    if !public(&body) {
        return Err(Failure::Unavailable);
    }
    let rows = body["mirrors"]
        .as_array()
        .filter(|a| a.len() <= 64)
        .ok_or(Failure::InvalidResponse)?;
    let denied: BTreeSet<_> = rows
        .iter()
        .filter(|row| !public(row) || !belongs(row, id))
        .filter_map(|row| row["embedUrl"].as_str())
        .collect();
    let mut tracks = Vec::new();
    let mut captions = Vec::new();
    let mut seen = BTreeSet::new();
    let mut blocked_cues = BTreeSet::new();
    for row in rows {
        let Some(url) = row["embedUrl"]
            .as_str()
            .filter(|url| clear_url(url) && !denied.contains(url))
        else {
            continue;
        };
        let name = row["serverName"]
            .as_str()
            .and_then(media::label)
            .unwrap_or(Registration::NAME);
        if !omnira_regional_video::players::public_hint(name) {
            continue;
        }
        let spoken = row["audioLanguage"].as_str().and_then(language);
        let quality = height(row, url);
        // Registered mirrors are opaque proposals. The guest does not fetch
        // a frame, transfer headers, or grant another host access.
        if let Some(service) = players::registered(url) {
            if let Ok(mut offer) = service.proposed(url)
                && seen.insert(url)
            {
                if let Some(h) = quality {
                    media::describe_choice(&mut offer, &format!("{h}p"), "Multi Audio");
                }
                offer.language = spoken.map(str::to_owned);
                tracks.push(offer);
            }
            continue;
        }
        let Some(track) = media::video(url, None, name, quality, None, spoken, "") else {
            continue;
        };
        if seen.insert(url) {
            tracks.push(track);
        }
        if let Some(cues) = row["subtitles"].as_array().filter(|c| c.len() <= 32) {
            for cue in cues {
                let Some(src) = cue["url"].as_str().filter(|v| clear_url(v)) else {
                    continue;
                };
                if !public(cue) || !belongs(cue, id) {
                    blocked_cues.insert(src);
                    continue;
                }
                if let Some(lang) = cue["language"].as_str().and_then(language)
                    && let Some(track) = media::caption(src, lang, None)
                {
                    captions.push((src, track));
                }
            }
        }
    }
    // Preserve unambiguous alternatives. Distinct URLs with identical player
    // identities cannot safely be selected or restored by key.
    let mut used = BTreeSet::new();
    tracks.retain(|track| used.insert(track.key.clone()));
    for (url, track) in captions {
        if tracks.len() >= 64 {
            break;
        }
        if !blocked_cues.contains(url) && used.insert(track.key.clone()) {
            tracks.push(track);
        }
    }
    Ok(tracks)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ids_and_restrictions_are_bound_to_the_selected_episode() {
        assert!(episode_id(r#"{"prepisodeId":321}"#).is_err());
        assert!(episode_id(r#"{"episodeId":"321text"}"#).is_err());
        assert!(!public(&serde_json::json!({"requiresLogin":true})));
        assert!(!belongs(&serde_json::json!({"episodeId":"34"}), 123));
        assert!(belongs(&serde_json::json!({"episodeId":"123"}), 123));
        assert!(
            episodes_in(
                r#"{"episodes":[{"slug":"one","episodeNumber":1,"locked":true}],"episodesTotal":1}"#
            )
            .is_err()
        );
    }

    #[test]
    fn ordered_episode_and_public_file_only() {
        let data = r#"\"episodes\":[{\"slug\":\"two\",\"episodeNumber\":2},{\"slug\":\"one\",\"episodeNumber\":1}],\"episodesTotal\":2"#;
        let episodes = episodes_in(data).expect("episodes");
        assert_eq!(episodes[0].target, "one/");
        assert_eq!(episodes[1].number, Some(2));
        assert!(episode_id(r#"{"episodeId":123,"next":{"episodeId":124}}"#).is_err());
        assert_eq!(episode_id(r#"{"episodeId":321}"#).expect("selected"), 321);
        let tracks=mirrors(r#"{"mirrors":[{"embedUrl":"https://frame.example.test/embed/8"},{"embedUrl":"https://cdn.example.test/movie.mp4","drm":true},{"embedUrl":"https://cdn.example.test/main.m3u8","quality":"720p"}]}"#,321).expect("mirrors");
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].label, "720p");
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 4>);
