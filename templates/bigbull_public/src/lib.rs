// SPDX-License-Identifier: GPL-3.0-or-later
//! Catalog and page controls for the BigBull public Turkish registration family.
//! The catalog has one HTTPS origin. Extractors and delivered files require
//! separate host review. No user-agent overrides, cookie state or scripted player.
pub mod api;
mod player;
mod players;
mod serial;

pub use players::Players;

use film_controls::coordinate::excluded;
use omnira_regional_video::{
    Guest,
    web::{self, Episode, Hosted, Result, Web, field, rows},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    protocol::{BookDetails, BookPage},
    templates::media::Edition,
};
use std::{collections::BTreeSet, marker::PhantomData};

pub type Public<T> = Guest<Hosted<Channel<T>>, 2>;
pub struct Channel<T>(PhantomData<T>);

/// A section and its public path are declared together, in the provider's own order.
#[macro_export]
macro_rules! shelves {
    ($($id:literal, $name:literal, $url:literal);+ $(;)?) => {
        const LISTS: &'static [(&'static str, &'static str)] = &[$(($id, $name)),+];
        const PATHS: &'static [&'static str] = &[$($url),+];
    };
}

pub trait Provider: Sized {
    const ID: &'static str;
    const NAME: &'static str;
    const KEY: &'static str;
    const BASE: &'static str;
    const INFO: &'static str;
    const LISTS: &'static [(&'static str, &'static str)];
    const PREFIXES: &'static [(&'static str, &'static str)];
    const SEARCH: (&'static str, &'static str);
    const PAGED_SEARCH: bool = false;
    const HAS_ALTERNATIVES: bool = false;
    const EPISODE_QUERY: bool = false;
    const FRAME_LIMIT: usize = 64;
    const EXCLUDE: &'static [&'static str] = &[];
    const PATHS: &'static [&'static str];

    const IFRAMES: &'static str = "iframe";

    fn list(section: &str, n: u32) -> Result<BookPage> {
        if n > 1 {
            return Ok(web::empty());
        }
        let i = Self::LISTS
            .iter()
            .position(|(key, _)| *key == section)
            .ok_or(Failure::Unsupported)?;
        let path = Self::PATHS.get(i).ok_or(Failure::Unsupported)?;
        index::<Self>(&format!("{}/{path}", Self::BASE), section, n, None)
    }

    fn playback_path(path: &str) -> Result<String> {
        Ok(path.to_owned())
    }

    fn controls(_html: &str, _edition: Edition<'_>, _choices: &mut Players) -> Result<()> {
        Ok(())
    }

    fn cards(_: &str) -> &'static str {
        "a[href]"
    }

    fn search(term: &str, n: u32) -> Result<BookPage> {
        if n > 1 && !Self::PAGED_SEARCH {
            return Ok(web::empty());
        }
        let (path, key) = Self::SEARCH;
        let mut url = web::query(&format!("{}/{path}", Self::BASE), key, term)?;
        if n > 1 {
            url.push_str(&format!("&paged={n}"));
        }
        index::<Self>(&url, "search", n, Some(term))
    }
}

fn permitted<T: Provider>(path: &str) -> bool {
    if web::route(path).is_err() || path.len() > 156 || excluded(path) {
        return false;
    }
    let lower = path.trim_end_matches('/').to_ascii_lowercase();
    if T::EXCLUDE
        .iter()
        .any(|s| lower.split('/').next() == Some(*s))
        || lower.contains("fragman")
        || lower.contains("yetiskin")
        || lower.contains("erotik")
        || lower.contains("izle-18")
        || lower.contains("bos-video")
        || lower.contains("reklam")
        || T::PATHS.iter().any(|v| v.trim_end_matches('/') == lower)
    {
        return false;
    }
    !lower.split('/').any(|part| {
        part.starts_with("wp-")
            || matches!(
                part,
                "tag"
                    | "etiket"
                    | "category"
                    | "kategori"
                    | "dizi-kategori"
                    | "tur"
                    | "film-tur"
                    | "dizi-tur"
                    | "ulke"
                    | "page"
                    | "oyuncu"
                    | "ara"
                    | "search"
                    | "arama"
                    | "hakkimizda"
                    | "iletisim"
                    | "uye-ol"
                    | "giris"
                    | "kayit"
                    | "feed"
                    | "verify"
                    | "admin"
                    | "settings"
                    | "profil"
                    | "reset"
                    | "subscribe"
                    | "delete"
                    | "share"
                    | "member"
                    | "api"
                    | "yil"
                    | "embed"
                    | "player"
            )
    })
}

fn kind<T: Provider>(path: &str) -> Result<&'static str> {
    if !permitted::<T>(path) {
        return Err(Failure::Permission);
    }
    let clean = path.trim_end_matches('/');
    for &(prefix, kind) in T::PREFIXES {
        if let Some(rest) = clean.strip_prefix(prefix).filter(|s| !s.is_empty()) {
            if prefix.is_empty() && rest.contains('/') {
                continue;
            }
            if kind == "movie" && serial::has_marker(clean) {
                continue;
            }
            return Ok(kind);
        }
    }
    Err(Failure::Unsupported)
}

fn normalize(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            'ç' | 'Ç' => 'c',
            'ı' | 'İ' | 'î' | 'Î' => 'i',
            'ş' | 'Ş' => 's',
            'ğ' | 'Ğ' => 'g',
            'ü' | 'Ü' | 'û' | 'Û' => 'u',
            'ö' | 'Ö' => 'o',
            'â' | 'Â' => 'a',
            '-' | '_' => ' ',
            other => other.to_ascii_lowercase(),
        })
        .collect()
}

fn title_valid(title: &str) -> bool {
    !title.is_empty()
        && title.len() <= 512
        && !title.eq_ignore_ascii_case("poster")
        && !excluded(title)
        && !normalize(title).contains("fragman")
}

pub fn page_of<T: Provider>(html: &str, selector: &str, query: Option<&str>) -> Result<BookPage> {
    let mut page = web::empty();
    let mut keys = BTreeSet::new();
    let needle = query.map(normalize);
    for item in rows(
        html,
        selector,
        &[
            ("", "href"),
            ("", "title"),
            ("img", "title"),
            ("img", "alt"),
            ("img", "data-src"),
            ("img", "src"),
            ("img", "data-original"),
            (".name, .title, h2, h3, b", ""),
            ("", ""),
            ("img", "data-lazy-src"),
            ("", "data-title"),
        ],
        512,
    )? {
        let Some(url) = field(&item, 0) else { continue };
        let Some(label) = [10, 1, 2, 7, 3, 8]
            .into_iter()
            .filter_map(|i| field(&item, i))
            .find(|v| !v.eq_ignore_ascii_case("poster"))
        else {
            continue;
        };
        if !title_valid(label) || field(&item, 8).is_some_and(excluded) {
            continue;
        }
        let Some(img) = [4, 6, 9, 5].into_iter().find_map(|i| field(&item, i)) else {
            continue;
        };
        let Some(path) = web::path::<Channel<T>>(url) else {
            continue;
        };
        if needle
            .as_deref()
            .is_some_and(|v| !normalize(label).contains(v) && !normalize(path).contains(v))
        {
            continue;
        }
        if keys.contains(path) {
            continue;
        }
        if let Some(book) = web::item::<Channel<T>>(path, label, Some(img)) {
            keys.insert(path.to_owned());
            page.books.push(book);
        }
    }
    Ok(page)
}

fn index<T: Provider>(url: &str, section: &str, n: u32, q: Option<&str>) -> Result<BookPage> {
    let html = web::fetch::<Channel<T>>(url)?;
    let mut page = page_of::<T>(&html, T::cards(section), q)?;
    if !page.books.is_empty() && q.is_some() && T::PAGED_SEARCH {
        let next = n + 1;
        page.has_next_page = !rows(
            &html,
            &format!("a[rel=next], a[href$='&paged={next}'], a[href*='/page/{next}/']"),
            &[("", "href")],
            24,
        )?
        .is_empty();
    }
    Ok(page)
}

impl<T: Provider> Web for Channel<T> {
    const ID: &'static str = T::ID;
    const KEY: &'static str = T::KEY;
    const NAME: &'static str = T::NAME;
    const LANG: &'static str = "tr";
    const BASE: &'static str = T::BASE;
    const INFO: &'static str = T::INFO;
    const LISTS: &'static [(&'static str, &'static str)] = T::LISTS;
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;

    fn list(section: &str, n: u32) -> Result<BookPage> {
        T::list(section, n)
    }

    fn search(q: &str, n: u32) -> Result<BookPage> {
        T::search(q, n)
    }

    fn kind(path: &str) -> Result<&'static str> {
        kind::<T>(path)
    }

    fn details(path: &str, html: &str) -> Result<BookDetails> {
        let mut info = web::info::<Self>(
            path,
            html,
            &[
                ("meta[property='og:title']", "content"),
                (
                    "#film-aciklama, .film-aciklama, .synopsis p, .post-info-content, .detail-summary, .plot",
                    "",
                ),
                ("meta[property='og:image']", "content"),
                ("h1", ""),
                (
                    "img.poster, .poster-img, .detail-poster, .post-info-poster img",
                    "src",
                ),
            ],
            None,
        )?;
        if !title_valid(&info.title) {
            return Err(Failure::Permission);
        }
        if info.description.is_none() {
            let meta = rows(
                html,
                "meta[property='og:description'], meta[name=description]",
                &[("", "content")],
                8,
            )?;
            info.description = meta
                .first()
                .and_then(|row| field(row, 0))
                .filter(|s| s.len() <= 8192)
                .map(str::to_owned);
        }
        Ok(info)
    }

    fn episodes(path: &str, body: &str) -> Result<Vec<Episode>> {
        serial::entries::<T>(path, body, Self::details(path, body)?.title)
    }

    fn playable(key: &str) -> bool {
        serial::target::<T>(key).is_some()
    }

    fn selection(req: &Request, edition: Edition<'_>, key: &str) -> Result<Page> {
        let (url_path, role) = serial::target::<T>(key).ok_or(Failure::Permission)?;
        if role != edition.work_kind {
            return Err(Failure::Permission);
        }
        player::selected::<T>(req, edition, &url_path)
    }
}
