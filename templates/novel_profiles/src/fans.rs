// Adapted from the public novel sources in IReader-extensions.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use super::*;

// Rewayah Fans and Rewayat Fans publish different WordPress archives.
pub fn fans<P: Profile>(net: bool, feed: &str, n: u32, query: Option<&str>) -> R<BookPage> {
    const ALL: &str =
        "/%d9%82%d8%a7%d8%a6%d9%85%d8%a9-%d8%a7%d9%84%d8%b1%d9%88%d8%a7%d9%8a%d8%a7%d8%aa";
    const DONE: &str = "/%d8%a7%d9%84%d8%b1%d9%88%d8%a7%d9%8a%d8%a7%d8%aa-%d8%a7%d9%84%d9%85%d9%83%d8%aa%d9%85%d9%84%d8%a9/";
    let (path, max) = match (query, feed) {
        (Some(q), _) => (format!("/page/{n}/?s={}", encode(q)), 5),
        (_, "latest") => (
            if n == 1 {
                "/".into()
            } else {
                format!("/page/{n}/")
            },
            if net { 1 } else { 10 },
        ),
        (_, "all") => (
            if n == 1 {
                format!("{ALL}/")
            } else {
                format!("{ALL}/{n}/")
            },
            if net { 1 } else { 6 },
        ),
        (_, "completed") => (DONE.into(), 1),
        _ => return Err(INVALID.into()),
    };
    if n > max {
        return Err(INVALID.into());
    }
    let html = P::get(&path)?.body;
    let selector = match (net, feed) {
        (true, "latest") => "figure.wp-block-image, figure.wp-block-media-text__media",
        (true, _) => "figure.wp-block-image",
        (_, "all") => ".entry-content figure.wp-block-image",
        _ => ".entry-content > figure.wp-block-image",
    };
    // Rewayahfans.kt uses a different caption for search. A figure can
    // contain both a book caption and an unrelated navigation link.
    let link = if net && query.is_some() {
        ".wp-element-caption a[href]"
    } else {
        "figcaption a[href]"
    };
    let fields = [
        (link, ""),
        (link, "href"),
        ("a[href]", "href"),
        ("img[data-permalink]", "data-permalink"),
        ("img", "data-src"),
        ("img", "data-lazy-src"),
        ("img", "src"),
        (link, "title"),
    ];
    let mut books = Vec::new();
    for row in utilities::html_rows(&html, selector, &fields, 512)? {
        let Some(key) = (1..=if net { 3 } else { 1 }).find_map(|i| P::key(field(&row, i)).ok())
        else {
            continue;
        };
        let Some(title) = optional(field(&row, 0))
            .or_else(|| optional(field(&row, 7)))
            .or_else(|| {
                let path = key.strip_prefix(P::BASE)?.split('?').next()?;
                decode_slug(path.trim_end_matches('/').rsplit('/').next()?)
            })
        else {
            continue;
        };
        let cover_url = (4..=6).find_map(|i| fans_cover::<P>(field(&row, i)));
        books.push(BookItem {
            key,
            title,
            author: None,
            cover_url,
        });
    }
    // A WordPress pager can end sooner than the upstream fetcher's cap.
    // Never follow a URL from the page. Only recognize the next search route.
    if let Some(q) = query
        && n < max
    {
        let doc = Node::parse(&html)?;
        if doc.select_first("nav.pagination .page-numbers")?.is_some() {
            let expected = P::key(&format!("/page/{}/?s={}", n + 1, encode(q)))?;
            let next = doc
                .select(concat!(
                    "nav.pagination a.page-numbers[href]",
                    ":not(.disabled, .disabled *, [aria-disabled=true], [aria-disabled=true] *, ",
                    "[hidden], [hidden] *, [aria-hidden=true], [aria-hidden=true] *)"
                ))?
                .iter()
                .any(|node| {
                    node.attr("href")
                        .and_then(|url| P::key(&url).ok())
                        .as_deref()
                        == Some(&expected)
                });
            return Ok(catalog_page(books, next));
        }
    }
    Ok(book_page(books, n < max))
}

pub fn fans_chapter<P: Profile>(key: &str, after_spacer: bool) -> R<Vec<Part>> {
    let doc = reader_document(&P::get(key)?.body)?;
    if doc.select_first(".post-password-form")?.is_some() {
        return Err("source.authentication".into());
    }
    if doc
        .select_first("#challenge-form, #cf-challenge-running")?
        .is_some()
    {
        return Err("source.verification".into());
    }
    // On the .net site the spacer separates the introduction from the chapter.
    // A WordPress group can contain several paragraphs between direct siblings.
    let selectors: &[&str] = if after_spacer {
        &[
            ".entry-content .wp-block-spacer ~ p",
            ".entry-content .wp-block-spacer ~ .wp-block-group p",
        ]
    } else {
        &[".entry-content p"]
    };
    let paragraphs = selectors
        .iter()
        .map(|s| {
            visible_section(&format!(
                "{s}:not(nav *):not(aside *):not(.wp-block-buttons *)"
            ))
        })
        .collect::<Vec<_>>()
        .join(", ");
    selected::<P>(
        key,
        &doc,
        &reader_selector(&paragraphs),
        "script, style, button, iframe, [hidden], [aria-hidden=true], [aria-busy=true]",
    )
}

pub fn fans_cover<P: Profile>(raw: &str) -> Option<String> {
    let path = raw.split('?').next()?;
    let marker = format!("{}/wp-content/", P::BASE.strip_prefix("https://")?);
    if let Some((_, rest)) = path.split_once(&marker) {
        P::cover(&format!("/wp-content/{rest}"))
    } else {
        P::cover(raw)
    }
}
