//! Apache-2.0. Keiyoushi src/es/olympusscanlation at 79b9d048914d.
//! Keep IDs and slugs together. No preference store or redirect discovery needed.
use crate::{SITE, reader::*, shared::*};

inputs!(
    public,
    page,
    public_link,
    clean,
    select,
    at,
    times,
    gallery,
    option_fields,
    parameter,
    string,
    scalar,
    list,
);

pub fn filters() -> Vec<FilterDef> {
    option_fields(&[("genres", "Género"), ("status", "Estado")])
}
fn slug(path: &str) -> ResultOf<&str> {
    let (id, name) = path.split_once('/').ok_or(BAD)?;
    decimal(id)?;
    clean(name)
}
pub fn validate(path: &str) -> ResultOf<()> {
    slug(path).map(|_| ())
}

pub fn catalog(mode: &str, q: &str, n: u32, f: &[FilterValue]) -> ResultOf<BookPage> {
    if mode == "search" && q.starts_with("https://") {
        if n != 1 {
            return Ok(BookPage {
                books: vec![],
                has_next_page: false,
            });
        }
        let tail = public_link(q, &[])?
            .strip_prefix("series/comic-")
            .ok_or(DENIED)?;
        let name = clean(tail.split(['/', '?']).next().ok_or(BAD)?)?;
        let data = xhr_json(&format!("{SITE}/api/series/{name}?type=comic"))?;
        let row = &data["data"];
        let id = scalar(&row["id"])?;
        let canonical = clean(required(&row["slug"])?)?;
        let path = format!("{}/{canonical}", decimal(&id)?);
        return Ok(one_book(series(&path, row)?));
    }
    let local = mode == "search" && !q.is_empty();
    let mut url = match mode {
        "popular" => format!("{SITE}/api/rankings?page={n}&period=total_ranking"),
        "latest" => format!("{SITE}/api/new-chapters?page={n}"),
        _ if local => format!("{SITE}/api/series/list"),
        _ => format!("{SITE}/api/series?page={n}&type=comic"),
    };
    let browse = mode == "search" && !local;
    if browse {
        for key in ["genres", "status"] {
            let raw = filter_text(f, key);
            if !raw.is_empty() {
                parameter(&mut url, key, decimal(raw)?);
            }
        }
    }
    let response = xhr_json(&url)?;
    let data = if browse {
        &response["data"]["series"]
    } else {
        &response
    };
    let mut books = vec![];
    let mut has_next_page = data["last_page"].as_u64().is_some_and(|v| v > u64::from(n));
    let mut skip = if local { (n - 1).saturating_mul(20) } else { 0 };
    let needle = q.to_lowercase();
    let mut seen = std::collections::BTreeSet::new();
    for item in array(&data["data"])? {
        if !browse && item["type"] != "comic" {
            continue;
        }
        let title = required(&item["name"])?;
        if local && !title.to_lowercase().contains(&needle) {
            continue;
        }
        let id = scalar(&item["id"])?;
        if !seen.insert(id.clone()) {
            continue;
        }
        if skip > 0 {
            skip -= 1;
            continue;
        }
        if local && books.len() == 20 {
            has_next_page = true;
            break;
        }
        let key = format!("{}/{}", decimal(&id)?, clean(required(&item["slug"])?)?);
        books.push(book(&key, title, item["cover"].as_str())?);
    }
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let response = xhr_json(&format!("{SITE}/api/series/{}?type=comic", slug(path)?))?;
    series(path, &response["data"])
}

fn series(path: &str, item: &Value) -> ResultOf<BookDetails> {
    if scalar(&item["id"])? != path.split('/').next().ok_or(BAD)? {
        return Err(DENIED.into());
    }
    let status = match item["status"]["id"].as_u64() {
        Some(1) => Some("Ongoing"),
        Some(3) => Some("Hiatus"),
        Some(4) => Some("Completed"),
        Some(5) => Some("Cancelled"),
        _ => None,
    };
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: scalar(&item["name"])?,
        cover_url: cover(item["cover"].as_str()),
        author: None,
        genres: list(&item["genres"], "name"),
        status: status.map(str::to_string),
        description: string(&item["summary"]),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    if n != 1 {
        return Err("source.removed".into());
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut dates = vec![];
    let mut chapters = vec![];
    let mut expected = None;
    for page in 1..=10 {
        let data = xhr_json(&format!(
            "{SITE}/api/series/{}/chapters?page={page}&direction=desc&type=comic",
            slug(path)?
        ))?;
        let total = data["meta"]["total"].as_u64().ok_or(BAD)?;
        if total > 4096 {
            return Err(LIMIT.into());
        }
        if expected.replace(total).is_some_and(|old| old != total) {
            return Err(BAD.into());
        }
        let previous = seen.len();
        for item in array(&data["data"])? {
            let id = scalar(&item["id"])?;
            decimal(&id)?;
            if !seen.insert(id.clone()) {
                continue;
            }
            if item["locked"] == true || item["premium"] == true {
                continue;
            }
            let name = required(&item["name"])?;
            chapters.push(chapter(
                path,
                &id,
                &format!("Capitulo {name}"),
                name.parse().ok(),
            )?);
            dates.push(string(&item["published_at"]).unwrap_or_default());
        }
        if seen.len() as u64 > total {
            return Err(BAD.into());
        }
        if seen.len() as u64 == total {
            times(&mut chapters, &dates, None)?;
            chapters.reverse();
            return Ok(ChapterPage {
                chapters,
                has_next_page: false,
            });
        }
        if previous == seen.len() {
            return Err(BAD.into());
        }
    }
    Err(LIMIT.into())
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let url = format!("{SITE}/capitulo/{}/comic-{}", decimal(id)?, slug(path)?);
    gallery(&page(&url)?, &url, "main.strip div.panel > img", "src")
}
