// SPDX-License-Identifier: GPL-3.0-or-later
use crate::{BASE, Title, number, public_text};
use europe_video::{Fail, Result, get, https, text};
use omnira_regional_video::web::{field, rows};
use omnira_source_sdk::protocol::{BookDetails, BookItem, BookPage};
use std::collections::BTreeSet;

fn poster(src: &str) -> Option<String> {
    let path = src.strip_prefix(BASE).unwrap_or(src);
    let relative = path.strip_prefix('/')?;
    if relative.starts_with('/') || relative.contains(['?', '#', '%', ':']) {
        return None;
    }
    let url = format!("{BASE}/{relative}");
    https(&url)?;
    Some(url)
}

pub fn list(url: &str, selector: &str, kind: Option<&str>) -> Result<BookPage> {
    let html = get(url)?;
    let selector =
        film_controls::public_control(&format!("{selector}:not([data-adult],[data-nsfw],.adult)"));
    let cards = rows(
        &html,
        &selector,
        &[
            ("", "data-type"),
            ("", "data-id"),
            ("", "data-title"),
            ("", "data-img"),
        ],
        256,
    )?;
    let mut books = Vec::new();
    let mut seen = BTreeSet::new();
    for row in cards {
        let Some(ty @ ("movie" | "series")) = field(&row, 0) else {
            continue;
        };
        let Some(id) = field(&row, 1).filter(|id| number(id)) else {
            continue;
        };
        let Some(label) = field(&row, 2).and_then(public_text) else {
            continue;
        };
        if kind.is_some_and(|expected| expected != ty)
            || !seen.insert((ty.to_owned(), id.to_owned()))
        {
            continue;
        }
        // This is a stable guest identity. HTTP is always the published PHP
        // operation below, never the query-free work key.
        books.push(BookItem {
            key: format!("{BASE}/{ty}/{id}"),
            title: label.to_owned(),
            author: None,
            cover_url: field(&row, 3).and_then(poster),
        });
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

pub fn load(title: Title<'_>) -> Result<(BookDetails, String)> {
    let Title { kind, id } = title;
    let path = format!("/{kind}.php?id={id}");
    let url = format!("{BASE}{path}");
    let html = get(&url)?;
    let restricted = concat!(
        "form input[type=password],.paywall,.locked,.premium,.adult,[data-adult=true],[data-nsfw=true],",
        "[data-premium=true],[data-locked=true],",
        "[data-encrypted],[data-drm],[data-requires-login],[itemprop=isAccessibleForFree][content=false]"
    );
    if !rows(&html, restricted, &[("", "class")], 64)?.is_empty() {
        return Err(Fail::Permission);
    }
    for row in rows(&html, "link[rel=canonical]", &[("", "href")], 2)? {
        let href = field(&row, 0).ok_or(Fail::Stale)?;
        if href != path && href != url {
            return Err(Fail::Stale);
        }
    }
    let (root, heading, description, image) = if kind == "movie" {
        ("main", "h1", "div:last-child > p", "div:nth-child(2) img")
    } else {
        ("section.bento-card", "h2", "p", "img")
    };
    let headings = rows(
        &html,
        root,
        &[
            (heading, ""),
            (description, ""),
            (image, "src"),
            ("", "data-id"),
            ("", "data-type"),
        ],
        2,
    )?;
    let [row] = headings.as_slice() else {
        return Err(Fail::Unavailable);
    };
    if field(row, 3).is_some_and(|value| value != id)
        || field(row, 4).is_some_and(|value| value != kind)
    {
        return Err(Fail::Stale);
    }
    let label = field(row, 0)
        .and_then(public_text)
        .ok_or(Fail::Unavailable)?;
    Ok((
        BookDetails {
            key: format!("{BASE}/{kind}/{id}"),
            title: label.to_owned(),
            description: field(row, 1)
                .and_then(|s| text(s, 16384))
                .map(str::to_owned),
            cover_url: field(row, 2).and_then(poster),
            author: None,
            genres: Vec::new(),
            status: None,
        },
        html,
    ))
}
