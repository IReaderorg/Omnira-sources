// SPDX-License-Identifier: Apache-2.0
//! Pencurimovie from CloudX-V2 d59a0061. The plain data-src branch
//! remains usable without a second origin request or an automatic redirect.
#[path = "../../indomax/src/controls.rs"]
pub mod controls;
#[path = "../../indomax/src/player_reference.rs"]
pub mod reference;

use omnira_regional_video::{
    Guest, episode, media, routing,
    web::{self, Episode, Hosted, Result, Web},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request, Track},
    host::html::Node,
    protocol::{BookDetails, BookPage},
    templates::media::Edition,
};
use std::collections::{BTreeMap, BTreeSet};

struct Registration;

fn excluded(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.contains("18+")
        || lower.contains("18-plus")
        || lower.split(|c: char| !c.is_alphanumeric()).any(|word| {
            matches!(
                word,
                "adult"
                    | "semi"
                    | "erotic"
                    | "erotica"
                    | "erotis"
                    | "dewasa"
                    | "nsfw"
                    | "xxx"
                    | "uncensored"
                    | "unrated"
                    | "trailer"
                    | "preview"
                    | "teaser"
                    | "sample"
                    | "premium"
                    | "locked"
                    | "drm"
            )
        })
}

fn cards(body: &str, more: bool) -> Result<BookPage> {
    let mut page = web::empty();
    let mut seen = BTreeSet::new();
    for row in web::rows(
        body,
        "div.ml-item",
        &[
            ("a[href]", "href"),
            ("a", "oldtitle"),
            ("h2", ""),
            ("img", "src"),
            ("img", "data-original"),
            ("img", "data-src"),
            ("img", "data-lazy-src"),
            ("", ""),
            ("span.mli-eps", ""),
        ],
        256,
    )? {
        let Some(href) = web::field(&row, 0) else {
            continue;
        };
        let Some(name) = web::field(&row, 1).or_else(|| web::field(&row, 2)) else {
            continue;
        };
        if excluded(name) || web::field(&row, 7).is_some_and(excluded) {
            continue;
        }
        let title = name.split('(').next().unwrap_or_default().trim();
        if let Some(mut item) = web::item::<Registration>(href, title, None)
            && (web::field(&row, 8).is_none() || item.key.contains("/series/"))
            && seen.insert(item.key.clone())
        {
            item.cover_url = [4, 5, 6, 3].into_iter().find_map(|i| {
                web::item::<Registration>(href, title, web::field(&row, i))?.cover_url
            });
            page.books.push(item);
        }
    }
    page.has_next_page = more && !page.books.is_empty();
    Ok(page)
}

fn offers(html: &str, path: &str, edition: Edition<'_>, bound: Point) -> Result<Vec<Track>> {
    let page = format!("{}/{path}", Registration::BASE);
    let denied = ".locked,.premium,[data-requires-login],[data-requires-auth],[data-private],[data-paid],[data-login-required]";
    let guarded = format!(
        ":is({denied}) div.movieplay, div.movieplay:is({denied}), div.movieplay :is({denied}) :is(video,source,track,iframe)"
    );
    if !web::rows(html, &guarded, &[("", "class")], 128)?.is_empty() {
        return Err(Failure::Unavailable);
    }
    let mut tracks = Vec::new();
    controls::collect(
        html,
        &page,
        Registration::NAME,
        edition,
        "div.movieplay",
        &["data-src"],
        &mut tracks,
    )?;
    // The shared collector owns host selection, expiry and URL checks.
    // Local hints may narrow an existing choice but never create a new one.
    let rows = web::rows(
        html,
        "div.movieplay video, div.movieplay video source, div.movieplay video track",
        &[
            ("", "src"),
            ("", "data-src"),
            ("", "data-lazy-src"),
            ("", "label"),
            ("", "title"),
            ("", "lang"),
            ("", "data-language"),
            ("", "data-requires-login"),
            ("", "data-private"),
            ("", "data-paid"),
        ],
        128,
    )?;
    let scope = bound.map_or((None, None), |(s, n)| (Some(s), Some(n)));
    let mut hints = BTreeMap::<String, Vec<_>>::new();
    for row in &rows {
        let Some(raw) = (0..3).find_map(|i| web::field(row, i)) else {
            continue;
        };
        let Some(url) = web::direct_url(&page, raw) else {
            continue;
        };
        hints.entry(url).or_default().push(row);
    }
    tracks.retain_mut(|track| {
        let Some(url) = track.url.as_deref() else {
            return true;
        };
        let name = episode::filename(url);
        let Some(mut selected) = episode::include(scope, name) else {
            return false;
        };
        let mut language = track.language.clone();
        for row in hints.get(url).into_iter().flatten() {
            if row[7..].iter().any(Option::is_some) {
                return false;
            }
            for label in row[3..5].iter().flatten() {
                let Some(next) = episode::include(selected, label) else {
                    return false;
                };
                selected = next;
            }
            if track.kind == "video" && track.edition.is_none() {
                for tag in row[5..7].iter().flatten().filter_map(|s| spoken(s)) {
                    if language.as_deref().is_some_and(|other| tag != other) {
                        return false;
                    }
                    language = Some(tag.to_owned());
                }
            }
        }
        if track.kind == "video" {
            track.language = language;
            if media::quality(&track.label).is_none()
                && let Some(n) = media::quality(name)
            {
                track.label = format!("{n}p");
            }
        }
        true
    });
    if !tracks
        .iter()
        .any(|track| track.kind == "video" && track.url.is_some())
    {
        tracks.retain(|track| track.kind == "video");
    }
    if tracks.is_empty() {
        return Err(if routing::ROUTING.supported() {
            Failure::Unavailable
        } else {
            Failure::Unsupported
        });
    }
    Ok(tracks)
}

fn spoken(value: &str) -> Option<&str> {
    match value.to_ascii_lowercase().as_str() {
        "indonesia" | "bahasa indonesia" | "indonesian" => Some("id"),
        "japanese" => Some("ja"),
        "english" => Some("en"),
        _ => media::language(value)
            .filter(|s| s.len() == 2 && s.bytes().all(|c| c.is_ascii_alphabetic())),
    }
}

fn coordinates(label: &str, season: u32, episode: u32) -> Result<()> {
    for (markers, expected) in [(["Season", "Musim"], season), (["Episode", "Ep"], episode)] {
        if web::ordinal(label, &markers).is_some_and(|n| n != expected) {
            return Err(Failure::Stale);
        }
    }
    Ok(())
}

fn show(body: &str) -> Result<Vec<Episode>> {
    let doc = Node::parse(body).map_err(|_| Failure::InvalidResponse)?;
    let sections = doc
        .select("div.tvseason")
        .map_err(|_| Failure::InvalidResponse)?;
    if sections.len() > 64 {
        return Err(Failure::InvalidResponse);
    }
    let mut entries = BTreeMap::<(u32, u32), Episode>::new();
    let mut targets = BTreeSet::new();
    let mut remaining = 512;
    for section in sections {
        let heading = section
            .select_first("strong")
            .map_err(|_| Failure::InvalidResponse)?
            .ok_or(Failure::InvalidResponse)?
            .text();
        let season = web::ordinal(&heading, &["Season", "Musim"])
            .filter(|v| (1..=999_999).contains(v))
            .ok_or(Failure::InvalidResponse)?;
        let nodes = section
            .select("div.les-content a[href]:not([hidden],[disabled],[data-premium],[data-locked],[data-paid],[aria-disabled=true],.locked):not(:is([hidden],[data-premium],[data-locked],.locked) *)")
            .map_err(|_| Failure::InvalidResponse)?;
        if nodes.len() > remaining {
            return Err(Failure::InvalidResponse);
        }
        remaining -= nodes.len();
        for node in nodes {
            let label = node.text();
            let Some(n) =
                web::ordinal(&label, &["Episode", "Ep"]).filter(|v| (1..=999_999).contains(v))
            else {
                continue;
            };
            coordinates(&label, season, n)?;
            let Some(href) = node.attr("href") else {
                continue;
            };
            let Some(path) = web::path::<Registration>(&href) else {
                continue;
            };
            if excluded(&label) || excluded(path) || label.len() > 512 {
                continue;
            }
            coordinates(path, season, n)?;
            let target = format!("e{season}-{n}/{path}");
            web::route(&target)?;
            if let Some(old) = entries.get(&(season, n)) {
                if old.target != target {
                    return Err(Failure::Stale);
                }
                continue;
            }
            if !targets.insert(path.to_owned()) {
                return Err(Failure::Stale);
            }
            entries.insert(
                (season, n),
                Episode {
                    target,
                    title: label,
                    number: Some(n),
                    season: Some((season, format!("Season {season}"))),
                },
            );
        }
    }
    if entries.is_empty() {
        return Err(Failure::Unavailable);
    }
    Ok(entries.into_values().collect())
}

type Point = Option<(u32, u32)>;

fn decode(target: &str) -> Option<(&str, Point)> {
    web::route(target).ok()?;
    if excluded(target) {
        return None;
    }
    let (mode, path) = target.split_once('/')?;
    if mode == "film" {
        return (Registration::kind(path).ok()? == "movie").then_some((path, None));
    }
    let (s, n) = mode.strip_prefix('e')?.split_once('-')?;
    let season = s
        .parse::<u32>()
        .ok()
        .filter(|n| (1..=999_999).contains(n))?;
    let number = n
        .parse::<u32>()
        .ok()
        .filter(|n| (1..=999_999).contains(n))?;
    if mode != format!("e{season}-{number}") || coordinates(path, season, number).is_err() {
        return None;
    }
    Some((path, Some((season, number))))
}

impl Web for Registration {
    const ID: &'static str = "org.omnira.id.pencurimovie";
    const KEY: &'static str = "pencurimovie";
    const NAME: &'static str = "Pencurimovie";
    const LANG: &'static str = "id";
    const BASE: &'static str = "https://ww11.pencurimovie.sbs";
    const INFO: &'static str =
        "Telusuri film dan serial menurut musim. Pilih pemutar publik tanpa pengalihan otomatis.";
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("movies", "Film terbaru"),
        ("series", "Serial TV"),
        ("most-rating", "Rating tertinggi"),
        ("top-imdb", "Teratas IMDb"),
        ("malaysia", "Malaysia"),
        ("indonesia", "Indonesia"),
        ("india", "India"),
        ("japan", "Jepang"),
        ("thailand", "Thailand"),
        ("china", "Tiongkok"),
    ];

    fn list(id: &str, n: u32) -> Result<BookPage> {
        let path = match id {
            "movies" | "series" | "most-rating" | "top-imdb" => id.to_owned(),
            "malaysia" | "indonesia" | "india" | "japan" | "thailand" | "china" => {
                format!("country/{id}")
            }
            _ => return Err(Failure::Unsupported),
        };
        let url = format!("{}/{path}/page/{n}", Self::BASE);
        cards(&web::fetch::<Self>(&url)?, true)
    }

    fn search(query: &str, n: u32) -> Result<BookPage> {
        if n != 1 || excluded(query) {
            return Ok(web::empty());
        }
        let url = web::query(&format!("{}/", Self::BASE), "s", query)?;
        cards(&web::fetch::<Self>(&url)?, false)
    }

    fn kind(path: &str) -> Result<&'static str> {
        let value = web::route(path)?.trim_end_matches('/');
        if excluded(value)
            || value
                .split('/')
                .any(|s| matches!(s, "episode" | "page" | "country" | "tag"))
        {
            return Err(Failure::Permission);
        }
        match value.split_once('/') {
            Some(("series", title)) if !title.contains('/') => Ok("series"),
            Some(("movie" | "movies", title)) if !title.contains('/') => Ok("movie"),
            None if !value.contains("series")
                && !matches!(value, "movies" | "most-rating" | "top-imdb") =>
            {
                Ok("movie")
            }
            _ => Err(Failure::InvalidResponse),
        }
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        let mut meta = web::info::<Self>(
            path,
            body,
            &[
                ("div.mvic-desc h3", ""),
                ("div.desc p.f-desc", ""),
                ("meta[property='og:image']", "content"),
                ("meta[property='og:title']", "content"),
                ("div.mvic-desc img", "src"),
            ],
            Some("div.mvic-info a[href*='/genre/']"),
        )?;
        if excluded(&meta.title) || meta.genres.iter().any(|v| excluded(v)) {
            return Err(Failure::Permission);
        }
        if meta.cover_url.is_none() {
            let rows = web::rows(
                body,
                "div.mvic-desc img",
                &[
                    ("", "data-original"),
                    ("", "data-src"),
                    ("", "data-lazy-src"),
                    ("", "src"),
                ],
                1,
            )?;
            if let Some(row) = rows.first() {
                meta.cover_url = row
                    .iter()
                    .flatten()
                    .find_map(|src| web::item::<Self>(path, &meta.title, Some(src))?.cover_url);
            }
        }
        Ok(meta)
    }

    fn episodes(path: &str, body: &str) -> Result<Vec<Episode>> {
        let meta = Self::details(path, body)?;
        if Self::kind(path)? == "series" {
            return show(body);
        }
        if !web::rows(body, "div.tvseason", &[("", "class")], 1)?.is_empty() {
            return Err(Failure::Stale);
        }
        offers(body, path, Edition::movie(), None)?;
        web::film::<Self>(&format!("film/{path}"), &meta.title)
    }

    fn playable(path: &str) -> bool {
        decode(path).is_some()
    }

    fn selection(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        let (path, bound) = decode(target).ok_or(Failure::Permission)?;
        let kind = if bound.is_some() { "series" } else { "movie" };
        if edition.work_kind != kind {
            return Err(Failure::Permission);
        }
        let body = web::fetch::<Self>(&format!("{}/{path}", Self::BASE))?;
        if let Some((season, episode)) = bound {
            for row in web::rows(
                &body,
                "div.mvic-desc h3, div.les-content a.active",
                &[("", "")],
                8,
            )? {
                if let Some(title) = web::field(&row, 0) {
                    if excluded(title) {
                        return Err(Failure::Permission);
                    }
                    coordinates(title, season, episode)?;
                }
            }
        } else {
            Self::details(path, &body)?;
            if !web::rows(&body, "div.tvseason", &[("", "class")], 1)?.is_empty() {
                return Err(Failure::Stale);
            }
        }
        routing::selected(
            req,
            edition,
            Self::NAME,
            offers(&body, path, edition, bound)?,
        )
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 5>);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spoken_languages_are_explicit() {
        assert_eq!(spoken("Bahasa Indonesia"), Some("id"));
        assert!(spoken("Sub Indo").is_none());
        assert!(spoken("720p").is_none());
    }

    #[test]
    fn only_canonical_public_targets_carry_a_coordinate() {
        assert_eq!(
            decode("e2-9/watch/river/"),
            Some(("watch/river/", Some((2, 9))))
        );
        assert!(decode("film/series/river/").is_none());
        assert!(decode("e2-9/watch/season-3-episode-9/").is_none());
        assert!(decode("e02-9/watch/other").is_none());
    }
}
