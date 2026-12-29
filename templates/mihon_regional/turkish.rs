//! Shared Keiyoushi AeroToon and Manga Diyarı series protocol (Apache-2.0).
use crate::{
    AERO, SITE,
    provider::{GENRES, SORT, STATUS, TYPE},
    reader::*,
};
use omnira_source_sdk::simple::encode_query_component as encode;

fn key(row: &Value) -> ResultOf<String> {
    if AERO {
        Ok(format!("seri/{}", row["id"].as_u64().ok_or(BAD)?))
    } else {
        let path = format!("series/{}", required(&row["slug"])?);
        validate(&path)?;
        Ok(path)
    }
}

pub fn validate(path: &str) -> ResultOf<()> {
    if AERO {
        decimal(path.strip_prefix("seri/").ok_or(DENIED)?).map(|_| ())
    } else {
        work_path(path, "series/")
    }
}

fn parameters(url: &mut String, q: &str, filters: &[FilterValue]) -> ResultOf<()> {
    let labels = filter_text(filters, "genre");
    let mut wanted: std::collections::BTreeSet<_> = labels
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    let mut genres = vec![];
    for (name, value, _) in GENRES {
        if wanted.remove(name) || wanted.remove(value) {
            genres.push(*value);
        }
    }
    if !wanted.is_empty() {
        return Err(UNSUPPORTED.into());
    }
    if !q.is_empty() {
        url.push_str(&format!("search={}&", encode(q)));
    }
    if !AERO {
        if !genres.is_empty() {
            url.push_str(&format!("genre={}&", encode(&genres.join(","))));
        }
        url.push_str(&format!(
            "sort={}&",
            SORT.selected(filters)?.unwrap_or("latest")
        ));
    }
    for (key, value) in [
        ("status", STATUS.selected(filters)?),
        ("type", TYPE.selected(filters)?),
    ] {
        if let Some(s) = value.filter(|v| !v.is_empty()) {
            url.push_str(&format!("{key}={s}&"));
        }
    }
    if AERO && !genres.is_empty() {
        url.push_str(&format!("genre={}&", encode(&genres.join(","))));
    }
    Ok(())
}

fn result(url: &str, group: &str) -> ResultOf<BookPage> {
    let data = xhr_json(url)?;
    let mut books = vec![];
    for row in array(&data[group])? {
        if AERO && row["type"] == "novel" {
            continue;
        }
        books.push(book(
            &key(row)?,
            required(&row["title"])?,
            row["cover_url"].as_str(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: data["hasMore"] == true,
    })
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let base = format!("{SITE}/api/series");
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/")) {
        let mut parts = raw.split(['/', '?']);
        let kind = parts.next().ok_or(BAD)?;
        let slug = parts.next().ok_or(BAD)?;
        work_path(slug, "")?;
        if AERO && kind == "tur" {
            let (_, value, _) = GENRES
                .iter()
                .find(|(_, _, s)| *s == slug)
                .ok_or(UNSUPPORTED)?;
            return result(
                &format!(
                    "{base}?sort=latest&limit=24&page={n}&genre={}",
                    encode(value)
                ),
                "series",
            );
        }
        if !matches!(kind, "seri" | "series") {
            return Err(DENIED.into());
        }
        let data = xhr_json(&format!("{base}/{slug}"))?;
        return Ok(one_book(metadata(&data["series"])?));
    }
    if mode == "latest" {
        let limit = if AERO { "" } else { "limit=24&" };
        return result(&format!("{base}/latest-updates?{limit}page={n}"), "updates");
    }
    let mut url = format!("{base}?");
    if AERO {
        let sort = if mode == "popular" {
            "popular"
        } else {
            SORT.selected(filters)?.unwrap_or("popular")
        };
        url.push_str(&format!("sort={sort}&limit=24&page={n}&"));
        if mode == "search" {
            parameters(&mut url, q, filters)?;
        }
        url.pop();
    } else {
        if mode == "popular" {
            url.push_str("sort=popular&");
        } else {
            parameters(&mut url, q, filters)?;
        }
        url.push_str(&format!("limit=24&page={n}"));
    }
    result(&url, "series")
}

fn load(path: &str) -> ResultOf<Value> {
    let (_, slug) = path.split_once('/').ok_or(DENIED)?;
    let data = xhr_json(&format!("{SITE}/api/series/{slug}"))?;
    if key(&data["series"])? != path || AERO && data["series"]["type"] == "novel" {
        return Err(DENIED.into());
    }
    Ok(data)
}

fn metadata(row: &Value) -> ResultOf<BookDetails> {
    if AERO && row["type"] == "novel" {
        return Err(DENIED.into());
    }
    let mut genres = vec![];
    genres.extend(row["type"].as_str().map(str::to_owned));
    if let Some(items) = row["genres"].as_array() {
        for item in items {
            let name = required(item)?.to_owned();
            if !genres.contains(&name) {
                genres.push(name);
            }
        }
    }
    let mut lines = vec![];
    if let Some(text) = row["description"].as_str() {
        lines.push(Node::parse(text)?.text());
    }
    lines.extend(row["alt_names"].as_str().map(str::to_owned));
    let people = ["author", "artist"]
        .into_iter()
        .filter_map(|k| row[k].as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    Ok(BookDetails {
        key: format!("{SITE}/{}", key(row)?),
        title: required(&row["title"])?.into(),
        genres,
        author: (!people.is_empty()).then_some(people),
        status: row["status"].as_str().map(str::to_owned),
        description: (!lines.is_empty()).then(|| lines.join("\n\n")),
        cover_url: cover(row["cover_url"].as_str()),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    metadata(&load(path)?["series"])
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        for item in array(&load(path)?["chapters"])? {
            if AERO && !item["external_url"].is_null() {
                continue;
            }
            let id = item["id"].as_u64().ok_or(BAD)?;
            let number = item["chapter_number"].as_f64().ok_or(BAD)?;
            let mut title = format!("Bölüm {number}");
            if let Some(name) = item["title"].as_str().filter(|s| !s.trim().is_empty()) {
                if !AERO {
                    title = name.to_owned();
                } else if name != number.to_string() && !name.eq_ignore_ascii_case(&title) {
                    title.push_str(&format!(" - {name}"));
                }
            }
            chapters.push(chapter(path, &id.to_string(), &title, Some(number as f32))?);
        }
        chapters.sort_by(|a, b| {
            b.number
                .unwrap_or_default()
                .total_cmp(&a.number.unwrap_or_default())
        });
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let data = xhr_json(&format!("{SITE}/api/chapters/{}", decimal(id)?))?;
    let mut pages = vec![];
    for (index, row) in array(&data["pages"])?.iter().enumerate() {
        let order = if AERO {
            index as u64
        } else {
            row["page_number"].as_u64().ok_or(BAD)?
        };
        pages.push((order, image(SITE, required(&row["display_image"])?)?));
    }
    if !AERO {
        pages.sort_by_key(|(order, _)| *order);
    }
    Ok(Images::Direct(
        pages.into_iter().map(|(_, url)| url).collect(),
    ))
}
