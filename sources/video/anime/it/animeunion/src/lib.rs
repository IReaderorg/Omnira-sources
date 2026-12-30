// SPDX-License-Identifier: GPL-3.0-or-later
//! Anonymous public HTML only. Stream candidates are read from literal data,
//! never evaluated as script and never visited by the guest.
mod streams;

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
use std::collections::BTreeSet;

struct Union;
type AnimeUnion = Guest<Hosted<Union>, 5>;
omnira_source_sdk::export_extended_source!(AnimeUnion);

fn slug(path: &str) -> Option<&str> {
    let value = web::route(path).ok()?.strip_prefix("anime/")?;
    (!value.is_empty() && !value.contains(['/', '.']) && value != "genere").then_some(value)
}

fn words(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect()
}

fn cards(body: &str, section: Option<&str>, query: Option<&str>) -> Result<BookPage> {
    let selector = if section.is_some() {
        "section h2, section a[href^='/anime/']"
    } else {
        "a[href^='/anime/']"
    };
    let data = rows(
        body,
        selector,
        &[
            ("", "href"),
            ("p", ""),
            ("img", "src"),
            ("img", "alt"),
            ("", ""),
            ("img", "data-src"),
        ],
        512,
    )?;
    let mut page = web::empty();
    let mut active = section.is_none();
    let mut seen = BTreeSet::new();
    for row in data {
        let Some(link) = field(&row, 0) else {
            active = section.is_some_and(|s| {
                field(&row, 4).is_some_and(|heading| heading.to_lowercase().contains(s))
            });
            continue;
        };
        let image = field(&row, 5).or_else(|| field(&row, 2));
        if !active || (image.is_none() && field(&row, 3).is_none()) {
            continue;
        }
        let Some(key) = link
            .strip_prefix("/anime/")
            .and_then(|s| s.split(['/', '?']).next())
        else {
            continue;
        };
        let Some(name) = field(&row, 1).or_else(|| field(&row, 3)) else {
            continue;
        };
        if let Some(q) = query {
            let norm = words(&format!("{name} {key}"));
            if !q.split_whitespace().all(|s| norm.contains(s)) {
                continue;
            }
        }
        if let Some(item) = web::item::<Union>(&format!("/anime/{key}"), name, image)
            && seen.insert(item.key.clone())
        {
            page.books.push(item);
        }
    }
    Ok(page)
}

fn number(segment: &str) -> Option<u32> {
    let first = segment.find(|c: char| c.is_ascii_digit())?;
    let digits = segment[first..]
        .split(|c: char| !c.is_ascii_digit())
        .next()?;
    if segment[first + digits.len()..]
        .bytes()
        .any(|b| b.is_ascii_digit())
    {
        return None;
    }
    digits.parse().ok().filter(|v| *v <= 999_999)
}

fn target(path: &str) -> Option<(&str, u32)> {
    web::route(path).ok()?;
    let (article, leaf) = path.rsplit_once('/')?;
    Some((slug(article)?, number(leaf)?))
}

impl Web for Union {
    const ID: &'static str = "org.omnira.it.animeunion";
    const KEY: &'static str = "animeunion";
    const NAME: &'static str = "AnimeUnion";
    const LANG: &'static str = "it";
    const BASE: &'static str = "https://animeunion.tv";
    const INFO: &'static str =
        "Anime, film e OVA. Versioni doppiate e sottotitolate indicate dal catalogo.";
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("latest", "Ultimi episodi rilasciati"),
        ("popular", "Più viste oggi"),
        ("series", "Nuove serie aggiunte"),
    ];

    fn kind(path: &str) -> Result<&'static str> {
        slug(path).map(|_| "anime").ok_or(Fail::Permission)
    }

    fn list(section: &str, page: u32) -> Result<BookPage> {
        if page != 1 {
            return Ok(web::empty());
        }
        let heading = match section {
            "latest" => "ultimi episodi",
            "popular" => "viste oggi",
            "series" => "nuove serie",
            _ => return Err(Fail::Unsupported),
        };
        let html = web::fetch::<Self>(&format!("{}/", Self::BASE))?;
        cards(&html, Some(heading), None)
    }

    fn search(query: &str, page: u32) -> Result<BookPage> {
        let needle = words(query);
        if page != 1 || needle.trim().is_empty() {
            return Ok(web::empty());
        }
        let q = encode_query_component(query);
        for field in ["q", "search", "query"] {
            let html = web::fetch::<Self>(&format!("{}/anime?{field}={q}", Self::BASE))?;
            let page = cards(&html, None, Some(&needle))?;
            if !page.books.is_empty() {
                return Ok(page);
            }
        }
        Ok(web::empty())
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        web::info::<Self>(
            path,
            body,
            &[
                ("h1", ""),
                ("p.whitespace-pre-line", ""),
                ("meta[property='og:image']", "content"),
                ("meta[property='og:title']", "content"),
                ("img[itemprop='image']", "src"),
            ],
            Some("a[href^='/anime/genere/']"),
        )
    }

    fn episodes(path: &str, body: &str) -> Result<Vec<Episode>> {
        let selected = slug(path).ok_or(Fail::Permission)?;
        let links = rows(
            body,
            "a[href^='/anime/']:not(.group)",
            &[
                ("", "href"),
                ("span.text-primary", ""),
                ("div.flex-1 span", ""),
                ("img", "src"),
                ("img", "alt"),
            ],
            512,
        )?;
        let mut seen = BTreeSet::new();
        let mut episodes = vec![];
        for row in &links {
            if field(row, 3).is_some() || field(row, 4).is_some() {
                continue;
            }
            let Some(url) = field(row, 0).and_then(|s| s.split('?').next()) else {
                continue;
            };
            let Some((series, n)) = url.strip_prefix('/').and_then(target) else {
                continue;
            };
            if series != selected || !seen.insert(url) {
                continue;
            }
            if let Some(given) = field(row, 1).and_then(|s| s.parse::<u32>().ok())
                && given != n
            {
                return Err(Fail::Stale);
            }
            let label = field(row, 2)
                .and_then(|v| text(v, 256))
                .map_or_else(|| format!("Episodio {n}"), str::to_owned);
            if let Some(ep) = web::episode::<Self>(url, &label, Some(n)) {
                episodes.push(ep);
            }
        }
        Ok(episodes)
    }

    fn playable(path: &str) -> bool {
        target(path).is_some()
    }

    fn resolve(page: &str, body: &str, links: &mut Links) -> Result<()> {
        let canonical = rows(body, "link[rel='canonical']", &[("", "href")], 2)?;
        if canonical.iter().filter_map(|r| field(r, 0)).any(|value| {
            let raw = value.split('?').next().unwrap_or_default();
            raw != page && Some(raw) != page.strip_prefix(Self::BASE)
        }) {
            return Err(Fail::Stale);
        }
        let (_, number) = web::path::<Self>(page)
            .and_then(target)
            .ok_or(Fail::Permission)?;
        match streams::literal(body)? {
            Some(rows) if !rows.is_empty() => streams::collect(rows, page, body, number, links),
            _ => {
                for track in streams::native(page, body, number)? {
                    links.add(track)?;
                }
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn article_and_episode_are_distinct_identities() {
        assert_eq!(slug("anime/fiume"), Some("fiume"));
        assert_eq!(target("anime/fiume/ep-2"), Some(("fiume", 2)));
        for raw in [
            "anime/genere/1",
            "anime/fiume/1?lang=dub",
            "anime/fiume/1/2",
            "anime/fiume/../2",
            "anime/fiume/1-2",
            "anime/fiume",
        ] {
            assert!(target(raw).is_none());
        }
    }
}
