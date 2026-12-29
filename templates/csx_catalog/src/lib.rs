// SPDX-License-Identifier: GPL-3.0-or-later
//! Standalone CSX article catalogs. No mirror bootstrap, challenge session,
// shortlink, remote configuration or download-button request.
mod details;
mod episodes;
mod guest;
mod playback;

pub use guest::Guest;
pub use playback::{binding, pages_binding};

// Share the public ID codec with the independent extractor, without
// linking its entry point, network implementation or permissions.
#[path = "../../../extractors/mediafire_public/src/reference.rs"]
pub mod mediafire;

// Reuse the exact public file-page registry used by the independently
// installed CSX extractors. It contains no network or account operations.
#[path = "../../../extractors/hubcloud_mov/src/reference.rs"]
pub mod file_pages;

use europe_video::{Fail, Result, decode, get, text};
use omnira_source_sdk::{
    capabilities::{Feature, HTML_ROWS},
    host::utilities,
    protocol::{BookItem, BookPage},
    simple::encode_query_component,
};
use serde::Deserialize;
use std::{collections::BTreeSet, marker::PhantomData};
use video_listings::{Catalog, ListingDetails};
pub use video_listings::{Resolver, Selection};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    Bolly,
    Drive,
    Mod,
    Vega,
}

pub trait Site {
    const ID: &'static str;
    const NAME: &'static str;
    const LANG: &'static str;
    const DESCRIPTION: &'static str;
    const PROFILE: Profile;
    const ORIGINS: &'static [&'static str];
    const SECTIONS: &'static [(&'static str, &'static str, &'static str)];
    // A file-host button or a metadata match alone is not a playback route.
    const RESOLVERS: &'static [Resolver] = &[];
}

pub struct Articles<S>(PhantomData<S>);

impl<S: Site> Catalog for Articles<S> {
    const ID: &'static str = S::ID;
    const NAME: &'static str = S::NAME;
    const LANGUAGE: &'static str = S::LANG;
    const DESCRIPTION: &'static str = S::DESCRIPTION;
    const ORIGINS: &'static [&'static str] = S::ORIGINS;
    const SECTIONS: &'static [(&'static str, &'static str, &'static str)] = S::SECTIONS;
    const FEATURES: &'static [Feature] = &[HTML_ROWS];
    const RESOLVERS: &'static [Resolver] = S::RESOLVERS;
    const ROUTE_EXTRACTORS: bool = !S::RESOLVERS.is_empty();

    fn browse(section: &str, page: u32) -> Result<BookPage> {
        let url = S::PROFILE.browse_url(S::ORIGINS[0], section, page);
        let body = get(&url)?;
        cards(S::PROFILE, S::ORIGINS[0], &body, page)
    }

    fn search(query: &str, page: u32) -> Result<BookPage> {
        let root = S::ORIGINS[0];
        let url = S::PROFILE.search_url(root, query, page)?;
        let body = get(&url)?;
        match S::PROFILE {
            Profile::Drive | Profile::Vega => hits(root, &body, page),
            Profile::Mod | Profile::Bolly => cards(S::PROFILE, root, &body, page),
        }
    }

    fn validate(path: &str) -> Result<()> {
        if article(path) {
            Ok(())
        } else {
            Err(Fail::Permission)
        }
    }

    fn load(path: &str) -> Result<ListingDetails> {
        let url = format!("{}/{path}", S::ORIGINS[0]);
        let body = get(&url)?;
        details::load::<S>(&url, &body)
    }

    fn load_playback(
        path: &str,
        routing: bool,
    ) -> Result<(ListingDetails, Option<video_listings::Offers>)> {
        playback::index::<S>(path, routing)
    }
}

impl Profile {
    fn browse_url(self, origin: &str, path: &str, page: u32) -> String {
        match self {
            Self::Bolly if page == 1 => format!("{origin}{path}"),
            Self::Bolly => format!("{origin}{path}page/{page}"),
            Self::Mod | Self::Drive => format!("{origin}{path}{page}"),
            Self::Vega => format!("{origin}{path}{page}/"),
        }
    }

    fn search_url(self, origin: &str, query: &str, page: u32) -> Result<String> {
        let encoded = encode_query_component(query);
        match self {
            Self::Bolly | Self::Mod => {
                if matches!(query, "." | "..") || query.contains(['/', '\\', '%']) {
                    return Err(Fail::InvalidResponse);
                }
                let suffix = if self == Self::Bolly { "/" } else { "" };
                Ok(format!("{origin}/search/{encoded}/page/{page}{suffix}"))
            }
            Self::Drive | Self::Vega => Ok(format!("{origin}/search.php?q={encoded}&page={page}")),
        }
    }
}

// Only ordinary, canonical article slugs become identities or load targets.
// In particular an intermediary query parameter never becomes a work key.
fn article(path: &str) -> bool {
    let slug = path.strip_suffix('/').unwrap_or(path);
    if path.len() > 256 || slug.split('/').count() > 6 {
        return false;
    }
    slug.split('/').all(|piece| {
        !piece.is_empty()
            && !matches!(
                piece.to_ascii_lowercase().as_str(),
                "wp-admin"
                    | "wp-json"
                    | "wp-content"
                    | "search"
                    | "page"
                    | "category"
                    | "redirect"
                    | "links"
                    | "link"
                    | "go"
                    | "dl"
                    | "download"
                    | "login"
            )
            && piece
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    })
}

fn same_site<'a>(root: &str, url: &'a str) -> Option<&'a str> {
    let path = url.strip_prefix(root).unwrap_or(url).strip_prefix('/')?;
    (!path.starts_with('/')).then_some(path)
}

fn thumbnail(root: &str, url: &str) -> Option<String> {
    let path = same_site(root, url.trim())?;
    if path.len() > 1024
        || !path.split('/').all(europe_video::identifier)
        || ![".jpg", ".jpeg", ".png", ".webp", ".avif"]
            .iter()
            .any(|ext| path.to_ascii_lowercase().ends_with(ext))
    {
        return None;
    }
    Some(format!("{root}/{path}"))
}

fn clean(value: &str, limit: usize) -> Option<String> {
    if value.len() > 2 * limit || value.contains("://") {
        return None;
    }
    let normalized = value.split_whitespace().collect::<Vec<_>>().join(" ");
    text(&normalized, limit).map(str::to_owned)
}

fn title(value: &str) -> Option<String> {
    let value = value.trim();
    clean(value.strip_prefix("Download ").unwrap_or(value), 512)
}

fn item(root: &str, href: &str, label: &str, cover_url: Option<String>) -> Option<BookItem> {
    let path = same_site(root, href.trim()).filter(|p| article(p))?;
    Some(BookItem {
        key: format!("{root}/{path}"),
        title: title(label)?,
        author: None,
        cover_url,
    })
}

fn finish(rows: usize, page: u32, items: impl Iterator<Item = BookItem>) -> Result<BookPage> {
    let mut seen = BTreeSet::new();
    let books: Vec<_> = items.filter(|b| seen.insert(b.key.clone())).collect();
    if rows > 0 && books.is_empty() {
        return Err(Fail::InvalidResponse);
    }
    Ok(BookPage {
        has_next_page: !books.is_empty() && page < 1000,
        books,
    })
}

fn cards(profile: Profile, root: &str, html: &str, page: u32) -> Result<BookPage> {
    let (css, link, label, image) = match profile {
        Profile::Bolly => ("div.post-cards > article", "a", ("a", "title"), "img"),
        Profile::Mod => ("div.post-cards > article", "a", ("a", "title"), "div > img"),
        Profile::Drive => ("#moviesGridMain > a", "", ("p", ""), "img"),
        Profile::Vega => ("div.movies-grid > a", "", ("img", "alt"), "img"),
    };
    let fields = [(link, "href"), label, (image, "src"), (image, "data-src")];
    let rows = utilities::html_rows(html, css, &fields, 256).map_err(|_| Fail::InvalidResponse)?;
    finish(
        rows.len(),
        page,
        rows.iter().filter_map(|row| {
            let field = |n: usize| row.get(n).and_then(Option::as_deref);
            let cover = field(2).and_then(|s| thumbnail(root, s)).or_else(|| {
                field(3)
                    .filter(|_| profile == Profile::Vega)
                    .and_then(|s| thumbnail(root, s))
            });
            item(root, field(0)?, field(1)?, cover)
        }),
    )
}

#[derive(Deserialize)]
struct Search {
    hits: Vec<Hit>,
}

#[derive(Deserialize)]
struct Hit {
    document: Document,
}

#[derive(Deserialize)]
struct Document {
    permalink: String,
    post_title: String,
    post_thumbnail: Option<String>,
}

fn hits(root: &str, body: &str, page: u32) -> Result<BookPage> {
    let search: Search = decode(body)?;
    if search.hits.len() > 256 {
        return Err(Fail::InvalidResponse);
    }
    finish(
        search.hits.len(),
        page,
        search.hits.into_iter().filter_map(|hit| {
            let doc = hit.document;
            let cover = doc
                .post_thumbnail
                .as_deref()
                .and_then(|s| thumbnail(root, s));
            item(root, &doc.permalink, &doc.post_title, cover)
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOT: &str = "https://catalog.example";

    #[test]
    fn pages_and_search_follow_each_sites_actual_suffixes() {
        assert_eq!(Profile::Bolly.browse_url(ROOT, "/", 1), format!("{ROOT}/"));
        assert_eq!(
            Profile::Bolly.browse_url(ROOT, "/anime/", 2),
            format!("{ROOT}/anime/page/2")
        );
        assert_eq!(
            Profile::Vega.browse_url(ROOT, "/page/", 3),
            format!("{ROOT}/page/3/")
        );
        assert_eq!(
            Profile::Drive.browse_url(ROOT, "/page/", 3),
            format!("{ROOT}/page/3")
        );
        assert_eq!(
            Profile::Mod.search_url(ROOT, "A & B", 2).unwrap(),
            format!("{ROOT}/search/A%20%26%20B/page/2")
        );
        assert_eq!(
            Profile::Vega.search_url(ROOT, "A&B", 2).unwrap(),
            format!("{ROOT}/search.php?q=A%26B&page=2")
        );
        assert!(Profile::Bolly.search_url(ROOT, "../", 1).is_err());
    }

    #[test]
    fn search_retains_only_public_articles_and_coalesces_duplicates() {
        let data = r#"{"hits":[
            {"document":{"permalink":"/show-1/","post_title":"Download Story","post_thumbnail":"https://other.example/cover.jpg"}},
            {"document":{"permalink":"https://catalog.example/show-1/","post_title":"Story"}},
            {"document":{"permalink":"https://elsewhere.example/a","post_title":"Offsite"}},
            {"document":{"permalink":"/go/?id=1","post_title":"Redirect"}}
        ]}"#;
        let page = hits(ROOT, data, 1).unwrap();
        assert!(page.has_next_page);
        assert_eq!(page.books.len(), 1);
        assert_eq!(page.books[0].title, "Story");
        assert_eq!(page.books[0].key, format!("{ROOT}/show-1/"));
        assert_eq!(page.books[0].cover_url, None);
        assert!(!hits(ROOT, r#"{"hits":[]}"#, 2).unwrap().has_next_page);
    }

    #[test]
    fn unsafe_article_paths_are_never_fetched() {
        for href in [
            "/wp-admin/test",
            "//foreign.example/show",
            "/./article",
            "/p%2fa",
            "/foo?go",
            "/article#link",
            "/download/",
            "/foo//bar",
            "https://catalog.example.net/title",
        ] {
            assert!(item(ROOT, href, "Title", None).is_none());
        }
        assert!(item(ROOT, "/download-field-notes-2024/", "Film", None).is_some());
    }
}
