// SPDX-License-Identifier: Apache-2.0
//! KatDrama. Follow a single expressly linked local archive when needed.
//! Direct controls on the post take priority over further lookup.
#[path = "../../skymovieshd/src/article.rs"]
mod article;
#[path = "../../skymovieshd/src/registered.rs"]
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
    ":not([data-referer]):not([data-cookie]):not([data-headers]):not([data-encrypted])",
);

struct Registration;
impl Web for Registration {
    const ID: &'static str = "org.omnira.hi.katdrama";
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const KEY: &'static str = "katdrama";
    const NAME: &'static str = "KatDrama";
    const LANG: &'static str = "hi";
    const BASE: &'static str = "https://katdrama.org";
    const INFO: &'static str = "हिन्दी डब ड्रामा और फ़िल्में खोजें। साफ़ एपिसोड नंबर और सीधे फ़ाइल विकल्प।";

    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("latest", "नवीनतम"),
        ("korean-drama-hindi-dubbed", "कोरियाई"),
        ("chinese-drama-hindi-dubbed", "चीनी"),
        ("movies", "फ़िल्में"),
        ("japanese-drama", "जापानी"),
        ("japanese-drama-hindi-dubbed", "जापानी हिन्दी डब"),
        ("thai-drama-hindi-dubbed", "थाई"),
        ("turkish-drama-hindi-dubbed", "तुर्की"),
        ("colombian-drama", "कोलंबियाई"),
        ("philippines-drama", "फ़िलिपीन्स"),
    ];

    fn list(section: &str, page: u32) -> Result<BookPage> {
        let root = if section == "latest" {
            format!("{}/", Self::BASE)
        } else if Self::LISTS.iter().any(|(id, _)| *id == section) {
            format!("{}/category/{section}/", Self::BASE)
        } else {
            return Err(Failure::Unsupported);
        };
        let url = if page == 1 {
            root
        } else {
            format!("{root}page/{page}/")
        };
        catalog(&url, section == "latest" && page == 1, false)
    }

    fn search(query: &str, page: u32) -> Result<BookPage> {
        if page != 1 || article::exclude(query) {
            return Ok(web::empty());
        }
        let url = web::query(&format!("{}/", Self::BASE), "s", query)?;
        catalog(&url, false, true)
    }

    fn kind(path: &str) -> Result<&'static str> {
        let slug = web::route(path)?.strip_suffix('/').unwrap_or(path);
        if slug.contains(['/', '.']) || article::exclude(slug) {
            return Err(Failure::Permission);
        }
        match slug.split('-').any(|w| w.eq_ignore_ascii_case("movie")) {
            true => Ok("movie"),
            false => Ok("series"),
        }
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        let mut info = web::info::<Self>(
            path,
            body,
            &[
                ("h1.entry-title,h1.post-title,h1", ""),
                ("div.entry-content p", ""),
                ("meta[property='og:image']", "content"),
                ("h1", ""),
                (
                    "img.poster-img,div.entry-content img,img.wp-post-image",
                    "src",
                ),
            ],
            Some("div.tags a,a[rel=tag]"),
        )?;
        if article::exclude(&info.title) || info.genres.iter().any(|g| article::exclude(g)) {
            return Err(Failure::Permission);
        }
        info.title = info
            .title
            .trim_end_matches("| Complete")
            .trim()
            .trim_end_matches("– All Episodes")
            .trim_end_matches("- All Episodes")
            .trim()
            .to_owned();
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

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 3>);

fn catalog(url: &str, home: bool, search: bool) -> Result<BookPage> {
    let body = web::fetch::<Registration>(url)?;
    let selector = if home {
        "div.hero-slide,div.trending-slide,article.latest-card"
    } else if search {
        "article.latest-card,article.post"
    } else {
        "article.latest-card"
    };
    let mut out = web::empty();
    let mut seen = BTreeSet::new();
    for row in web::rows(
        &body,
        selector,
        &[
            (
                "h3.latest-title a,a.trending-poster-link,a.btn-watch,a.btn-primary",
                "href",
            ),
            ("h3.latest-title a,h2.hero-title", ""),
            ("div.trending-poster img", "alt"),
            ("div.latest-poster img,div.trending-poster img", "src"),
            ("div.latest-poster img", "data-src"),
        ],
        256,
    )? {
        let Some(path) = web::field(&row, 0) else {
            continue;
        };
        let Some(title) = web::field(&row, 1).or_else(|| web::field(&row, 2)) else {
            continue;
        };
        if article::exclude(title) {
            continue;
        }
        if let Some(item) = web::item::<Registration>(
            path,
            title,
            web::field(&row, 3).or_else(|| web::field(&row, 4)),
        ) && seen.insert(item.key.clone())
        {
            out.books.push(item);
        }
    }
    out.has_next_page = !search
        && !out.books.is_empty()
        && !web::rows(
            &body,
            "div.pagination a.next,a.next.page-numbers",
            &[("", "href")],
            1,
        )?
        .is_empty();
    Ok(out)
}

type Archives = BTreeSet<(String, Option<u32>)>;

fn controls(body: &str, fallback: Option<u32>) -> Result<(Vec<Row>, Archives)> {
    let root = if !web::rows(body, "div.entry-content", &[("", "id")], 2)?.is_empty() {
        "div.entry-content"
    } else {
        "article"
    };
    let selector = format!("{root} :is(h2,h3,h4,h5,strong),{root} :is(a,button){CLEAR}");
    let rows = web::rows(
        body,
        &selector,
        &[
            ("", "href"),
            ("", "data-href"),
            ("", "data-url"),
            ("", ""),
            ("", "hreflang"),
            ("", "type"),
        ],
        512,
    )?;
    let mut archives = BTreeSet::new();
    let mut out = vec![];
    let mut heading = String::new();
    let mut quality = fallback;
    for row in rows {
        let label = web::field(&row, 3).unwrap_or_default();
        let Some(url) = (0..3).find_map(|n| web::field(&row, n)) else {
            let lower = label.to_ascii_lowercase();
            if label.len() > 120 || article::exclude(label) || lower.contains("pack") {
                heading.clear();
                quality = fallback;
            } else if lower.split(|c: char| !c.is_alphanumeric()).any(|word| {
                matches!(word, "episode" | "ep" | "e")
                    || word.starts_with(['e', 's']) && word.bytes().any(|b| b.is_ascii_digit())
            }) {
                heading = label.to_owned();
                quality = omnira_regional_video::media::quality(label).or(fallback);
            } else if let Some(n) = omnira_regional_video::media::quality(label) {
                quality = Some(n);
            } else {
                heading.clear();
                quality = fallback;
            }
            continue;
        };
        if article::exclude(label) || article::exclude(url) {
            continue;
        }
        let height = omnira_regional_video::media::quality(label).or(quality);
        if let Some(path) = web::path::<Registration>(url)
            && path.starts_with("archives/")
            && path.trim_end_matches('/').split('/').count() == 2
        {
            archives.insert((path.to_string(), height));
        } else if registered::control(url) {
            let quality = height.map(|n| format!("{n}p")).unwrap_or_default();
            // type="button" describes the control. An anchor's MIME
            // declaration still has to agree with the literal file type.
            let mime = web::field(&row, 5)
                .filter(|kind| {
                    web::field(&row, 0).is_some() || !kind.eq_ignore_ascii_case("button")
                })
                .map(str::to_owned);
            out.push(vec![
                Some(url.to_owned()),
                Some(format!("{quality} {label} {heading}")),
                row[4].clone(),
                mime,
                None,
            ]);
        }
    }
    Ok((out, archives))
}

fn article_rows(path: &str, html: &str) -> Result<(String, Vec<Row>)> {
    let title = Registration::details(path, html)?.title;
    let (mut rows, archives) = controls(html, None)?;
    if rows.is_empty()
        && archives.len() == 1
        && let Some((archive, fallback)) = archives.into_iter().next()
    {
        let url = format!("{}/{archive}", Registration::BASE);
        let body = web::fetch::<Registration>(&url)?;
        rows = controls(&body, fallback)?.0;
    }
    Ok((title, rows))
}
