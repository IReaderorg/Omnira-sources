// SPDX-License-Identifier: Apache-2.0
//! hungrysturdy@03675774661d2cf994f720f6e71266ee0675d0e4
//! Multi/src/main/kotlin/com/hungrysturdy/SkymoviesHD.kt. Public page behavior independently implemented. No upstream source included.
//! No bundled host adapters, session data or generated links.
mod article;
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
    const ID: &'static str = "org.omnira.hi.skymovieshd";
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const KEY: &'static str = "skymovieshd";
    const NAME: &'static str = "SkyMoviesHD";
    const LANG: &'static str = "hi";
    const BASE: &'static str = "https://new6.skymovieshd.clinic";
    const INFO: &'static str =
        "फ़िल्में और सीरीज़ खोजें। केवल सीधे उपलब्ध वीडियो और स्पष्ट एपिसोड नंबर वाले लिंक चुनें।";

    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("latest", "Latest Updated Movies"),
        ("Bollywood-Movies", "Bollywood Movies"),
        (
            "South-Indian-Hindi-Dubbed-Movies",
            "South Indian Hindi Dubbed Movies",
        ),
        ("Bengali-Movies", "Bengali Movies"),
        ("Pakistani-Movies", "Pakistani Movies"),
        ("Hollywood-English-Movies", "Hollywood English Movies"),
        (
            "Hollywood-Hindi-Dubbed-Movies",
            "Hollywood Hindi Dubbed Movies",
        ),
        ("Tamil-Movies", "Tamil Movies"),
        ("Telugu-Movies", "Telugu Movies"),
        ("Punjabi-Movies", "Punjabi Movies"),
        ("Bhojpuri-Movies", "Bhojpuri Movies"),
        ("Bangladeshi-Movies", "Bangladeshi Movies"),
        ("Marathi-Movies", "Marathi Movies"),
        ("Kannada-Movies", "Kannada Movies"),
        ("TV-Serial-Episodes", "TV Serial Episodes"),
        ("Gujrati-Movies-", "Gujrati Movies"),
        ("Malayalam-Movies", "Malayalam Movies"),
        ("Korean-and-China-Movies", "Korean and China Movies"),
        ("All-Web-Series", "All Web Series"),
        ("Regional-Movies", "Regional Movies"),
    ];

    fn list(section: &str, n: u32) -> Result<BookPage> {
        let route = match (section, n) {
            ("latest", 1) => String::new(),
            ("latest", _) => format!("?page={n}"),
            (_, 1) => format!("category/{section}.html"),
            _ => format!("category/{section}/{n}.html"),
        };
        cards(&format!("{}/{route}", Self::BASE), Some(n + 1))
    }

    fn search(query: &str, n: u32) -> Result<BookPage> {
        if n != 1 || article::exclude(query) {
            return Ok(web::empty());
        }
        let url = web::query(&format!("{}/search.php", Self::BASE), "search", query)?;
        cards(&format!("{url}&cat=All"), None)
    }

    fn kind(path: &str) -> Result<&'static str> {
        let slug = web::route(path)?
            .strip_prefix("movie/")
            .and_then(|value| value.strip_suffix(".html"))
            .filter(|value| !value.is_empty() && !value.contains('/'))
            .ok_or(Failure::InvalidResponse)?;
        if slug.to_ascii_lowercase().contains("skybap") {
            return Err(Failure::Permission);
        }
        article::kind(path)
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        let mut info = web::info::<Self>(
            path,
            body,
            &[
                ("title", ""),
                (".description, .story", ""),
                ("img", "data-src"),
                ("title", ""),
                ("img", "src"),
            ],
            None,
        )?;
        if article::exclude(&info.title) {
            return Err(Failure::Permission);
        }
        if let Some((title, _)) = info.title.split_once("||") {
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

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 3>);

fn cards(url: &str, more: Option<u32>) -> Result<BookPage> {
    let body = web::fetch::<Registration>(url)?;
    let mut page = web::empty();
    let mut seen = BTreeSet::new();
    let list = web::rows(
        &body,
        "div.L, div.Let, div.Fmvideo",
        &[
            ("a[href*='/movie/'], a[href^='movie/']", "href"),
            ("a[href*='/movie/'], a[href^='movie/']", ""),
            ("img", "data-src"),
            ("img", "src"),
            ("", ""),
        ],
        256,
    )?;
    for row in list {
        let (Some(url), Some(title)) = (web::field(&row, 0), web::field(&row, 1)) else {
            continue;
        };
        if article::exclude(title) || web::field(&row, 4).is_some_and(article::exclude) {
            continue;
        }
        if let Some(book) = web::item::<Registration>(
            url,
            title,
            web::field(&row, 2).or_else(|| web::field(&row, 3)),
        ) && seen.insert(book.key.clone())
        {
            page.books.push(book);
        }
    }
    if let Some(next) = more {
        let selector = format!("a[rel=next], a[href$='?page={next}'], a[href$='/{next}.html']");
        page.has_next_page =
            !page.books.is_empty() && !web::rows(&body, &selector, &[("", "href")], 16)?.is_empty();
    }
    Ok(page)
}

fn article_rows(path: &str, html: &str) -> Result<(String, Vec<Row>)> {
    let title = Registration::details(path, html)?.title;
    let anchors = web::rows(
        html,
        &format!("div.Bolly > a[href]{CLEAR}"),
        &[
            ("", "href"),
            ("", ""),
            ("", "hreflang"),
            ("", "type"),
            ("", "class"),
        ],
        256,
    )?;
    Ok((title, anchors))
}
