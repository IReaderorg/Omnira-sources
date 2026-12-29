//! Keiyoushi src/id/{kumapoi,sektedoujin}, Apache-2.0. Same bootstrap/read API.
use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const KIND: Select<'static> = Select {
    id: "kind",
    label: "Tipe",
    options: &[
        ("Semua", ""),
        ("Manhwa", "Manhwa"),
        ("Manga", "Manga"),
        ("Manhua", "Manhua"),
        ("Doujinshi", "Doujinshi"),
    ],
};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[
        ("Semua", ""),
        ("Ongoing", "Ongoing"),
        ("Completed", "Completed"),
        ("Hiatus", "Hiatus"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![
        KIND.definition(),
        STATUS.definition(),
        FilterDef::Text {
            id: "genre".into(),
            label: "Genre".into(),
        },
    ]
}

use crate::TRAILING_SLASH;

fn work(slug: &str) -> ResultOf<String> {
    let path = format!("manga/{slug}{}", if TRAILING_SLASH { "/" } else { "" });
    validate(&path)?;
    Ok(path)
}

fn slug(path: &str) -> ResultOf<&str> {
    path.trim_end_matches('/')
        .strip_prefix("manga/")
        .ok_or_else(|| DENIED.into())
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "manga/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(link) = ["manga", "read"]
        .iter()
        .find_map(|prefix| q.strip_prefix(&format!("{SITE}/{prefix}/")))
    {
        let path = work(link.split(['/', '?', '#']).next().ok_or(BAD)?)?;
        return Ok(one_book(details(&path)?));
    }
    let (data, has_next_page) = if mode == "popular" {
        let data = xhr_json(&format!("{SITE}/api/bootstrap"))?;
        (data["popularSidebar"]["all"].clone(), false)
    } else {
        let mut url = format!("{SITE}/api/latest?page={n}&limit=24");
        if !q.is_empty() {
            url.push_str(&format!("&q={}", encode(q.trim())));
        }
        let genre = filter_text(filters, "genre");
        if !genre.is_empty() {
            let bootstrap = xhr_json(&format!("{SITE}/api/bootstrap"))?;
            if !array(&bootstrap["genres"])?
                .iter()
                .any(|r| r["name"] == genre)
            {
                return Err(UNSUPPORTED.into());
            }
        }
        let kind = KIND.selected(filters)?.unwrap_or("");
        let status = STATUS.selected(filters)?.unwrap_or("");
        let params = if TRAILING_SLASH {
            [("type", kind), ("status", status), ("genre", genre)]
        } else {
            [("genre", genre), ("type", kind), ("status", status)]
        };
        for (key, value) in params {
            if !value.is_empty() {
                url.push_str(&format!("&{key}={}", encode(value)));
            }
        }
        let mut data = xhr_json(&url)?;
        let page = data["page"].as_u64().unwrap_or(u64::from(n));
        (
            data["items"].take(),
            page < data["totalPages"].as_u64().ok_or(BAD)?,
        )
    };
    let mut books = vec![];
    for row in array(&data)? {
        books.push(book(
            &work(required(&row["slug"])?)?,
            required(&row["title"])?,
            row["cover_image"].as_str(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page,
    })
}

fn series(path: &str) -> ResultOf<Value> {
    let slug = slug(path)?;
    let data = xhr_json(&format!("{SITE}/api/series/{slug}"))?;
    if data["series"]["slug"] != slug {
        return Err(DENIED.into());
    }
    Ok(data)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let v = series(path)?;
    let row = &v["series"];
    let people: Vec<_> = ["author", "artist"]
        .iter()
        .filter_map(|k| row[*k].as_str())
        .filter(|s| !matches!(*s, "" | "-" | "N/A"))
        .collect();
    let genres = row["type"]
        .as_str()
        .into_iter()
        .chain(row["genres"].as_str().unwrap_or_default().split(','))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["title"])?.into(),
        genres,
        author: (!people.is_empty()).then(|| people.join(", ")),
        status: row["status"].as_str().map(str::to_owned),
        description: row["synopsis"].as_str().map(str::to_owned),
        cover_url: cover(row["cover_image"].as_str()),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let data = series(path)?;
    let mut chapters = vec![];
    for row in array(&data["chapters"])? {
        let raw = required(&row["chapter_number"])?;
        if matches!(raw, "." | "..") || raw.contains(['/', '\\', '#', '?']) {
            return Err(BAD.into());
        }
        let value = if TRAILING_SLASH {
            raw.split_whitespace().next()
        } else {
            raw.split(|c: char| !c.is_ascii_digit() && c != '.')
                .find(|s| !s.is_empty())
        };
        chapters.push(chapter(
            path,
            &encode(raw),
            required(&row["title"])?,
            value.and_then(|v| v.parse().ok()),
        )?);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let slug = slug(path)?;
    let data = chapter_json(
        &format!("{SITE}/api/read/{slug}/{id}"),
        &format!("{SITE}/read/{slug}/chapter-{id}"),
    )?;
    let urls = array(&data["chapter"]["images"])?
        .iter()
        .map(|v| image(SITE, required(v)?))
        .collect::<ResultOf<Vec<_>>>()?;
    Ok(Images::Direct(urls))
}
