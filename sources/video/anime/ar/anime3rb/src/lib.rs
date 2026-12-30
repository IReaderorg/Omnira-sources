// SPDX-License-Identifier: Apache-2.0
//! Anime3rb's public HTML surface. No Livewire submission, stored session
//! or mobile client. An attached download is never a playback track.
pub mod player;

use omnira_regional_video::{
    Guest, episode, routing,
    web::{self, Episode, Hosted, Result, Web},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    protocol::{BookDetails, BookPage},
    templates::media::Edition,
};
use std::collections::BTreeMap;

struct Anime3rb;

fn selection(path: &str) -> Option<(&str, &str)> {
    let (kind, slug) = web::route(path)
        .ok()?
        .trim_end_matches('/')
        .split_once('/')?;
    match kind {
        "titles" | "title" | "anime" | "movie" | "film" if !slug.contains('/') => {
            Some((kind, slug))
        }
        "episode" if slug.split('/').count() <= 2 => Some((kind, slug)),
        _ => None,
    }
}

fn cards(html: &str, search: bool) -> Result<BookPage> {
    if !search {
        return web::catalog::<Anime3rb>(
            html,
            "#videos a.video-card, .glide__slide:not(.glide__slide--clone) a.video-card",
            &[
                ("", "href"),
                ("h3.title-name", ""),
                ("img", "data-src"),
                ("", "title"),
                ("img", "src"),
                ("", "data-title"),
            ],
            false,
        );
    }
    let mut list = web::empty();
    let mut seen = std::collections::BTreeSet::new();
    for row in web::rows(
        html,
        ".titles-list .title-card, .search-results .title-card, a.simple-title-card, \
         .search-results a[href], .titles-list a[href]",
        &[
            ("", "href"),
            ("a[href]", "href"),
            (".title-name,h2,h3,h4", ""),
            ("", "data-title"),
            ("", "title"),
            ("img", "data-src"),
            ("img", "src"),
            ("", ""),
        ],
        512,
    )? {
        let Some(href) = [0, 1]
            .into_iter()
            .filter_map(|i| web::field(&row, i))
            .find(|href| {
                web::path::<Anime3rb>(href)
                    .and_then(selection)
                    .is_some_and(|(section, _)| matches!(section, "titles" | "title" | "anime"))
            })
        else {
            continue;
        };
        let Some(title) = [2, 3, 4, 7].into_iter().find_map(|i| web::field(&row, i)) else {
            continue;
        };
        let image = web::field(&row, 5).or_else(|| web::field(&row, 6));
        if let Some(book) = web::item::<Anime3rb>(href, title, image)
            && seen.insert(book.key.clone())
        {
            list.books.push(book);
        }
    }
    Ok(list)
}

fn numbered(value: &str) -> Option<u32> {
    let plain = value.trim();
    let number = if plain
        .chars()
        .all(|c| matches!(c, '0'..='9' | '٠'..='٩' | '۰'..='۹'))
    {
        web::ordinal(&format!("ep {plain}"), &["ep"])
    } else if !plain.contains('.') {
        web::ordinal(plain, &["الحلقة", "حلقة", "episode", "ep"])
    } else {
        None
    };
    number.filter(|n| (1..=9999).contains(n))
}

fn movie(html: &str) -> Result<bool> {
    let fields = web::rows(
        html,
        "html",
        &[("h1", ""), (".anime-type, .badge, .type, [data-type]", "")],
        1,
    )?;
    Ok(fields.iter().flatten().flatten().any(|s| {
        s.split(|c: char| !c.is_alphanumeric()).any(|word| {
            word == "فيلم"
                || word.eq_ignore_ascii_case("film")
                || word.eq_ignore_ascii_case("movie")
        })
    }))
}

impl Web for Anime3rb {
    const ID: &'static str = "org.omnira.ar.anime3rb";
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const KEY: &'static str = "anime3rb";
    const NAME: &'static str = "Anime3rb";
    const LANG: &'static str = "ar";
    const BASE: &'static str = "https://anime3rb.com";
    const INFO: &'static str =
        "الأنمي المترجم إلى العربية من الصفحات العامة. تتطلب المشاهدة رابطًا مباشرًا مصرحًا به.";
    const LISTS: &'static [(&'static str, &'static str)] = &[("home", "الرئيسية")];

    fn list(section: &str, n: u32) -> Result<BookPage> {
        if section != "home" {
            return Err(Failure::Unsupported);
        }
        if n != 1 {
            return Ok(web::empty());
        }
        cards(&web::fetch::<Self>(&format!("{}/", Self::BASE))?, false)
    }

    fn search(query: &str, n: u32) -> Result<BookPage> {
        if n != 1 {
            return Ok(web::empty());
        }
        let url = web::query(&format!("{}/search", Self::BASE), "q", query)?;
        cards(&web::fetch::<Self>(&url)?, true)
    }

    fn catalog_path(raw: &str) -> Result<&str> {
        selection(raw).map(|_| raw).ok_or(Failure::InvalidResponse)
    }

    fn kind(path: &str) -> Result<&'static str> {
        match selection(path) {
            Some(("film" | "movie", _)) => Ok("movie"),
            Some(_) => Ok("anime"),
            None => Err(Failure::InvalidResponse),
        }
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        let mut info = web::info::<Self>(
            path,
            body,
            &[
                ("h1", ""),
                ("p.synopsis", ""),
                (".anime-poster img, .poster img, .cover img", "data-src"),
                ("meta[property='og:title']", "content"),
                ("meta[property='og:image']", "content"),
            ],
            None,
        )?;
        if info.description.is_none() {
            info.description = web::rows(body, "meta[name='description']", &[("", "content")], 1)?
                .first()
                .and_then(|row| web::field(row, 0))
                .filter(|v| v.len() <= 8192)
                .map(str::to_owned);
        }
        Ok(info)
    }

    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        let (section, slug) = selection(path).ok_or(Failure::InvalidResponse)?;
        let film = Self::kind(path)? == "movie" || movie(html)?;
        let mut entries: Vec<Episode> = Vec::new();
        let mut seen = BTreeMap::<String, usize>::new();
        let mut controls = web::rows(
            html,
            ".video-list a[href], .videos-list a[href], .videos-container a[href]",
            FIELDS,
            512,
        )?;
        if controls.is_empty() {
            controls = web::rows(html, "a[href*='/episode/']", FIELDS, 512)?;
        }
        for row in controls {
            let Some(url) = web::field(&row, 0) else {
                continue;
            };
            let Some(target) = web::path::<Self>(url) else {
                continue;
            };
            let Some(("episode", id)) = selection(target) else {
                continue;
            };
            if let Some((parent, _)) = id.split_once('/') {
                let owner = slug.split_once('/').map_or(slug, |(name, _)| name);
                if parent != owner {
                    continue;
                }
            }
            let mut number = [1, 2, 3, 4]
                .into_iter()
                .filter_map(|i| web::field(&row, i))
                .find_map(numbered);
            if number.is_none() {
                number = id.split_once('/').and_then(|(_, suffix)| numbered(suffix));
            }
            let title = [5, 6, 7, 4, 8]
                .into_iter()
                .find_map(|i| web::field(&row, i))
                .unwrap_or("");
            let Some(ep) = web::episode::<Self>(url, title, number) else {
                continue;
            };
            if let Some(&pos) = seen.get(&ep.target) {
                let previous = &mut entries[pos];
                if matches!((previous.number, ep.number), (Some(a), Some(b)) if a != b) {
                    return Err(Failure::Stale);
                }
                previous.number = previous.number.or(ep.number);
                continue;
            }
            seen.insert(ep.target.clone(), entries.len());
            entries.push(ep);
        }
        entries.sort_by_key(|entry| entry.number.unwrap_or(u32::MAX));
        if entries.is_empty() && (section == "episode" || film) {
            return web::film::<Self>(path, &Self::details(path, html)?.title);
        }
        if film && entries.len() > 1 {
            return Err(Failure::Stale);
        }
        if entries.is_empty() {
            return Err(Failure::Unavailable);
        }
        Ok(entries)
    }

    fn playable(path: &str) -> bool {
        selection(path).is_some()
    }

    fn selection(req: &Request, edition: Edition<'_>, path: &str) -> Result<Page> {
        let (section, id) = crate::selection(path).ok_or(Failure::Permission)?;
        if req.extraction()?.1.is_some()
            || !matches!(edition.work_kind, "anime" | "movie")
            || section != "episode" && edition.work_kind != Self::kind(path)?
        {
            return Err(Failure::Permission);
        }
        let page = format!("{}/{path}", Self::BASE);
        let html = web::fetch::<Self>(&page)?;
        if !matches!(section, "episode" | "film" | "movie") && !movie(&html)? {
            return Err(Failure::Stale);
        }
        // The /episode/{series}/{ordinal} route is also used by episodes().
        // A single component may be an opaque post id, never its ordinal.
        let mut scope = (None, None);
        if section == "episode" {
            if let Some((_, suffix)) = id.split_once('/') {
                scope.1 = numbered(suffix);
            }
            for part in id.split('/') {
                scope = episode::include(scope, part).ok_or(Failure::Stale)?;
            }
        }
        let tracks = player::selected(&page, &html, edition, scope)?;
        routing::selected(req, edition, Self::NAME, tracks)
    }
}

const FIELDS: &[web::Field] = &[
    ("", "href"),
    ("", "data-episode-number"),
    (
        ".video-data, .video-metadata, .episode-data, .episode-info",
        "data-episode-number",
    ),
    (".number,.episode-number", ""),
    (
        ".video-data > :first-child,.video-metadata > :first-child",
        "",
    ),
    (
        ".video-data > :nth-child(2),.video-metadata > :nth-child(2)",
        "",
    ),
    (".episode-name,.title,h3,h4", ""),
    ("", "title"),
    ("", ""),
];

omnira_source_sdk::export_extended_source!(Guest<Hosted<Anime3rb>, 4>);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_download_or_guessed_coordinate() {
        assert_eq!(selection("episode/river/2/"), Some(("episode", "river/2")));
        for path in [
            "download/9",
            "episode/../9",
            "episode/river/1/admin",
            "episode/x?y",
            "player/7",
        ] {
            assert!(selection(path).is_none());
        }
        assert_eq!(numbered("الحلقة ٣"), Some(3));
        assert_eq!(numbered("الحلقة ٢.٥"), None);
        assert_eq!(numbered("20235"), None);
    }
}
