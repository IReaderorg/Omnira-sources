// SPDX-License-Identifier: Apache-2.0
//! Bristege public category and search cards. A bare series or film label
//! cannot be used as a persistent identity for a PHP query.
#[path = "../../fivetv/src/arabic.rs"]
pub mod arabic;
#[path = "../../tuniflix/src/coordinates.rs"]
mod coordinates;
mod episodes;
#[path = "../../egydead/src/sites.rs"]
pub mod sites;
mod watch;

use omnira_regional_video::{
    Guest,
    web::{self, Episode, Hosted, Result, Web},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    protocol::{BookDetails, BookPage},
    templates::media::Edition,
};
use std::collections::BTreeSet;

struct Registration;

const LISTS: &[(&str, &str)] = &[
    ("bristege", "prss7-2025"),
    ("ramadan", "ramdan2026"),
    ("arabic", "arab8-2025"),
    ("turkish", "ty9-2025"),
];

fn cards(html: &str, category: bool) -> Result<BookPage> {
    let selector = if category {
        "ul.pcg-series-grid > li,ul.pcg-episodes-grid > li,ul.pcg-featured-grid > li,ul[class*='pm-ul-browse-videos'] > li,ul[class*='pm-ul-carousel-videos'] > li"
    } else {
        "ul.prs-grid > li,ul.pm-ul-browse-videos > li,ul.pcg-episodes-grid > li"
    };
    const TITLE: &str =
        "a.pcg-series-card,.prs-caption h3 a,.pcg-caption h3 a,div.caption h3 a,a.pcg-card-title";
    const IMAGE: &str = "a.prs-image,div.pm-video-thumb a,.pcg-media a";
    let mut page = web::empty();
    let mut seen = BTreeSet::new();
    for row in web::rows(
        html,
        selector,
        &[
            (TITLE, "href"),
            (TITLE, "title"),
            (".pcg-series-name span", ""),
            (TITLE, ""),
            (IMAGE, "href"),
            (IMAGE, "title"),
            ("img", "src"),
            ("img", "data-src"),
            ("img", "data-original"),
            ("img", "data-echo"),
            ("source", "srcset"),
            ("", ""),
        ],
        256,
    )? {
        let (link, title) = if let Some(link) = web::field(&row, 0) {
            (link, (1..=3).find_map(|i| web::field(&row, i)))
        } else {
            let Some(link) = web::field(&row, 4) else {
                continue;
            };
            (link, web::field(&row, 5))
        };
        let (Some(url), Some(title)) = (arabic::url(link), title) else {
            continue;
        };
        if arabic::blocked(title) || web::field(&row, 11).is_some_and(arabic::blocked) {
            continue;
        }
        let image = (6..=10)
            .filter_map(|i| web::field(&row, i))
            .find(|s| !s.starts_with("data:"))
            .and_then(|s| s.split_whitespace().next());
        if let Some(item) = web::item::<Registration>(&url, title, image)
            && seen.insert(item.key.clone())
        {
            page.books.push(item);
        }
    }
    page.has_next_page = category && !page.books.is_empty();
    Ok(page)
}

impl Web for Registration {
    const ID: &'static str = "org.omnira.ar.bristege";
    const KEY: &'static str = "bristege";
    const NAME: &'static str = "bristege";
    const LANG: &'static str = "ar";
    const BASE: &'static str = "https://hd1.brstej.com";
    const INFO: &'static str = "تصفّح المسلسلات والأفلام، واختر الموسم والحلقة والخادم المتاح.";
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("bristege", "مسلسلات برستيج"),
        ("ramadan", "مسلسلات رمضان 2026"),
        ("arabic", "مسلسلات عربية"),
        ("turkish", "مسلسلات تركية 2026"),
    ];

    fn list(section: &str, n: u32) -> Result<BookPage> {
        let (_, cat) = LISTS
            .iter()
            .find(|(k, _)| *k == section)
            .ok_or(Failure::Unsupported)?;
        let mut url = format!("{}/cat03.php?cat={cat}", Self::BASE);
        if n > 1 {
            url = web::query(&url, "page", &n.to_string())?;
        }
        cards(&web::fetch::<Self>(&url)?, true)
    }

    fn search(q: &str, n: u32) -> Result<BookPage> {
        if n != 1 || arabic::blocked(q) {
            return Ok(web::empty());
        }
        let url = web::query(&format!("{}/search.php", Self::BASE), "keywords", q)?;
        cards(&web::fetch::<Self>(&url)?, false)
    }

    fn catalog_path(path: &str) -> Result<&str> {
        arabic::route(path)
    }

    fn kind(path: &str) -> Result<&'static str> {
        let name = web::form_value(arabic::route(path)?)
            .ok_or(Failure::Permission)?
            .to_ascii_lowercase()
            .replace(['-', '_', '/'], " ");
        if name.split_whitespace().any(|v| {
            matches!(
                v,
                "modal" | "embed" | "search" | "proxy" | "redirect" | "category" | "member" | "ads"
            )
        }) {
            return Err(Failure::Permission);
        }
        if name.contains("فيلم") || name.split_whitespace().any(|v| v == "movie") {
            if arabic::episode(&name).is_some() {
                return Err(Failure::Stale);
            }
            Ok("movie")
        } else {
            Ok("series")
        }
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        let info = web::info::<Self>(
            path,
            body,
            &[
                ("#pds-title,.pwr-heading h1,div.pm-video-heading h1,h1", ""),
                (
                    ".pds-description,.pwr-description p,div.pm-video-description > div.txtv",
                    "",
                ),
                ("meta[property='og:image']", "content"),
                ("meta[property='og:title']", "content"),
                (".pds-art img,.pwu-poster-image,#BiBplayer img", "src"),
            ],
            Some(".pds-crumb li a,.pwr-breadcrumb a,.pwr-meta dd a"),
        )?;
        if arabic::blocked(&info.title) || info.genres.iter().any(|g| arabic::blocked(g)) {
            return Err(Failure::Permission);
        }
        Ok(info)
    }

    fn episodes(path: &str, body: &str) -> Result<Vec<Episode>> {
        let info = Self::details(path, body)?;
        if Self::kind(path)? == "movie" {
            if episodes::groups(body)?
                || arabic::episode(&info.title).is_some()
                || info.title.contains("مسلسل")
            {
                return Err(Failure::Stale);
            }
            let mut list = arabic::film(path, &info.title)?;
            for item in &mut list {
                item.target = format!("film/{}", item.target);
            }
            return Ok(list);
        }
        episodes::list(path, body, &info.title)
    }

    fn playable(path: &str) -> bool {
        arabic::expand(path).is_ok()
    }

    fn selection(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        watch::open(req, edition, target)
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 3>);
