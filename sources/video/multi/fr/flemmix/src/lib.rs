// SPDX-License-Identifier: Apache-2.0
use omnira_regional_video::{
    Guest, Site, media,
    web::{self, Episode, Hosted, Result, Web},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    protocol::{BookDetails, BookPage},
    templates::playback::Links,
};
use std::collections::BTreeSet;

mod players;
mod transport;

struct Flemmix;
struct Catalog;

fn kind(raw: &str) -> Option<&'static str> {
    let path = web::route(raw).ok()?.strip_suffix(".html")?;
    let lang = path.starts_with("vf/") || path.starts_with("vostfr/");
    let rest = path
        .strip_prefix("vf/")
        .or_else(|| path.strip_prefix("vostfr/"))
        .unwrap_or(path);
    let (route, slug) = rest.split_once('/').unwrap_or(("", rest));
    let (num, name) = slug.split_once('-')?;
    if num.is_empty()
        || !num.bytes().all(|b| b.is_ascii_digit())
        || name.is_empty()
        || name.contains('/')
    {
        return None;
    }
    match route {
        "film-en-streaming" | "film-ancien" => Some("movie"),
        "serie-en-streaming" | "saison-complete" => Some("series"),
        "" if lang => Some(
            if web::ordinal(name, &["saison", "season", "serie", "series"]).is_some() {
                "series"
            } else {
                "movie"
            },
        ),
        _ => None,
    }
}

fn catalog(body: &str, filter: Option<&str>, n: u32) -> Result<BookPage> {
    let mut items = web::empty();
    let mut seen = BTreeSet::new();
    for row in web::rows(
        body,
        ".full-wrap > .mov, a.fsr-wrap, a.mov-t",
        &[
            ("a.mov-t", "href"),
            ("", "href"),
            ("a.mov-t", ""),
            (".fsr-title", ""),
            ("", ""),
            (".nbloc1-2, .block-sai", ""),
            ("img", "data-src"),
            ("img", "data-lazy-src"),
            ("img", "src"),
            ("a.mov-t", "title"),
        ],
        1024,
    )? {
        let Some(path) = [0, 1]
            .into_iter()
            .find_map(|i| web::field(&row, i))
            .and_then(web::path::<Flemmix>)
        else {
            continue;
        };
        let Some(media) = kind(path) else { continue };
        if filter.is_some_and(|wanted| wanted != media) || !seen.insert(path.to_owned()) {
            continue;
        }
        let Some(title) = [2, 3, 9, 4].into_iter().find_map(|i| web::field(&row, i)) else {
            continue;
        };
        let mut display = title.to_owned();
        if media == "series"
            && web::ordinal(title, &["saison"]).is_none()
            && let Some(s) =
                web::field(&row, 5).and_then(|label| web::ordinal(label, &["saison", "s"]))
        {
            display.push_str(&format!(" - Saison {s}"));
        }
        let cover = (6..=8).find_map(|i| web::field(&row, i));
        if let Some(book) = web::item::<Flemmix>(path, &display, cover) {
            if items.books.len() >= 512 {
                return Err(Failure::InvalidResponse);
            }
            items.books.push(book);
        }
    }
    if let Some(section) = filter
        && !items.books.is_empty()
    {
        let prefix = if section == "movie" {
            "/film-en-streaming/page/"
        } else {
            "/serie-en-streaming/page/"
        };
        items.has_next_page = web::rows(body, "a[href*='/page/']", &[("", "href")], 256)?
            .iter()
            .filter_map(|r| web::field(r, 0))
            .filter_map(|raw| {
                raw.strip_prefix(Flemmix::BASE)
                    .unwrap_or(raw)
                    .strip_prefix(prefix)
            })
            .filter_map(|n| n.trim_end_matches('/').parse::<u32>().ok())
            .any(|page| page > n);
    }
    Ok(items)
}

fn verify(path: &str, body: &str) -> Result<()> {
    for row in web::rows(body, "link[rel=canonical]", &[("", "href")], 4)? {
        if web::field(&row, 0).and_then(web::path::<Flemmix>) != Some(path) {
            return Err(Failure::Stale);
        }
    }
    Ok(())
}

impl Web for Flemmix {
    const ID: &'static str = "org.omnira.fr.flemmix";
    const KEY: &'static str = "flemmix";
    const NAME: &'static str = "Flemmix";
    const LANG: &'static str = "fr";
    const BASE: &'static str = "https://flemmix.mobi";
    const INFO: &'static str =
        "Films et séries sur les pages publiques, versions et lecteurs directs autorisés.";
    const LISTS: &'static [(&'static str, &'static str)] =
        &[("movie", "Derniers films"), ("tv", "Dernières séries")];
    fn list(id: &str, n: u32) -> Result<BookPage> {
        let (route, kind) = match id {
            "movie" => ("film-en-streaming", "movie"),
            "tv" => ("serie-en-streaming", "series"),
            _ => return Err(Failure::Unsupported),
        };
        let path = if n == 1 {
            format!("{route}/")
        } else {
            format!("{route}/page/{n}/")
        };
        catalog(&transport::get(&path)?, Some(kind), n)
    }
    fn search(term: &str, n: u32) -> Result<BookPage> {
        transport::search(term, n)
    }
    fn kind(path: &str) -> Result<&'static str> {
        kind(path).ok_or(Failure::InvalidResponse)
    }
    fn details(path: &str, body: &str) -> Result<BookDetails> {
        verify(path, body)?;
        web::info::<Self>(
            path,
            body,
            &[
                ("h1[itemprop=name], h1", ""),
                ("span[itemprop=description]", ""),
                ("img#posterimg", "src"),
                (
                    "meta[property='og:title'],meta[name='twitter:title']",
                    "content",
                ),
                ("meta[property='og:image']", "content"),
            ],
            Some("span[itemprop=genre]"),
        )
    }
    fn episodes(path: &str, body: &str) -> Result<Vec<Episode>> {
        verify(path, body)?;
        players::index(path, body)
    }
    fn playable(target: &str) -> bool {
        players::selection(target).is_some()
    }
    fn load(target: &str, links: &mut Links) -> Result<()> {
        players::deliver(target, links)
    }
}

impl Site for Catalog {
    const ID: &'static str = Flemmix::ID;
    const NAME: &'static str = Flemmix::NAME;
    const LANG: &'static str = Flemmix::LANG;
    const BASE: &'static str = Flemmix::BASE;
    const INFO: &'static str = Flemmix::INFO;
    const LISTS: &'static [(&'static str, &'static str)] = Flemmix::LISTS;
    const HTML: bool = true;
    fn list(id: &str, n: u32) -> Result<BookPage> {
        Flemmix::list(id, n)
    }
    fn search(term: &str, n: u32) -> Result<BookPage> {
        Flemmix::search(term, n)
    }
    fn kind(key: &str) -> Result<&'static str> {
        Flemmix::kind(key)
    }
    fn details(key: &str) -> Result<BookDetails> {
        Self::kind(key)?;
        Flemmix::details(key, &transport::get(key)?)
    }
    fn episodes(req: &Request) -> Result<Page> {
        Self::kind(&req.work_key)?;
        Flemmix::episode_page(req, &transport::get(&req.work_key)?)
    }
    fn links(req: &Request, handle: &str, key: &str) -> Result<Page> {
        if !handle.starts_with("builtin.flemmix.movie.h.")
            && !handle.starts_with("builtin.flemmix.series.p.")
        {
            return Err(Failure::Permission);
        }
        Hosted::<Flemmix>::links(req, handle, key)
    }
}

omnira_source_sdk::export_extended_source!(transport::Public);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_language_path_does_not_override_a_series() {
        assert_eq!(
            kind("vf/serie-en-streaming/871-example.html"),
            Some("series")
        );
        assert_eq!(kind("vostfr/8-example-saison-2.html"), Some("series"));
        assert_eq!(kind("film-en-streaming/91-river.html"), Some("movie"));
        assert_eq!(kind("admin/91-river.html"), None);
    }
}
