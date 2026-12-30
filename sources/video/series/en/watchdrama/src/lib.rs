// SPDX-License-Identifier: GPL-3.0-or-later
//! Public metadata and user-selected direct links only. See NOTICE.
#[path = "../../../../anime/en/bingecloud/src/catalog.rs"]
mod catalog;
mod direct;
use omnira_cloud_video::renditions;

omnira_source_sdk::export_extended_source!(catalog::Video<4>);

const LINKS: Option<catalog::Links> = Some(resolve);
const ID: &str = "org.omnira.en.watchdrama";
const PROVIDER: &str = "watchdrama";
const NAME: &str = "WatchDrama";
const LANG: &str = "en";
const NSFW: bool = false;
const ORIGINS: &[&str] = &["https://watchdrama.app"];
const DESCRIPTION: &str = "Browse short dramas and select a published episode. Only unprotected direct streams can play, after review of the destination.";

#[cfg(test)]
mod tests;

use catalog::{field, get, text};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    host::utilities::html_rows,
    protocol::*,
    simple::encode_query_component,
};
use serde_json::{Deserializer, Value};
use std::collections::{BTreeMap, BTreeSet};

const SECTIONS: &[(&str, &str)] = &[
    ("home", "Home"),
    ("romance", "Romance"),
    ("revenge", "Revenge"),
    ("billionaire", "Billionaire"),
    ("ceo", "CEO & Office"),
    ("hidden-identity", "Hidden Identity"),
    ("rebirth", "Rebirth & Time Travel"),
    ("werewolf", "Werewolf"),
    ("fantasy", "Fantasy"),
    ("historical", "Historical"),
    ("family", "Family Drama"),
    ("strong-heroine", "Strong Heroine"),
    ("action", "Action"),
    ("thriller", "Thriller & Horror"),
    ("anime", "Anime"),
    ("dubbed", "English Dubbed"),
];

fn kind(_: &str) -> &'static str {
    "series"
}

fn identify(path: &str) -> Result<&str, Failure> {
    path.strip_prefix("watch/")
        .filter(|s| direct::slug(s, 120))
        .ok_or(Failure::InvalidResponse)
}

fn list(section: &str, search: Option<&str>, page: u32) -> Result<BookPage, Failure> {
    if page != 1 {
        return Err(Failure::Unsupported);
    }
    let path = match search {
        Some(s) => format!("/search?q={}", encode_query_component(s)),
        None if section == "home" => "/".into(),
        None => format!("/genre/{section}"),
    };
    let page = get(&format!("{}{path}", ORIGINS[0]))?;
    let rows = html_rows(
        &page,
        "a[href^='/watch/']",
        &[
            ("", "href"),
            (".card-title", ""),
            ("img", "alt"),
            ("img", "src"),
            ("", "aria-label"),
        ],
        512,
    )
    .map_err(|_| Failure::InvalidResponse)?;
    let mut seen = BTreeSet::new();
    let mut books = Vec::new();
    for row in &rows {
        let [Some(href), title, alt, image, aria] = row.as_slice() else {
            continue;
        };
        let Some(path) = href.strip_prefix('/') else {
            continue;
        };
        let Ok(id) = identify(path) else {
            continue;
        };
        let Some(label) = [title, alt, aria]
            .into_iter()
            .find_map(|v| text(v.as_deref()?))
        else {
            continue;
        };
        if seen.insert(id) {
            books.push(BookItem {
                key: format!("{}{href}", ORIGINS[0]),
                title: label.to_owned(),
                cover_url: image.as_deref().and_then(direct::home_href),
                author: None,
            });
        }
        if books.len() == 128 {
            break;
        }
    }
    if books.is_empty() && search.is_none() {
        return Err(Failure::Unavailable);
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

struct Drama {
    title: String,
    description: Option<String>,
    cover: Option<String>,
    genres: Vec<String>,
    episodes: Vec<Episode>,
}

struct Episode {
    key: String,
    number: u32,
    label: String,
    stream: Value,
}

fn decode(row: &Value) -> Option<Episode> {
    if !direct::public(row) {
        return None;
    }
    let id = field(&row["episodeId"]).filter(|s| direct::slug(s, 64))?;
    let n = row["number"].as_u64().filter(|n| *n < 999_999)? as u32 + 1;
    let stream = direct::stream(row["streamUrl"].as_str()?)?;
    let label = field(&row["title"])
        .map(str::to_owned)
        .unwrap_or_else(|| format!("Episode {n}"));
    Some(Episode {
        key: id.into(),
        number: n,
        label,
        stream,
    })
}

fn parse(body: &str) -> Result<Drama, Failure> {
    // Only a static JSON string is decoded. Do not evaluate page code.
    let decoded;
    let document = if body.contains(r#"\"video\""#) {
        let mut blocks = body
            .split("self.__next_f.push([1,")
            .skip(1)
            .filter(|s| s.contains(r#"\"video\""#));
        let block = blocks.next().ok_or(Failure::InvalidResponse)?;
        if blocks.next().is_some() {
            return Err(Failure::InvalidResponse);
        }
        decoded = Deserializer::from_str(block.trim_start())
            .into_iter::<String>()
            .next()
            .and_then(Result::ok)
            .ok_or(Failure::InvalidResponse)?;
        &decoded
    } else {
        body
    };
    // Restrict episodes to the same JSON object as the selected video.
    // The order of those fields is not stable across server renderers.
    let mut hits = document.match_indices(r#""video""#);
    let (at, _) = hits.next().ok_or(Failure::Unavailable)?;
    if hits.next().is_some() {
        return Err(Failure::InvalidResponse);
    }
    let first = document.find(r#""episodes""#).unwrap_or(at).min(at);
    let data = document[..first]
        .rmatch_indices('{')
        .take(12)
        .filter_map(|(start, _)| {
            Deserializer::from_str(&document[start..])
                .into_iter::<Value>()
                .next()?
                .ok()
        })
        .find(|v| {
            v["video"].is_object()
                && (v["episodes"].is_array() || v["video"]["episodes"].is_array())
        })
        .ok_or(Failure::InvalidResponse)?;
    let video = &data["video"];
    if !direct::public(&data) || !direct::public(video) {
        return Err(Failure::Permission);
    }
    let episodes = video.get("episodes").unwrap_or(&data["episodes"]);
    let rows = episodes
        .as_array()
        .filter(|v| v.len() <= 512)
        .ok_or(Failure::InvalidResponse)?;
    let mut ordered = BTreeMap::new();
    let mut keys = BTreeSet::new();
    // The publisher can repeat the episode in a directory and a locked
    // card. A conflicting access state must win regardless of row order.
    let denied: BTreeSet<_> = rows
        .iter()
        .filter(|row| !direct::public(row))
        .filter_map(|row| field(&row["episodeId"]))
        .collect();
    for row in rows {
        if field(&row["episodeId"]).is_some_and(|id| denied.contains(id)) {
            continue;
        }
        let Some(ep) = decode(row) else {
            continue;
        };
        if !keys.insert(ep.key.clone()) || ordered.insert(ep.number, ep).is_some() {
            return Err(Failure::InvalidResponse);
        }
    }
    Ok(Drama {
        title: field(&video["title"])
            .ok_or(Failure::InvalidResponse)?
            .to_owned(),
        description: video["description"]
            .as_str()
            .map(|d| d.chars().take(4096).collect()),
        cover: field(&video["posterUrl"]).and_then(direct::home_href),
        genres: video["genres"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(field)
            .take(24)
            .map(str::to_owned)
            .collect(),
        episodes: ordered.into_values().collect(),
    })
}

fn details(key: &str, _: &str) -> Result<BookDetails, Failure> {
    let item = parse(&get(key)?)?;
    Ok(BookDetails {
        key: key.into(),
        title: item.title,
        author: None,
        cover_url: item.cover,
        description: item.description,
        status: None,
        genres: item.genres,
    })
}

fn build(key: &str, episodes: &[Episode], cursor: Option<&str>) -> Result<Page, Failure> {
    let slug = identify(key)?;
    let start = match cursor {
        None => 0,
        Some(c) => episodes
            .iter()
            .position(|ep| ep.key == c)
            .map(|i| i + 1)
            .filter(|i| *i < episodes.len() && i % 128 == 0)
            .ok_or(Failure::Stale)?,
    };
    let end = (start + 128).min(episodes.len());
    let items = episodes[start..end]
        .iter()
        .map(|e| direct::Item {
            key: format!("episode-{}", e.key),
            label: e.label.clone(),
            number: e.number,
            season: 1,
            handle: format!("{slug}.{}", e.key),
        })
        .collect();
    direct::page(
        key,
        items,
        (end < episodes.len()).then(|| episodes[end - 1].key.clone()),
        ORIGINS[0],
    )
}

fn index(req: &Request, _: &str) -> Result<Page, Failure> {
    let body = get(&format!("{}/{}", ORIGINS[0], req.work_key))?;
    build(
        &req.work_key,
        &parse(&body)?.episodes,
        req.cursor.as_deref(),
    )
}

fn find<'a>(episodes: &'a [Episode], id: &str) -> Result<&'a Value, Failure> {
    episodes
        .iter()
        .find(|ep| ep.key == id)
        .map(|ep| &ep.stream)
        .ok_or(Failure::Stale)
}

fn resolve(req: &Request, handle: &str) -> Result<Page, Failure> {
    direct::selected(req, handle, "series", |s, links| {
        let (slug, id) = s.split_once('.').ok_or(Failure::InvalidResponse)?;
        if !direct::slug(slug, 120) || !direct::slug(id, 64) {
            return Err(Failure::InvalidResponse);
        }
        let show = parse(&get(&format!("{}/watch/{slug}", ORIGINS[0]))?)?;
        direct::emit(std::slice::from_ref(find(&show.episodes, id)?), &[], links)
    })
}
