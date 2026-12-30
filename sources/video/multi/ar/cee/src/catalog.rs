// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared wire format, distinct catalogs. No content or grants cross origins.
use crate::{BASE, KEY, NAME, SHABAKATY};
use europe_video::{Fail, Result, decode, get, https, text};
use omnira_cloud_video::renditions;
use omnira_regional_video::Site;
use omnira_source_sdk::{
    content::{Page, Request},
    protocol::{BookDetails, BookItem, BookPage},
    simple::encode_query_component,
};
use serde_json::Value;
use std::{cmp::Reverse, collections::BTreeSet};

#[path = "selection.rs"]
mod selection;

pub struct Catalog;

fn fetch(route: &str) -> Result<Value> {
    decode(&get(&format!("{BASE}/api/android/{route}"))?)
}

fn rows(v: &Value, limit: usize) -> Result<&[Value]> {
    v.as_array()
        .filter(|a| a.len() <= limit)
        .map(Vec::as_slice)
        .ok_or(Fail::InvalidResponse)
}

fn decimal(s: &str) -> Option<u32> {
    let n = s.parse::<u32>().ok()?;
    (n > 0 && n.to_string() == s).then_some(n)
}

fn number(v: &Value) -> Option<u32> {
    if let Some(s) = v.as_str() {
        return decimal(s);
    }
    u32::try_from(v.as_u64()?).ok().filter(|&n| n > 0)
}

fn identity(key: &str) -> Result<(&'static str, u32)> {
    let (kind, id) = key.split_once('/').ok_or(Fail::Permission)?;
    let kind = match kind {
        "movie" => "movie",
        "series" => "series",
        _ => return Err(Fail::Permission),
    };
    Ok((kind, decimal(id).ok_or(Fail::Permission)?))
}
fn kind(row: &Value) -> Option<&'static str> {
    match number(&row["kind"])? {
        1 => Some("movie"),
        2 => Some("series"),
        _ => None,
    }
}

// Recognize access flags before translating field names. An empty search
// may use the older year window. A challenge or denial may never do so.
fn visible(v: &Value) -> bool {
    v.as_object().is_some_and(|map| {
        renditions::direct(v)
            && map
                .iter()
                .all(|(k, val)| match k.to_ascii_lowercase().as_str() {
                    "locked" | "private" | "premium" | "subscription" | "paid" | "restricted"
                    | "adult" | "isadult" | "geoblocked" | "blocked" | "requireslogin"
                    | "error" | "auth" | "token" | "password" | "verification" | "captcha" => {
                        val.is_null() || val == false || val == 0 || val == "0"
                    }
                    "available" | "isavailable" | "playable" | "canplay" => {
                        val == true || val == 1 || val == "1"
                    }
                    _ => true,
                })
    })
}

fn checked_info(id: u32) -> Result<Value> {
    let v = fetch(&format!("allVideoInfo/id/{id}"))?;
    if !visible(&v) {
        return Err(Fail::Permission);
    }
    if number(&v["nb"]) != Some(id) {
        return Err(Fail::Stale);
    }
    Ok(v)
}

fn work_info(category: &str, id: u32) -> Result<Value> {
    let v = checked_info(id)?;
    if kind(&v) != Some(category) {
        return Err(Fail::Stale);
    }
    Ok(v)
}

fn field<'a>(row: &'a Value, k: &str) -> Option<&'a str> {
    text(row[k].as_str()?, 512).filter(|s| *s != "null")
}
fn title(row: &Value) -> Option<&str> {
    let fields = if SHABAKATY {
        ["ar_title", "en_title"]
    } else {
        ["en_title", "ar_title"]
    };
    fields.into_iter().find_map(|k| field(row, k))
}
fn cover(row: &Value) -> Option<String> {
    ["imgObjUrl", "img"].into_iter().find_map(|k| {
        let src = row[k].as_str()?.trim();
        if src.is_empty() || src == "null" || src.contains('?') {
            return None;
        }
        let url = if src.starts_with("//") {
            format!("https:{src}")
        } else if src.starts_with("https://") {
            src.to_owned()
        } else {
            let path = src
                .strip_prefix('/')
                .or_else(|| src.strip_prefix("./"))
                .unwrap_or(src);
            if path.contains([':', '@']) || path.starts_with('/') {
                return None;
            }
            format!("{BASE}/{path}")
        };
        https(&url)?.strip_prefix(BASE)?.strip_prefix('/')?;
        Some(url)
    })
}
fn item(v: &Value, category: Option<&str>) -> Option<BookItem> {
    let id = number(&v["nb"])?;
    let k = kind(v)?;
    if !visible(v) || category.is_some_and(|c| c != k) {
        return None;
    }
    Some(BookItem {
        key: format!("{BASE}/{k}/{id}"),
        title: title(v)?.into(),
        author: None,
        cover_url: cover(v),
    })
}

fn page(mut books: Vec<BookItem>, has_next_page: bool) -> BookPage {
    let mut ids = BTreeSet::new();
    books.retain(|v| ids.insert(v.key.clone()));
    BookPage {
        books,
        has_next_page,
    }
}

fn score(v: &Value, query: &str) -> usize {
    ["ar_title", "en_title"]
        .iter()
        .filter_map(|k| field(v, k))
        .map(|t| {
            let title = t.to_lowercase();
            if title == query {
                100
            } else if title.starts_with(query) {
                80
            } else if title.contains(query) {
                60
            } else {
                40 + query
                    .split_whitespace()
                    .filter(|w| title.contains(*w))
                    .count()
            }
        })
        .max()
        .unwrap_or_default()
}

fn search(term: &str, n: u32, year: u32) -> Result<BookPage> {
    let q = encode_query_component(term).replace("%20", "+");
    let limit = if SHABAKATY { 12 } else { 30 };
    let lookup = |target: &str| {
        fetch(&format!(
            "AdvancedSearch?level=0&videoTitle={q}&staffTitle={q}&year=1900,{year}&page={n}&type={target}&itemsPerPage={limit}"
        ))
    };
    let movies = lookup("movies")?;
    let movies = rows(&movies, 128)?;
    let series = lookup("series")?;
    let series = rows(&series, 128)?;
    if SHABAKATY && n == 0 && year > 2024 && movies.is_empty() && series.is_empty() {
        return search(term, 0, 2024);
    }
    let query = term.to_lowercase();
    let mut found = Vec::new();
    for i in 0..movies.len().max(series.len()) {
        for (group, k) in [(movies, "movie"), (series, "series")] {
            if let Some(v) = group.get(i)
                && let Some(book) = item(v, Some(k))
            {
                let rank = if SHABAKATY { score(v, &query) } else { 0 };
                found.push((Reverse(rank), book));
            }
        }
    }
    found.sort_by_key(|row| row.0);
    let more = SHABAKATY && !found.is_empty();
    Ok(page(found.into_iter().map(|(_, b)| b).collect(), more))
}

fn groups() -> Result<BookPage> {
    let response = fetch("videoGroups/lang/ar/level/0")?;
    if !visible(&response) {
        return Err(Fail::Permission);
    }
    let mut books = Vec::new();
    for group in rows(&response["groups"], 64)? {
        if !visible(group) || field(group, "title").is_none() {
            continue;
        }
        if [
            &group["groupsID"],
            &group["analytics"]["eventInt"],
            &group["list_id"],
        ]
        .into_iter()
        .all(|id| number(id).is_none())
        {
            continue;
        }
        if let Ok(entries) = rows(&group["content"], 128) {
            books.extend(
                entries
                    .iter()
                    .filter_map(|v| item(v, None))
                    .take(128 - books.len()),
            );
        }
        if books.len() == 128 {
            break;
        }
    }
    Ok(page(books, false))
}

impl Site for Catalog {
    const ID: &'static str = crate::ID;
    const NAME: &'static str = crate::NAME;
    const BASE: &'static str = crate::BASE;
    const LANG: &'static str = "ar";
    const INFO: &'static str = crate::INFO;
    const LISTS: &'static [(&'static str, &'static str)] = crate::LISTS;
    const PLAYBACK_STEPS: bool = true;

    fn list(section: &str, p: u32) -> Result<BookPage> {
        // Guest validates the listing against this package's static sections.
        let n = p.checked_sub(1).ok_or(Fail::Permission)?;
        let (route, category) = match section {
            "latest" if SHABAKATY => (
                format!("newlyVideosItems/level/0/offset/12/page/{n}/"),
                None,
            ),
            "latest" => (format!("newlyVideosItems/level/0/offset/12/page/{p}"), None),
            "banner" | "groups" if SHABAKATY && n != 0 => return Ok(page(vec![], false)),
            "banner" if SHABAKATY => ("banner/level/0".into(), None),
            "groups" if SHABAKATY => return groups(),
            _ => {
                let (category, sort) = section.split_once('-').ok_or(Fail::Permission)?;
                let k = match category {
                    "movie" => 1,
                    "series" => 2,
                    _ => return Err(Fail::Permission),
                };
                let sort = sort.replace('-', "_");
                let path = if SHABAKATY {
                    format!(
                        "video/V/2?videoKind={k}&langNb=&itemsPerPage=30&pageNumber={n}&level=0&sortParam={sort}"
                    )
                } else {
                    format!(
                        "video/V/2?videoKind={k}&itemsPerPage=30&pageNumber={n}&sortParam={sort}"
                    )
                };
                (path, Some(category))
            }
        };
        let v = fetch(&route)?;
        let books: Vec<_> = rows(&v, 128)?
            .iter()
            .filter_map(|row| item(row, category))
            .collect();
        let more = section != "banner" && books.len() >= if SHABAKATY { 12 } else { 24 };
        Ok(page(books, more))
    }
    fn search(query: &str, p: u32) -> Result<BookPage> {
        if !SHABAKATY && p > 1 {
            return Ok(page(vec![], false));
        }
        // ABI 1 has no calendar service. Freeze the upper year at the reviewed snapshot.
        search(query, p.checked_sub(1).ok_or(Fail::Permission)?, 2026)
    }
    fn details(path: &str) -> Result<BookDetails> {
        let (k, id) = identity(path)?;
        let row = work_info(k, id)?;
        let genres = row["categories"]
            .as_array()
            .into_iter()
            .flatten()
            .take(64)
            .filter_map(title)
            .map(str::to_owned)
            .collect();
        Ok(BookDetails {
            key: format!("{BASE}/{path}"),
            title: title(&row).ok_or(Fail::InvalidResponse)?.into(),
            description: ["ar_content", "en_content"]
                .into_iter()
                .find_map(|k| text(row[k].as_str()?, 16384))
                .map(str::to_owned),
            genres,
            cover_url: cover(&row),
            author: None,
            status: None,
        })
    }
    fn kind(path: &str) -> Result<&'static str> {
        Ok(identity(path)?.0)
    }
    fn episodes(req: &Request) -> Result<Page> {
        selection::index(req)
    }
    fn links(req: &Request, handle: &str, provider: &str) -> Result<Page> {
        if provider != KEY {
            return Err(Fail::Permission);
        }
        selection::resolve(req, handle)
    }
}

#[cfg(test)]
mod cover_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn images_never_rebind_an_unapproved_origin_or_traversal() {
        for bad in [
            "//other.example.org/art.jpg",
            "https://other.example.org/art.jpg",
            "http://other.example.org/art.jpg",
            "data:image/png;base64,AA==",
            "../art.jpg",
            "/%2e%2e/art.jpg",
            "/image.jpg?private=1",
            "/image.jpg#frag",
        ] {
            assert_eq!(cover(&json!({"imgObjUrl":bad})), None);
            assert_eq!(
                cover(&json!({"imgObjUrl":bad,"img":"./art/poster.jpg"})),
                Some(format!("{BASE}/art/poster.jpg"))
            );
        }
    }
}
