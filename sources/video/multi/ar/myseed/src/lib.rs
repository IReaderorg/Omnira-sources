// SPDX-License-Identifier: Apache-2.0
//! Public MySeed pages only. Per-server exchanges and download wrappers
//! are separate upstream routes and are never requested by this guest.
#[path = "../../fivetv/src/arabic.rs"]
pub mod arabic;
mod content;
mod watch;

#[path = "../../egydead/src/sites.rs"]
pub mod sites;
use omnira_source_sdk::{content::{Page, Request}, templates::media::Edition};
use content::{Item, cards, episode_links};
use omnira_regional_video::{
    Guest,
    web::{self, Episode, Hosted, Result, Web},
};
use omnira_source_sdk::{
    capabilities::Failure,
    protocol::{BookDetails, BookPage},
};
use std::collections::BTreeSet;

struct Registration;

impl Web for Registration {
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const ID: &'static str = "org.omnira.ar.myseed";
    const KEY: &'static str = "myseed";
    const NAME: &'static str = "MySeed";
    const LANG: &'static str = "ar";
    const BASE: &'static str = "https://m.myseed.tv";
    const INFO: &'static str = "تصفّح الأفلام والمسلسلات حسب الموسم والحلقة واختر ملفات الفيديو المتاحة مباشرة.";
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("movies", "أحدث الأفلام"),
        ("series", "أحدث المسلسلات"),
        ("recently", "المضاف حديثًا"),
    ];

    fn catalog_path(raw: &str) -> Result<&str> {
        arabic::route(raw)
    }

    fn list(section: &str, page: u32) -> Result<BookPage> {
        if !Self::LISTS.iter().any(|(k, _)| *k == section) {
            return Err(Failure::Unsupported);
        }
        let mut url = format!("{}/{section}/", Self::BASE);
        if page > 1 {
            url.push_str(&format!("page/{page}/"));
        }
        let body = web::fetch::<Self>(&url)?;
        let mut out = cards(&body, section)?;
        out.has_next_page = !out.books.is_empty()
            && (out.books.len() >= 20 || arabic::more(&body, page + 1)?);
        Ok(out)
    }

    fn search(query: &str, page: u32) -> Result<BookPage> {
        if page != 1 || arabic::blocked(query) {
            return Ok(web::empty());
        }
        let base = web::query(&format!("{}/find/", Self::BASE), "word", query)?.replace('+', "%20");
        let mut results = web::empty();
        let mut shows = BTreeSet::new();
        for filter in ["movies", "series", "episodes"] {
            let page = web::fetch::<Self>(&format!("{base}&type={filter}"))?;
            for item in cards(&page, filter)?.books {
                let path = web::path::<Self>(&item.key).ok_or(Failure::InvalidResponse)?;
                let content = Item::parse(path)?;
                // Prefer a returned root over a child. Keep the exact URL and
                // edition suffix. Never manufacture a parent from a title.
                if content.series && !shows.insert(content.root) {
                    continue;
                }
                if results.books.len() < 128 {
                    results.books.push(item);
                }
            }
        }
        Ok(results)
    }

    fn kind(path: &str) -> Result<&'static str> {
        Ok(if Item::parse(path)?.series { "series" } else { "movie" })
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        let info = web::info::<Self>(path, body, &[
            ("h1", ""), ("meta[name=description],meta[property='og:description']", "content"),
            ("meta[property='og:image']", "content"), ("meta[property='og:title']", "content"),
            ("img[src*='/wp-content/uploads']", "src"),
        ], Some("a[href*='/genre/'],a[href*='/country/']"))?;
        if arabic::blocked(&info.title) || info.genres.iter().any(|g| arabic::blocked(g)) {
            return Err(Failure::Permission);
        }
        content::check_title(&info.title, &Item::parse(path)?)?;
        Ok(info)
    }

    fn episodes(path: &str, body: &str) -> Result<Vec<Episode>> {
        let title = Self::details(path, body)?.title;
        let item = Item::parse(path)?;
        if !item.series {
            return arabic::film(path, &title);
        }
        episode_links(path, body, &title, &item)
    }

    fn playable(target: &str) -> bool {
        arabic::expand(target).ok().and_then(|path| Item::parse(&path).ok())
            .is_some_and(|item| !item.series || item.episode.is_some())
    }

    fn selection(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        let path = arabic::expand(target)?;
        let item = Item::parse(&path)?;
        if req.extraction()?.1.is_some()
            || edition.work_kind != if item.series { "series" } else { "movie" }
        {
            return Err(Failure::Permission);
        }
        let url = format!("{}/{}", Self::BASE, path.trim_end_matches('/'));
        let fresh = web::fetch::<Self>(&format!("{url}/"))?;
        Self::details(&path, &fresh)?;
        let page = format!("{url}/watch/");
        let body = web::fetch::<Self>(&page)?;
        sites::registered(req, edition, &page, watch::selected(&body, &item)?)
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 2>);
