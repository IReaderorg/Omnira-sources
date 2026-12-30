// SPDX-License-Identifier: Apache-2.0
//! Public title and viewer fields from Keiyoushi src/ja/zerosumonline.
use crate::{reader::*, wire::Message};
use omnira_source_sdk::{host::request::Request, simple::encode_query_component as encode};

const API: &str = "https://api.zerosumonline.com/api/v1";
const SORT: [(&str, &str); 3] = [
    ("更新日が新しい順", "date"),
    ("作品名順", "title"),
    ("著者名順", "author"),
];

pub fn filters() -> Vec<FilterDef> {
    vec![FilterDef::Select {
        id: "sort".into(),
        label: "並び順".into(),
        options: SORT.iter().map(|(label, _)| (*label).into()).collect(),
    }]
}

// No client headers, bearer, cookies, redirects or retries. The empty viewer
// POST still needs explicit write approval for the exact API origin.
fn request(method: &str, endpoint: &str, query: &str) -> ResultOf<Vec<u8>> {
    let path = format!("{API}/{endpoint}");
    let mut req = Request::new(method, format!("{path}?{query}"));
    req.bytes = true;
    let response = req.send()?;
    if response.final_url != path {
        return Err(DENIED.into());
    }
    match response.status {
        200 => Ok(response.bytes),
        401 | 403 => Err(DENIED.into()),
        404 | 410 => Err("source.removed".into()),
        429 => Err("source.rate_limited".into()),
        _ => Err("source.unavailable".into()),
    }
}

fn tag(path: &str) -> ResultOf<&str> {
    let slug = path.strip_prefix("detail/").ok_or(DENIED)?;
    if slug.is_empty()
        || slug.len() > 256
        || !slug
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_'))
    {
        return Err(DENIED.into());
    }
    Ok(slug)
}

pub fn validate(path: &str) -> ResultOf<()> {
    tag(path).map(|_| ())
}

fn title(row: &Message<'_>) -> ResultOf<BookItem> {
    let path = format!("detail/{}", row.text(2)?.ok_or(BAD)?);
    validate(&path)?;
    let mut item = book(&path, row.text(3)?.ok_or(BAD)?, row.text(8)?)?;
    item.author = row.text(5)?.filter(|v| !v.is_empty()).map(str::to_owned);
    Ok(item)
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut page = BookPage {
        books: Vec::new(),
        has_next_page: false,
    };
    if n != 1 {
        return Ok(page);
    }
    let data = if q.is_empty() {
        let choice = filter_text(filters, "sort");
        let sort = if mode == "search" && !choice.is_empty() {
            SORT.iter()
                .find(|(s, _)| *s == choice)
                .ok_or(UNSUPPORTED)?
                .1
        } else {
            "date"
        };
        request("GET", "list", &format!("category=series&sort={sort}"))?
    } else {
        request("GET", "search", &format!("keyword={}", encode(q)))?
    };
    let list = Message::parse(&data)?;
    for entry in list.rows(3) {
        page.books.push(title(&entry?)?);
    }
    Ok(page)
}

fn fetch_title(path: &str) -> ResultOf<Vec<u8>> {
    request("GET", "title", &format!("tag={}", encode(tag(path)?)))
}

fn selected<'a>(view: &Message<'a>, path: &str) -> ResultOf<Message<'a>> {
    let row = view.message(2)?;
    if row.text(2)? != Some(tag(path)?) {
        return Err(BAD.into());
    }
    Ok(row)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let bytes = fetch_title(path)?;
    let row = selected(&Message::parse(&bytes)?, path)?;
    let item = title(&row)?;
    Ok(BookDetails {
        key: item.key,
        title: item.title,
        author: item.author,
        cover_url: item.cover_url,
        description: row.text(7)?.map(str::to_owned),
        status: None,
        genres: vec![],
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let mut page = ChapterPage {
        chapters: vec![],
        has_next_page: false,
    };
    if n != 1 {
        return Ok(page.into());
    }
    let bytes = fetch_title(path)?;
    let view = Message::parse(&bytes)?;
    let work = title(&selected(&view, path)?)?;
    for result in view.rows(3).rev() {
        let row = result?;
        let id = i32::try_from(row.number(1)?).map_err(|_| BAD)?;
        if id <= 0 {
            return Err(BAD.into());
        }
        let mut item = chapter(path, &id.to_string(), row.text(2)?.ok_or(BAD)?, None)?;
        let seconds = i64::try_from(row.number(4)?).map_err(|_| BAD)?;
        if seconds > 0 {
            item.date_upload = Some(seconds.checked_mul(1000).ok_or(BAD)?);
        }
        page.chapters.push(item);
    }
    if page.chapters.is_empty() {
        return Err("source.unavailable".into());
    }
    Ok(Index {
        page,
        publication: Publication::titled(&work.title),
    })
}

pub fn images(_: &Selection<'_>, id: &str) -> ResultOf<Images> {
    // This ID must also belong to the freshly retrieved title index.
    let id = decimal(id)?;
    let bytes = request("POST", "viewer", &format!("chapter_id={id}"))?;
    let mut urls = vec![];
    for row in Message::parse(&bytes)?.rows(5) {
        if let Some(url) = row?.text(1)?.filter(|s| !s.is_empty()) {
            if urls.len() >= 1024 {
                return Err(LIMIT.into());
            }
            origin(url)?;
            urls.push(url.to_owned());
        }
    }
    if urls.is_empty() {
        return Err(BAD.into());
    }
    Ok(Images::Direct(urls))
}
