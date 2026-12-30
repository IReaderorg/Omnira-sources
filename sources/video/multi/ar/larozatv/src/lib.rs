// SPDX-License-Identifier: Apache-2.0
//! Independent LarozaTv implementation. Only literal public entries, never
//! a programmatic visit to a redirector, script player or alternate site.
#[path = "../../fivetv/src/arabic.rs"]
pub mod arabic;
#[path = "../../tuniflix/src/coordinates.rs"]
mod coordinates;
mod episodes;
mod player;
#[path = "../../egydead/src/sites.rs"]
pub mod sites;

use crate::arabic::blocked;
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
const SECTIONS: &[(&str, &str)] = &[
    ("series", "moslslat4.php"),
    ("world", "category.php?cat=all_movies_13"),
    ("arabic", "category.php?cat=arabic-movies35"),
    ("latest", "newvideos1.php"),
];

fn cards(html: &str, search: Option<u32>) -> Result<BookPage> {
    let selector = if search.is_some() {
        "ul.pm-ul-browse-videos > li"
    } else {
        "div.thumbnail"
    };
    let mut seen = BTreeSet::new();
    let mut page = web::empty();
    for row in web::rows(
        html,
        selector,
        &[
            ("a[href]", "href"),
            ("h3", ""),
            ("", "title"),
            (".caption h3 a", ""),
            ("img", "alt"),
            ("img", "data-src"),
            ("img", "src"),
            ("", ""),
        ],
        256,
    )? {
        let Some(link) = web::field(&row, 0).and_then(arabic::url) else {
            continue;
        };
        let Some(name) = (1..=4).find_map(|i| web::field(&row, i)) else {
            continue;
        };
        if blocked(name) || web::field(&row, 7).is_some_and(blocked) {
            continue;
        }
        let Some(path) = web::path::<Registration>(&link) else {
            continue;
        };
        if name.contains("مسلسل") && Registration::kind(path).ok() != Some("series") {
            // A title hint alone can't give a work a different durable URL.
            continue;
        }
        let image = web::field(&row, 5)
            .or_else(|| web::field(&row, 6))
            .and_then(|s| s.split_whitespace().next());
        if let Some(item) = web::item::<Registration>(&link, name, image)
            && seen.insert(item.key.clone())
        {
            page.books.push(item);
        }
    }
    page.has_next_page = !page.books.is_empty()
        && match search {
            None => true,
            Some(n) => {
                page.books.len() >= 12
                    || web::rows(html, "ul.pagination li a[href]", &[("", "href")], 128)?
                        .iter()
                        .any(|row| {
                            web::field(row, 0)
                                .and_then(|url| url.split_once('?'))
                                .is_some_and(|(_, q)| {
                                    q.split('&').any(|pair| pair == format!("page={n}"))
                                })
                        })
            }
        };
    Ok(page)
}

impl Web for Registration {
    const ID: &'static str = "org.omnira.ar.larozatv";
    const KEY: &'static str = "larozatv";
    const NAME: &'static str = "LarozaTv";
    const LANG: &'static str = "ar";
    const BASE: &'static str = "https://laroza1.skin";
    const INFO: &'static str =
        "ابحث عن الأفلام والمسلسلات وتصفّح المواسم والحلقات واختر خادمًا عامًا متاحًا.";
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("series", "المسلسلات"),
        ("world", "الأفلام الأجنبية"),
        ("arabic", "الأفلام العربية"),
        ("latest", "جديد الحلقات"),
    ];

    fn list(id: &str, n: u32) -> Result<BookPage> {
        let (_, route) = SECTIONS
            .iter()
            .find(|(key, _)| *key == id)
            .ok_or(Failure::Unsupported)?;
        let mut url = format!("{}/{route}", Self::BASE);
        if n > 1 {
            url = web::query(&url, "page", &n.to_string())?;
        }
        cards(&web::fetch::<Self>(&url)?, None)
    }

    fn search(q: &str, n: u32) -> Result<BookPage> {
        if blocked(q) {
            return Ok(web::empty());
        }
        let mut url = web::query(&format!("{}/search.php", Self::BASE), "keywords", q)?;
        if n > 1 {
            url = web::query(&url, "page", &n.to_string())?;
        }
        cards(&web::fetch::<Self>(&url)?, Some(n.saturating_add(1)))
    }

    fn catalog_path(raw: &str) -> Result<&str> {
        arabic::route(raw)
    }

    fn kind(path: &str) -> Result<&'static str> {
        let slug = web::form_value(arabic::route(path)?)
            .ok_or(Failure::Permission)?
            .to_ascii_lowercase();
        if slug.split('/').any(|s| {
            matches!(
                s,
                "page"
                    | "admin"
                    | "account"
                    | "member"
                    | "members"
                    | "category"
                    | "tg"
                    | "tag"
                    | "search"
                    | "redirect"
                    | "links"
                    | "embed"
            )
        }) {
            return Err(Failure::Permission);
        }
        if slug.contains("serie") || slug.contains("moslslat") || slug.contains("مسلسل") {
            Ok("series")
        } else {
            Ok("movie")
        }
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        let info = web::info::<Self>(
            path,
            body,
            &[
                ("h1", ""),
                ("[itemprop=description]", ""),
                ("meta[property='og:image']", "content"),
                ("meta[property='og:title']", "content"),
                ("link[rel=image_src]", "href"),
            ],
            Some(".video-tags-wrap a"),
        )?;
        if blocked(&info.title) || info.genres.iter().any(|s| blocked(s)) {
            return Err(Failure::Permission);
        }
        Ok(info)
    }

    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        let info = Self::details(path, html)?;
        if Self::kind(path)? == "series" {
            return episodes::list(html);
        }
        if info.title.contains("مسلسل") || episodes::has_groups(html)? {
            return Err(Failure::Stale);
        }
        let mut entries = arabic::film(path, &info.title)?;
        for item in &mut entries {
            item.target = format!("film/{}", item.target);
        }
        Ok(entries)
    }

    fn playable(target: &str) -> bool {
        // The list builder also checks the compact site-issued path before
        // binding a coordinate. Opening always requires the typed prefix.
        arabic::expand(target).is_ok()
    }

    fn selection(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        player::open(req, edition, target)
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 4>);
