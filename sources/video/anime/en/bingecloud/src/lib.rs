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

omnira_source_sdk::export_extended_source!(catalog::Video);

const LINKS: Option<catalog::Links> = Some(resolve);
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
    let data: Value = serde_json::from_str(&response).map_err(|_| Failure::InvalidResponse)?;
    if data
        .get("errors")
        .is_some_and(|v| v.as_array().is_none_or(|e| !e.is_empty()))
    {
        return Err(Failure::Unavailable);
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

fn media(id: &str) -> Result<(Value, BookItem), Failure> {
    let n = id.parse::<i32>().map_err(|_| Failure::InvalidResponse)?;
    let mut body = graphql(
        "query($id:Int!){Media(id:$id,type:ANIME,isAdult:false){id type isAdult title{english romaji native} coverImage{large} genres description(asHtml:false) format episodes status nextAiringEpisode{episode}}}",
        serde_json::json!({"id":n}),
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
    let (row, book) = media(id)?;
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
    let (row, book) = media(id)?;
    let count = released(&row)?;
    let name = field(&row["title"]["romaji"]).unwrap_or(&book.title);
    // AniList can publish a four-digit count. A range skips earlier pages
    // without materializing labels for episodes outside this 128-row window.
    let episodes = (0..count).map(|offset| {
        let n = offset + 1;
        let label = if row["format"] == "MOVIE" && count == 1 {
            book.title.clone()
        } else {
            format!("Episode {n}")
        };
        (n, label)
    });
    guide(req, id, name, 1, episodes)
}
