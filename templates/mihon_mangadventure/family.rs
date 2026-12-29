// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi MangAdventure.kt, MangAdventureFilters.kt and MangAdventureAPI.kt.
use super::reader_helpers::cover;
use super::*;
use omnira_source_sdk::simple::encode_query_component as encode;
include!("../mihon_mangathemesia/controls.rs");
include!("../mihon_mangathemesia/input.rs");
use serde_json::Value;

pub const RELATED: Option<Related> = None;

pub fn direct() -> Option<LinkHandler> {
    Some(from_link)
}

pub fn filters() -> Vec<FilterDef> {
    let mut defs = vec![
        input("author", "Author"),
        input("artist", "Artist"),
        choice(
            "status",
            "Status",
            &["Any", "Completed", "Ongoing", "Hiatus", "Cancelled"],
        ),
        choice(
            "sort",
            "Sort",
            &[
                "Default",
                "title",
                "-title",
                "views",
                "-views",
                "latest_upload",
                "-latest_upload",
                "chapter_count",
                "-chapter_count",
            ],
        ),
    ];
    for category in CATEGORIES {
        defs.push(choice(category, category, &["Any", "Include", "Exclude"]));
    }
    defs
}

fn api(route: &str) -> Reply<Value> {
    // The upstream page-list operation explicitly requests view tracking.
    // There is no authorized reporting flow or documented alternative here.
    if route
        .split_once('?')
        .is_some_and(|(_, query)| query.split('&').any(|pair| pair == "track=true"))
    {
        return Err(DENIED.into());
    }
    serde_json::from_str(&get(&format!("{BASE}/api/v2/{route}"))?).map_err(|_| INVALID.into())
}

fn rows(data: &Value) -> Reply<&[Value]> {
    data["results"]
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| INVALID.into())
}

fn string(value: &Value) -> Reply<&str> {
    value
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| INVALID.into())
}

fn slug(value: &str) -> Reply<&str> {
    if value.is_empty()
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return Err(DENIED.into());
    }
    Ok(value)
}

fn series(key: &str) -> Reply<&str> {
    let route = path(key)?.trim_end_matches('/');
    slug(route.strip_prefix("reader/").unwrap_or(route))
}

fn names(value: &Value) -> Vec<String> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

fn item(row: &Value) -> Reply<BookItem> {
    let id = slug(string(&row["slug"])?)?;
    let author = names(&row["authors"]).join(", ");
    Ok(BookItem {
        key: format!("{BASE}/reader/{id}"),
        title: string(&row["title"])?.into(),
        cover_url: cover(BASE, row["cover"].as_str().map(str::to_owned)),
        author: (!author.is_empty()).then_some(author),
    })
}

pub fn browse(listing: &str, query: &str, n: u32, f: &[FilterValue]) -> Reply<BookPage> {
    let mut route = format!("series?page={n}");
    match listing {
        "popular" => route.push_str("&sort=-views"),
        "latest" => route.push_str("&sort=-latest_upload"),
        _ => {
            route.push_str(&format!("&title={}", encode(query)));
            for param in ["author", "artist", "status", "sort"] {
                let value = field(f, param);
                if !matches!(value, "" | "Default" | "Any") {
                    route.push_str(&format!("&{param}={}", encode(value)));
                }
            }
            let cats = CATEGORIES
                .iter()
                .filter_map(|name| match field(f, name) {
                    "Include" => Some(name.to_string()),
                    "Exclude" => Some(format!("-{name}")),
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join(",");
            if !cats.is_empty() {
                route.push_str(&format!("&categories={}", encode(&cats)));
            }
        }
    }
    let data = api(&route)?;
    Ok(BookPage {
        books: rows(&data)?.iter().map(item).collect::<Reply<_>>()?,
        has_next_page: !data["last"].as_bool().ok_or(INVALID)?,
    })
}

pub fn details(key: &str) -> Reply<BookDetails> {
    let data = api(&format!("series/{}", series(key)?))?;
    let book = item(&data)?;
    if series(&book.key)? != series(key)? {
        return Err(DENIED.into());
    }
    Ok(BookDetails {
        key: key.into(),
        title: book.title,
        author: book.author,
        cover_url: book.cover_url,
        genres: names(&data["categories"]),
        description: data["description"].as_str().map(str::to_owned),
        status: if data["licensed"] == true {
            Some("Licensed".into())
        } else {
            data["status"].as_str().map(str::to_owned)
        },
    })
}

pub fn chapters(key: &str) -> Reply<Vec<ChapterRow>> {
    let id = series(key)?;
    if details(key)?.status.as_deref() == Some("Licensed") {
        return Err(DENIED.into());
    }
    let data = api(&format!("series/{id}/chapters?date_format=timestamp"))?;
    rows(&data)?
        .iter()
        .rev()
        .map(|row| {
            let num = row["id"].as_u64().ok_or(INVALID)?;
            let mut title = string(&row["full_title"])?.to_owned();
            if row["final"] == true {
                title.push_str(" [END]");
            }
            let mut c = chapter(format!("{BASE}/api/v2/chapters/{num}/read"), title)?;
            c.number = row["number"]
                .as_f64()
                .map(|v| v as f32)
                .filter(|v| v.is_finite());
            c.volume = row["volume"]
                .as_u64()
                .and_then(|v| u32::try_from(v).ok())
                .filter(|n| *n > 0);
            let groups = row["groups"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|v| v.as_str())
                .map(str::trim)
                .filter(|g| !g.is_empty())
                .collect::<Vec<_>>()
                .join(", ");
            c.scanlator = (!groups.is_empty()).then_some(groups);
            c.date_upload = row["published"].as_str().and_then(|v| v.parse().ok());
            Ok(c)
        })
        .collect()
}

pub fn pages(key: &str) -> Reply<Vec<String>> {
    let id = path(key)?
        .strip_prefix("api/v2/chapters/")
        .and_then(|s| s.strip_suffix("/read"))
        .and_then(|s| s.parse::<u64>().ok())
        .ok_or(DENIED)?;
    let data = api(&format!("chapters/{id}/pages?track=true"))?;
    rows(&data)?
        .iter()
        .map(|row| absolute(key, string(&row["image"])?))
        .collect()
}

fn from_link(url: &str) -> Reply<BookDetails> {
    let series = slug(path(url)?.split('/').nth(1).ok_or(DENIED)?)?;
    details(&format!("{BASE}/reader/{series}"))
}
