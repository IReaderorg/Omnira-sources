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
type DoramyWorld = Guest<Hosted<Doramy>, 5>;
omnira_source_sdk::export_extended_source!(DoramyWorld);

fn catalog(html: &str, page: Option<(&str, u32)>) -> Result<BookPage> {
    let next = if let Some((section, n)) = page {
        let target = format!("/{section}/page/{}", n + 1);
        rows(html, "a[href*='/page/']", &[("", "href")], 128)?
            .iter()
            .filter_map(|r| web::field(r, 0))
            .any(|href| {
                href.strip_prefix(Doramy::BASE)
                    .unwrap_or(href)
                    .trim_end_matches('/')
                    == target
            })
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
    let mut options = BTreeMap::<Pair, Entry>::new();
    let mut labels = BTreeMap::new();
    // The upstream default translation key is the original button index.
    // Removing a disabled row first would bind the next voice to its files.
    let voices = rows(
        html,
        "button.player-voice-btn",
        &[
            ("", "data-translation"),
            ("", ""),
            ("", "data-src"),
            ("", "disabled"),
            ("", "data-drm"),
            ("", "data-license"),
            ("", "data-headers"),
            ("", "data-cookie"),
            ("", "data-encrypted"),
            ("", "data-premium"),
            ("", "data-key"),
            ("", "data-referer"),
        ],
        32,
    )?;
    for (index, voice) in voices.into_iter().enumerate() {
        let key = web::field(&voice, 0).map_or_else(|| index.to_string(), str::to_owned);
        let title = web::field(&voice, 1).unwrap_or(Doramy::NAME);
        let clear = voice[3..].iter().all(Option::is_none);
        let label = clear.then(|| title.to_owned());
        if media::label(&key).is_none() || labels.insert(key.clone(), label).is_some() {
            return Err(Fail::InvalidResponse);
        }
        if movie
            && clear
            && let Some(track) = web::field(&voice, 2).and_then(|url| choice(url, title, &key))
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
    let doc = Node::parse(html).map_err(|_| Fail::InvalidResponse)?;
    const CLEAR: &str = concat!(
        ":not([hidden]):not([data-locked]):not([aria-disabled=true]):not([disabled]):not([data-drm]):not([data-license]):not([data-premium])",
        ":not([data-headers]):not([data-cookie]):not([data-encrypted]):not([data-key]):not([data-referer])"
    );
    let groups = doc
        .select(&format!("div.player-episodes{CLEAR}"))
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
        let label = match labels.get(id) {
            Some(Some(name)) => name.as_str(),
            Some(None) => continue,
            None if labels.is_empty() => Doramy::NAME,
            None => continue,
        };
        let season = group
            .attr("data-season")
            .unwrap_or_else(|| "0".into())
            .parse::<u32>()
            .ok()
            .filter(|n| *n < 999_999)
            .ok_or(Fail::InvalidResponse)?
            + 1;
        let episodes = group
            .select(&format!("button.player-episode-btn[data-src]{CLEAR}"))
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

fn verify(path: &str, html: &str) -> Result<()> {
    for row in rows(html, "link[rel~=canonical]", &[("", "href")], 4)? {
        if web::field(&row, 0)
            .and_then(web::path::<Doramy>)
            .map(|v| v.trim_end_matches('/'))
            != Some(path.trim_end_matches('/'))
        {
            return Err(Fail::Stale);
        }
    }
    Ok(())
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
        catalog(&html, Some((section, n)))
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
        verify(path, body)?;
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
        verify(path, html)?;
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
        verify(path, &html)?;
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
