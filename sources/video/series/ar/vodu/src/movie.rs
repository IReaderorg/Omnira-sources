// SPDX-License-Identifier: Apache-2.0
//! The same /item/ namespace serves movies and series. Keep legacy series keys.
//! The film/ prefix is an internal key only. Never send it to the site.
use super::{Hosted, Registration};
use omnira_regional_video::{
    Site,
    web::{self, Result, Web},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    protocol::{BookDetails, BookPage},
};

pub struct Catalogue;

pub fn item(key: &str) -> Option<&str> {
    let path = key.strip_prefix("film/")?;
    let id = path.strip_prefix("item/")?;
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        || web::route(key).is_err() {
        return None;
    }
    Some(path)
}

pub fn card<'a>(href: &'a str, chip: &str) -> Option<std::borrow::Cow<'a, str>> {
    let path = web::path::<Registration>(href)?;
    path.strip_prefix("item/")?;
    let label = chip.trim().to_ascii_lowercase();
    let series = label.contains("series") || label.contains("مسلسل");
    let film = label.split(|c: char| !c.is_alphanumeric())
        .any(|w| matches!(w, "movie" | "film" | "فيلم"));
    match (series, film) {
        (true, false) => Some(path.into()),
        (false, true) => {
            let key = format!("film/{path}");
            item(&key)?;
            Some(key.into())
        }
        _ => None,
    }
}

fn page(key: &str) -> Result<String> {
    let path = item(key).ok_or(Failure::Permission)?;
    web::fetch::<Registration>(&format!("{}/{path}", Registration::BASE))
}

fn bound_link<'a>(key: &str, href: &'a str) -> Option<&'a str> {
    let expected = item(key)?.strip_prefix("item/")?;
    if !href.starts_with('/') && !href.starts_with(Registration::BASE) {
        return None;
    }
    let target = web::path::<Registration>(href)?;
    (target.strip_prefix("play/")? == expected).then_some(target)
}

// The provider also has an inferred /play/ fallback. Only a matching public
// link actually returned for this item may authorize the second selection GET.
pub fn play(key: &str, body: &str) -> Result<String> {
    let rows = web::rows(
        body,
        concat!(
            "#seasonTabs, div[id^='seasonPanel_'], ",
            "a[href*='/play/']:not([onclick]):not([hidden]):not([disabled]):not([aria-hidden=true])",
            ":not([aria-disabled=true]):not([data-ticket]):not([data-drm]):not([data-locked])",
            ":not([data-premium]):not([data-license]):not([data-protected]):not([data-headers])",
            ":not([data-expiry]):not([data-expires]):not([data-subscription]):not([data-auth])",
            ":not([data-encrypted]):not(.locked):not(.trailer):not(.ad):not(.premium):not(.hidden)"
        ),
        &[("", "href")],
        32,
    )?;
    let mut link = None;
    for row in &rows {
        let href = web::field(row, 0).ok_or(Failure::Stale)?;
        link = Some(bound_link(key, href).ok_or(Failure::Stale)?);
    }
    let path = link.ok_or(Failure::Unavailable)?;
    Ok(format!("{}/{path}", Registration::BASE))
}

pub fn player(target: &str) -> Result<String> {
    play(target, &page(target)?)
}

// Only the public item lookup needs translation. The regular Web owner
// still handles paging, key encoding, approval and playback dispatch.
impl Site for Catalogue {
    const ID: &'static str = Registration::ID;
    const NAME: &'static str = Registration::NAME;
    const LANG: &'static str = Registration::LANG;
    const BASE: &'static str = Registration::BASE;
    const INFO: &'static str = Registration::INFO;
    const LISTS: &'static [(&'static str, &'static str)] = Registration::LISTS;
    const HTML: bool = true;
    const NSFW: bool = Registration::NSFW;

    fn list(section: &str, n: u32) -> Result<BookPage> {
        Registration::list(section, n)
    }

    fn search(query: &str, n: u32) -> Result<BookPage> {
        Registration::search(query, n)
    }

    fn kind(key: &str) -> Result<&'static str> {
        Hosted::<Registration>::kind(key)
    }

    fn details(key: &str) -> Result<BookDetails> {
        if item(key).is_none() {
            return Hosted::<Registration>::details(key);
        }
        let body = page(key)?;
        play(key, &body)?;
        Registration::details(key, &body)
    }

    fn episodes(req: &Request) -> Result<Page> {
        if item(&req.work_key).is_none() {
            return Hosted::<Registration>::episodes(req);
        }
        Registration::episode_page(req, &page(&req.work_key)?)
    }

    fn links(req: &Request, handle: &str, provider: &str) -> Result<Page> {
        let (kind, token) = handle.strip_prefix("builtin.vodu.")
            .and_then(|rest| rest.split_once('.')).ok_or(Failure::Permission)?;
        let (_, path) = token.split_once('.').ok_or(Failure::Permission)?;
        if !(kind == "movie" && path.starts_with("film.item.")
            || kind == "series" && path.starts_with("play.episode."))
        {
            return Err(Failure::Permission);
        }
        Hosted::<Registration>::links(req, handle, provider)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_series_keep_their_key_and_films_require_a_matching_explicit_player() {
        let key = card("/item/77", "Movie").unwrap();
        assert_eq!(key, "film/item/77");
        assert_eq!(card("/item/77", "مسلسل").unwrap(), "item/77");
        assert!(card("/item/77", "Series Movie").is_none());
        assert!(card("/item/77", "").is_none());
        assert_eq!(item(&key), Some("item/77"));
        assert_eq!(bound_link(&key, "/play/77"), Some("play/77"));
        for href in ["/play/7", "/play/episode/77", "/play/77?f=1", "https://other.example.org/play/77"] {
            assert!(bound_link(&key, href).is_none());
        }
    }
}
