//! Keiyoushi MinoTruyen.kt, Filters.kt and Dto.kt. Fixed public API only.
//! Never discover alternate hosts from scripts or use protected fallbacks.
use crate::{API, SITE, next::props, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const CATEGORY: Select<'static> = Select {
    id: "category",
    label: "MinoTruyen",
    options: &[
        ("MinoTruyen Manga", "manga"),
        ("MinoTruyen Comics", "comics"),
        ("MinoTruyen Hentai", "hentai"),
    ],
};
pub fn filters() -> Vec<FilterDef> {
    vec![
        CATEGORY.definition(),
        FilterDef::Text {
            id: "tags".into(),
            label: "Thể loại".into(),
        },
    ]
}

fn split(path: &str) -> ResultOf<(&str, &str)> {
    let (category, id) = path.split_once("/books/").ok_or(DENIED)?;
    if !CATEGORY.options.iter().any(|(_, c)| *c == category) {
        return Err(DENIED.into());
    }
    Ok((category, decimal(id)?))
}
pub fn validate(path: &str) -> ResultOf<()> {
    split(path).map(|_| ())
}

fn check_category(row: &Value, category: &str) -> ResultOf<()> {
    if row.get("category").is_some_and(|c| c != category) {
        return Err(DENIED.into());
    }
    Ok(())
}

fn card(row: &Value, category: &str) -> ResultOf<BookItem> {
    check_category(row, category)?;
    let id = row["bookId"].as_u64().ok_or(BAD)?;
    let path = format!("{category}/books/{id}");
    validate(&path)?;
    book(
        &path,
        required(&row["info"]["title"])?,
        row["cover"]["imageUrl"].as_str(),
    )
}

pub fn catalog(_: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let selected = CATEGORY.selected(filters)?;
    if q.contains("://") {
        let raw = local_path(q)?;
        let mut fields = raw.trim_end_matches('/').split('/');
        let category = fields.next().ok_or(DENIED)?;
        if selected.is_some_and(|s| s != category) || fields.next() != Some("books") {
            return Err(DENIED.into());
        }
        let path = format!("{category}/books/{}", fields.next().ok_or(DENIED)?);
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let category = selected.unwrap_or("manga");
    let mut route = format!("{API}/api/books?take=24&page={n}&category={category}");
    if !q.is_empty() {
        route.push_str(&format!("&q={}", encode(q)))
    }
    let labels = filter_text(filters, "tags").trim();
    if !labels.is_empty() {
        let list = xhr_json(&format!("{API}/api/books/tags?take=50&category={category}"))?;
        let tags = array(&list["data"]["tags"])?;
        for term in labels.split(',').map(str::trim).filter(|t| !t.is_empty()) {
            let id = tags
                .iter()
                .find(|t| t["name"] == term)
                .and_then(|t| t["tagId"].as_u64())
                .ok_or(UNSUPPORTED)?;
            route.push_str(&format!("&includeTags={id}"));
        }
    }
    let data = xhr_json(&route)?;
    let rows = array(&data["data"]["books"])?;
    if rows.len() > 24 {
        return Err(LIMIT.into());
    }
    Ok(BookPage {
        books: rows
            .iter()
            .map(|row| card(row, category))
            .collect::<ResultOf<_>>()?,
        has_next_page: data["meta"]["pageCount"].as_u64().ok_or(BAD)? > u64::from(n),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let (category, id) = split(path)?;
    let data = xhr_json(&format!("{API}/api/books/{id}"))?;
    let row = &data["data"]["book"];
    let item = card(row, category)?;
    if item.key != format!("{SITE}/{path}") {
        return Err(DENIED.into());
    }
    let authors = row["authors"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v["author"]["name"].as_str())
        .collect::<Vec<_>>();
    let genres = row["tags"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v["name"].as_str().map(str::to_owned))
        .collect();
    Ok(BookDetails {
        key: item.key,
        title: item.title,
        author: (!authors.is_empty()).then(|| authors.join(", ")),
        status: None,
        cover_url: item.cover_url,
        description: row["description"].as_str().map(str::to_owned),
        genres,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let (category, id) = split(path)?;
    let mut chapters = vec![];
    let mut dates = vec![];
    if n == 1 {
        let data = xhr_json(&format!("{API}/api/books/{id}/chapters?order=desc"))?;
        check_category(&data["data"], category)?;
        for row in array(&data["data"]["chapters"])? {
            check_category(row, category)?;
            if row
                .get("bookId")
                .is_some_and(|v| v.as_u64().map(|k| k.to_string()).as_deref() != Some(id))
            {
                return Err(DENIED.into());
            }
            if row.get("isLocked").is_some_and(|v| v != false) {
                continue;
            }
            let key = row["chapterId"].as_u64().ok_or(BAD)?.to_string();
            let number = required(&row["chapterNumber"])?;
            let fallback = format!("Chapter {number}");
            let title = required(&row["title"]).unwrap_or(&fallback);
            chapters.push(chapter(path, decimal(&key)?, title, number.parse().ok())?);
            dates.push(row["createdAt"].as_str().unwrap_or_default().to_owned());
        }
    }
    upload_dates(&mut chapters, &dates);
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

fn direct(servers: &Value) -> ResultOf<String> {
    let servers = array(servers)?;
    // Check every alternative before selecting a server for this page.
    if servers
        .iter()
        .any(|s| !s["drmData"].is_null() || !s["drm_data"].is_null())
    {
        return Err(UNSUPPORTED.into());
    }
    let mut first = None;
    for server in servers {
        let url = image(SITE, required(&server["imageUrl"])?)?;
        let host = origin(&url)?;
        if !host.contains("ibyteimg.com") {
            return Ok(url);
        }
        if first.is_none() {
            first = Some(url)
        }
    }
    first.ok_or_else(|| UNSUPPORTED.into())
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let (category, book_id) = split(path)?;
    let doc = document(&format!("{SITE}/{path}/{}", decimal(id)?))?;
    let row = props(&doc, |v| {
        v["chapterId"].is_number() && v["images"].is_array()
    })
    .map_err(|_| UNSUPPORTED)?;
    if row["chapterId"].as_u64().ok_or(BAD)?.to_string() != id
        || row.get("isLocked").is_some_and(|v| v != false)
        || row
            .get("bookId")
            .is_some_and(|v| v.as_u64().map(|i| i.to_string()).as_deref() != Some(book_id))
    {
        return Err(DENIED.into());
    }
    check_category(&row, category)?;
    let mut pages = std::collections::BTreeMap::new();
    for page in array(&row["images"])? {
        if !page["drmData"].is_null() || !page["drm_data"].is_null() {
            return Err(UNSUPPORTED.into());
        }
        let order = page["order"].as_u64().ok_or(BAD)?;
        if pages.insert(order, direct(&page["servers"])?).is_some() {
            return Err(BAD.into());
        }
    }
    if pages.is_empty() {
        return Err(UNSUPPORTED.into());
    }
    Ok(Images::Direct(pages.into_values().collect()))
}
