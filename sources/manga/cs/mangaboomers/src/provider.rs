use crate::{SITE, reader::*};
use serde_json::json;
use std::collections::BTreeMap;

const WORK: &str = "read/m/";

#[derive(Default)]
pub struct MangaBoomers;

impl Profile for MangaBoomers {
    const RELATIVE_PREFIX: Option<&'static str> = Some(WORK);
}

pub fn filters() -> Vec<FilterDef> {
    [
        ("genres", "Žánry (oddělené čárkami)"),
        ("type", "Typ"),
        ("state", "Stav překladu"),
    ]
    .into_iter()
    .map(|(id, label)| FilterDef::Text {
        id: id.into(),
        label: label.into(),
    })
    .collect()
}

fn id(path: &str) -> ResultOf<u32> {
    let digits = if let Some(raw) = path.strip_prefix(WORK) {
        if raw.len() > 1 && raw.starts_with('0') {
            return Err(DENIED.into());
        }
        raw
    } else {
        // Preserve the original public locator on existing library records.
        path.strip_prefix("read?m=").ok_or(DENIED)?
    };
    decimal(digits)?.parse().map_err(|_| DENIED.into())
}

pub fn validate(path: &str) -> ResultOf<()> {
    id(path).map(|_| ())
}

// Browser links can put the current chapter before the work. Only the
// numeric work id is allowed to select an API request.
fn linked_work(query: &str) -> ResultOf<u32> {
    let mut work = None;
    for pair in query.split('#').next().ok_or(DENIED)?.split('&') {
        if let Some(raw) = pair.strip_prefix("m=") {
            if work.is_some() {
                return Err(DENIED.into());
            }
            work = Some(id(&format!("read?m={raw}"))?);
        }
    }
    work.ok_or_else(|| DENIED.into())
}

// The JSON API publishes both root-relative and document-relative paths.
// Dot prefixes are relative to the site root, never the API request path.
fn asset(raw: &str) -> ResultOf<String> {
    let raw = raw.trim();
    if raw.starts_with("./") || raw.starts_with("../") {
        let url = omnira_source_sdk::host::utilities::join(&format!("{SITE}/"), raw)?;
        if origin(&url)? != SITE {
            return Err(DENIED.into());
        }
        return Ok(url);
    }
    image(SITE, raw)
}

fn thumbnail(row: &Value) -> Option<String> {
    let url = asset(row["thumbnail"].as_str()?).ok()?;
    cover(Some(&url))
}

fn genres(filters: &[FilterValue]) -> ResultOf<Vec<Value>> {
    let selected = filter_text(filters, "genres");
    if selected.is_empty() {
        return Ok(vec![]);
    }
    let options = post_json("api/optionsForSearch", json!({}))?;
    let tags = array(&options["tags"])?;
    let mut result = vec![];
    for name in selected.split(',').map(|s| s.trim().to_lowercase()) {
        let tag = tags
            .iter()
            .find(|t| t["name"].as_str().is_some_and(|s| s.to_lowercase() == name))
            .ok_or(UNSUPPORTED)?;
        result.push(json!({"id": tag["id"].as_u64().ok_or(BAD)?}));
    }
    Ok(result)
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    if n > 1 {
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    if let Some(query) = q.strip_prefix(&format!("{SITE}/read?")) {
        return Ok(one_book(details(&format!(
            "{WORK}{}",
            linked_work(query)?
        ))?));
    }
    let data = match mode {
        "popular" => post_json("api/popularmangalist", json!({}))?,
        "latest" => post_json("api/newmangalist", json!({}))?,
        _ => post_json("api/searchManga", json!({"genres": genres(filters)?}))?,
    };
    let query = q.to_lowercase();
    let matches = |key: &str, value: &Value| {
        let option = filter_text(filters, key);
        mode != "search" || option.is_empty() || value.as_str().map(str::trim) == Some(option)
    };
    for row in array(if mode == "search" {
        &data["mangas"]
    } else {
        &data
    })? {
        let name = required(&row["name"])?;
        if name.to_lowercase().contains(&query)
            && matches("type", &row["type"])
            && matches("state", &row["translateState"])
        {
            let key = format!("{WORK}{}", row["id"].as_u64().ok_or(BAD)?);
            validate(&key)?;
            books.push(BookItem {
                key,
                title: name.to_owned(),
                author: None,
                cover_url: thumbnail(row),
            });
        }
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let number = id(path)?;
    let data = post_json("api/mangaInfo", json!({"mangaId": number}))?;
    if data["id"].as_u64() != Some(number.into()) {
        return Err(BAD.into());
    }
    let mut genres = vec![];
    if !data["genres"].is_null() {
        for item in array(&data["genres"])? {
            genres.push(required(&item["name"])?.to_string());
        }
    }
    let value = |key: &str| {
        data[key]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    genres.extend(value("type"));
    let mut text = vec![];
    if let Some(body) = value("description") {
        let doc = Node::parse(&body)?;
        text.extend(
            doc.select("p")?
                .iter()
                .map(Node::text)
                .filter(|s| !s.is_empty()),
        );
        if text.is_empty() {
            text.push(doc.text());
        }
    }
    text.extend(value("originalName"));
    text.extend(value("alternateNames"));
    if let Some(state) = value("state") {
        text.push(format!("Stav originálu: {state}"));
    }
    Ok(BookDetails {
        key: if path.starts_with(WORK) {
            path.to_owned()
        } else {
            format!("{SITE}/{path}")
        },
        title: required(&data["name"])?.into(),
        author: value("author"),
        description: (!text.is_empty()).then(|| text.join("\n\n")),
        cover_url: thumbnail(&data),
        genres,
        status: value("translateState").map(|state| match state.to_lowercase().as_str() {
            "překládá se" => "Ongoing".into(),
            "dokončeno" => "Completed".into(),
            "hiatus" | "pozastaveno" => "On hiatus".into(),
            "zrušeno" => "Cancelled".into(),
            _ => state,
        }),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let data = xhr_json(&format!("{SITE}/api/chapterdata?mangaId={}", id(path)?))?;
        let mut seen = BTreeMap::new();
        for group in array(&data)? {
            for row in array(&group["chapters"])? {
                let key = row["id"].as_u64().ok_or(BAD)?;
                let raw = required(&row["nameFixed"])?;
                if let Some(previous) = seen.insert(key, raw) {
                    if previous != raw {
                        return Err(BAD.into());
                    }
                    continue;
                }
                if seen.len() > 4096 {
                    return Err(LIMIT.into());
                }
                let number = raw.parse::<f32>().ok();
                let name = if number.is_some() {
                    format!("{raw}. kapitola")
                } else {
                    raw.into()
                };
                chapters.push(chapter(path, &key.to_string(), &name, number)?);
            }
        }
        chapters.reverse();
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, part: &str) -> ResultOf<Images> {
    let data = xhr_json(&format!(
        "{SITE}/api/pagedata?mangaId={}&chapterId={}",
        id(path)?,
        decimal(part)?
    ))?;
    let mut urls = vec![];
    for page in array(&data["pages"])? {
        urls.push(asset(required(&page["image"])?)?);
    }
    if urls.is_empty() {
        return Err(BAD.into());
    }
    Ok(Images::Direct(urls))
}
