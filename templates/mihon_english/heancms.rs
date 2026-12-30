// SPDX-License-Identifier: Apache-2.0
// Public HeanCMS endpoints from Keiyoushi 79b9d048, lib-multisrc/heancms.
// Only explicitly free chapters are listed. No login, credentials or paid mode.
use crate::{LATEST_ORDER, SITE};
use mihon_illustrated::*;
use omnira_source_sdk::{host::utilities, simple::encode_query_component};
use serde_json::Value;
use std::collections::BTreeSet;

#[derive(Default)]
struct Comics;
include!("../source_version.rs");
type Source = Guest<Comics, SOURCE_VERSION>;
omnira_source_sdk::export_extended_source!(Source);

fn api(route: &str) -> ResultOf<Value> {
    let body = get(&format!("{}{route}", SITE.origins[1]))?;
    serde_json::from_str(&body).map_err(|_| INVALID.into())
}

fn slug(s: &str) -> ResultOf<&str> {
    if s.is_empty()
        || s.len() > 150
        || !s
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return Err(DENIED.into());
    }
    Ok(s)
}

fn series(key: &str) -> ResultOf<&str> {
    let id = slug(key.strip_prefix("series/").ok_or(DENIED)?)?;
    if id == "chapter" {
        return Err(DENIED.into());
    }
    Ok(id)
}

fn text<'a>(v: &'a Value, field: &str) -> Option<&'a str> {
    v[field]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "-")
}

fn image(raw: &str) -> ResultOf<String> {
    if raw.starts_with("https://") {
        return SITE.image(raw);
    }
    if raw.is_empty() || raw.starts_with("//") || raw.contains(':') {
        return Err(DENIED.into());
    }
    SITE.image(&format!(
        "{}/{}",
        SITE.origins[1],
        raw.trim_start_matches('/')
    ))
}

fn item(row: &Value) -> ResultOf<BookItem> {
    let key = format!("series/{}", text(row, "series_slug").ok_or(INVALID)?);
    series(&key)?;
    Ok(BookItem {
        key,
        title: text(row, "title").ok_or(INVALID)?.into(),
        author: text(row, "author").map(String::from),
        cover_url: text(row, "thumbnail").and_then(|s| image(s).ok()),
    })
}

fn lookup(key: &str) -> ResultOf<Value> {
    let id = series(key)?;
    let row = api(&format!("/series/{id}"))?;
    if text(&row, "series_slug") != Some(id) {
        return Err(DENIED.into());
    }
    Ok(row)
}

fn more(result: &Value, page: u32) -> ResultOf<bool> {
    let meta = &result["meta"];
    if meta["current_page"].as_u64() != Some(page as u64) {
        return Err(INVALID.into());
    }
    Ok(meta["last_page"].as_u64().ok_or(INVALID)? > page as u64)
}

fn chapter_images(work: &str, key: &str) -> ResultOf<Vec<String>> {
    let id = series(work)?;
    let (parent, chapter) = key.split_once("/chapter/").ok_or(DENIED)?;
    if parent != work {
        return Err(DENIED.into());
    }
    let result = api(&format!("/chapter/{id}/{}", slug(chapter)?))?;
    if !matches!(result.get("paywall"), None | Some(Value::Bool(false))) {
        return Err("source.subscription".into());
    }
    let row = &result["chapter"];
    if row.get("price").is_some() && row["price"].as_u64() != Some(0) {
        return Err("source.subscription".into());
    }
    if row.get("chapter_slug").is_some() && text(row, "chapter_slug") != Some(chapter) {
        return Err(DENIED.into());
    }
    row["chapter_data"]["images"]
        .as_array()
        .ok_or(INVALID)?
        .iter()
        .map(|v| image(v.as_str().ok_or(INVALID)?))
        .collect()
}

const STATUS: &[&str] = &["All", "Ongoing", "Hiatus", "Dropped", "Completed"];
const SORT: &[&str] = &["Views", "Title", "Latest", "Created"];
const ORDER: &[&str] = &["Descending", "Ascending"];

fn filter(filters: &[FilterValue], key: &str, options: &[&str]) -> ResultOf<usize> {
    match filters.iter().find(|v| v.id == key) {
        Some(v) if !v.value.is_empty() => options
            .iter()
            .position(|s| *s == v.value)
            .ok_or_else(|| INVALID.into()),
        _ => Ok(0),
    }
}

impl Reader for Comics {
    fn site(&self) -> &'static Site {
        &SITE
    }

    fn filters(&self) -> Vec<FilterDef> {
        [
            ("status", "Status", STATUS),
            ("sort", "Sort by", SORT),
            ("order", "Order", ORDER),
        ]
        .into_iter()
        .map(|(id, label, values)| FilterDef::Select {
            id: id.into(),
            label: label.into(),
            options: values.iter().map(|s| s.to_string()).collect(),
        })
        .collect()
    }

    fn browse(
        &self,
        listing: &str,
        query: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> ResultOf<BookPage> {
        if !(1..=1000).contains(&page) || filters.len() > 3 {
            return Err(LIMIT.into());
        }
        if query.starts_with("https://") {
            let key = query
                .strip_prefix(SITE.base())
                .and_then(|s| s.strip_prefix('/'))
                .ok_or(DENIED)?
                .trim_end_matches('/');
            series(key)?;
            let books = if page == 1 {
                vec![item(&lookup(key)?)?]
            } else {
                vec![]
            };
            return Ok(BookPage {
                books,
                has_next_page: false,
            });
        }
        let status = STATUS[filter(filters, "status", STATUS)?];
        let (by, order) = if listing == "latest" {
            ("latest", LATEST_ORDER)
        } else {
            (
                ["total_views", "title", "latest", "created_at"][filter(filters, "sort", SORT)?],
                ["desc", "asc"][filter(filters, "order", ORDER)?],
            )
        };
        let query = encode_query_component(query);
        let result = api(&format!(
            "/query?query_string={query}&status={status}&order={order}&orderBy={by}&series_type=Comic&page={page}&perPage=12&tags_ids=%5B%5D&adult=true"
        ))?;
        let books = result["data"]
            .as_array()
            .ok_or(INVALID)?
            .iter()
            .map(item)
            .collect::<ResultOf<Vec<_>>>()?;
        let has_next_page = !books.is_empty() && !result["meta"].is_null() && more(&result, page)?;
        Ok(BookPage {
            books,
            has_next_page,
        })
    }

    fn details(&self, key: &str) -> ResultOf<BookDetails> {
        let row = lookup(key)?;
        let book = item(&row)?;
        let mut genres: Vec<_> = row["tags"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|tag| text(tag, "name").map(String::from))
            .collect();
        genres.sort();
        genres.dedup();
        Ok(BookDetails {
            key: book.key,
            title: book.title,
            author: book.author,
            cover_url: book.cover_url,
            description: text(&row, "description").map(String::from),
            genres,
            status: text(&row, "status").map(|s| {
                if s == "Finished" {
                    "Completed".into()
                } else {
                    s.into()
                }
            }),
        })
    }

    fn chapters(&self, key: &str) -> ResultOf<Vec<ChapterItem>> {
        let id = lookup(key)?["id"]
            .as_u64()
            .filter(|n| *n > 0)
            .ok_or(INVALID)?;
        let mut entries = vec![];
        let mut seen = BTreeSet::new();
        for page in 1..=4 {
            let result = api(&format!(
                "/chapter/query?page={page}&perPage=1000&series_id={id}"
            ))?;
            for row in result["data"].as_array().ok_or(INVALID)? {
                let part = chapter_key(key, slug(text(row, "chapter_slug").ok_or(INVALID)?)?);
                if !seen.insert(part.clone()) || row["price"].as_u64() != Some(0) {
                    continue;
                }
                let name = text(row, "chapter_name").ok_or(INVALID)?;
                let number = name
                    .split_whitespace()
                    .last()
                    .and_then(|s| s.parse::<f32>().ok())
                    .filter(|n| n.is_finite() && *n >= 0.);
                let title = match text(row, "chapter_title") {
                    Some(t) => format!("{name} - {t}"),
                    None => name.into(),
                };
                let date_upload = text(row, "created_at").and_then(|s| utilities::date(s).ok());
                entries.push(ChapterItem {
                    key: part,
                    title,
                    number,
                    date_upload,
                });
            }
            if !more(&result, page)? {
                entries.reverse();
                return Ok(entries);
            }
        }
        Err(LIMIT.into())
    }

    fn images(&self, work: &str, key: &str) -> ResultOf<Vec<String>> {
        if !self.chapters(work)?.iter().any(|row| row.key == key) {
            return Err(DENIED.into());
        }
        chapter_images(work, key)
    }
    fn listed_pages(
        &self,
        work: &str,
        row: &ChapterItem,
    ) -> ResultOf<Vec<(String, Option<String>)>> {
        Ok(chapter_images(work, &row.key)?
            .into_iter()
            .map(|url| (url, None))
            .collect())
    }
}

#[test]
fn scoped_routes() {
    assert!(series("series/title-1").is_ok());
    for key in [
        "series/../private",
        "series/%2f",
        "series/ok?q=1",
        "series/chapter",
    ] {
        assert!(series(key).is_err());
    }
    assert!(image("//example.invalid/a").is_err());
    assert!(image("https://example.invalid/a").is_err());
    assert!(image("../a").is_err());
}
