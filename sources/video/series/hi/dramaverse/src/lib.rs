// SPDX-License-Identifier: Apache-2.0
//! DramaVerse public article controls. Direct files and exact installed extractors
//! under the selected article and episode. No external link exchanges.
#[path = "../../../../multi/hi/skymovieshd/src/article.rs"]
mod article;
#[path = "../../../../multi/hi/skymovieshd/src/registered.rs"]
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

const SECTIONS: bool = false;
const CLEAR: &str = concat!(
    ":not([data-paid]):not([data-premium]):not([data-locked]):not([data-protected])",
    ":not([data-login]):not([data-authorization]):not([disabled]):not([aria-disabled='true'])",
    ":not([onclick]):not([hidden]):not([data-drm]):not([data-license]):not([data-key])",
    ":not([data-referer]):not([data-cookie]):not([data-headers]):not([data-encrypted])"
);

struct Registration;
impl Web for Registration {
    const ID: &'static str = "org.omnira.hi.dramaverse";
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const KEY: &'static str = "dramaverse";
    const NAME: &'static str = "DramaVerse";
    const LANG: &'static str = "hi";
    const BASE: &'static str = "https://mydverse.com";
    const INFO: &'static str = "कोरियाई और चीनी ड्रामा के सीधे उपलब्ध एपिसोड देखें।";

    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("latest", "नवीनतम"),
        ("korean", "कोरियाई ड्रामा"),
        ("chinese", "चीनी ड्रामा"),
        ("all-drama-list", "सभी ड्रामा"),
    ];

    fn list(section: &str, page: u32) -> Result<BookPage> {
        let root = match section {
            "latest" => format!("{}/", Self::BASE),
            "korean" | "chinese" | "all-drama-list" => format!("{}/{section}/", Self::BASE),
            _ => return Err(Failure::Unsupported),
        };
        let url = if page == 1 {
            root
        } else {
            format!("{root}page/{page}/")
        };
        catalog(&url, Some(page + 1))
    }

    fn search(query: &str, page: u32) -> Result<BookPage> {
        if page > 1 || article::exclude(query) {
            return Ok(web::empty());
        }
        catalog(&web::query(&format!("{}/", Self::BASE), "s", query)?, None)
    }

    fn kind(path: &str) -> Result<&'static str> {
        let slug = web::route(path)?.trim_end_matches('/');
        if slug.contains(['/', '.'])
            || article::exclude(slug)
            || matches!(slug, "korean" | "chinese" | "all-drama-list" | "upcoming")
        {
            return Err(Failure::Permission);
        }
        Ok("series")
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        let mut info = web::info::<Self>(
            path,
            body,
            &[
                ("h1.entry-title,h1.post-title,h1.pTtl", ""),
                (".entry-content p,.post-body p", ""),
                (
                    ".post-thumb img,.entry-content img,.post-body img",
                    "data-src",
                ),
                ("h1.entry-title", ""),
                (".post-thumb img,.entry-content img,.post-body img", "src"),
            ],
            None,
        )?;
        if article::exclude(&info.title) {
            return Err(Failure::Permission);
        }
        if let Some((title, _)) = info.title.split_once('|') {
            info.title = title.trim().to_owned();
        }
        if info.title.is_empty() {
            return Err(Failure::InvalidResponse);
        }
        Ok(info)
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

fn catalog(url: &str, next: Option<u32>) -> Result<BookPage> {
    let body = web::fetch::<Registration>(url)?;
    let mut out = web::empty();
    let mut keys = BTreeSet::new();
    let rows = web::rows(
        &body,
        "li.post-item,article.item-list,div.post-element,a.post-thumb",
        &[
            ("h2.post-title a,h3.post-title a", "href"),
            ("", "href"),
            ("a.post-thumb", "href"),
            ("h2.post-title a,h3.post-title a", ""),
            ("", "aria-label"),
            ("img", "alt"),
            ("img", "data-src"),
            ("img", "src"),
        ],
        256,
    )?;
    for row in rows {
        let Some(path) = (0..3).find_map(|n| web::field(&row, n)) else {
            continue;
        };
        let Some(raw) = (3..6).find_map(|n| web::field(&row, n)) else {
            continue;
        };
        let title = raw.split('|').next().unwrap_or("").trim();
        if !article::exclude(raw)
            && let Some(item) = web::item::<Registration>(
                path,
                title,
                web::field(&row, 6).or_else(|| web::field(&row, 7)),
            )
            && keys.insert(item.key.clone())
        {
            out.books.push(item);
        }
    }
    if let Some(page) = next {
        out.has_next_page = !out.books.is_empty()
            && !web::rows(
                &body,
                &format!("a[rel=next],a[href$='/page/{page}/']"),
                &[("", "href")],
                1,
            )?
            .is_empty();
    }
    Ok(out)
}

fn article_rows(path: &str, body: &str) -> Result<(String, Vec<Row>)> {
    let title = Registration::details(path, body)?.title;
    let groups = !web::rows(body, "div.EpItem", &[("", "id")], 512)?.is_empty();
    let selector = if groups {
        format!("div.EpItem,div.EpItem a[href]{CLEAR}")
    } else {
        format!(":is(#postBody,.entry-content,.post-body) a[href]{CLEAR}")
    };
    let rows = web::rows(
        body,
        &selector,
        &[
            ("", "href"),
            ("", ""),
            (".EpName", ""),
            ("", "hreflang"),
            ("", "type"),
        ],
        512,
    )?;
    let mut episode = None;
    let mut files = vec![];
    for row in rows {
        let Some(url) = web::field(&row, 0) else {
            episode = web::field(&row, 2)
                .filter(|s| !article::exclude(s))
                .map(|s| {
                    if s.bytes().all(|b| b.is_ascii_digit()) {
                        format!("Episode {s}")
                    } else {
                        s.to_owned()
                    }
                });
            continue;
        };
        if groups && episode.is_none() {
            continue;
        }
        if !registered::control(url)
            || [
                "xcloud",
                "terabox",
                "blogspot.",
                "sohojgyan.",
                "workers.dev",
            ]
            .iter()
            .any(|v| url.to_ascii_lowercase().contains(v))
        {
            continue;
        }
        let label = web::field(&row, 1).unwrap_or_default();
        let ep = episode.as_deref().unwrap_or_default();
        files.push(vec![
            Some(url.to_owned()),
            Some(format!("{ep} {label}")),
            row[3].clone(),
            row[4].clone(),
            None,
        ]);
    }
    Ok((title, files))
}
