// SPDX-License-Identifier: GPL-3.0-or-later
//! Bind public article controls to a work and an explicit episode. The
//! installer owns file services. The catalog can only propose references.
mod controls;
pub mod coordinate;
pub mod frames;
pub use controls::{PASSIVE, buttons, public_control};
#[path = "../../../extractors/hubcloud_mov/src/reference.rs"]
pub mod registry;
#[path = "../../../extractors/sendnow_public/src/routes.rs"]
pub mod services;

use coordinate::{excluded, kind, serial, target};
use omnira_regional_video::{
    routing,
    web::{self, Episode, Result, Web, field, rows},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    protocol::{BookDetails, BookPage},
    templates::media::Edition,
};
use std::{collections::BTreeSet, marker::PhantomData};

pub trait Portal: Sized {
    const ID: &'static str;
    const KEY: &'static str;
    const NAME: &'static str;
    const BASE: &'static str;
    const LISTS: &'static [(&'static str, &'static str)];
    const LANG: &'static str = "hi";
    const INFO: &'static str;
    const CARDS: &'static str;
    const FIELDS: &'static [web::Field];
    const DETAILS: &'static [web::Field];
    const TAGS: Option<&'static str> = None;
    const ANCHORS: &'static str;
    const HEADINGS: Option<&'static str> = None;
    const DIRECTORY: Option<(&'static str, &'static str)> = None;
    const NSFW: bool = false;
    const ALLOW_SUBFOLDERS: bool = false;
    const SECTION: &'static str = "category";
    const HOME: &'static str = "";
    const NEXT: &'static str = "a.next.page-numbers";
    const SEARCH_CARDS: &'static str = Self::CARDS;
    // A site with a first-party metadata endpoint can decline an empty
    // or missing page in favor of its own documented HTML equivalent.
    fn listing(_section: &str, _page: u32, _query: Option<&str>) -> Result<Option<BookPage>> {
        Ok(None)
    }
    fn controls(html: &str) -> Result<Vec<web::Row>> {
        controls::buttons::<Self>(html)
    }
    const PLAYERS: &'static [&'static str];
    const FULL_PAGE: Option<usize> = None;
}

pub struct Feed<T>(PhantomData<T>);

impl<T: Portal> Feed<T> {
    fn catalog(url: &str, page: Option<u32>) -> Result<BookPage> {
        let html = web::fetch::<Self>(url)?;
        let mut result = web::empty();
        let mut seen = BTreeSet::new();
        let cards = if page.is_some() {
            T::CARDS
        } else {
            T::SEARCH_CARDS
        };
        let entries = rows(&html, cards, T::FIELDS, 256)?;
        let count = entries.len();
        for row in entries {
            let (Some(href), Some(title)) = (
                field(&row, 0).or_else(|| field(&row, 8)),
                field(&row, 1)
                    .or_else(|| field(&row, 3))
                    .or_else(|| field(&row, 5))
                    .or_else(|| field(&row, 9))
                    .or_else(|| field(&row, 10)),
            ) else {
                continue;
            };
            if excluded(title) {
                continue;
            }
            let image = field(&row, 2)
                .or_else(|| field(&row, 4))
                .or_else(|| field(&row, 6))
                .or_else(|| field(&row, 7));
            if let Some(item) = web::item::<Self>(href, title, image)
                && seen.insert(item.key.clone())
            {
                result.books.push(item);
            }
        }
        if let Some(n) = page
            && n < 1000
            && !result.books.is_empty()
        {
            let selector = if T::FULL_PAGE.is_some() {
                format!("{},nav.pagination a[href*='/page/{}/']", T::NEXT, n + 1)
            } else {
                T::NEXT.to_owned()
            };
            result.has_next_page = T::FULL_PAGE.is_some_and(|min| count >= min)
                || !rows(&html, &selector, &[("", "href")], 64)?.is_empty();
        }
        Ok(result)
    }
}

impl<T: Portal> Web for Feed<T> {
    const ID: &'static str = T::ID;
    const KEY: &'static str = T::KEY;
    const NAME: &'static str = T::NAME;
    const LANG: &'static str = T::LANG;
    const BASE: &'static str = T::BASE;
    const INFO: &'static str = T::INFO;
    const LISTS: &'static [(&'static str, &'static str)] = T::LISTS;
    const NSFW: bool = T::NSFW;
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;

    fn list(section: &str, page: u32) -> Result<BookPage> {
        if !T::LISTS.iter().any(|&(id, _)| id == section) {
            return Err(Failure::Unsupported);
        }
        if let Some(result) = T::listing(section, page, None)? {
            return Ok(result);
        }
        let mut url = format!("{}/", T::BASE);
        if section == "latest" {
            url.push_str(T::HOME);
        } else {
            url.push_str(&format!("{}/{section}/", T::SECTION));
        }
        if page > 1 {
            url.push_str(&format!("page/{page}/"));
        }
        Self::catalog(&url, Some(page))
    }

    fn search(query: &str, page: u32) -> Result<BookPage> {
        if page != 1 || excluded(query) {
            return Ok(web::empty());
        }
        if let Some(result) = T::listing("", page, Some(query))? {
            return Ok(result);
        }
        let value = omnira_source_sdk::simple::encode_query_component(query).replace("%20", "+");
        Self::catalog(&format!("{}/?s={value}", T::BASE), None)
    }

    fn kind(path: &str) -> Result<&'static str> {
        if !T::ALLOW_SUBFOLDERS && path.trim_end_matches('/').contains('/') {
            return Err(Failure::Permission);
        }
        kind(path)
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        let info = web::info::<Self>(path, body, T::DETAILS, T::TAGS)?;
        if excluded(&info.title) || info.genres.iter().any(|v| excluded(v)) {
            return Err(Failure::Permission);
        }
        if kind(path)? == "movie" && (serial(&info.title) || info.genres.iter().any(|v| serial(v)))
        {
            return Err(Failure::Stale);
        }
        Ok(info)
    }

    fn episodes(path: &str, body: &str) -> Result<Vec<Episode>> {
        let title = Self::details(path, body)?.title;
        let groups = controls::group::<T>(path, &title, body)?;
        let mut result = vec![];
        for slot in groups.into_keys() {
            let key = slot.key().ok_or(Failure::InvalidResponse)?;
            result.push(Episode {
                target: format!("{key}/{path}"),
                title: slot
                    .episode
                    .map_or_else(|| title.clone(), |e| format!("Episode {e}")),
                number: slot.episode,
                season: slot.season.map(|s| (s, format!("Season {s}"))),
            });
        }
        Ok(result)
    }

    fn playable(raw: &str) -> bool {
        target(raw).is_some_and(|(path, _)| Self::kind(path).is_ok())
    }

    fn selection(req: &Request, edition: Edition<'_>, raw: &str) -> Result<Page> {
        let (path, slot) = target(raw).ok_or(Failure::Permission)?;
        if req.cursor.is_some() || Self::kind(path)? != edition.work_kind {
            return Err(Failure::Permission);
        }
        let body = web::fetch::<Self>(&format!("{}/{path}", T::BASE))?;
        let title = Self::details(path, &body)?.title;
        let offers = controls::group::<T>(path, &title, &body)?
            .remove(&slot)
            .ok_or(Failure::Stale)?;
        routing::selected(req, edition, T::NAME, controls::choices::<T>(slot, offers)?)
    }
}
