// SPDX-License-Identifier: GPL-3.0-or-later
//! See NOTICE for the upstream mapping and authorization limits.
mod anime;
mod catalog;
use omnira_cloud_video::renditions;
#[cfg(test)]
mod tests;

use anime::{cover, guide, kind, resolve, title};
use catalog::field;
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    protocol::*,
};
use serde_json::Value;

omnira_source_sdk::export_extended_source!(catalog::Video<4>);

const LINKS: Option<catalog::Links> = Some(resolve);
const ANIZONE_KEYS: &[&str] = &[
    "anizone",
    "anizone-english",
    "anizone-native",
    "anizone-part2",
];
const ID: &str = "org.omnira.en.bingecloud";
const NAME: &str = "BingeCloud (AniList)";
const LANG: &str = "en";
const NSFW: bool = false;
const ORIGINS: &[&str] = &["https://anilist.co", "https://graphql.anilist.co"];
const DESCRIPTION: &str = "Browse and search anime on AniList. Select AniZone separately for eligible episodes. No accounts, downloads or automatic playback.";

const SECTIONS: &[(&str, &str)] = &[
    ("popular", "Popular anime"),
    ("trending", "Trending anime"),
    ("airing", "Now airing"),
    ("movies", "Anime films"),
];

fn identify(path: &str) -> Result<&str, Failure> {
    path.strip_prefix("anime/")
        .filter(|id| {
            id.parse::<i32>()
                .is_ok_and(|n| n > 0 && n.to_string() == *id)
        })
        .ok_or(Failure::InvalidResponse)
}

// Queries are fixed read-only operations. User input is always a variable.
fn graphql(query: &str, variables: Value) -> Result<Value, Failure> {
    let body = serde_json::json!({"query":query,"variables":variables});
    let mut req = HostHttpRequest::post(format!("{}/", ORIGINS[1]), body.to_string());
    req.headers
        .insert("Content-Type".into(), "application/json".into());
    req.headers
        .insert("Accept".into(), "application/json".into());
    let response = catalog::request(req)?;
    let mut data: Value = serde_json::from_str(&response).map_err(|_| Failure::InvalidResponse)?;
    if let Some(errors) = data.get("errors") {
        let errors = errors.as_array().ok_or(Failure::Unavailable)?;
        if !errors.is_empty() {
            // Losing optional relations should not lose the current work.
            // Never join an incomplete relation list or accept an error
            // affecting the work's own identity or release status.
            if body["variables"]["index"] != true
                || !errors
                    .iter()
                    .all(|e| e["path"][0] == "Media" && e["path"][1] == "relations")
            {
                return Err(Failure::Unavailable);
            }
            let media = data
                .pointer_mut("/data/Media")
                .and_then(Value::as_object_mut)
                .ok_or(Failure::Unavailable)?;
            media.remove("relations");
        }
    }
    Ok(data)
}

fn entry(id: &str, row: &Value) -> Result<BookItem, Failure> {
    let key = format!("anime/{id}");
    identify(&key)?;
    if row["type"] != "ANIME"
        || row["isAdult"] != false
        || row["id"].as_i64().is_none_or(|n| n.to_string() != id)
    {
        return Err(Failure::Stale);
    }
    Ok(BookItem {
        key: format!("{}/{key}", ORIGINS[0]),
        title: title(&row["title"])
            .ok_or(Failure::InvalidResponse)?
            .to_owned(),
        cover_url: field(&row["coverImage"]["large"]).and_then(cover),
        author: None,
    })
}

fn list(section: &str, search: Option<&str>, page: u32) -> Result<BookPage, Failure> {
    let filter = match (search, section) {
        (Some(_), _) => "search:$search,sort:SEARCH_MATCH",
        (None, "popular") => "sort:POPULARITY_DESC",
        (None, "trending") => "sort:TRENDING_DESC",
        (None, "airing") => "status:RELEASING,sort:POPULARITY_DESC",
        (None, "movies") => "format:MOVIE,sort:POPULARITY_DESC",
        _ => return Err(Failure::Unsupported),
    };
    let mut vars = serde_json::json!({"page":page});
    let param = if let Some(search) = search {
        vars["search"] = Value::String(search.to_owned());
        ",$search:String!"
    } else {
        ""
    };
    let query = format!(
        "query($page:Int!{param}){{Page(page:$page,perPage:10){{pageInfo{{currentPage hasNextPage}} media(type:ANIME,isAdult:false,{filter}){{id type isAdult title{{english romaji native}} coverImage{{large}}}}}}}}"
    );
    let data = graphql(&query, vars)?;
    catalog_page(&data["data"]["Page"], page)
}

fn catalog_page(data: &Value, page: u32) -> Result<BookPage, Failure> {
    let info = &data["pageInfo"];
    if info["currentPage"] != page {
        return Err(Failure::Stale);
    }
    let rows = data["media"]
        .as_array()
        .filter(|r| r.len() <= 10)
        .ok_or(Failure::InvalidResponse)?;
    let mut seen = std::collections::BTreeSet::new();
    let books: Vec<_> = rows
        .iter()
        .filter_map(|r| {
            let id = r["id"].as_i64()?;
            let book = entry(&id.to_string(), r).ok()?;
            seen.insert(id).then_some(book)
        })
        .collect();
    if books.is_empty() && !rows.is_empty() {
        return Err(Failure::Unavailable);
    }
    let more = info["hasNextPage"]
        .as_bool()
        .ok_or(Failure::InvalidResponse)?;
    Ok(BookPage {
        books,
        has_next_page: more && !rows.is_empty() && page < 500,
    })
}

fn media(id: &str, index: bool) -> Result<(Value, BookItem), Failure> {
    let n = id.parse::<i32>().map_err(|_| Failure::InvalidResponse)?;
    let mut body = graphql(
        "query($id:Int!,$index:Boolean!){Media(id:$id,type:ANIME,isAdult:false){id type isAdult title{english romaji native} coverImage{large} genres description(asHtml:false) format episodes status nextAiringEpisode{episode} relations @include(if:$index){edges{relationType node{id type isAdult title{english romaji native} format episodes status nextAiringEpisode{episode}}}}}}",
        serde_json::json!({"id":n,"index":index}),
    )?;
    let row = body
        .get_mut("data")
        .and_then(|v| v.get_mut("Media"))
        .ok_or(Failure::InvalidResponse)?
        .take();
    if row.is_null() {
        return Err(Failure::Removed);
    }
    let book = entry(id, &row)?;
    Ok((row, book))
}

fn details(_: &str, id: &str) -> Result<BookDetails, Failure> {
    let (row, book) = media(id, false)?;
    Ok(BookDetails {
        key: book.key,
        title: book.title,
        cover_url: book.cover_url,
        author: None,
        description: row["description"]
            .as_str()
            .map(|s| s.chars().take(4096).collect()),
        status: field(&row["status"]).map(str::to_owned),
        genres: row["genres"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(field)
            .take(24)
            .map(str::to_owned)
            .collect(),
    })
}

fn released(row: &Value) -> Result<u32, Failure> {
    let total = row["episodes"].as_u64();
    let count = match field(&row["status"]) {
        Some("FINISHED") => total,
        Some("RELEASING") => row["nextAiringEpisode"]["episode"]
            .as_u64()
            .and_then(|n| n.checked_sub(1))
            .filter(|n| total.is_none_or(|t| *n <= t)),
        _ => None,
    }
    .filter(|n| *n > 0)
    .ok_or(Failure::Unavailable)?;
    if count > 999_999 {
        return Err(Failure::InvalidResponse);
    }
    Ok(count as u32)
}

fn index(req: &Request, id: &str) -> Result<Page, Failure> {
    let (row, book) = media(id, true)?;
    published(req, id, &row, &book.title)
}

// BingeCloudProvider.loadFromAniList joins a single same-title Part 2.
// Only trust the reviewed work's direct relation, never a fuzzy search hit.
fn sequel<'a>(row: &'a Value, title: &str, after: u32) -> Option<anime::Sequel<'a>> {
    if row["status"] != "FINISHED"
        || !matches!(field(&row["format"]), Some("TV" | "TV_SHORT" | "ONA"))
    {
        return None;
    }
    let base = title.to_lowercase();
    if base.split_whitespace().any(|word| word == "part") {
        return None;
    }
    let edges = row["relations"]["edges"]
        .as_array()
        .filter(|edges| edges.len() <= 64)?;
    let mut matched = None;
    for edge in edges {
        let node = &edge["node"];
        if edge["relationType"] != "SEQUEL"
            || node["format"] != row["format"]
            || node["type"] != "ANIME"
            || node["isAdult"] != false
            || node["id"] == row["id"]
        {
            continue;
        }
        let Some(id) = node["id"]
            .as_u64()
            .filter(|n| (1..=i32::MAX as u64).contains(n))
        else {
            continue;
        };
        let Some(name) = anime::title(&node["title"]).filter(|s| anime::provider_title(s)) else {
            continue;
        };
        let lower = name.to_lowercase();
        if lower
            .strip_suffix(" part 2")
            .map(|s| s.trim_end_matches([' ', ':', '-', '–', '—']))
            != Some(base.as_str())
        {
            continue;
        }
        if matched.is_some() {
            return None;
        }
        let aired = released(node).ok()?;
        if after + aired > 999_999 {
            return None;
        }
        matched = Some(anime::Sequel {
            id: id.to_string(),
            title: name,
            after,
            aired,
        });
    }
    matched
}

fn published(req: &Request, id: &str, row: &Value, title: &str) -> Result<Page, Failure> {
    if row["format"] == "MOVIE" {
        if row["status"] != "FINISHED" || (!row["episodes"].is_null() && row["episodes"] != 1) {
            return Err(Failure::Unavailable);
        }
        return anime::film(req, title);
    }
    let name = field(&row["title"]["romaji"])
        .filter(|s| anime::provider_title(s))
        .unwrap_or(title);
    let base = released(row)?;
    let split = sequel(row, title, base);
    let count = base + split.as_ref().map_or(0, |s| s.aired);
    // AniList can publish a four-digit count. A range skips earlier pages
    // without materializing labels for episodes outside this 128-row window.
    let episodes = (0..count).map(|offset| {
        let n = offset + 1;
        (n, format!("Episode {n}"))
    });
    let mut page = guide(
        req,
        id,
        name,
        1,
        episodes,
        Some(&row["title"]),
        split.as_ref(),
    )?;
    page.work.title = title.to_owned();
    Ok(page)
}
