// SPDX-License-Identifier: Apache-2.0
//! India4Movies public article controls. Direct files and exact installed extractors
//! under the selected article and episode. No external link exchanges.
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
    ":not([data-referer]):not([data-cookie]):not([data-headers]):not([data-encrypted])"
);

struct Registration;
impl Web for Registration {
    const ID: &'static str = "org.omnira.hi.india4movies";
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const KEY: &'static str = "india4movies";
    const NAME: &'static str = "India4Movies";
    const LANG: &'static str = "hi";
    const BASE: &'static str = "https://go4.india4movies.click";
    const INFO: &'static str = "फ़िल्में और सीरीज़। सीधे उपलब्ध फ़ाइलें और कड़ी संख्या वाले वीडियो।";

    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("latest", "नवीनतम"),
        ("4k-movies", "4K फ़िल्में"),
        ("web-series", "वेब सीरीज़"),
        ("bollywood-movies-download", "बॉलीवुड"),
        ("hollywood-hindi-movies", "हॉलीवुड हिन्दी डब"),
        ("south-indian-hindi-dubbed-movies", "दक्षिण भारतीय हिन्दी डब"),
        ("hollywood-movies", "हॉलीवुड"),
        ("punjabi-movies-list", "पंजाबी"),
        ("tamil-movies", "तमिल"),
        ("new-telugu-movies", "तेलुगु"),
        ("tv-show", "टीवी शो"),
        ("dual-audio", "दो भाषाएँ"),
        ("multi-audio", "कई भाषाएँ"),
    ];

    fn list(section: &str, n: u32) -> Result<BookPage> {
        let mut url = if section == "latest" {
            format!("{}/", Self::BASE)
        } else if Self::LISTS.iter().any(|(id, _)| *id == section) {
            format!("{}/category/{section}/", Self::BASE)
        } else {
            return Err(Failure::Unsupported);
        };
        if n > 1 {
            url.push_str(&format!("page/{n}/"));
        }
        catalog(&url, true)
    }

    fn search(query: &str, n: u32) -> Result<BookPage> {
        if n != 1 || article::exclude(query) {
            return Ok(web::empty());
        }
        let fallback = web::query(&format!("{}/", Self::BASE), "s", query)?;
        if query
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
            && let Some((_, encoded)) = fallback.split_once("?s=")
        {
            let part = encoded.replace('+', "%20");
            let primary = catalog(&format!("{}/search/{part}/", Self::BASE), false)?;
            if !primary.books.is_empty() {
                return Ok(primary);
            }
        }
        catalog(&fallback, false)
    }

    fn kind(path: &str) -> Result<&'static str> {
        let slug = web::route(path)?.trim_end_matches('/');
        if slug.contains(['/', '.']) || article::exclude(slug) {
            return Err(Failure::Permission);
        }
        if slug.contains("-tv-show-") {
            return Ok("series");
        }
        article::kind(path)
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        let mut info = web::info::<Self>(
            path,
            body,
            &[
                ("div.mp-title", ""),
                ("meta[name=description]", "content"),
                ("div.mp-hero img", "src"),
                ("h1.entry-title", ""),
                ("meta[property='og:image']", "content"),
            ],
            None,
        )?;
        if article::exclude(&info.title) {
            return Err(Failure::Permission);
        }
        for row in web::rows(body, "div.mp-info div", &[("b", ""), ("", "")], 64)? {
            let Some(title) = web::field(&row, 0) else {
                continue;
            };
            let Some((_, value)) = web::field(&row, 1).and_then(|v| v.split_once(':')) else {
                continue;
            };
            let field = title.trim_end_matches(':').trim();
            if field.eq_ignore_ascii_case("plot") && value.trim().len() <= 8192 {
                info.description = Some(value.trim().to_owned());
            } else if field.eq_ignore_ascii_case("genre") {
                if article::exclude(value) {
                    return Err(Failure::Permission);
                }
                info.genres = value
                    .split(',')
                    .map(str::trim)
                    .filter(|v| !v.is_empty() && v.len() <= 96)
                    .take(20)
                    .map(str::to_owned)
                    .collect();
            }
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

fn series(class: &str) -> bool {
    class.split_whitespace().any(|tag| {
        matches!(
            tag,
            "category-web-series" | "category-tv-show" | "category-webtv" | "movie_type-tv-series"
        )
    })
}

fn catalog(url: &str, listing: bool) -> Result<BookPage> {
    let html = web::fetch::<Registration>(url)?;
    let selector = if listing {
        "div.posts-wrapper article"
    } else {
        "div.posts-wrapper article,article.post"
    };
    let rows = web::rows(
        &html,
        selector,
        &[
            ("h2.blog-entry-title a", "href"),
            ("div.nv-post-thumbnail-wrap a", "href"),
            ("h2.blog-entry-title a", ""),
            ("div.nv-post-thumbnail-wrap a", "aria-label"),
            ("div.nv-post-thumbnail-wrap img", "src"),
            ("", "class"),
        ],
        256,
    )?;
    let mut out = web::empty();
    let mut keys = BTreeSet::new();
    for row in rows {
        let Some(path) = web::field(&row, 0)
            .or_else(|| web::field(&row, 1))
            .and_then(web::path::<Registration>)
        else {
            continue;
        };
        let Some(title) = web::field(&row, 2).or_else(|| web::field(&row, 3)) else {
            continue;
        };
        if article::exclude(title)
            || web::field(&row, 5).is_some_and(article::exclude)
            || web::field(&row, 5).is_some_and(series)
                && !matches!(Registration::kind(path), Ok("series"))
        {
            continue;
        }
        if let Some(item) = web::item::<Registration>(path, title, web::field(&row, 4))
            && keys.insert(item.key.clone())
        {
            out.books.push(item);
        }
    }
    out.has_next_page = listing
        && !out.books.is_empty()
        && !web::rows(&html, "nav.nv-posts-pagination a.next", &[("", "href")], 1)?.is_empty();
    Ok(out)
}

fn article_rows(path: &str, html: &str) -> Result<(String, Vec<Row>)> {
    let title = Registration::details(path, html)?.title;
    if Registration::kind(path)? == "movie"
        && web::rows(html, "article.nv-single-post-wrap", &[("", "class")], 4)?
            .iter()
            .filter_map(|r| web::field(r, 0))
            .any(series)
    {
        return Err(Failure::Stale);
    }
    let mut rows = web::rows(
        html,
        &format!("div.mp-section a.mp-btn[href]{CLEAR}"),
        &[
            ("", "href"),
            ("", ""),
            ("", "hreflang"),
            ("", "type"),
            ("", "class"),
        ],
        256,
    )?;
    rows.retain(|row| {
        let Some(url) = web::field(row, 0) else {
            return false;
        };
        let Some(label) = web::field(row, 1) else {
            return false;
        };
        let lower = url.to_ascii_lowercase();
        !label.to_ascii_lowercase().contains("encoding process")
            && !["kmphotos.", "transfer.it", "download99.php", "dlinstant."]
                .iter()
                .any(|s| lower.contains(s))
            && registered::control(url)
    });
    Ok((title, rows))
}
