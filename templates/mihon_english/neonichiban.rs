// SPDX-License-Identifier: Apache-2.0
// Keiyoushi src/en/neonichiban at 79b9d048. Public issue samples only.
use super::reader_helpers::cover;
use super::*;
use omnira_source_sdk::simple::encode_query_component as encode;
use serde_json::Value;
use std::collections::BTreeSet;
include!("indexed_series.rs");

const PREFIX: &str = "series-run/";
pub const RELATED: Option<Related> = None;
const SORT: &[(&str, &str)] = &[
    ("Last updated", "updated_at"),
    ("Date added", "created_at"),
    ("Start date", "start_date"),
    ("Title", "title"),
];
const DIRECTION: &[(&str, &str)] = &[("Descending", "DESC"), ("Ascending", "ASC")];

pub fn filters() -> Vec<FilterDef> {
    vec![
        options("sort", "Sort by", SORT),
        options("direction", "Direction", DIRECTION),
    ]
}

fn get(path: &str) -> Reply<Value> {
    let mut req = HostHttpRequest::get(format!("{SITE}/api/{path}"));
    req.allow_redirects = false;
    req.use_cookies = false;
    serde_json::from_str(&response(http::request(&req)?)?).map_err(|_| INVALID.into())
}

fn text(value: &Value) -> Option<&str> {
    value.as_str().map(str::trim).filter(|s| !s.is_empty())
}

fn run_id(key: &str) -> Reply<u64> {
    let s = slug(key)?;
    s.parse::<u64>()
        .ok()
        .filter(|i| *i > 0 && i.to_string() == s)
        .ok_or_else(|| DENIED.into())
}

fn book(row: &Value) -> Reply<BookItem> {
    let id = row["id"].as_u64().filter(|n| *n > 0).ok_or(INVALID)?;
    let image = &row["cover"];
    let cover_url = [
        &image["original_url"],
        &image["medium_url"],
        &row["banner"]["series_run_banner_url"],
    ]
    .into_iter()
    .filter_map(text)
    .find_map(|s| cover(SITE, Some(s.to_owned())));
    Ok(BookItem {
        key: format!("{SITE}/{PREFIX}{id}"),
        title: text(&row["title"]).ok_or(INVALID)?.to_owned(),
        author: None,
        cover_url,
    })
}

pub fn browse(listing: &str, q: &str, n: u32, filters: &[FilterValue]) -> Reply<BookPage> {
    if !matches!(listing, "popular" | "search") {
        return Err(UNSUPPORTED.into());
    }
    let sort = selection(filters, "sort", SORT)?;
    let dir = selection(filters, "direction", DIRECTION)?;
    let sort = if sort.is_empty() { "updated_at" } else { sort };
    let dir = if dir.is_empty() { "DESC" } else { dir };
    let mut path = format!("ni/series_run?page={n}&per_page=50&order_by={sort}&direction={dir}");
    if !q.trim().is_empty() {
        path.push_str(&format!("&filter%5Btitle%5D={}", encode(q.trim())));
    }
    let data = get(&path)?;
    let books = data["series_run"]
        .as_array()
        .ok_or(INVALID)?
        .iter()
        .map(book)
        .collect::<Reply<Vec<_>>>()?;
    Ok(BookPage {
        books,
        has_next_page: data["pages_count"].as_u64().ok_or(INVALID)? > u64::from(n),
    })
}

pub fn details(key: &str) -> Reply<BookDetails> {
    let id = run_id(key)?;
    let data = get(&format!("ni/series_run/{id}"))?;
    let row = &data["series_run"];
    let item = book(row)?;
    if item.key != key {
        return Err(DENIED.into());
    }
    let series = &row["series"];
    Ok(BookDetails {
        key: item.key,
        title: item.title,
        cover_url: item.cover_url,
        author: None,
        description: text(&row["description"])
            .or_else(|| text(&series["description"]))
            .map(str::to_owned),
        genres: text(&series["series_category"])
            .map(str::to_owned)
            .into_iter()
            .collect(),
        status: Some(
            if row["end_date"].is_null() {
                "Ongoing"
            } else {
                "Completed"
            }
            .to_owned(),
        ),
    })
}

pub fn chapters(key: &str) -> Reply<Vec<ChapterRow>> {
    let run = run_id(key)?;
    let mut rows = vec![];
    let mut seen = BTreeSet::new();
    for n in 1..=8 {
        let data = get(&format!(
            "ni/issues?page={n}&per_page=100&filter%5Bseries_run_id%5D={run}&order_by=original_publication_date&direction=DESC"
        ))?;
        let count = data["pages_count"].as_u64().ok_or(INVALID)?;
        let items = data["issues"].as_array().ok_or(INVALID)?;
        if count > 8 || items.len() > 100 {
            return Err(LIMIT.into());
        }
        for item in items {
            // Upstream only offers the preview fallback for priced issues.
            // Zero-price issues instead require adding them to a collection.
            if item["price_usd"].as_u64().is_none_or(|price| price == 0) {
                continue;
            }
            if let Some(parent) = item.get("series_run_id")
                && parent.as_u64() != Some(run)
            {
                return Err(DENIED.into());
            }
            let id = item["id"].as_u64().filter(|i| *i > 0).ok_or(INVALID)?;
            if !seen.insert(id) {
                continue;
            }
            let title = text(&item["full_title"]).ok_or(INVALID)?;
            let mut row = chapter(format!("{key}/chapter/{id}"), format!("{title} (Preview)"))?;
            row.date_upload = text(&item["original_publication_date"])
                .and_then(|date| utilities::date(date).ok());
            row.reader = Some(IndexedReader {
                id: id.to_string(),
                pages: preview,
            });
            rows.push(row);
        }
        if n >= count {
            rows.reverse();
            return Ok(rows);
        }
    }
    Err(LIMIT.into())
}

fn preview(_: &str, id: &str) -> Reply<Vec<String>> {
    let data = get(&format!("reader/frameflow/{id}/preview"))?;
    let issue = &data["issue"];
    if let Some(actual) = issue.get("id")
        && actual.as_u64() != id.parse().ok()
    {
        return Err(DENIED.into());
    }
    let flow = &issue["frameflow"];
    let pages = flow["pages"].as_array().ok_or(INVALID)?;
    if pages.is_empty() {
        return Err(INVALID.into());
    }
    std::iter::once(&flow["cover_image"])
        .chain(pages.iter().map(|v| &v["image"]))
        .map(|v| absolute(SITE, text(&v["url"]).ok_or(INVALID)?))
        .collect()
}
