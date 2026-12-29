use crate::{SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component as encode;

const API: &str = "https://01.komiku.asia/api/v2/comics";

pub fn filters() -> Vec<FilterDef> {
    [
        ("sort", "Sort"),
        ("status", "Status"),
        ("type", "Type"),
        ("genres", "Genre"),
    ]
    .into_iter()
    .map(|(id, label)| FilterDef::Text {
        id: id.into(),
        label: label.into(),
    })
    .collect()
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "manga/")
}

fn writers(row: &Value) -> Option<String> {
    let names = ["author", "artist"]
        .iter()
        .filter_map(|key| row[*key].as_str())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>();
    (!names.is_empty()).then(|| names.join(", "))
}

fn arguments(q: &str, filters: &[FilterValue]) -> ResultOf<String> {
    let mut url = if q.is_empty() {
        format!("{API}?")
    } else {
        format!("{API}/search?q={}&", encode(q))
    };
    if filters.iter().all(|v| v.value.trim().is_empty()) {
        return Ok(url);
    }
    let options = xhr_json(&format!("{API}/filters"))?;
    let sort = filter_text(filters, "sort");
    if let Some(sorts) = options["sorts"].as_array() {
        let match_sort = sorts.iter().find(|v| {
            if sort.is_empty() {
                v["key"] == "update"
            } else {
                v["label"] == sort || v["key"] == sort
            }
        });
        if let Some(value) = match_sort {
            url.push_str(&format!("sort={}&", encode(required(&value["key"])?)));
        } else if !sort.is_empty() {
            return Err(UNSUPPORTED.into());
        }
    } else if !sort.is_empty() {
        return Err(UNSUPPORTED.into());
    }
    for (parameter, list) in [
        ("status", "statuses"),
        ("type", "types"),
        ("genres", "genres"),
    ] {
        for value in filter_text(filters, parameter)
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty() && *s != "Semua")
        {
            if value == "ngoing" || !array(&options[list])?.iter().any(|v| v == value) {
                return Err(UNSUPPORTED.into());
            }
            url.push_str(&format!("{parameter}={}&", encode(value)));
        }
    }
    Ok(url)
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = ["/manga/", "/read/id/"]
        .iter()
        .find_map(|prefix| q.strip_prefix(SITE)?.strip_prefix(*prefix))
    {
        let path = format!("manga/{}", raw.split(['/', '?']).next().ok_or(DENIED)?);
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let url = match mode {
        "popular" => format!("{API}?sort=popular&"),
        "latest" => format!("{API}?sort=update&"),
        _ => arguments(q, filters)?,
    };
    let data = xhr_json(&format!("{url}page={n}"))?;
    let (rows, more) = if q.is_empty() {
        let items = if data["items"].is_null() {
            &[][..]
        } else {
            array(&data["items"])?
        };
        (
            items,
            data["page"].as_u64().unwrap_or(0) < data["totalPages"].as_u64().unwrap_or(0),
        )
    } else {
        let rows = array(&data)?;
        (rows, !rows.is_empty())
    };
    let mut books = vec![];
    for row in rows {
        let path = format!("manga/{}", required(&row["slug"])?);
        validate(&path)?;
        let mut item = book(&path, required(&row["title"])?, row["coverUrl"].as_str())?;
        item.author = writers(row);
        books.push(item);
    }
    Ok(BookPage {
        books,
        has_next_page: more,
    })
}

fn comic(path: &str) -> ResultOf<Value> {
    let slug = path
        .strip_prefix("manga/")
        .ok_or(DENIED)?
        .trim_end_matches('/');
    let row = xhr_json(&format!("{API}/{slug}"))?;
    if row["slug"] != slug {
        return Err(DENIED.into());
    }
    Ok(row)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = comic(path)?;
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: required(&row["title"])?.into(),
        author: writers(&row),
        cover_url: cover(row["coverUrl"].as_str()),
        description: row["synopsis"].as_str().map(str::to_owned),
        status: row["comicStatus"].as_str().map(str::to_owned),
        genres: row["genres"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect(),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let id = comic(path)?["id"].as_u64().ok_or(BAD)?;
    let list = xhr_json(&format!("{API}/{id}/chapters"))?;
    let mut chapters = vec![];
    for row in array(&list)? {
        let chapter_id = row["id"].as_u64().ok_or(BAD)?;
        let n = row["n"].as_f64();
        let fallback = n.map(|v| format!("Chapter {v}")).unwrap_or_default();
        let title = row["title"].as_str().unwrap_or(&fallback);
        chapters.push(chapter(
            path,
            &format!("{id}/{chapter_id}"),
            title,
            n.map(|v| v as f32),
        )?);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let (parent, child) = id.split_once('/').ok_or(DENIED)?;
    let row = xhr_json(&format!(
        "{API}/{}/chapters/id/{}",
        decimal(parent)?,
        decimal(child)?
    ))?;
    if row["id"].as_u64().ok_or(BAD)?.to_string() != child {
        return Err(DENIED.into());
    }
    let mut urls = vec![];
    for page in array(&row["pages"])? {
        urls.push(image(SITE, required(&page["url"])?)?);
    }
    Ok(Images::Direct(urls))
}
