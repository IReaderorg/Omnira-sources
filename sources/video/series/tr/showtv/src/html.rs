// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared public catalog projections for broadcaster sites.
use crate::{
    ORIGINS,
    catalog::{get, text},
    direct,
};
use omnira_source_sdk::{
    capabilities::Failure,
    host::utilities::html_rows,
    protocol::{BookDetails, BookItem, BookPage},
};
type Row = Vec<Option<String>>;

pub fn path(raw: &str) -> Option<&str> {
    let path = raw
        .strip_prefix(ORIGINS[0])
        .unwrap_or(raw)
        .strip_prefix('/')?
        .trim_end_matches('/');
    (path.len() <= 172 && path.split('/').all(|p| direct::slug(p, 112))).then_some(path)
}

pub fn rows(body: &str, selector: &str, cols: &[(&str, &str)]) -> Result<Vec<Row>, Failure> {
    html_rows(body, selector, cols, 2048).map_err(|_| Failure::InvalidResponse)
}

pub fn value(row: &Row, cols: &[usize]) -> Option<String> {
    cols.iter()
        .find_map(|&i| text(row.get(i)?.as_deref()?))
        .map(str::to_owned)
}

pub fn preview(s: &str) -> bool {
    let folded = s.to_lowercase();
    [
        "fragman",
        "tanıtım",
        "tanitim",
        "yakında",
        "yakinda",
        "ozelvideo",
        "ön izleme",
        "sneak-peek",
        "trailer",
        "teaser",
    ]
    .iter()
    .any(|part| folded.contains(part))
}

pub fn card(work: &str, title: String, image: Option<String>) -> Option<BookItem> {
    crate::identify(work).ok()?;
    if preview(&title) {
        return None;
    }
    Some(BookItem {
        key: format!("{}/{work}", ORIGINS[0]),
        title,
        cover_url: image.as_deref().and_then(direct::home_href),
        author: None,
    })
}

fn fold(s: &str) -> String {
    s.replace('İ', "i").replace('I', "ı").to_lowercase()
}

pub fn listing(urls: Vec<String>, search: Option<&str>, local: bool) -> Result<BookPage, Failure> {
    let needle = search.filter(|_| local).map(fold);
    let mut books = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for url in urls {
        let body = get(&format!("{}{url}", ORIGINS[0]))?;
        for book in crate::cards(&body)? {
            if let Some(q) = &needle
                && !fold(&book.title).contains(q)
                && !book.key.contains(q)
            {
                continue;
            }
            if seen.insert(book.key.clone()) {
                books.push(book);
            }
            if books.len() > 256 {
                return Err(Failure::InvalidResponse);
            }
        }
    }
    if books.is_empty() && search.is_none() {
        return Err(Failure::Unavailable);
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

pub fn details(key: &str, _: &str) -> Result<BookDetails, Failure> {
    let body = get(key)?;
    let info = rows(
        &body,
        "html",
        &[
            ("meta[property='og:title']", "content"),
            ("h1,h2.title", ""),
            ("meta[property='og:image']", "content"),
            (
                "meta[property='og:description'],meta[name=description]",
                "content",
            ),
        ],
    )?;
    let row = info.first().ok_or(Failure::InvalidResponse)?;
    let headline = value(row, &[0, 1]).ok_or(Failure::InvalidResponse)?;
    let title = headline
        .split('|')
        .next()
        .and_then(text)
        .ok_or(Failure::InvalidResponse)?;
    Ok(BookDetails {
        key: key.to_string(),
        title: title.into(),
        author: None,
        cover_url: value(row, &[2]).as_deref().and_then(direct::home_href),
        description: value(row, &[3]),
        genres: vec![],
        status: None,
    })
}

pub fn number(s: &str) -> Option<u32> {
    let n = s.parse().ok()?;
    (1..=999_999).contains(&n).then_some(n)
}
