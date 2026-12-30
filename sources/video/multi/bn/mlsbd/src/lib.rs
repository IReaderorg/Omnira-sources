// SPDX-License-Identifier: Apache-2.0
//! Redowan-CloudStream@c9d14515cf4cba26c1843a8b0e5cd22f3da289b6
//! Mlsbd/src/main/kotlin/com/redowan/MlsbdProvider.kt. Public HTML fallback and download section behavior independently implemented. No upstream source included.
//! Also BDIX-ftp-server-CloudStream@c250079a779337f32af31525cf8a00eca5d880ac, MlsbdProvider.kt.
//! No bundled host adapters, session data or generated links.
#[path = "../../../hi/skymovieshd/src/article.rs"]
mod article;
#[path = "../../../hi/skymovieshd/src/registered.rs"]
pub mod registered;
use omnira_regional_video::{
    Guest,
    web::{self, Episode, Hosted, Result, Row, Web},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    protocol::{BookDetails, BookPage},
    templates::media::Edition,
    templates::playback::Links,
};
use std::collections::BTreeSet;

const SECTIONS: bool = true;
const CLEAR: &str = concat!(
    ":not([data-paid]):not([data-premium]):not([data-locked]):not([data-protected])",
    ":not([data-login]):not([data-authorization]):not([disabled]):not([aria-disabled='true'])",
    ":not([onclick]):not([hidden]):not([data-drm]):not([data-license]):not([data-key])",
    ":not([data-referer]):not([data-cookie]):not([data-headers]):not([data-encrypted])"
);

struct Registration;
impl Web for Registration {
    const ID: &'static str = "org.omnira.bn.mlsbd";
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const KEY: &'static str = "mlsbd";
    const NAME: &'static str = "MLSBD";
    const LANG: &'static str = "bn";
    const BASE: &'static str = "https://mlsbd.co";
    const INFO: &'static str =
        "সিনেমা ও সিরিজ খুঁজুন। সরাসরি ভিডিও এবং স্পষ্ট পর্ব নম্বর থাকলে সেগুলো বেছে নিন।";

    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("latest", "Latest Movies"),
        ("bangla-dubbed", "Bangla Dubbed"),
        ("dual-audio-movies", "Multi Audio Movies"),
        ("tv-series", "TV Series"),
        ("foreign-language-film", "Foreign Language Film"),
        ("bollywood-movies", "Bollywood Movies"),
        ("bangla-movies", "Bengali Movies"),
        ("hollywood-movies", "Hollywood Movies"),
        ("natok-teleflim", "Natok & Telefilm"),
    ];

    fn list(section: &str, n: u32) -> Result<BookPage> {
        let mut url = format!("{}/", Self::BASE);
        if section != "latest" {
            url.push_str(&format!("category/{section}/"));
        }
        if n > 1 {
            url.push_str(&format!("page/{n}/"));
        }
        cards(&url, Some(n + 1))
    }

    fn search(query: &str, n: u32) -> Result<BookPage> {
        if n != 1 || article::exclude(query) {
            return Ok(web::empty());
        }
        cards(&web::query(&format!("{}/", Self::BASE), "s", query)?, None)
    }

    fn kind(path: &str) -> Result<&'static str> {
        let slug = web::route(path)?.trim_end_matches('/');
        if slug.is_empty()
            || slug.contains('/')
            || !slug.contains('-')
            || slug.ends_with(".json")
            || slug.ends_with(".html")
            || slug.starts_with("wp-")
        {
            return Err(Failure::InvalidResponse);
        }
        article::kind(path)
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        for row in web::rows(
            body,
            ".post-meta, .category, h1, .single-post-title, .name, .category-unrated, .category-1816",
            &[("", ""), ("", "class")],
            64,
        )? {
            if web::field(&row, 0).is_some_and(article::exclude)
                || web::field(&row, 1)
                    .is_some_and(|v| article::exclude(v) || v.contains("category-1816"))
            {
                return Err(Failure::Permission);
            }
        }
        web::info::<Self>(
            path,
            body,
            &[
                (".single-post-title", ""),
                (".storyline, .details", ""),
                ("img.aligncenter", "src"),
                (".name", ""),
            ],
            Some(".post-meta .category"),
        )
    }

    fn episodes(path: &str, body: &str) -> Result<Vec<Episode>> {
        registered::episodes(path, body)
    }

    fn playable(target: &str) -> bool {
        article::playable(target)
    }

    fn load(target: &str, links: &mut Links) -> Result<()> {
        article::load(target, links)
    }

    fn selection(request: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        registered::select(request, edition, target)
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 4>);

fn cards(url: &str, more: Option<u32>) -> Result<BookPage> {
    let body = web::fetch::<Registration>(url)?;
    let mut page = web::empty();
    let mut seen = BTreeSet::new();
    for row in web::rows(
        &body,
        "div.single-post:not(.category-unrated):not(.category-1816)",
        &[
            (".thumb > a", "href"),
            (".post-title", ""),
            (".thumb img", "src"),
            ("", ""),
            ("a[href*='/category/unrated/']", "href"),
        ],
        256,
    )? {
        let (Some(url), Some(title)) = (web::field(&row, 0), web::field(&row, 1)) else {
            continue;
        };
        if article::exclude(title)
            || web::field(&row, 3).is_some_and(article::exclude)
            || web::field(&row, 4).is_some()
        {
            continue;
        }
        if let Some(book) = web::item::<Registration>(url, title, web::field(&row, 2))
            && seen.insert(book.key.clone())
        {
            page.books.push(book);
        }
    }
    if let Some(next) = more {
        let selector = format!("a.next.page-numbers, a[rel=next], a[href$='/page/{next}/']");
        page.has_next_page =
            !page.books.is_empty() && !web::rows(&body, &selector, &[("", "href")], 16)?.is_empty();
    }
    Ok(page)
}

fn article_rows(path: &str, html: &str) -> Result<(String, Vec<Row>)> {
    let title = Registration::details(path, html)?.title;
    // Include section boundaries in document order. A second heading closes
    // the previous episode even when it has no usable links.
    let selector = format!(
        ".post-content .post-section-title:not([href]), .post-content a.Dbtn[href]:not(.watch){CLEAR}"
    );
    let mut anchors = web::rows(
        html,
        &selector,
        &[
            ("", "href"),
            ("", ""),
            ("", "hreflang"),
            ("", "type"),
            ("", "class"),
        ],
        256,
    )?;
    anchors.retain(|row| {
        web::field(row, 0).is_none()
            || web::field(row, 4).is_some_and(|v| {
                v.split_whitespace()
                    .any(|token| matches!(token, "hd" | "sd" | "hevc"))
            })
    });
    Ok((title, anchors))
}
