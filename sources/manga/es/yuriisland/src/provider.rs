//! YuriIsland.kt. The public library response also holds each chapter's ordered page IDs.
use crate::{SITE, navigation::readable, reader::*, shared::*};
use std::collections::BTreeMap;
inputs!(option_fields, clean, string, list, detail_line);

pub fn filters() -> Vec<FilterDef> {
    let mut fields = option_fields(&[("_status", "Estado"), ("_genre", "Género")]);
    fields.push(FilterDef::Select {
        id: "_sort".into(),
        label: "Orden".into(),
        options: ["latest", "title", "chapters", "popular"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
    });
    fields
}
pub fn validate(path: &str) -> ResultOf<()> {
    clean(path).map(|_| ())
}
fn library() -> ResultOf<Value> {
    let data = xhr_json(&format!("{SITE}/api/library"))?;
    if !readable(&data) {
        return Err(DENIED.into());
    }
    Ok(data)
}

fn work<'a>(data: &'a Value, id: &str) -> ResultOf<&'a Value> {
    let mut matches = array(&data["works"])?.iter().filter(|row| row["id"] == id);
    let row = matches.next().ok_or(DENIED)?;
    if matches.next().is_some() || !readable(row) {
        return Err(DENIED.into());
    }
    Ok(row)
}

fn entry(row: &Value) -> ResultOf<BookItem> {
    let key = clean(required(&row["id"])?)?;
    let poster = clean(required(&row["coverId"])?)?;
    book(
        key,
        required(&row["title"])?,
        Some(&format!("{SITE}/api/media/{poster}")),
    )
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if n > 1 {
        return Err("source.removed".into());
    }
    if q.contains("://") {
        let fragment = q
            .strip_prefix(SITE)
            .and_then(|s| s.strip_prefix("/#"))
            .ok_or(DENIED)?;
        let (kind, key) = fragment.split_once('=').ok_or(DENIED)?;
        clean(key)?;
        if !matches!(kind, "leer" | "obra") {
            return Err(DENIED.into());
        }
        let data = library()?;
        let id = if kind == "leer" {
            let mut matches = array(&data["chapters"])?
                .iter()
                .filter(|row| row["id"] == key);
            let row = matches.next().ok_or(DENIED)?;
            if matches.next().is_some() || !readable(row) {
                return Err(DENIED.into());
            }
            required(&row["workId"])?
        } else {
            key
        };
        return Ok(BookPage {
            books: vec![entry(work(&data, id)?)?],
            has_next_page: false,
        });
    }
    let data = library()?;
    let query = q.to_lowercase();
    let status = filter_text(filters, "_status").to_lowercase();
    let genre = filter_text(filters, "_genre");
    let mut rows = vec![];
    for row in array(&data["works"])? {
        if !readable(row) {
            continue;
        }
        let tags = list(&row["genres"], "");
        if !matches!(status.as_str(), "" | "todos los estados")
            && required(&row["status"])?.to_lowercase() != status
        {
            continue;
        }
        if !genre.is_empty() && !tags.iter().any(|s| s.eq_ignore_ascii_case(genre)) {
            continue;
        }
        if !query.is_empty()
            && !["title", "original", "author"].iter().any(|&k| {
                row[k]
                    .as_str()
                    .is_some_and(|s| s.to_lowercase().contains(&query))
            })
            && !tags.iter().any(|s| s.to_lowercase().contains(&query))
        {
            continue;
        }
        rows.push(row)
    }
    let order = if mode == "search" {
        filter_text(filters, "_sort")
    } else {
        mode
    };
    match order {
        "popular" | "latest" => {
            let field = if order == "popular" {
                "views"
            } else {
                "updated"
            };
            rows.sort_by_key(|v| std::cmp::Reverse(v[field].as_i64().unwrap_or_default()))
        }
        "title" => rows.sort_by(|a, b| a["title"].as_str().cmp(&b["title"].as_str())),
        "chapters" => {
            // Upstream ranks the highest chapter number, including fractional chapters.
            let mut highest = BTreeMap::<&str, f64>::new();
            for unit in array(&data["chapters"])? {
                if readable(unit) {
                    let max = highest.entry(required(&unit["workId"])?).or_default();
                    *max = max.max(unit["number"].as_f64().ok_or(BAD)?)
                }
            }
            let score = |row: &Value| {
                highest
                    .get(row["id"].as_str().unwrap_or_default())
                    .copied()
                    .unwrap_or_default()
            };
            rows.sort_by(|a, b| score(b).total_cmp(&score(a)))
        }
        _ => {}
    }
    let books = rows.into_iter().map(entry).collect::<ResultOf<Vec<_>>>()?;
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let data = library()?;
    let row = work(&data, path)?;
    let item = entry(row)?;
    let mut genres = list(&row["genres"], "");
    if let Some(kind) = string(&row["type"]) {
        genres.insert(0, kind)
    }
    let mut description = string(&row["description"]);
    if let Some(alt) = string(&row["original"]) {
        detail_line(&mut description, "Otros títulos", &alt)
    }
    let status = match required(&row["status"])?.to_lowercase().as_str() {
        "en emisión" => Some("Ongoing".into()),
        "finalizada" => Some("Completed".into()),
        "pausada" => Some("Hiatus".into()),
        _ => string(&row["status"]),
    };
    Ok(BookDetails {
        key: item.key,
        title: item.title,
        cover_url: item.cover_url,
        author: string(&row["author"]),
        genres,
        status,
        description,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    if n != 1 {
        return Err("source.removed".into());
    }
    let mut data = library()?;
    let mut publication = Publication::titled(required(&work(&data, path)?["title"])?);
    let mut chapters = vec![];
    for unit in array(&data["chapters"])? {
        if unit["workId"] != path || !readable(unit) {
            continue;
        }
        let id = clean(required(&unit["id"])?)?;
        let mut item = chapter(
            path,
            id,
            required(&unit["title"])?,
            unit["number"].as_f64().map(|v| v as f32),
        )?;
        item.date_upload = unit["updated"].as_i64().filter(|&t| t > 0);
        chapters.push(item)
    }
    chapters.sort_by(|a, b| {
        a.number
            .unwrap_or_default()
            .total_cmp(&b.number.unwrap_or_default())
    });
    publication.current_index = Some(data["chapters"].take());
    Ok(Index {
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
        publication,
    })
}

pub fn images(selection: &Selection<'_>, id: &str) -> ResultOf<Images> {
    let path: &str = selection;
    let unit = array(selection.index()?)?
        .iter()
        .find(|row| row["workId"] == path && row["id"] == id && readable(row))
        .ok_or(DENIED)?;
    let mut pages = vec![];
    for page in array(&unit["pages"])? {
        let key = clean(required(page)?)?;
        pages.push(format!("{SITE}/api/media/{key}"))
    }
    direct(pages)
}
