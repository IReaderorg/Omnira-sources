// SPDX-License-Identifier: GPL-3.0-or-later
//! Anonymous public post metadata and literal episode data only. The
//! service owner handles the actual file under a distinct approval.
use film_controls::{
    Feed, Portal,
    coordinate::{Slot, excluded},
};
use omnira_regional_video::{
    Guest,
    web::{self, Field, Hosted, Result, Row, field, rows},
};
use omnira_source_sdk::{
    capabilities::Failure, protocol::BookPage, simple::encode_query_component,
};
use serde::Deserialize;
use std::collections::BTreeSet;

const CATEGORIES: &[(&str, u16)] = &[
    ("bangla-movie", 54),
    ("bangla-dubbed", 2),
    ("bangla-series", 51),
    ("kolkata-movie", 807),
    ("hollywood", 47),
    ("animation", 55),
    ("bollywood", 42),
    ("hindi-dubbed", 37),
    ("south-movie", 758),
    ("china-korean-japan", 90),
    ("marvel-movie-series", 60),
    ("web-series", 46),
    ("tv-shows", 929),
    ("indonesian", 82),
];
const WP_FIELDS: &str = "_fields=link,title.rendered,categories,meta.fifu_image_url,class_list";

struct Registration;

impl Portal for Registration {
    const ID: &'static str = "org.omnira.bn.emwbd";
    const NAME: &'static str = "EmwBD";
    const KEY: &'static str = "emwbd";
    const LANG: &'static str = "bn";
    const BASE: &'static str = "https://www.emwbd.site";
    const NSFW: bool = true;
    const INFO: &'static str = "সিনেমা ও পর্বের তালিকা দেখুন। প্লেয়ার বেছে নিতে আলাদা অনুমতি লাগবে।";
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("latest", "Latest Movies"),
        ("bangla-movie", "Bangla Movies"),
        ("bangla-dubbed", "Bangla Dubbed"),
        ("bangla-series", "Natok & TeleFilm"),
        ("kolkata-movie", "Kolkata Movies"),
        ("hollywood", "Hollywood Movies"),
        ("animation", "Animation + Anime"),
        ("bollywood", "Bollywood Movies"),
        ("hindi-dubbed", "Hindi Dubbed"),
        ("south-movie", "South Movies"),
        ("china-korean-japan", "C-J-K Drama"),
        ("marvel-movie-series", "Marvel + DC"),
        ("web-series", "Web Series"),
        ("tv-shows", "TV Shows"),
        ("indonesian", "Indonesian"),
    ];
    const FULL_PAGE: Option<usize> = Some(16);
    const NEXT: &'static str = "a.next.page-numbers,link[rel=next],.nav-links a.next";
    const CARDS: &'static str = "div.movie-card";
    const FIELDS: &'static [Field] = &[
        ("a.title", "href"),
        ("a.title", "title"),
        ("img", "data-src"),
        (".content h3", ""),
        ("img", "data-lazy-src"),
        ("a.title", ""),
        ("img", "src"),
    ];
    const DETAILS: &'static [Field] = &[
        ("h2.mb-2,.movie-card-view h2", ""),
        (
            ".movie-extra-info p:not(.info-line),.storyline,.synopsis",
            "",
        ),
        (".wp-post-image,.movie-card-view img", "src"),
        ("h2,h1", ""),
        ("meta[property='og:image']", "content"),
    ];
    const TAGS: Option<&'static str> = Some(".movie-extra-info a[href*='/category/'],.type-value");
    const ANCHORS: &'static str = "a.btn[href]";
    const PLAYERS: &'static [&'static str] = &["Vidoza", "Videzz", "4Shared"];

    fn listing(section: &str, page: u32, query: Option<&str>) -> Result<Option<BookPage>> {
        let filter = if let Some(q) = query {
            format!(
                "search={}&per_page=25",
                encode_query_component(q).replace("%20", "+")
            )
        } else {
            let mut filter = format!("per_page=24&page={page}");
            if section != "latest" {
                let (_, cat) = CATEGORIES
                    .iter()
                    .find(|c| c.0 == section)
                    .ok_or(Failure::Unsupported)?;
                filter.push_str(&format!("&categories={cat}"));
            }
            filter
        };
        let url = format!("{}/wp-json/wp/v2/posts?{filter}&{WP_FIELDS}", Self::BASE);
        let body = match web::fetch::<Feed<Self>>(&url) {
            Ok(body) => body,
            Err(Failure::Removed) => return Ok(None),
            Err(error) => return Err(error),
        };
        let posts: Vec<Post> = serde_json::from_str(&body).map_err(|_| Failure::InvalidResponse)?;
        if posts.len() > 25 {
            return Err(Failure::InvalidResponse);
        }
        if posts.is_empty() {
            return Ok(None);
        }
        let more = query.is_none() && page < 1000 && posts.len() == 24;
        let mut result = web::empty();
        let mut seen = BTreeSet::new();
        for post in posts {
            let title = post.title.rendered;
            if post.categories.contains(&72)
                || excluded(&title)
                || title.contains(['<', '>'])
                || post.class_list.iter().any(|tag| excluded(tag))
            {
                continue;
            }
            let image = post.meta.and_then(|meta| meta.fifu_image_url);
            if let Some(book) = web::item::<Feed<Self>>(&post.link, &title, image.as_deref())
                && seen.insert(book.key.clone())
            {
                result.books.push(book);
            }
        }
        result.has_next_page = more && !result.books.is_empty();
        Ok(Some(result))
    }

    fn controls(body: &str) -> Result<Vec<Row>> {
        let mut selection = None;
        let public = film_controls::public_control("script:not([src])");
        for row in rows(body, &public, &[("", "")], 128)? {
            let Some(script) = field(&row, 0) else {
                continue;
            };
            let mut declarations = script.match_indices("const mediaData");
            let Some((at, prefix)) = declarations.next() else {
                continue;
            };
            if selection.is_some()
                || declarations.next().is_some()
                || !script[..at].trim().is_empty()
            {
                return Err(Failure::InvalidResponse);
            }
            let source = script[at + prefix.len()..]
                .trim_start()
                .strip_prefix('=')
                .ok_or(Failure::InvalidResponse)?
                .trim_start();
            selection = Some(media_rows(source)?);
        }
        match selection {
            Some(rows) => Ok(rows),
            None => film_controls::buttons::<Self>(body),
        }
    }
}

#[derive(Deserialize)]
struct Post {
    link: String,
    title: Title,
    categories: Vec<u16>,
    #[serde(default)]
    class_list: Vec<String>,
    meta: Option<Images>,
}

#[derive(Deserialize)]
struct Title {
    rendered: String,
}
#[derive(Deserialize)]
struct Images {
    fifu_image_url: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Entry {
    title: String,
    link: String,
    r#type: String,
    qualities: Vec<serde_json::Value>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Quality {
    quality: String,
    text: String,
    link: String,
}

fn media_rows(input: &str) -> Result<Vec<Row>> {
    let (json, _) = input.split_once("];").ok_or(Failure::InvalidResponse)?;
    if !json.starts_with('[') || json.len() > 256 * 1024 {
        return Err(Failure::InvalidResponse);
    }
    let entries: Vec<Entry> =
        serde_json::from_str(&input[..=json.len()]).map_err(|_| Failure::InvalidResponse)?;
    if entries.len() > 512 {
        return Err(Failure::InvalidResponse);
    }
    let single = entries.len() == 1;
    let mut out = Vec::new();
    for entry in entries {
        let Some(slot) = Slot::parse(&entry.title) else {
            continue;
        };
        if entry.r#type.eq_ignore_ascii_case("episode") {
            if slot.episode.is_none() {
                continue;
            }
        } else if !single
            || slot != Slot::default()
            || !matches!(
                entry.r#type.to_ascii_lowercase().as_str(),
                "" | "movie" | "film"
            )
        {
            continue;
        }
        if entry.qualities.len() > 16 || out.len() + entry.qualities.len().max(1) > 512 {
            return Err(Failure::InvalidResponse);
        }
        if entry.qualities.is_empty() {
            out.push(vec![Some(entry.link), Some(entry.title)]);
            continue;
        }
        for raw in entry.qualities {
            // A restricted or malformed alternate cannot authorize a URL,
            // nor should it discard a sibling with independent public fields.
            let Ok(choice) = serde_json::from_value::<Quality>(raw) else {
                continue;
            };
            let hint = format!("{} {} {}", entry.title, choice.quality, choice.text);
            if Slot::parse(&hint) == Some(slot) {
                out.push(vec![Some(choice.link), Some(hint)]);
            }
        }
    }
    Ok(out)
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Feed<Registration>>, 4>);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuse_expression_handoffs_and_cross_episode_quality_rows() {
        for invalid in [
            "[{title: 'Episode 3'}];",
            r#"[{"type":"episode","title":"EP 3","protected":true}];"#,
            "[] + more();",
        ] {
            assert!(media_rows(invalid).is_err());
        }
        let rows = media_rows(
            r#"[{"type":"episode","title":"E3","qualities":[
            {"text":"E4","quality":"720p","link":"other"},
            {"text":"Bangla","quality":"1080p","link":"same"}
        ]}];"#,
        )
        .expect("literal item");
        assert_eq!(rows.len(), 1);
        assert_eq!(field(&rows[0], 0), Some("same"));
    }
}
