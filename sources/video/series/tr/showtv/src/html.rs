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

// The lazy attributes used by the broadcasters often coexist with a pixel
// or a CDN URL outside the current grant. Check candidates independently.
pub fn poster(raw: &str) -> Option<String> {
    let url = direct::home_href(raw.trim())?;
    let (stem, _) = url.rsplit('/').next()?.rsplit_once('.')?;
    if matches!(
        stem.to_ascii_lowercase().as_str(),
        "pixel"
            | "blank"
            | "lazy"
            | "placeholder"
            | "empty"
            | "spacer"
            | "transparent"
            | "altyazi"
            | "dublaj"
            | "tr-flag"
            | "en-flag"
    ) {
        return None;
    }
    Some(url)
}

fn image(fields: &[Option<String>]) -> Option<String> {
    let (attrs, extra) = fields.split_at(10);
    attrs
        .iter()
        .flatten()
        .find_map(|s| poster(s))
        .or_else(|| {
            extra[..2]
                .iter()
                .flatten()
                .flat_map(|s| s.split(','))
                .find_map(|entry| poster(entry.split_ascii_whitespace().next()?))
        })
        .or_else(|| {
            let style = extra[2].as_deref()?;
            let raw = style.split_once("url(")?.1.split_once(')')?.0;
            poster(raw.trim().trim_matches(['"', '\'']))
        })
}

pub fn card_rows(
    body: &str,
    selector: &str,
    fields: &[(&str, &str)],
) -> Result<Vec<(Row, Option<String>)>, Failure> {
    // host.html_rows v1 accepts twelve fields. Reuse the same selector and
    // immutable document so the secondary projection stays in card order.
    let mut cols = fields.to_vec();
    cols.extend([
        ("img", "data-src"),
        ("img", "data-original"),
        ("img", "data-lazy-src"),
    ]);
    let primary = rows(body, selector, &cols)?;
    let secondary = rows(
        body,
        selector,
        &[
            ("img", "data-wpfc-original-src"),
            ("img", "data-lazy"),
            ("img", "data-bg"),
            ("img", "data-background"),
            ("img", "data-image"),
            ("img", "data-poster"),
            ("img", "src"),
            ("img", "data-srcset"),
            ("img", "srcset"),
            ("img", "style"),
        ],
    )?;
    if primary.len() != secondary.len() {
        return Err(Failure::InvalidResponse);
    }
    Ok(primary
        .into_iter()
        .zip(secondary)
        .map(|(mut row, extra)| {
            row.extend(extra);
            let cover = image(&row[fields.len()..]);
            row.truncate(fields.len());
            (row, cover)
        })
        .collect())
}

pub fn card(work: &str, title: String, image: Option<String>) -> Option<BookItem> {
    crate::identify(work).ok()?;
    if preview(&title) {
        return None;
    }
    Some(BookItem {
        key: format!("{}/{work}", ORIGINS[0]),
        title,
        cover_url: image,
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
        cover_url: value(row, &[2]).as_deref().and_then(poster),
        description: value(row, &[3]),
        genres: vec![],
        status: None,
    })
}

pub fn number(s: &str) -> Option<u32> {
    let n = s.parse().ok()?;
    (1..=999_999).contains(&n).then_some(n)
}

#[cfg(test)]
mod poster_tests {
    use super::*;

    #[test]
    fn lazy_images_use_only_granted_paths() {
        let mut fields = vec![None; 13];
        fields[0] = Some("https://elsewhere.example.test/poster.jpg".into());
        fields[9] = Some("/pixel.GIF".into());
        fields[11] = Some("//outside.example.test/1.jpg 1x, /large.webp 2x".into());
        fields[12] = Some("background-image: url('/art.jpg')".into());
        assert_eq!(image(&fields), Some(format!("{}/large.webp", ORIGINS[0])));
        fields[11] = None;
        assert_eq!(image(&fields), Some(format!("{}/art.jpg", ORIGINS[0])));
        assert!(poster("/../elsewhere.jpg").is_none());
    }
}
