// SPDX-License-Identifier: Apache-2.0
// Keiyoushi src/en/fropi at 79b9d048. Only open chapters are indexed.
use super::reader_helpers::cover;
use super::*;
use omnira_source_sdk::simple::encode_query_component as encode;
use serde_json::Value;
use std::collections::BTreeSet;
include!("indexed_series.rs");

const PREFIX: &str = "series/";
pub const RELATED: Option<Related> = Some(related);
const SORT: &[(&str, &str)] = &[
    ("Default", ""),
    ("Newest", "latest"),
    ("Chapters", "chapters"),
    ("Last update", "updated"),
    ("Popularity", "popularity"),
    ("Rating", "rating"),
    ("Votes", "votes"),
    ("Likes", "likes"),
    ("Bookmarks", "bookmarks"),
    ("Views", "views"),
];
const TYPES: &[(&str, &str)] = &[
    ("All", ""),
    ("Manga", "manga"),
    ("Manhua", "manhua"),
    ("Manhwa", "manhwa"),
];
const STATUS: &[(&str, &str)] = &[
    ("All", ""),
    ("Ongoing", "ongoing"),
    ("Completed", "completed"),
    ("Hiatus", "hiatus"),
    ("Cancelled", "cancelled"),
];
const ORDER: &[(&str, &str)] = &[("Descending", ""), ("Ascending", "asc")];

pub fn filters() -> Vec<FilterDef> {
    vec![
        options("sort", "Sort by", SORT),
        options("order", "Direction", ORDER),
        options("type", "Type", TYPES),
        options("status", "Status", STATUS),
    ]
}

fn fetch(route: &str) -> Reply<Value> {
    let mut req = HostHttpRequest::get(format!("{}/v1/{route}", ORIGINS[1]));
    req.allow_redirects = false;
    req.use_cookies = false;
    let response = response_from(http::request(&req)?, ORIGINS[1])?;
    serde_json::from_str(&response).map_err(|_| INVALID.into())
}

fn field<'a>(row: &'a Value, name: &str) -> Option<&'a str> {
    row[name].as_str().map(str::trim).filter(|s| !s.is_empty())
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

fn book(row: &Value) -> Reply<BookItem> {
    let slug = segment(field(row, "slug").ok_or(INVALID)?)?;
    let author = strings(&row["authors"]).join(", ");
    Ok(BookItem {
        key: format!("{SITE}/series/{slug}"),
        title: field(row, "title").ok_or(INVALID)?.into(),
        author: (!author.is_empty()).then_some(author),
        cover_url: cover(SITE, field(&row["cover"], "url").map(String::from)),
    })
}

fn related(key: &str) -> Reply<Vec<BookItem>> {
    let result = fetch(&format!("series/{}/similar", slug(key)?))?;
    result["items"]
        .as_array()
        .ok_or(INVALID)?
        .iter()
        .map(|v| book(&v["series"]))
        .collect()
}

// Cursors are scoped to the request and its filters. Rebuild the chain from
// page one for random access without storing opaque values in library keys.
fn collect(route: &str, wanted: Option<u32>) -> Reply<(Vec<Value>, bool)> {
    if wanted.is_some_and(|n| !(1..=8).contains(&n)) {
        return Err(LIMIT.into());
    }
    let mut seen = BTreeSet::new();
    let mut next = route.to_string();
    let mut rows = vec![];
    for n in 1..=8 {
        let mut result = fetch(&next)?;
        let items = result["items"].as_array_mut().ok_or(INVALID)?;
        if items.len() > 50 {
            return Err(LIMIT.into());
        }
        if wanted.is_none() || wanted == Some(n) {
            rows.append(items);
        }
        let cursor = field(&result, "nextCursor");
        if let Some(token) = cursor {
            if token.len() > 1024 || !seen.insert(token.to_string()) {
                return Err(INVALID.into());
            }
            next = format!("{route}&cursor={}", encode(token));
        }
        if cursor.is_none() || wanted == Some(n) {
            return Ok((rows, cursor.is_some()));
        }
    }
    Err(LIMIT.into())
}

pub fn browse(listing: &str, q: &str, n: u32, filters: &[FilterValue]) -> Reply<BookPage> {
    let mut route = if listing == "latest" {
        "updates?limit=50"
    } else {
        "series?limit=50"
    }
    .to_string();
    if listing != "latest" {
        if !q.is_empty() {
            route.push_str(&format!("&q={}", encode(q)));
        }
        for (id, param, choices) in [
            ("sort", "sort", SORT),
            ("order", "dir", ORDER),
            ("type", "type", TYPES),
            ("status", "status", STATUS),
        ] {
            let mut v = selection(filters, id, choices)?;
            if id == "sort" && v.is_empty() && listing == "popular" {
                v = "popularity";
            }
            if !v.is_empty() {
                route.push_str(&format!("&{param}={v}"));
            }
        }
    }
    let (items, has_next_page) = collect(&route, Some(n))?;
    let books = items
        .iter()
        .map(|row| {
            book(if listing == "latest" {
                &row["series"]
            } else {
                row
            })
        })
        .collect::<Reply<_>>()?;
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(key: &str) -> Reply<BookDetails> {
    let row = fetch(&format!("series/{}", slug(key)?))?;
    let card = book(&row)?;
    if card.key != key {
        return Err(DENIED.into());
    }
    let mut genres = strings(&row["genres"]);
    for tag in strings(&row["tags"]) {
        if !genres.contains(&tag) {
            genres.push(tag);
        }
    }
    let status = field(&row, "status").and_then(|s| {
        STATUS
            .iter()
            .skip(1)
            .find(|(_, k)| k.eq_ignore_ascii_case(s))
            .map(|(label, _)| label.to_string())
    });
    Ok(BookDetails {
        key: card.key,
        title: card.title,
        cover_url: card.cover_url,
        author: card.author,
        genres,
        status,
        description: field(&row, "description").map(String::from),
    })
}

pub fn chapters(key: &str) -> Reply<Vec<ChapterRow>> {
    let parent = slug(key)?;
    let (items, _) = collect(&format!("series/{parent}/chapters?limit=50"), None)?;
    let mut rows = vec![];
    let mut seen = BTreeSet::new();
    for item in items {
        let id = segment(field(&item, "id").ok_or(INVALID)?)?;
        if !seen.insert(id.to_owned()) || item["access"]["locked"].as_bool() != Some(false) {
            continue;
        }
        let n = item["number"]
            .as_f64()
            .filter(|n| n.is_finite() && n.abs() <= f32::MAX as f64)
            .ok_or(INVALID)?;
        let mut title = format!("Chapter {n}");
        if let Some(season) = item["season"].as_u64() {
            title = format!("Season {season} {title}");
        }
        if let Some(extra) = field(&item, "title") {
            title.push_str(&format!(": {extra}"));
        }
        let mut row = chapter(format!("{key}/chapter/{id}"), title)?;
        row.number = Some(n as f32);
        row.scanlator = field(&item, "translator").map(String::from);
        row.date_upload = field(&item, "publishedAt").and_then(|d| utilities::date(d).ok());
        row.reader = Some(IndexedReader {
            id: format!("series/{parent}/chapters/{id}"),
            pages: images,
        });
        rows.push(row);
    }
    rows.reverse();
    Ok(rows)
}

fn images(_: &str, route: &str) -> Reply<Vec<String>> {
    let data = fetch(route)?;
    if data.get("access").is_some() && data["access"]["locked"].as_bool() != Some(false) {
        return Err("source.subscription".into());
    }
    data["pages"]
        .as_array()
        .ok_or(INVALID)?
        .iter()
        .map(|page| absolute(SITE, field(page, "url").ok_or(INVALID)?))
        .collect()
}
