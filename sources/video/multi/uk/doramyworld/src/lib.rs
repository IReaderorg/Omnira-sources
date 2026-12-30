// SPDX-License-Identifier: GPL-3.0-only
//! The catalog owns the episode grid. Never follow or store third-party frame URLs.
use europe_video::{Fail, https, text};
use omnira_regional_video::{
    Guest, media,
    web::{self, Episode, Hosted, Result, Web, rows},
};
use omnira_source_sdk::{
    content::Track,
    host::html::Node,
    protocol::{BookDetails, BookPage},
    simple::encode_query_component,
    templates::playback::Links,
};
use std::collections::BTreeMap;

struct Doramy;
type DoramyWorld = Guest<Hosted<Doramy>, 2>;
omnira_source_sdk::export_extended_source!(DoramyWorld);

fn catalog(html: &str, page: Option<u32>) -> Result<BookPage> {
    let next = if let Some(n) = page {
        !rows(
            html,
            &format!("a[href$='/page/{}/']", n + 1),
            &[("", "href")],
            32,
        )?
        .is_empty()
    } else {
        false
    };
    web::catalog::<Doramy>(
        html,
        "article.type-dorama, article.type-film, article.type-show",
        &[
            ("h3.post-title a", "href"),
            ("h3.post-title a span", ""),
            ("img", "src"),
            ("h3.post-title a", ""),
        ],
        next,
    )
}

fn article(raw: &str) -> Option<&'static str> {
    let (dir, slug) = web::route(raw)
        .ok()?
        .trim_end_matches('/')
        .split_once('/')?;
    if slug.is_empty() || slug.contains('/') || slug == "page" {
        return None;
    }
    match dir {
        "film" => Some("movie"),
        "dorama" | "show" => Some("series"),
        _ => None,
    }
}

type Pair = (u32, u32);
const FILM: Pair = (0, 0);

fn split(target: &str) -> Option<(&str, Pair)> {
    let (s, tail) = target.split_once('/')?;
    let (e, path) = tail.split_once('/')?;
    let n: Pair = (s.parse().ok()?, e.parse().ok()?);
    if s != n.0.to_string() || e != n.1.to_string() {
        return None;
    }
    match (article(path)?, n) {
        ("movie", FILM) | ("series", (1..=999_999, 1..=999_999)) => Some((path, n)),
        _ => None,
    }
}

#[derive(Default)]
struct Entry {
    title: String,
    tracks: BTreeMap<String, Track>,
}

fn number(title: &str) -> Option<u32> {
    let mut tokens = title
        .split(|ch: char| !ch.is_ascii_digit())
        .filter(|s| !s.is_empty());
    let n = tokens.next()?.parse::<u32>().ok()?;
    (tokens.next().is_none() && (1..=999_999).contains(&n)).then_some(n)
}

fn choice(raw: &str, label: &str, id: &str) -> Option<Track> {
    let media_url = if raw.starts_with("//") {
        format!("https:{raw}")
    } else {
        raw.to_owned()
    };
    let url = https(&media_url)?;
    if !url
        .split('?')
        .next()?
        .to_ascii_lowercase()
        .ends_with(".m3u8")
    {
        return None;
    }
    let lower = label.to_lowercase();
    if lower.contains("трейлер") || lower.contains("trailer") {
        return None;
    }
    let name = media::label(label).unwrap_or(Doramy::NAME);
    let mut track = media::video(
        url,
        Some("hls"),
        name,
        media::quality(label),
        None,
        None,
        id,
    )?;
    if lower.contains("суб") || lower.contains("sub") {
        track.edition = Some("Субтитри".into());
    } else if lower.contains("озвуч") || lower.contains("дубл") {
        track.edition = Some("Озвучення".into());
    }
    Some(track)
}

fn buttons(html: &str, movie: bool, selected: Option<Pair>) -> Result<BTreeMap<Pair, Entry>> {
    let doc = Node::parse(html).map_err(|_| Fail::InvalidResponse)?;
    let mut options = BTreeMap::<Pair, Entry>::new();
    let mut labels = BTreeMap::<String, String>::new();
    let voices = doc
        .select("button.player-voice-btn:not([disabled]):not([data-drm]):not([data-license])")
        .map_err(|_| Fail::InvalidResponse)?;
    if voices.len() > 32 {
        return Err(Fail::InvalidResponse);
    }
    for (index, voice) in voices.into_iter().enumerate() {
        let key = voice
            .attr("data-translation")
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| index.to_string());
        let title = voice.text();
        if media::label(&key).is_none() || labels.insert(key.clone(), title.clone()).is_some() {
            return Err(Fail::InvalidResponse);
        }
        if movie
            && let Some(track) = voice
                .attr("data-src")
                .and_then(|url| choice(&url, &title, &key))
        {
            options
                .entry(FILM)
                .or_default()
                .tracks
                .insert(track.key.clone(), track);
        }
    }
    if movie {
        return Ok(options);
    }
    let groups = doc
        .select("div.player-episodes:not([data-drm]):not([data-license])")
        .map_err(|_| Fail::InvalidResponse)?;
    if groups.len() > 128 {
        return Err(Fail::InvalidResponse);
    }
    let mut count = 0;
    for group in groups {
        let key = group
            .attr("data-translation")
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "0".into());
        let Some(id) = media::label(&key) else {
            continue;
        };
        let label = labels.get(id).map(String::as_str).unwrap_or(Doramy::NAME);
        let season = group
            .attr("data-season")
            .unwrap_or_else(|| "0".into())
            .parse::<u32>()
            .ok()
            .filter(|n| *n < 999_999)
            .ok_or(Fail::InvalidResponse)?
            + 1;
        let episodes = group.select("button.player-episode-btn[data-src]:not([disabled]):not([data-drm]):not([data-license])")
            .map_err(|_| Fail::InvalidResponse)?;
        count += episodes.len();
        if count > 1024 {
            return Err(Fail::InvalidResponse);
        }
        for ep in episodes {
            let raw = ep.text();
            let Some(title) = text(&raw, 512) else {
                continue;
            };
            let Some(n) = number(title) else { continue };
            let coordinate = (season, n);
            if selected.is_some_and(|v| v != coordinate) {
                continue;
            }
            let Some(track) = ep.attr("data-src").and_then(|url| choice(&url, label, id)) else {
                continue;
            };
            let row = options.entry(coordinate).or_insert_with(|| Entry {
                title: title.into(),
                ..Default::default()
            });
            if selected.is_some() {
                if row
                    .tracks
                    .get(&track.key)
                    .is_some_and(|other| other.url != track.url)
                {
                    return Err(Fail::InvalidResponse);
                }
                row.tracks.insert(track.key.clone(), track);
            }
        }
    }
    Ok(options)
}

impl Web for Doramy {
    const ID: &'static str = "org.omnira.uk.doramyworld";
    const KEY: &'static str = "doramyworld";
    const NAME: &'static str = "Doramy World";
    const LANG: &'static str = "uk";
    const BASE: &'static str = "https://doramy.world";
    const INFO: &'static str = "Дорами, фільми та шоу. Прямі HLS-варіанти з вибором перекладу.";
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("film", "Фільми"),
        ("dorama", "Дорами"),
        ("show", "Розважальні шоу"),
    ];
    fn list(section: &str, n: u32) -> Result<BookPage> {
        let html = web::fetch::<Self>(&format!("{}/{section}/page/{n}/", Self::BASE))?;
        catalog(&html, Some(n))
    }
    fn search(query: &str, n: u32) -> Result<BookPage> {
        if n > 1 {
            return Ok(web::empty());
        }
        let query = encode_query_component(query).replace("%20", "+");
        catalog(
            &web::fetch::<Self>(&format!("{}/?s={query}", Self::BASE))?,
            None,
        )
    }
    fn kind(path: &str) -> Result<&'static str> {
        article(path).ok_or(Fail::Permission)
    }
    fn details(path: &str, body: &str) -> Result<BookDetails> {
        web::info::<Self>(
            path,
            body,
            &[
                ("h1.project-title", ""),
                ("div.about-text-holder p", ""),
                ("meta[property='og:image']", "content"),
            ],
            Some("a[href*='/genre/']"),
        )
    }
    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        let movie = Self::kind(path)? == "movie";
        let mut entries = Vec::new();
        for ((season, ep), row) in buttons(html, movie, None)? {
            let target = format!("{season}/{ep}/{path}");
            let title = if movie {
                Self::details(path, html)?.title
            } else {
                row.title
            };
            let mut part = web::episode::<Self>(&target, &title, (!movie).then_some(ep))
                .ok_or(Fail::InvalidResponse)?;
            if !movie {
                part.season = Some((season, format!("Сезон {season}")));
            }
            entries.push(part);
        }
        Ok(entries)
    }
    fn playable(target: &str) -> bool {
        split(target).is_some()
    }
    fn load(target: &str, links: &mut Links) -> Result<()> {
        let (path, coord) = split(target).ok_or(Fail::Permission)?;
        let html = web::fetch::<Self>(&format!("{}/{path}", Self::BASE))?;
        let selected = buttons(&html, coord == FILM, Some(coord))?
            .remove(&coord)
            .ok_or(Fail::Stale)?;
        for track in selected.tracks.into_values() {
            links.add(track)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selected_numbers_are_independent_of_translation_order() {
        assert_eq!(split("2/7/dorama/cloud/"), Some(("dorama/cloud/", (2, 7))));
        assert_eq!(number("Серія 07"), Some(7));
        assert!(number("Серія 7 та 8").is_none());
        assert!(split("2/7/film/cloud/").is_none());
        assert!(split("0/0/dorama/cloud/").is_none());
        assert!(split("01/2/dorama/cloud/").is_none());
    }

    #[test]
    fn hls_audio_variants_are_distinct_but_query_rotation_is_not() {
        let a = choice("//edge.example.org/show.m3u8?v=1", "Озвучення", "1")
            .expect("resolve the protocol-relative voice track");
        let b = choice("https://edge.example.org/show.m3u8?v=2", "Озвучення", "1")
            .expect("resolve the same voice track after query rotation");
        let sub = choice("//edge.example.org/sub.m3u8", "Субтитри", "2")
            .expect("resolve the distinct subtitled track");
        assert_eq!(a.key, b.key);
        assert_ne!(a.key, sub.key);
        assert_eq!(sub.edition.as_deref(), Some("Субтитри"));
        assert!(choice("https://edge.example.org/embed/watch", "HD", "2").is_none());
        assert!(choice("http://edge.example.org/a.m3u8", "HD", "2").is_none());
    }
}
