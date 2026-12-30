//! Ariverse.kt, Filters.kt, Dto.kt. Public comic requests only. No R18
//! confirmation, credential acquisition, session, or retry on denied content.
use crate::{API, CDN, SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};
const STATUS: Select<'static> = Select {
    id: "status",
    label: "Status",
    options: &[
        ("All", ""),
        ("Ongoing", "ongoing"),
        ("Completed", "completed"),
    ],
};
const SORT: Select<'static> = Select {
    id: "sort",
    label: "Sort by",
    options: &[
        ("Relevance", ""),
        ("Latest update", "&sort=updated_at&order=desc"),
        ("Newest published", "&sort=published_at&order=desc"),
        ("Title A–Z", "&sort=title&order=asc"),
        ("Title Z–A", "&sort=title&order=desc"),
        ("Recently added", "&sort=created_at&order=desc"),
    ],
};
pub fn filters() -> Vec<FilterDef> {
    vec![STATUS.definition(), SORT.definition()]
}

const PREFIX: &str = "comic/story/";
fn slug(text: &str) -> ResultOf<&str> {
    if text.is_empty()
        || text.len() > 240
        || !text
            .chars()
            .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
    {
        return Err(DENIED.into());
    }
    Ok(text)
}
fn story(path: &str) -> ResultOf<&str> {
    slug(path.strip_prefix(PREFIX).ok_or(DENIED)?)
}
pub fn validate(path: &str) -> ResultOf<()> {
    story(path).map(|_| ())
}

fn get(route: &str) -> ResultOf<Value> {
    xhr_json(&format!("{API}/api/v1/stories{route}"))
}
fn public(row: &Value) -> bool {
    row.get("is_18_plus")
        .is_none_or(|flag| flag == false || flag == 0 || flag == "0")
        && row.get("type").is_none_or(|kind| kind == "comic")
}
fn thumbnail(row: &Value) -> Option<String> {
    let raw = required(&row["cover_path"]).ok()?.replace('\\', "/");
    let url = image(CDN, &raw).ok()?;
    cover(Some(&url))
}
pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if q.contains("://") {
        let path = local_path(q)?;
        let id = path
            .strip_prefix(PREFIX)
            .and_then(|tail| tail.split('/').next())
            .ok_or(DENIED)?;
        return Ok(one_book(details(&format!("{PREFIX}{id}"))?));
    }
    let mut books = vec![];
    let hot = mode == "popular" && filters.is_empty();
    let route = if hot {
        if n != 1 {
            return Ok(BookPage {
                books,
                has_next_page: false,
            });
        }
        "/hot?type=comic&is_18_plus=0&limit=50&period=week".to_owned()
    } else if mode == "latest" && filters.is_empty() {
        format!("?type=comic&is_18_plus=0&sort=updated_at&order=desc&per_page=50&page={n}")
    } else {
        let mut url = format!("?type=comic&is_18_plus=0&per_page=50&page={n}");
        if !q.is_empty() {
            url.push_str(&format!("&q={}", encode(q)))
        }
        if let Some(status) = STATUS.selected(filters)?.filter(|v| !v.is_empty()) {
            url.push_str(&format!("&status={status}"))
        }
        url.push_str(SORT.selected(filters)?.unwrap_or(""));
        url
    };
    let response = get(&route)?;
    let more = if hot {
        false
    } else {
        if response["current_page"] != n {
            return Err(BAD.into());
        }
        response["last_page"].as_u64().ok_or(BAD)? > u64::from(n)
    };
    for row in array(&response["data"])? {
        if !public(row) {
            continue;
        }
        let path = format!("{PREFIX}{}", slug(required(&row["slug"])?)?);
        books.push(book(
            &path,
            required(&row["title"])?,
            thumbnail(row).as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: more,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let id = story(path)?;
    let data = get(&format!("/{id}"))?;
    let row = &data["data"];
    if row["slug"] != id || !public(row) {
        return Err(DENIED.into());
    }
    let description = row["description"]
        .as_str()
        .map(|s| Node::parse(s).map(|doc| doc.text().trim().to_owned()))
        .transpose()?;
    let genres = row["genres"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|g| g["name"].as_str().map(str::to_owned))
        .collect();
    let status = row["status"]
        .as_str()
        .and_then(|s| match s.to_ascii_lowercase().as_str() {
            "ongoing" => Some("Ongoing"),
            "completed" => Some("Completed"),
            "hiatus" => Some("Hiatus"),
            "cancelled" => Some("Cancelled"),
            "dropped" => Some("Dropped"),
            _ => None,
        })
        .map(str::to_owned);
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["title"])?.to_owned(),
        cover_url: thumbnail(row),
        author: row["author"].as_str().map(str::to_owned),
        description,
        genres,
        status,
    })
}
pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let id = story(path)?;
        let data = get(&format!("/{id}/chapters"))?;
        let index = &data["data"];
        if index["story"]["slug"] != id || !public(&index["story"]) {
            return Err(DENIED.into());
        }
        let mut dates = vec![];
        for row in array(&index["chapters"])? {
            if !public(row) || row.get("content_locked").is_some_and(|v| v != false) {
                continue;
            }
            let number = row["number"].as_f64().ok_or(BAD)? as f32;
            if !number.is_finite() {
                return Err(BAD.into());
            }
            let label = required(&row["title"])
                .map(str::to_owned)
                .unwrap_or_else(|_| number.to_string());
            chapters.push(chapter(
                path,
                slug(required(&row["slug"])?)?,
                &label,
                Some(number),
            )?);
            dates.push(row["published_at"].as_str().unwrap_or_default().to_owned());
        }
        upload_dates(&mut chapters, &dates);
        chapters.sort_by(|a, b| {
            b.number
                .partial_cmp(&a.number)
                .unwrap_or(std::cmp::Ordering::Equal)
        })
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}
pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let data = get(&format!("/{}/chapters/{}", story(path)?, slug(id)?))?;
    let entry = &data["data"];
    if !public(entry)
        || entry["content_locked"] != false
        || entry.get("slug").is_some_and(|v| v != id)
        || entry
            .get("content_gating_message")
            .is_some_and(|v| !v.is_null() && v.as_str() != Some(""))
    {
        return Err(DENIED.into());
    }
    let pages = array(&entry["content"])?;
    if pages.is_empty() {
        return Err(DENIED.into());
    }
    let mut urls = vec![];
    for page in pages {
        let url = required(page)?;
        origin(url)?;
        urls.push(url.to_owned())
    }
    Ok(Images::Direct(urls))
}
