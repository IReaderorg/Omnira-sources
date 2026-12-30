// SPDX-License-Identifier: Apache-2.0
//! OlaMovies public article controls. Direct files and exact installed extractors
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
    const ID: &'static str = "org.omnira.hi.olamovies";
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const KEY: &'static str = "olamovies";
    const NAME: &'static str = "OlaMovies";
    const LANG: &'static str = "hi";
    const BASE: &'static str = "https://v6.olamovies.mov";
    const INFO: &'static str = "सार्वजनिक फ़िल्में और सीरीज़ खोजें। केवल सीधे फ़ाइल विकल्प उपलब्ध हैं।";

    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("latest", "नवीनतम"),
        ("trending", "लोकप्रिय"),
        ("most_viewed", "सबसे ज़्यादा देखी गईं"),
        ("movies", "फ़िल्में"),
        ("hollywood", "हॉलीवुड"),
        ("bollywood", "बॉलीवुड"),
        ("south-indian", "दक्षिण भारतीय"),
        ("korean-movies", "कोरियाई फ़िल्में"),
        ("chinese-movies", "चीनी फ़िल्में"),
        ("anime-movies", "एनीमे फ़िल्में"),
        ("japanese-movies", "जापानी फ़िल्में"),
        ("documentary-movies", "वृत्तचित्र"),
        ("short-films", "लघु फ़िल्में"),
        ("bangla", "बंगाली"),
        ("other", "अन्य फ़िल्में"),
        ("tv-series", "सीरीज़"),
        ("english-tv-series", "अंग्रेज़ी सीरीज़"),
        ("hindi-tv-series", "हिन्दी सीरीज़"),
        ("korean-tv-series", "कोरियाई सीरीज़"),
        ("south-tv-series", "दक्षिण भारतीय सीरीज़"),
        ("anime-tv-series", "एनीमे सीरीज़"),
        ("chinese-tv-series", "चीनी सीरीज़"),
        ("bangla-tv-series", "बंगाली सीरीज़"),
        ("other-tv-series", "अन्य सीरीज़"),
        ("tv-shows", "टीवी शो"),
        ("hindi-tv-shows", "हिन्दी शो"),
        ("documentary", "डॉक्यूमेंट्री शो"),
        ("award-shows", "पुरस्कार समारोह"),
        ("cartoon-tvs", "कार्टून"),
        ("survival", "सर्वाइवल शो"),
        ("specials-tv-shows", "विशेष शो"),
        ("talk-shows", "टॉक शो"),
    ];

    fn list(section: &str, page: u32) -> Result<BookPage> {
        let mut url = match section {
            "latest" => format!("{}/", Self::BASE),
            "trending" | "most_viewed" => format!("{}/?sort={section}", Self::BASE),
            _ if Self::LISTS.iter().any(|(id, _)| *id == section) => {
                format!("{}/categories/{section}", Self::BASE)
            }
            _ => return Err(Failure::Unsupported),
        };
        if page > 1 {
            url = web::query(&url, "page", &page.to_string())?;
        }
        catalog(&url, true)
    }

    fn search(query: &str, page: u32) -> Result<BookPage> {
        if page > 1 || !public(query) {
            return Ok(web::empty());
        }
        let url = web::query(&format!("{}/search", Self::BASE), "q", query)?;
        catalog(&url, false)
    }

    fn kind(path: &str) -> Result<&'static str> {
        let (section, slug) = web::route(path)?
            .trim_end_matches('/')
            .split_once('/')
            .ok_or(Failure::Permission)?;
        if slug.contains(['/', '.']) || !public(slug) {
            return Err(Failure::Permission);
        }
        match section {
            "movies" => Ok("movie"),
            "tv-series" | "tv-shows" => Ok("series"),
            _ => Err(Failure::Permission),
        }
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        let info = web::info::<Self>(
            path,
            body,
            &[
                ("main h1", ""),
                ("meta[name=description]", "content"),
                ("meta[property='og:image']", "content"),
                ("h1", ""),
                ("main img", "src"),
            ],
            Some("main a[href*='/tags/'],main a[href*='/categories/']"),
        )?;
        if !public(&info.title) || info.genres.iter().any(|tag| !public(tag)) {
            return Err(Failure::Permission);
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

fn public(value: &str) -> bool {
    !article::exclude(value)
        && !value.split(|c: char| !c.is_alphanumeric()).any(|word| {
            matches!(
                word.to_ascii_lowercase().as_str(),
                "paid" | "premium" | "members" | "collection" | "sso" | "login" | "locked"
            )
        })
}

fn catalog(url: &str, listing: bool) -> Result<BookPage> {
    let html = web::fetch::<Registration>(url)?;
    let mut out = web::empty();
    let mut seen = BTreeSet::new();
    for row in web::rows(
        &html,
        "main a[href*='/movies/'],main a[href*='/tv-series/'],main a[href*='/tv-shows/']",
        &[
            ("", "href"),
            ("span[class*='13.5px']", ""),
            ("", ""),
            ("img", "src"),
            ("img", "data-src"),
            ("[aria-label*='Paid']", "aria-label"),
        ],
        256,
    )? {
        let Some(path) = web::field(&row, 0) else {
            continue;
        };
        let Some(title) = web::field(&row, 1).or_else(|| web::field(&row, 2)) else {
            continue;
        };
        if !public(title) || web::field(&row, 5).is_some() {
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
    out.has_next_page = listing && !out.books.is_empty();
    Ok(out)
}

fn article_rows(path: &str, html: &str) -> Result<(String, Vec<Row>)> {
    let title = Registration::details(path, html)?.title;
    let mut files = vec![];
    let selector = format!("#downloads :is(a[href],button[data-url],button[data-href]){CLEAR}");
    for row in web::rows(
        html,
        &selector,
        &[
            ("", "href"),
            ("", "data-url"),
            ("", "data-href"),
            ("", ""),
            ("", "aria-label"),
            ("", "type"),
            ("", "hreflang"),
        ],
        256,
    )? {
        let Some(url) = (0..3).find_map(|n| web::field(&row, n)) else {
            continue;
        };
        let Some(label) = web::field(&row, 3).or_else(|| web::field(&row, 4)) else {
            continue;
        };
        if !public(url)
            || !public(label)
            || web::field(&row, 4).is_some_and(|text| !public(text))
            || url.contains("drive.olamovies.")
            || url.contains("googleusercontent.")
            || !registered::control(url)
        {
            continue;
        }
        let mime =
            web::field(&row, 5).filter(|v| row[0].is_some() || !v.eq_ignore_ascii_case("button"));
        files.push(vec![
            Some(url.to_owned()),
            Some(label.to_owned()),
            row[6].clone(),
            mime.map(str::to_owned),
            None,
        ]);
    }
    Ok((title, files))
}
