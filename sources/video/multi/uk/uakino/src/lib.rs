// SPDX-License-Identifier: GPL-3.0-only
//! No embedded players, referral overrides or playlist probes. The second
//! lookup (when needed) is pinned to the listing's published news ID.
mod playlist;

use europe_video::{Fail, text};
use omnira_regional_video::{
    Guest,
    web::{self, Episode, Hosted, Result, Web, field, rows},
};
use omnira_source_sdk::{
    protocol::{BookDetails, BookPage},
    simple::encode_query_component,
    templates::playback::Links,
};
use std::{collections::BTreeSet, fmt::Write};

struct Portal;
type Uakino = Guest<Hosted<Portal>, 5>;
omnira_source_sdk::export_extended_source!(Uakino);

fn identity(path: &str) -> Option<(&'static str, &str)> {
    let local = web::route(path).ok()?;
    let (category, file) = local.rsplit_once('/')?;
    let (id, slug) = file.strip_suffix(".html")?.split_once('-')?;
    if slug.is_empty()
        || id.len() > 12
        || id.starts_with('0')
        || !id.bytes().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    if category
        .split('/')
        .any(|v| matches!(v, "news" | "franchise" | "anonsi" | "adult" | "18plus"))
    {
        return None;
    }
    let kind = match category.split('/').next()? {
        "filmy" => "movie",
        "cartoon" if !category.split('/').any(|v| v == "cartoonseries") => "movie",
        "cartoon" | "seriesss" => "series",
        "animeukr" => "anime",
        _ => return None,
    };
    Some((kind, id))
}

// The upstream playlist selects episodes by exact label, independently
// of voice. Encode it losslessly so a refreshed row never shifts indices.
fn handle(path: &str, label: &str) -> Option<String> {
    let label = text(label, 64)?;
    let mut value = String::from("ep-");
    for b in label.bytes() {
        write!(value, "{b:02x}").ok()?;
    }
    value.push('/');
    value.push_str(path);
    web::route(&value).ok()?;
    Some(value)
}

fn selection(target: &str) -> Option<&str> {
    let (id, path) = target.strip_prefix("ep-")?.split_once('/')?;
    ((2..=128).contains(&id.len())
        && id.len().is_multiple_of(2)
        && id
            .bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        && identity(path)?.0 != "movie")
        .then_some(path)
}

fn playlist_id<'a>(path: &'a str, body: &str) -> Result<&'a str> {
    let (_, id) = identity(path).ok_or(Fail::Permission)?;
    for row in rows(body, "link[rel~=canonical]", &[("", "href")], 4)? {
        if field(&row, 0).and_then(web::path::<Portal>) != Some(path) {
            return Err(Fail::Stale);
        }
    }
    let metadata = rows(
        body,
        "div.playlists-ajax[data-news_id]",
        &[("", "data-news_id")],
        8,
    )?;
    if metadata.iter().any(|v| field(v, 0) != Some(id)) {
        return Err(Fail::Stale);
    }
    Ok(id)
}

fn playlist(id: &str) -> Result<Vec<web::Row>> {
    let url = format!(
        "{}/engine/ajax/playlists.php?news_id={id}&xfield=playlist",
        Portal::BASE
    );
    let response = web::fetch::<Portal>(&url)?;
    let body = playlist::body(&response, id)?;
    rows(
        &body,
        concat!(
            "div.playlists-videos:not([hidden]):not([data-locked]):not([data-drm]):not([data-premium]):not([data-headers]):not([data-license]) li[data-file]:not([disabled]):not([data-locked]):not([data-drm]):not([data-license]):not(.trailer)",
            ":not([data-headers]):not([data-cookie]):not([data-referer]):not([data-encrypted])",
            ":not([data-premium]):not([data-key]):not([data-preview]):not([hidden])"
        ),
        &[("", ""), ("", "data-file"), ("", "data-voice")],
        512,
    )
}

impl Web for Portal {
    const ID: &'static str = "org.omnira.uk.uakino";
    const KEY: &'static str = "uakino";
    const NAME: &'static str = "Uakino";
    const LANG: &'static str = "uk";
    const BASE: &'static str = "https://uakino.best";
    const INFO: &'static str =
        "Уточнений вибір серії та озвучення. Лише відкриті плейлисти й прямі файли.";
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("filmy", "Фільми"),
        ("seriesss", "Серіали"),
        ("doramy", "Дорами"),
        ("cartoon", "Мультфільми"),
        ("cartoonseries", "Мультсеріали"),
        ("animeukr", "Аніме"),
    ];
    fn list(section: &str, page: u32) -> Result<BookPage> {
        let dir = match section {
            "doramy" => "seriesss/doramy",
            "cartoonseries" => "cartoon/cartoonseries",
            other => other,
        };
        let body = web::fetch::<Self>(&format!("{}/{dir}/page/{page}", Self::BASE))?;
        let next = format!(
            "a[href$='/page/{}'], a[href$='/page/{}/']",
            page + 1,
            page + 1
        );
        let target = format!("/{dir}/page/{}", page + 1);
        let more = rows(&body, &next, &[("", "href")], 64)?
            .iter()
            .filter_map(|r| field(r, 0))
            .any(|href| {
                href.strip_prefix(Self::BASE)
                    .unwrap_or(href)
                    .trim_end_matches('/')
                    == target
            });
        let mut result = catalog(&body, "div.owl-item, div.movie-item", more)?;
        result.books.retain(|item| {
            let Some(path) = web::path::<Self>(&item.key) else {
                return false;
            };
            match section {
                "cartoon" => matches!(Self::kind(path), Ok("movie")),
                "seriesss" => !path.starts_with("seriesss/doramy/"),
                _ => true,
            }
        });
        result.has_next_page &= !result.books.is_empty();
        Ok(result)
    }

    fn search(term: &str, page: u32) -> Result<BookPage> {
        if page != 1 {
            return Ok(web::empty());
        }
        if term.contains(['/', '\\', '%']) || matches!(term, "." | "..") {
            return Err(Fail::Permission);
        }
        let url = format!("{}/search/{}/", Self::BASE, encode_query_component(term));
        catalog(
            &web::fetch::<Self>(&url)?,
            "div.movie-item.short-item",
            false,
        )
    }

    fn kind(path: &str) -> Result<&'static str> {
        identity(path).map(|v| v.0).ok_or(Fail::Permission)
    }

    fn details(path: &str, html: &str) -> Result<BookDetails> {
        playlist_id(path, html)?;
        web::info::<Self>(
            path,
            html,
            &[
                ("h1 span.solototle", ""),
                ("div[itemprop=description]", ""),
                ("div.film-poster img", "src"),
            ],
            Some(
                ".fi-desc a[href*='/filmy/'], .fi-desc a[href*='/seriesss/'], .fi-desc a[href*='/cartoon/']",
            ),
        )
    }

    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        if Self::kind(path)? == "movie" {
            return web::film::<Self>(path, &Self::details(path, html)?.title);
        }
        let rows = playlist(playlist_id(path, html)?)?;
        let mut known = BTreeSet::new();
        let mut items = Vec::new();
        for row in rows {
            let Some(label) = field(&row, 0) else {
                continue;
            };
            let Some(id) = handle(path, label) else {
                continue;
            };
            if !playlist::choices(&row)?.is_empty()
                && known.insert(id.clone())
                && let Some(ep) =
                    web::episode::<Self>(&id, label, web::ordinal(label, &["серія", "Серія"]))
            {
                items.push(ep);
            }
        }
        Ok(items)
    }

    fn playable(target: &str) -> bool {
        identity(target).is_some_and(|v| v.0 == "movie") || selection(target).is_some()
    }

    fn load(target: &str, links: &mut Links) -> Result<()> {
        if !Self::playable(target) {
            return Err(Fail::Permission);
        }
        let label = selection(target);
        let path = label.unwrap_or(target);
        let body = web::fetch::<Self>(&format!("{}/{path}", Self::BASE))?;
        let id = playlist_id(path, &body)?;
        if label.is_none() {
            let tracks = playlist::film(&body)?;
            if !tracks.is_empty() {
                for track in tracks {
                    links.add(track)?;
                }
                return Ok(());
            }
        }
        let mut found = false;
        for row in playlist(id)? {
            if label.is_some()
                && field(&row, 0).and_then(|s| handle(path, s)).as_deref() != Some(target)
            {
                continue;
            }
            found = true;
            for track in playlist::choices(&row)? {
                links.add(track)?;
            }
        }
        if label.is_some() && !found {
            return Err(Fail::Stale);
        }
        Ok(())
    }
}

fn catalog(body: &str, selector: &str, more: bool) -> Result<BookPage> {
    web::catalog::<Portal>(
        body,
        selector,
        &[
            ("a.movie-title, a.full-movie", "href"),
            ("a.movie-title, div.full-movie-title", ""),
            ("img", "src"),
        ],
        more,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_positional_or_cross_category_episode_fallback() {
        let path = "seriesss/doramy/34-rain.html";
        let a = handle(path, "3 серія").expect("bind episode three to its series path");
        assert_eq!(
            selection(&a).expect("recover the series path from the episode handle"),
            path
        );
        assert_ne!(
            a,
            handle(path, "4 серія").expect("build a separate handle for episode four")
        );
        assert!(!Portal::playable(&a.replace(path, "filmy/34-rain.html")));
        assert!(identity("franchise/20-sample.html").is_none());
        assert!(identity("filmy/anonsi/34-rain.html").is_none());
        assert!(identity("filmy/34-rain.html?ref=x").is_none());
    }
}
