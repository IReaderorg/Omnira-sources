// SPDX-License-Identifier: Apache-2.0
//! The two PHP layouts share a public card grid, canonical paths,
// itemprop details and a player list. They do not share permissions.
use crate::{Registration as Site, arabic, tabs};
use omnira_regional_video::web::{self, Episode, Result, Web};
use omnira_source_sdk::{
    capabilities::Failure,
    protocol::{BookDetails, BookPage},
};
use std::collections::BTreeSet;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Layout {
    CimaLight,
    Elif,
}

impl Layout {
    fn cards(self, body: &str, search: bool) -> Result<BookPage> {
        let selector = match (self, search) {
            (_, true) => "ul#pm-grid li",
            (Self::CimaLight, false) => concat!(
                "ul[id*='pm-carousel_featured'] > li,div.sSlide.feat li.block-post,",
                "ul[class*='pm-ul-'] > li,div.block-series"
            ),
            (Self::Elif, false) => "ul.pm-ul-browse-videos li,ul#pm-grid li",
        };
        let fields: &[web::Field] = match self {
            Self::CimaLight => &[
                ("a:not(.pm-watch-later-add)", "href"),
                ("h3 a", ""),
                ("div.title", ""),
                ("a:not(.pm-watch-later-add)", "title"),
                ("img", "src"),
                ("", ""),
                ("span.ep,div.ribbon", "class"),
            ],
            Self::Elif => &[
                (".caption h3 a", "href"),
                (".caption h3 a", ""),
                (".pm-video-thumb img", "src"),
                ("", ""),
            ],
        };
        let mut page = web::empty();
        let mut seen = BTreeSet::new();
        for row in web::rows(body, selector, fields, 256)? {
            let (image, end) = if self == Self::CimaLight {
                (4, 5)
            } else {
                (2, 3)
            };
            let Some(link) = web::field(&row, 0).and_then(arabic::url) else {
                continue;
            };
            let Some(title) = (1..image).find_map(|i| web::field(&row, i)) else {
                continue;
            };
            if arabic::blocked(title) || web::field(&row, end).is_some_and(arabic::blocked) {
                continue;
            }
            let Some(path) = web::path::<Site>(&link) else {
                continue;
            };
            if (serial(title) || web::field(&row, 6).is_some())
                && Site::kind(path).ok() != Some("series")
            {
                continue;
            }
            if let Some(book) = web::item::<Site>(&link, title, web::field(&row, image))
                && seen.insert(book.key.clone())
            {
                page.books.push(book);
            }
        }
        Ok(page)
    }

    pub(super) fn list(self, items: &[(&str, &str)], id: &str, n: u32) -> Result<BookPage> {
        let (_, path) = items
            .iter()
            .find(|(key, _)| *key == id)
            .ok_or(Failure::Unsupported)?;
        if n != 1 {
            return Ok(web::empty());
        }
        self.cards(
            &web::fetch::<Site>(&format!("{}/{path}", Site::BASE))?,
            false,
        )
    }

    pub(super) fn search(self, q: &str, n: u32) -> Result<BookPage> {
        if n != 1 || arabic::blocked(q) {
            return Ok(web::empty());
        }
        let url = web::query(&format!("{}/search.php", Site::BASE), "keywords", q)?;
        self.cards(&web::fetch::<Site>(&url)?, true)
    }

    pub(super) fn details(self, path: &str, body: &str) -> Result<BookDetails> {
        let summary = if self == Self::Elif {
            ("meta[property='og:description']", "content")
        } else {
            ("div[itemprop=description] p", "")
        };
        let info = web::info::<Site>(
            path,
            body,
            &[
                ("h1[itemprop=name]", ""),
                summary,
                ("meta[property='og:image']", "content"),
            ],
            None,
        )?;
        if arabic::blocked(&info.title) {
            return Err(Failure::Permission);
        }
        Ok(info)
    }

    pub(super) fn episodes(self, path: &str, body: &str) -> Result<Vec<Episode>> {
        let info = self.details(path, body)?;
        if Site::kind(path)? == "series" {
            return tabs::list(self, path, body, &info.title);
        }
        if serial(&info.title) || tabs::groups(self, body)? {
            return Err(Failure::Stale);
        }
        let mut entries = arabic::film(path, &info.title)?;
        for entry in &mut entries {
            entry.target = format!("film/{}", entry.target);
            web::route(&entry.target)?;
        }
        Ok(entries)
    }
}

fn serial(value: &str) -> bool {
    ["مسلسل", "الحلقة", "الحلقه", "الموسم"]
        .iter()
        .any(|&v| value.contains(v))
        || arabic::episode(value).is_some()
}

pub(super) fn kind(path: &str) -> Result<&'static str> {
    let slug = web::form_value(arabic::route(path)?)
        .ok_or(Failure::Permission)?
        .to_ascii_lowercase()
        .replace(['-', '_', '/'], " ");
    let mut tokens = slug.split_whitespace();
    if tokens.clone().any(|s| {
        matches!(
            s,
            "play"
                | "player"
                | "embed"
                | "search"
                | "category"
                | "member"
                | "tag"
                | "admin"
                | "login"
                | "register"
                | "advert"
                | "redirect"
                | "go"
                | "ads"
                | "proxy"
        )
    }) {
        return Err(Failure::Permission);
    }
    if serial(&slug) || tokens.any(|s| matches!(s, "series" | "episode" | "episodes" | "season")) {
        Ok("series")
    } else {
        Ok("movie")
    }
}
