// SPDX-License-Identifier: Apache-2.0
//! Public KMMovies catalog. Extractor choices carry an opaque file ID.
//! Only an explicitly selected index may visit its linked episode list.
mod index;
mod options;
#[path = "../../../../../../extractors/mediafire_public/src/page.rs"]
mod page;
#[path = "../../../../../../extractors/sendnow_public/src/routes.rs"]
pub mod routes;

use omnira_regional_video::{
    Guest, Site,
    web::{self, Result, field, rows},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    protocol::{BookDetails, BookItem, BookPage},
};
use std::collections::BTreeSet;

struct Catalog;
omnira_source_sdk::export_extended_source!(Guest<Catalog, 4>);

const EPISODES: &str = "https://episodes.magiclinks.lol";

fn protected(value: &str) -> bool {
    value.contains("18+")
        || value
            .to_ascii_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .any(|part| {
                matches!(
                    part,
                    "adult"
                        | "xxx"
                        | "nsfw"
                        | "unrated"
                        | "uncensored"
                        | "porn"
                        | "trailer"
                        | "preview"
                        | "teaser"
                        | "sample"
                        | "login"
                        | "premium"
                        | "paid"
                        | "locked"
                        | "drm"
                        | "password"
                        | "combined"
                        | "bundle"
                        | "pack"
                        | "archive"
                )
            })
}

fn public_path(path: &str) -> Result<&str> {
    web::route(path).map_err(|_| Failure::Permission)?;
    if path.len() > 162
        || path.ends_with(".json")
        || path.ends_with(".html")
        || protected(path)
        || path.trim_end_matches('/').split('/').count() > 3
        || matches!(
            path.split('/').next(),
            Some(
                "page"
                    | "category"
                    | "genre"
                    | "year"
                    | "tag"
                    | "author"
                    | "search"
                    | "trending"
                    | "feed"
                    | "wp-content"
                    | "wp-json"
            )
        )
    {
        return Err(Failure::Permission);
    }
    Ok(path)
}

fn image(value: &str) -> Option<String> {
    let local = value
        .strip_prefix(Catalog::BASE)
        .unwrap_or(value)
        .strip_prefix('/')?;
    if local.is_empty()
        || local.len() > 1024
        || local.starts_with('/')
        || local.contains("..")
        || local.contains(['?', '#', ':', '\\'])
        || local.chars().any(char::is_whitespace)
    {
        return None;
    }
    Some(format!("{}/{local}", Catalog::BASE))
}

fn listing(url: &str, search: bool) -> Result<BookPage> {
    let html = page::get_text(Catalog::BASE, url)?;
    let selector = if search {
        "article.movie-card"
    } else {
        "div.recent-grid article.movie-card"
    };
    let mut keys = BTreeSet::new();
    let mut result = web::empty();
    for row in rows(
        &html,
        selector,
        &[
            ("a[href]", "href"),
            ("h3.movie-title", ""),
            ("", "aria-label"),
            ("img.poster", "src"),
            ("img.poster", "data-src"),
            ("div.meta-row", ""),
        ],
        256,
    )? {
        let (Some(href), Some(title)) = (field(&row, 0), field(&row, 1).or_else(|| field(&row, 2)))
        else {
            continue;
        };
        let path = match href.strip_prefix(Catalog::BASE) {
            Some(tail) => match tail.strip_prefix('/') {
                Some(local) => local,
                None => continue,
            },
            None => href.strip_prefix('/').unwrap_or(href),
        };
        if public_path(path).is_err()
            || protected(title)
            || title.len() > 512
            || title.chars().any(char::is_control)
            || field(&row, 5).is_some_and(protected)
            || !keys.insert(path.to_owned())
        {
            continue;
        }
        result.books.push(BookItem {
            key: format!("{}/{path}", Catalog::BASE),
            title: title.to_owned(),
            cover_url: field(&row, 3).or_else(|| field(&row, 4)).and_then(image),
            author: None,
        });
    }
    result.has_next_page =
        !search && !rows(&html, "nav.pager a.next[href]", &[("", "href")], 1)?.is_empty();
    Ok(result)
}

fn article(path: &str) -> Result<String> {
    let url = format!("{}/{}", Catalog::BASE, public_path(path)?);
    let html = page::request_page(Catalog::BASE, &url)?;
    if !rows(
        &html,
        "input[type=password],form[data-premium]",
        &[("", "type")],
        1,
    )?
    .is_empty()
    {
        return Err(Failure::Permission);
    }
    Ok(html)
}

fn details(path: &str, html: &str) -> Result<BookDetails> {
    let info = rows(
        html,
        "html",
        &[
            ("h1.hero-title", ""),
            ("meta[property='og:title']", "content"),
            ("img.hero-poster", "src"),
            ("meta[property='og:image']", "content"),
            ("div.hero-description", ""),
            ("div.hero-meta-row", ""),
        ],
        1,
    )?;
    let row = info.first().ok_or(Failure::InvalidResponse)?;
    let title = field(row, 0)
        .or_else(|| field(row, 1).and_then(|v| v.split(" - ").next()))
        .filter(|v| v.len() <= 512 && !v.chars().any(char::is_control))
        .ok_or(Failure::InvalidResponse)?;
    if protected(title) || field(row, 5).is_some_and(protected) {
        return Err(Failure::Permission);
    }
    let mut genres = Vec::new();
    for row in rows(
        html,
        "div.about-meta-box a[href*='/genre/']",
        &[("", "")],
        48,
    )? {
        if let Some(v) = field(&row, 0).filter(|v| v.len() <= 96) {
            if protected(v) {
                return Err(Failure::Permission);
            }
            if !genres.iter().any(|tag| tag == v) {
                genres.push(v.to_owned());
            }
        }
    }
    Ok(BookDetails {
        key: format!("{}/{path}", Catalog::BASE),
        title: title.to_owned(),
        description: field(row, 4).filter(|v| v.len() <= 8192).map(str::to_owned),
        cover_url: field(row, 2).or_else(|| field(row, 3)).and_then(image),
        author: None,
        status: None,
        genres,
    })
}

impl Site for Catalog {
    const ID: &'static str = "org.omnira.hi.kmmovies";
    const NAME: &'static str = "KMMovies";
    const LANG: &'static str = "hi";
    const BASE: &'static str = "https://kmmovies.casa";
    const INFO: &'static str = "फ़िल्म और सीरीज़ खोजें। हर सर्वर और फ़ाइल सेवा की अनुमति अलग है।";
    const HTML: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("latest", "हाल ही में जोड़ी गई"),
        ("trending", "लोकप्रिय"),
        ("movies", "फ़िल्में"),
        ("tv-series", "टीवी सीरीज़"),
        ("bollywood", "बॉलीवुड"),
        ("hollywood", "हॉलीवुड"),
        ("south", "दक्षिण भारतीय"),
        ("dual-audio", "दो भाषाओं में"),
        ("kdrama", "कोरियाई धारावाहिक"),
        ("anime", "ऐनिमे"),
        ("4k", "4K"),
    ];

    fn origins() -> Vec<String> {
        vec![Self::BASE.into(), EPISODES.into()]
    }

    fn list(section: &str, number: u32) -> Result<BookPage> {
        let mut url = format!("{}/", Self::BASE);
        match section {
            "latest" => {}
            "trending" => url.push_str("trending/"),
            _ => url.push_str(&format!("category/{section}/")),
        }
        if number != 1 {
            url.push_str(&format!("page/{number}/"));
        }
        listing(&url, false)
    }

    fn search(query: &str, page: u32) -> Result<BookPage> {
        if page != 1 {
            return Ok(web::empty());
        }
        listing(&web::query(&format!("{}/", Self::BASE), "s", query)?, true)
    }

    fn kind(path: &str) -> Result<&'static str> {
        public_path(path).map(|_| "mixed")
    }

    fn details(path: &str) -> Result<BookDetails> {
        details(path, &article(path)?)
    }

    fn episodes(request: &Request) -> Result<Page> {
        let path = &request.work_key;
        let body = article(path)?;
        let book = details(path, &body)?;
        index::selected(request, &body, &book.title)
    }

    fn links(request: &Request, handle: &str, provider: &str) -> Result<Page> {
        options::selected(request, handle, provider)
    }
}
