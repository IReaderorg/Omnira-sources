// SPDX-License-Identifier: Apache-2.0
//! Independent public-page implementation for Cs-Karma/Sokuja.
//! Upstream attribution and scope are recorded in MIGRATIONS.md#regional-video-drafts.
use omnira_regional_video::media;
use omnira_regional_video::{
    Guest,
    web::{self, Episode, Hosted, Result, Web},
};
use omnira_source_sdk::templates::playback::Links;
use omnira_source_sdk::{
    capabilities::Failure,
    protocol::{BookDetails, BookPage},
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
        web::info::<Self>(
            path,
            html,
            &[
                ("h1", ""),
                ("div.prose p", ""),
                ("div.flex-shrink-0 img", "src"),
            ],
            Some("a[href^='/genre/']"),
        )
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
    fn resolve(_: &str, html: &str, links: &mut Links) -> Result<()> {
        let id = episode_id(html)?;
        let page = web::fetch::<Self>(&format!("{}/api/video-mirrors/?e={id}", Self::BASE))?;
        mirrors(&page, links)
    }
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
        &[("", "href"), ("h3", ""), ("img", "src")],
        next,
    )
}

// Read only the public list followed by its published count. Do not execute
// scripts or use recommendation arrays as an episode list.
fn episodes_in(html: &str) -> Result<Vec<Episode>> {
    let mut found = None;
    for (begin, end, escaped) in [
        (r#""episodes":["#, r#"],"episodesTotal""#, false),
        (r#"\"episodes\":["#, r#"],\"episodesTotal\""#, true),
    ] {
        for section in html.split(begin).skip(1) {
            let Some((data, _)) = section.split_once(end) else {
                continue;
            };
            if data.len() > 192 * 1024 {
                return Err(Failure::InvalidResponse);
            }
            let data = if escaped {
                serde_json::from_str::<String>(&format!("\"{data}\""))
                    .map_err(|_| Failure::InvalidResponse)?
            } else {
                data.into()
            };
            if found.as_ref().is_some_and(|prev| prev != &data) {
                return Err(Failure::Stale);
            }
            found = Some(data);
        }
    }
    let Some(data) = found else {
        return Ok(vec![]);
    };
    let episodes: Vec<Value> =
        serde_json::from_str(&format!("[{data}]")).map_err(|_| Failure::InvalidResponse)?;
    if episodes.len() > 512 {
        return Err(Failure::InvalidResponse);
    }
    let mut choices = vec![];
    let mut seen = BTreeSet::new();
    for ep in episodes {
        let Some(slug) = ep["slug"]
            .as_str()
            .filter(|s| !s.is_empty() && !s.contains('/'))
        else {
            continue;
        };
        if !seen.insert(slug.to_owned()) {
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
    choices.reverse();
    Ok(choices)
}
fn episode_id(html: &str) -> Result<u64> {
    let mut result = None;
    for suffix in html.split("episodeId").skip(1) {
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
        if !(3..=15).contains(&digits.len()) {
            continue;
        }
        let id = digits.parse().map_err(|_| Failure::InvalidResponse)?;
        if result.replace(id).is_some_and(|old| old != id) {
            return Err(Failure::Stale);
        }
    }
    result.ok_or(Failure::Unavailable)
}
fn mirrors(raw: &str, links: &mut Links) -> Result<()> {
    let body: Value = serde_json::from_str(raw).map_err(|_| Failure::InvalidResponse)?;
    let rows = body["mirrors"]
        .as_array()
        .filter(|a| a.len() <= 64)
        .ok_or(Failure::InvalidResponse)?;
    for row in rows {
        if ["drm", "headers", "locked", "proxy", "encrypted"]
            .into_iter()
            .any(|k| row.get(k).is_some_and(|v| !v.is_null() && v != false))
        {
            continue;
        }
        let Some(url) = row["embedUrl"].as_str() else {
            continue;
        };
        let name = row["serverName"]
            .as_str()
            .and_then(media::label)
            .unwrap_or(Registration::NAME);
        let height = row["quality"].as_str().and_then(media::quality);
        if let Some(track) = media::video(url, None, name, height, None, None, "") {
            links.add(track)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ordered_episode_and_public_file_only() {
        let data = r#"\"episodes\":[{\"slug\":\"two\",\"episodeNumber\":2},{\"slug\":\"one\",\"episodeNumber\":1}],\"episodesTotal\":2"#;
        let episodes = episodes_in(data).expect("episodes");
        assert_eq!(episodes[0].target, "one/");
        assert_eq!(episodes[1].number, Some(2));
        assert!(episode_id(r#"{"episodeId":123,"next":{"episodeId":124}}"#).is_err());
        assert_eq!(episode_id(r#"{"episodeId":321}"#).expect("selected"), 321);
        let mut links = Links::default();
        mirrors(r#"{"mirrors":[{"embedUrl":"https://frame.example.test/embed/8"},{"embedUrl":"https://cdn.example.test/movie.mp4","drm":true},{"embedUrl":"https://cdn.example.test/main.m3u8","quality":"720p"}]}"#,&mut links).expect("mirrors");
        let tracks = links
            .segment(
                omnira_source_sdk::templates::media::Edition::anime(),
                "watch",
            )
            .expect("file")
            .tracks;
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].label, "720p");
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 3>);
