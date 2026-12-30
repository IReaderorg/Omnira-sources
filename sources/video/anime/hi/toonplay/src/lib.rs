// SPDX-License-Identifier: GPL-3.0-or-later
//! Public metadata and user-selected direct links only. See NOTICE.
#[path = "../../../../anime/en/bingecloud/src/catalog.rs"]
mod catalog;
#[path = "../../../../series/en/watchdrama/src/direct.rs"]
mod direct;
use omnira_cloud_video::renditions;

#[path = "../../../../series/bn/dflixseries/src/regional.rs"]
mod regional;
omnira_source_sdk::export_extended_source!(regional::Video<5>);

const LINKS: Option<catalog::Links> = Some(resolve);
const ID: &str = "org.omnira.hi.toonplay";
const PROVIDER: &str = "toonplay";
const NAME: &str = "ToonPlay";
const LANG: &str = "hi";
const NSFW: bool = false;
const ORIGINS: &[&str] = &["https://toonplay.in", "https://animesalt.streamindia.co.in"];
const DESCRIPTION: &str = "Browse the public ToonPlay anime catalog and choose an episode. Only direct, unprotected media from the selected server is supported.";

#[cfg(test)]
mod tests;

use catalog::{field, get};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    protocol::*,
    simple::encode_query_component,
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

const SECTIONS: &[(&str, &str)] = &[
    ("trending", "Trending Now"),
    ("latest_releases", "Latest Episodes & Releases"),
    ("global_latest_releases", "Global Latest Releases"),
    ("popular_series", "Most Popular TV Series"),
    ("popular_movies", "Anime Movies"),
    ("hero", "Featured"),
];

fn kind(_: &str) -> &'static str {
    "anime"
}

fn identify(path: &str) -> Result<&str, Failure> {
    path.strip_prefix("watch/")
        .filter(|s| direct::slug(s, 96))
        .ok_or(Failure::InvalidResponse)
}

fn api(path: &str) -> Result<Value, Failure> {
    let doc = get(&format!("{}/api/{path}", ORIGINS[1]))?;
    let data: Value = serde_json::from_str(&doc).map_err(|_| Failure::InvalidResponse)?;
    if !direct::public(&data)
        || data["success"] == false
        || data
            .get("error")
            .is_some_and(|v| !v.is_null() && v != false)
    {
        return Err(Failure::Unavailable);
    }
    Ok(data)
}

fn poster(row: &Value) -> Option<String> {
    ["image", "poster_image", "image_url", "backdrop"]
        .into_iter()
        .find_map(|k| {
            let raw = field(&row[k])?;
            // Preserve already valid primary-site paths, including encoded filenames.
            direct::home_href(raw).or_else(|| regional::artwork(raw))
        })
}

// optString in the publisher's API accepts integer IDs too. Preserve string
// spelling (including leading zeros) and never coerce floats or booleans.
fn title_id(value: &Value) -> Option<String> {
    if let Some(id) = value.as_u64() {
        return Some(id.to_string());
    }
    field(value)
        .filter(|id| direct::slug(id, 96))
        .map(str::to_owned)
}

fn cards(data: &Value, section: Option<&str>) -> Result<BookPage, Failure> {
    let records = if let Some(key) = section {
        data["data"][key].as_array()
    } else {
        [
            &data["results"],
            &data["data"],
            &data["data"]["results"],
            &data["data"]["anime"],
        ]
        .into_iter()
        .find_map(Value::as_array)
    }
    .filter(|v| v.len() <= 512)
    .ok_or(Failure::InvalidResponse)?;
    let mut seen = BTreeSet::new();
    let books: Vec<_> = records
        .iter()
        .filter_map(|row| {
            let id = title_id(&row["id"])?;
            let title = field(&row["title"])?;
            if !direct::public(row) || !seen.insert(id.clone()) {
                return None;
            }
            Some(BookItem {
                key: format!("{}/watch/{id}", ORIGINS[0]),
                title: title.into(),
                author: None,
                cover_url: poster(row),
            })
        })
        .take(128)
        .collect();
    if !records.is_empty() && books.is_empty() {
        return Err(Failure::Unavailable);
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

fn list(section: &str, search: Option<&str>, page: u32) -> Result<BookPage, Failure> {
    if page != 1 {
        return Err(Failure::Unsupported);
    }
    if let Some(s) = search {
        return cards(
            &api(&format!("search?q={}", encode_query_component(s)))?,
            None,
        );
    }
    cards(&api("home")?, Some(section))
}

fn check(row: &Value, id: &str) -> Result<(), Failure> {
    if row
        .get("id")
        .is_some_and(|v| title_id(v).as_deref() != Some(id))
    {
        return Err(Failure::Stale);
    }
    if !direct::public(row) {
        return Err(Failure::Permission);
    }
    Ok(())
}

fn info(id: &str) -> Result<Value, Failure> {
    let mut data = api(&format!("info?id={id}"))?;
    let key = if data["anime"].is_object() {
        "anime"
    } else {
        "data"
    };
    let row = data
        .get_mut(key)
        .filter(|v| v.is_object())
        .ok_or(Failure::Removed)?
        .take();
    check(&row, id)?;
    Ok(row)
}

fn details(key: &str, id: &str) -> Result<BookDetails, Failure> {
    let row = info(id)?;
    Ok(BookDetails {
        key: key.into(),
        title: field(&row["title"]).ok_or(Failure::InvalidResponse)?.into(),
        cover_url: poster(&row),
        author: None,
        genres: row["genres"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(field)
            .take(24)
            .map(str::to_owned)
            .collect(),
        description: row["overview"]
            .as_str()
            .map(|s| s.chars().take(4096).collect()),
        status: None,
    })
}

fn coordinate(value: &Value) -> Option<u32> {
    value
        .as_u64()
        .or_else(|| field(value)?.parse().ok())
        .filter(|n| (1..=999_999).contains(n))
        .map(|n| n as u32)
}

// Only the provider's explicit episode reference can enter its public
// resolver request. In particular no user-supplied URL is forwarded.
fn target(raw: &str) -> Option<&str> {
    let path = raw
        .strip_prefix("https://animesalt.cx/")
        .or_else(|| raw.strip_prefix('/'))
        .unwrap_or(raw);
    let slug = path.strip_prefix("episode/")?;
    let slug = slug.strip_suffix('/').unwrap_or(slug);
    direct::slug(slug, 96).then_some(slug)
}

struct Episode {
    key: String,
    title: String,
    season: u32,
    number: u32,
    movie: bool,
}

fn rows(row: &Value, id: &str) -> Result<Vec<Episode>, Failure> {
    check(row, id)?;
    let mut all = BTreeMap::new();
    let mut keys = BTreeSet::new();
    if let Some(list) = row["seasonsList"].as_array() {
        if list.len() > 128 {
            return Err(Failure::InvalidResponse);
        }
        for group in list {
            if !direct::public(group) {
                continue;
            }
            let Some(s) = coordinate(&group["season"]) else {
                continue;
            };
            for ep in group["episodes"].as_array().into_iter().flatten() {
                if !direct::public(ep) {
                    continue;
                }
                let Some(n) = coordinate(&ep["number"]) else {
                    continue;
                };
                let Some(key) = field(&ep["id"]).and_then(target) else {
                    continue;
                };
                let title = field(&ep["title"])
                    .map(str::to_owned)
                    .unwrap_or_else(|| format!("Episode {n}"));
                let episode = Episode {
                    key: key.into(),
                    title,
                    season: s,
                    number: n,
                    movie: false,
                };
                if all.len() >= 512 || !keys.insert(key) || all.insert((s, n), episode).is_some() {
                    return Err(Failure::InvalidResponse);
                }
            }
        }
    }
    if all.is_empty()
        && row["seasonsList"].as_array().is_none_or(Vec::is_empty)
        && let Some(slug) = id
            .strip_prefix("movies-")
            .or_else(|| id.strip_prefix("movie-"))
        && direct::slug(slug, 96)
        && field(&row["type"]).is_none_or(|s| s.to_ascii_lowercase().contains("movie"))
    {
        all.insert(
            (1, 1),
            Episode {
                key: slug.into(),
                title: field(&row["title"]).ok_or(Failure::InvalidResponse)?.into(),
                season: 1,
                number: 1,
                movie: true,
            },
        );
    }
    if all.is_empty() {
        return Err(Failure::Unavailable);
    }
    Ok(all.into_values().collect())
}

fn index(req: &Request, id: &str) -> Result<Page, Failure> {
    let entries = rows(&info(id)?, id)?;
    let start = match &req.cursor {
        None => 0,
        Some(c) => entries
            .iter()
            .position(|e| e.key == *c)
            .map(|n| n + 1)
            .filter(|n| n % 128 == 0 && *n < entries.len())
            .ok_or(Failure::Stale)?,
    };
    let end = (start + 128).min(entries.len());
    let items = entries[start..end]
        .iter()
        .map(|ep| direct::Item {
            key: format!("entry-{}", ep.key),
            label: ep.title.clone(),
            season: ep.season,
            number: ep.number,
            handle: format!("{id}.{}", ep.key),
        })
        .collect();
    let cursor = (end < entries.len()).then(|| entries[end - 1].key.clone());
    direct::page(&req.work_key, items, cursor, ORIGINS[1])
}

fn same_part(row: &Value, episode: &Episode) -> bool {
    let (identity, scope) = if episode.movie {
        ("movieId", "movies")
    } else {
        ("episodeId", "episode")
    };
    row.get(identity).is_none_or(|v| {
        field(v).is_some_and(|s| {
            s == episode.key
                || s == format!("{scope}/{}", episode.key)
                || s == format!("https://animesalt.cx/{scope}/{}/", episode.key)
        })
    }) && row
        .get("seasonNumber")
        .is_none_or(|v| coordinate(v) == Some(episode.season))
        && row
            .get("episodeNumber")
            .is_none_or(|v| coordinate(v) == Some(episode.number))
}

fn directs(reply: &Value, episode: &Episode) -> Result<Vec<Value>, Failure> {
    let data = &reply["data"];
    if !direct::public(data) {
        return Err(Failure::Permission);
    }
    if !same_part(reply, episode) || !same_part(data, episode) {
        return Err(Failure::Stale);
    }
    if data["watchServers"]
        .as_array()
        .is_some_and(|rows| rows.len() > 64)
    {
        return Err(Failure::InvalidResponse);
    }
    let named = data["watchServers"]
        .as_array()
        .into_iter()
        .flatten()
        .take(64);
    let mut denied = BTreeSet::new();
    let mut options = Vec::new();
    for player in named {
        let Some(raw) = player["url"].as_str() else {
            continue;
        };
        if !direct::public(player) || !same_part(player, episode) {
            denied.insert(raw);
            continue;
        }
        options.push((raw, Some(player)));
    }
    options.extend(
        data["videoPlayerUrls"]
            .as_array()
            .into_iter()
            .flatten()
            .take(64)
            .filter_map(Value::as_str)
            .map(|url| (url, None)),
    );
    options.extend(data["videoPlayerUrl"].as_str().map(|url| (url, None)));
    let mut seen = BTreeSet::new();
    let mut streams = Vec::new();
    for (raw, server) in options {
        if denied.contains(raw)
            || !seen.insert(raw)
            || !raw.starts_with("https://")
            || raw.contains("data=")
        {
            continue;
        }
        let Some(origin) = renditions::candidate(raw) else {
            continue;
        };
        let mut stream = match server {
            Some(row) => {
                // Preserve the publisher's media hints and rejection flags.
                // Never identify a server by its response position.
                let mut stream = row.clone();
                if stream["server"].is_null() {
                    stream["server"] = row["name"].clone();
                }
                if stream["seekable"].is_null() {
                    stream["seekable"] = true.into();
                }
                if stream["quality"].is_null()
                    && let Some(file) = direct::stream(raw)
                {
                    stream["quality"] = file["quality"].clone();
                }
                stream
            }
            None => match direct::stream(raw) {
                Some(file) => file,
                None => continue,
            },
        };
        if let Some(cues) = stream["subtitles"].as_array_mut() {
            cues.truncate(32);
            cues.retain(|cue| direct::public(cue) && same_part(cue, episode));
        }
        if renditions::offered(std::slice::from_ref(&stream), &[origin]) {
            streams.push(stream);
        }
    }
    if streams.is_empty() {
        return Err(Failure::Unavailable);
    }
    Ok(streams)
}

fn resolve(req: &Request, handle: &str) -> Result<Page, Failure> {
    direct::selected(req, handle, "anime", |suffix, links| {
        let (id, key) = suffix.split_once('.').ok_or(Failure::InvalidResponse)?;
        if !direct::slug(id, 96) || !direct::slug(key, 96) {
            return Err(Failure::InvalidResponse);
        }
        let episode = rows(&info(id)?, id)?
            .into_iter()
            .find(|e| e.key == key)
            .ok_or(Failure::Stale)?;
        let scope = if episode.movie { "movies" } else { "episode" };
        let target = format!("https://animesalt.cx/{scope}/{key}/");
        let response = api(&format!("extract?url={}", encode_query_component(&target)))?;
        let streams = directs(&response, &episode)?;
        let captions: Vec<_> = response["data"]["subtitles"]
            .as_array()
            .into_iter()
            .flatten()
            .take(64)
            .filter(|cue| direct::public(cue) && same_part(cue, &episode))
            .cloned()
            .collect();
        direct::emit(&streams, &captions, links)
    })
}
