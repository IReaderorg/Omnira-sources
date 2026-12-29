//! Keiyoushi MonochromeCMS. Keep version and page count out of saved keys.
use crate::{API, SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component;

pub fn filters() -> Vec<FilterDef> {
    vec![]
}

fn uuid(id: &str) -> ResultOf<&str> {
    if id.len() != 36
        || !id.bytes().enumerate().all(|(n, b)| match n {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_hexdigit(),
        })
    {
        return Err(DENIED.into());
    }
    Ok(id)
}

pub fn validate(path: &str) -> ResultOf<()> {
    uuid(path.strip_prefix("manga/").ok_or(DENIED)?).map(|_| ())
}

fn card(row: &Value) -> ResultOf<BookItem> {
    let id = uuid(required(&row["id"])?)?;
    let version = row["version"].as_u64().ok_or(BAD)?;
    let cover = format!("{API}/media/{id}/cover.jpg?version={version}");
    let mut item = book(
        &format!("manga/{id}"),
        required(&row["title"])?,
        Some(&cover),
    )?;
    item.author = row["author"].as_str().map(str::to_owned);
    Ok(item)
}

pub fn catalog(_: &str, q: &str, n: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    if let Some(id) = q.strip_prefix(&format!("{SITE}/manga/")) {
        if n == 1 {
            let path = format!("manga/{}", uuid(id.trim_end_matches('/'))?);
            let item = card(&json(&format!("{API}/{path}"))?)?;
            if item.key != format!("{SITE}/{path}") {
                return Err(DENIED.into());
            }
            books.push(item);
        }
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    let url = format!(
        "{API}/manga?limit=10&offset={}&title={}",
        10 * (n - 1),
        encode_query_component(q)
    );
    let data = json(&url)?;
    for row in array(&data["results"])? {
        books.push(card(row)?);
    }
    let offset = data["offset"].as_u64().ok_or(BAD)?;
    let limit = data["limit"].as_u64().ok_or(BAD)?;
    let end = offset
        .saturating_mul(limit)
        .saturating_add(books.len() as u64);
    Ok(BookPage {
        has_next_page: !books.is_empty() && data["total"].as_u64().ok_or(BAD)? > end,
        books,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let row = json(&format!("{API}/{path}"))?;
    let item = card(&row)?;
    Ok(BookDetails {
        key: item.key,
        title: item.title,
        author: item.author,
        cover_url: item.cover_url,
        description: row["description"].as_str().map(str::to_owned),
        genres: vec![],
        status: match row["status"].as_str() {
            Some("ongoing" | "hiatus") => Some("Ongoing".into()),
            Some("completed" | "cancelled") => Some("Completed".into()),
            _ => None,
        },
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let rows = json(&format!("{API}/{path}/chapters"))?;
        for row in array(&rows)? {
            let number = row["number"].as_f64().ok_or(BAD)?;
            let volume = row["volume"]
                .as_u64()
                .map(|v| format!("Vol {v} "))
                .unwrap_or_default();
            let digits = format!("{number:.2}");
            let mut title = format!(
                "{volume}Chapter {}",
                digits.trim_end_matches('0').trim_end_matches('.')
            );
            if let Some(name) = row["name"].as_str().filter(|s| !s.is_empty()) {
                title.push_str(&format!(" - {name}"));
            }
            if let Some(group) = row["scanGroup"].as_str().filter(|s| !s.is_empty()) {
                title.push_str(&format!(" [{group}]"));
            }
            chapters.push(chapter(
                path,
                uuid(required(&row["id"])?)?,
                &title,
                Some(number as f32),
            )?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, id: &str) -> ResultOf<Images> {
    let rows = json(&format!("{API}/{path}/chapters"))?;
    let row = array(&rows)?.iter().find(|r| r["id"] == id).ok_or(DENIED)?;
    let length = row["length"]
        .as_u64()
        .filter(|n| (1..=1024).contains(n))
        .ok_or(LIMIT)?;
    let version = row["version"].as_u64().ok_or(BAD)?;
    Ok(Images::Direct(
        (1..=length)
            .map(|n| format!("{API}/media/{id}/{n}.jpg?version={version}"))
            .collect(),
    ))
}
