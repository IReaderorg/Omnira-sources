use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const LIST: Select<'static> = Select {
    id: "list",
    label: "List",
    options: &[
        ("人気 TOP100", "articles/rank"),
        ("トレンド TOP100", "articles/trend"),
        ("エロ漫画", "categories/4"),
        ("エロ同人誌", "categories/2"),
        ("アーティストCG", "categories/1"),
        ("画像集", "categories/6"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![LIST.definition()]
}

pub fn validate(path: &str) -> ResultOf<()> {
    decimal(path.strip_prefix("articles/").ok_or(DENIED)?).map(|_| ())
}

fn source_list(raw: &str, n: u32) -> ResultOf<(String, u32)> {
    let (path, query) = raw.split_once('?').unwrap_or((raw, ""));
    let (kind, key) = path.trim_end_matches('/').split_once('/').ok_or(DENIED)?;
    match kind {
        "categories" | "tags" | "artists" | "groups" | "parodies" | "characters" => {
            decimal(key)?;
        }
        "articles" if matches!(key, "rank" | "trend" | "search") => {}
        _ => return Err(DENIED.into()),
    }
    let mut start: u32 = 1;
    let mut list = format!("{kind}/{key}");
    for pair in query.split('&') {
        if let Some(page) = pair.strip_prefix("page=") {
            start = page.parse().map_err(|_| BAD)?;
        } else if let Some(q) = pair.strip_prefix("keyword=")
            && key == "search"
            && !q.contains(['?', '#'])
            && !list.contains('?')
        {
            list.push_str(&format!("?keyword={q}"));
        }
    }
    if !(1..=10000).contains(&start) {
        return Err(LIMIT.into());
    }
    Ok((list, start + n - 1))
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let (mut path, page) = if let Some(raw) = q.strip_prefix(&format!("{SITE}/")) {
        let path = raw.split('?').next().ok_or(BAD)?.trim_end_matches('/');
        if validate(path).is_ok() {
            return Ok(one_book(details(path)?));
        }
        source_list(raw, n)?
    } else if !q.is_empty() {
        (format!("articles/search?keyword={}", encode(q)), n)
    } else {
        let route = match mode {
            "popular" => "articles/rank",
            "latest" => "categories/4",
            _ => LIST.selected(filters)?.unwrap_or("articles/rank"),
        };
        (route.into(), n)
    };
    if page > 1 {
        let join = if path.contains('?') { '&' } else { '?' };
        path.push_str(&format!("{join}page={page}"));
    }
    let doc = document(&format!("{SITE}/{path}"))?;
    let mut books = vec![];
    for link in doc.select(".gallery-list > a.gallery-item")? {
        let path = href(&link)?;
        validate(&path)?;
        books.push(book(
            &path,
            &field(&link, ".gallery-item-ttl")?.ok_or(BAD)?,
            attr(&link, "img", "src")?.as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: doc.select_first("a.next")?.is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut artist = None;
    let mut group = None;
    let mut genres = vec![];
    let pages = doc.select(".article-page-list > img")?;
    let mut lines = vec![format!("{}ページ", pages.len())];
    for row in doc.select(".detail-tags")? {
        let name = field(&row, ".tag-ttl")?.ok_or(BAD)?;
        let values: Vec<_> = row.select("a.tag")?.iter().map(Node::text).collect();
        if values.is_empty() {
            continue;
        }
        match name.as_str() {
            "サークル" => group = Some(values.join(", ")),
            "作者" => artist = Some(values.join(", ")),
            "内容" => genres = values,
            _ => lines.push(format!("{name} {}", values.join(", "))),
        }
    }
    Ok(BookDetails {
        key,
        title: field(&doc, "h1.detail-ttl")?.ok_or(BAD)?,
        genres,
        description: Some(lines.join("\n")),
        author: group.or(artist),
        status: Some("Completed".into()),
        cover_url: cover(pages.first().and_then(|img| img.attr("src")).as_deref()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    crate::oneshot::chapters(path, n, "Chapter")
}

pub fn images(path: &str, _: &str) -> ResultOf<Images> {
    crate::oneshot::gallery(path, "h1.detail-ttl", ".article-page-list > img", "src")
}
