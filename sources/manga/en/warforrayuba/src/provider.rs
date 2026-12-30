//! WarForRayuba.kt:57–104. See NOTICE.
//! Use the normal host identity. Neither upstream client-specific user agent
//! is sent. A provider refusal is terminal, never a reason to spoof a client.
use crate::{ORIGINS, SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::embedded};
use std::collections::BTreeSet;

const ROOT: &str = "xrabohrok/WarMap/";
const DIRECTORY: &str = "https://api.github.com/repos/xrabohrok/WarMap/contents/tools";

pub fn filters() -> Vec<FilterDef> {
    vec![]
}

fn valid(segment: &str) -> bool {
    !segment.is_empty()
        && !segment.starts_with('.')
        && segment.len() <= 128
        && segment
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
}

pub fn validate(path: &str) -> ResultOf<()> {
    let (branch, file) = path
        .strip_prefix(ROOT)
        .and_then(|s| s.split_once("/tools/"))
        .ok_or(DENIED)?;
    if !matches!(branch, "main" | "master")
        && !(branch.len() == 40 && branch.bytes().all(|v| v.is_ascii_hexdigit()))
    {
        return Err(DENIED.into());
    }
    let file = file.strip_suffix(".json").ok_or(DENIED)?;
    if !valid(&file.replace("%20", "-")) {
        return Err(DENIED.into());
    }
    Ok(())
}

pub fn catalog(mode: &str, query: &str, n: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    if !matches!(mode, "popular" | "search") {
        return Err(UNSUPPORTED.into());
    }
    let data = xhr_json(DIRECTORY)?;
    let query = query.to_lowercase();
    let mut seen = BTreeSet::new();
    let mut books = vec![];
    for row in array(&data)? {
        let name = required(&row["name"])?;
        if !name.ends_with(".json") || !name.to_lowercase().contains(&query) {
            continue;
        }
        let raw = required(&row["download_url"])?;
        let path = raw
            .strip_prefix(SITE)
            .and_then(|s| s.strip_prefix('/'))
            .ok_or(DENIED)?;
        validate(path)?;
        if path.rsplit('/').next() != Some(&encode(name)) {
            return Err(DENIED.into());
        }
        if !seen.insert(path) {
            return Err(BAD.into());
        }
        books.push(book(path, name, None)?);
    }
    let offset = (n - 1) as usize * 50;
    Ok(BookPage {
        has_next_page: books.len() > offset + 50,
        books: books.into_iter().skip(offset).take(50).collect(),
    })
}

fn round(path: &str) -> ResultOf<Value> {
    validate(path)?;
    embedded::document(&fetch(&format!("{SITE}/{path}"), true)?).map_err(|_| BAD.into())
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = round(path)?;
    // No grants for arbitrary cover hosts in a third-party round file.
    let cover_url = row["cover"]
        .as_str()
        .filter(|v| v.starts_with(&format!("{SITE}/{ROOT}")) && !v.contains(['?', '#', '%']))
        .and_then(|s| cover(Some(s)));
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["title"])?.into(),
        author: row["author"].as_str().map(str::to_owned),
        description: row["description"].as_str().map(str::to_owned),
        cover_url,
        genres: vec![],
        status: None,
    })
}

fn route(raw: &str) -> ResultOf<&str> {
    let group = raw.strip_prefix("/read/").ok_or(DENIED)?;
    if group.len() > 240 || !group.trim_end_matches('/').split('/').all(valid) {
        return Err(DENIED.into());
    }
    Ok(raw)
}

pub fn chapters(work: &str, n: u32) -> ResultOf<Index> {
    let data = round(work)?;
    let rows = data["chapters"].as_object().ok_or(BAD)?;
    let mut groups = serde_json::Map::new();
    let mut chapters = vec![];
    if n == 1 {
        for (key, entry) in rows {
            let serial: u32 = key.parse().map_err(|_| BAD)?;
            if key != &serial.to_string() || serial > 1_000_000 {
                return Err(BAD.into());
            }
            let name = format!("{serial} {}", entry["title"].as_str().unwrap_or_default());
            let mut item = chapter(work, key, name.trim(), Some(serial as f32))?;
            item.date_upload = entry["last_updated"]
                .as_i64()
                .filter(|v| *v > 0)
                .map(|t| if t < 10_000_000_000 { t * 1000 } else { t });
            chapters.push(item);
            groups.insert(
                key.clone(),
                Value::String(required(&entry["groups"]["primary"])?.into()),
            );
        }
        chapters.sort_by(|a, b| {
            b.number
                .unwrap_or_default()
                .total_cmp(&a.number.unwrap_or_default())
        });
    }
    let mut publication = Publication::titled(required(&data["title"])?);
    publication.current_index = Some(Value::Object(groups));
    Ok(Index {
        page: ChapterPage {
            chapters,
            has_next_page: false,
        },
        publication,
    })
}

pub fn images(work: &Selection<'_>, key: &str) -> ResultOf<Images> {
    let group = route(required(&work.index()?[key])?)?;
    let data = xhr_json(&format!("{}{group}", ORIGINS[2]))?;
    let rows = array(&data)?;
    if rows.is_empty() || rows.len() > 1024 {
        return Err(BAD.into());
    }
    let mut pages = vec![];
    for row in rows {
        let src = required(&row["src"])?;
        // Repository and group endpoints are not page image services.
        if src.contains(['?', '#', '%']) || ORIGINS.contains(&origin(src)?) {
            return Err(DENIED.into());
        }
        pages.push(src.to_owned());
    }
    Ok(Images::Direct(pages))
}
