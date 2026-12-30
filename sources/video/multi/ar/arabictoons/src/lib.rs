// SPDX-License-Identifier: Apache-2.0
//! Independent public-page implementation for cartoonyrepo/ArabicToons.
//! Upstream attribution and scope are recorded in MIGRATIONS.md#regional-video-drafts.
pub mod players;

use omnira_regional_video::{
    Guest, routing,
    web::{self, Episode, Hosted, Result, Web},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    protocol::{BookDetails, BookPage},
    templates::media::Edition,
};
use std::collections::BTreeSet;
use serde_json::Value;

struct Registration;
impl Web for Registration {
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const ID: &'static str = "org.omnira.ar.arabictoons";
    const KEY: &'static str = "arabictoons";
    const NAME: &'static str = "ArabicToons";
    const LANG: &'static str = "ar";
    const BASE: &'static str = "https://www.arabic-toons.com";
    const INFO: &'static str =
        "البحث في أفلام ومسلسلات الرسوم المتحركة والحلقات المنشورة في مشغّل الموقع.";

    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("series", "مسلسلات كرتون"),
        ("movies", "أفلام كرتون"),
        ("new-series", "أحدث المسلسلات"),
        ("new-movies", "أحدث الأفلام"),
    ];
    fn list(id: &str, n: u32) -> Result<BookPage> {
        let (section, last, selector) = match id {
            "series" => ("cartoon.php", 55, SERIES),
            "movies" => ("movies.php", 30, MOVIES),
            "new-series" => ("index.php", 1, SERIES),
            "new-movies" => ("index.php", 1, MOVIES),
            _ => return Err(Failure::Unsupported),
        };
        if n > last {
            return Ok(web::empty());
        }
        let page = if n > 1 {
            format!("?next={n}")
        } else {
            String::new()
        };
        let html = web::fetch::<Self>(&format!("{}/{section}{page}", Self::BASE))?;
        web::catalog::<Self>(&html, selector, CARDS, n < last)
    }
    fn search(q: &str, n: u32) -> Result<BookPage> {
        if n != 1 {
            return Ok(web::empty());
        }
        let url = web::query(&format!("{}/search_results.php", Self::BASE), "q", q)?;
        let hits = search_hits(&web::fetch::<Self>(&format!("{url}&ajax=1"))?)?;
        if !hits.books.is_empty() {
            return Ok(hits);
        }
        // ArabicToons.search offers one HTML fallback after an empty public
        // result. Request errors and verification stop before this point.
        let html = web::fetch::<Self>(&url)?;
        web::catalog::<Self>(&html, &format!("{SERIES}, {MOVIES}"), CARDS, false)
    }
    fn kind(raw: &str) -> Result<&'static str> {
        work(raw)
            .map(|(kind, _)| kind)
            .ok_or(Failure::InvalidResponse)
    }
    fn playable(path: &str) -> bool {
        coordinate(path).is_some() || Self::kind(path) == Ok("movie")
    }
    fn details(path: &str, html: &str) -> Result<BookDetails> {
        web::info::<Self>(
            path,
            html,
            &[
                ("h1", ""),
                (".description, .story, .plot, p", ""),
                ("meta[property='og:image']", "content"),
                ("title", ""),
            ],
            None,
        )
    }
    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        let (kind, id) = work(path).ok_or(Failure::InvalidResponse)?;
        let links = web::rows(
            html,
            "a[href*='.html']",
            &[("", "href"), ("", ""), ("", "title")],
            2048,
        )?;
        let mut choices = episode_links(id, &links);
        if kind == "movie" {
            if choices.len() > 1 {
                return Err(Failure::InvalidResponse);
            }
            let title = Self::details(path, html)?.title;
            if let Some(episode) = choices.first_mut() {
                episode.title = title;
                episode.number = None;
            } else {
                players::offers(path, html, Edition::movie(), None)?;
                return web::film::<Self>(path, &title);
            }
        }
        Ok(choices)
    }
    fn selection(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        if !matches!(edition.work_kind, "movie" | "series")
            || work(target).is_some() && edition.work_kind != "movie"
        {
            return Err(Failure::Permission);
        }
        let page = web::fetch::<Self>(&format!("{}/{target}", Self::BASE))?;
        let tracks = players::offers(target, &page, edition, None)?;
        routing::selected(req, edition, Self::NAME, tracks)
    }
}
const SERIES: &str = "a[href*='-anime-streaming']";
const MOVIES: &str = "a[href*='-movies-streaming']";
const CARDS: &[web::Field] = &[
    ("", "href"), ("", "title"), ("img", "src"),
    ("img", "alt"), ("img", "data-src"), ("", ""),
];

fn number(raw: &str, min: usize, max: usize) -> bool {
    (min..=max).contains(&raw.len()) && raw.bytes().all(|v| v.is_ascii_digit())
}
fn show_id(raw: &str) -> Option<&str> {
    let (slug, id) = raw.rsplit_once('-')?;
    (!slug.is_empty() && !slug.contains('/') && number(id, 4, 12)).then_some(id)
}
fn work(path: &str) -> Option<(&'static str, &str)> {
    if let Some(show) = path.strip_suffix("-anime-streaming.html") {
        Some(("series", show_id(show)?))
    } else {
        Some((
            "movie",
            show_id(path.strip_suffix("-movies-streaming.html")?)?,
        ))
    }
}
fn coordinate(path: &str) -> Option<(&str, &str)> {
    let (show, episode) = path.strip_suffix(".html")?.rsplit_once('-')?;
    if !number(episode, 3, 8) {
        return None;
    }
    Some((show_id(show)?, episode))
}

fn episode_links(show: &str, rows: &[web::Row]) -> Vec<Episode> {
    let mut ids = BTreeSet::new();
    let mut episodes = vec![];
    for row in rows {
        let Some(url) = web::field(row, 0).and_then(web::path::<Registration>) else {
            continue;
        };
        let Some((parent, id)) = coordinate(url) else {
            continue;
        };
        if parent != show || ids.contains(id) {
            continue;
        }
        let title = web::field(row, 1)
            .or_else(|| web::field(row, 2))
            .unwrap_or(id);
        let number = (title != id)
            .then(|| {
                title
                    .split(|c: char| !c.is_ascii_digit())
                    .rev()
                    .find(|s| !s.is_empty())?
                    .parse()
                    .ok()
            })
            .flatten();
        if let Some(ep) = web::episode::<Registration>(url, title, number) {
            episodes.push(ep);
            ids.insert(id);
        }
    }
    episodes.sort_by_key(|e| e.number.unwrap_or(u32::MAX));
    episodes
}

fn search_hits(body: &str) -> Result<BookPage> {
    let json: Value = serde_json::from_str(body).map_err(|_| Failure::InvalidResponse)?;
    let root = json.get("results").unwrap_or(&json);
    if [&json, root].iter().any(|value| {
        value.get("success").is_some_and(|ok| ok != true)
            || value.get("error").is_some_and(|v| !v.is_null() && v != false)
            || value.get("requiresLogin").is_some_and(|flag| flag != false)
    }) {
        return Err(Failure::Permission);
    }
    let mut page = web::empty();
    let mut seen = BTreeSet::new();
    let mut recognized = false;
    for (key, suffix) in [("series", "anime"), ("movies", "movies")] {
        let Some(items) = root.get(key) else { continue };
        let items = items
            .as_array()
            .filter(|v| v.len() <= 256)
            .ok_or(Failure::InvalidResponse)?;
        recognized = true;
        for item in items {
            let (Some(slug), Some(title)) = (item["slug"].as_str(), item["title"].as_str()) else {
                continue;
            };
            let id = match &item["id"] {
                Value::Number(n) => n.to_string(),
                Value::String(v) => v.clone(),
                _ => continue,
            };
            if !number(&id, 4, 12) || slug.is_empty() || slug.contains('/') {
                continue;
            }
            let href = format!("{slug}-{id}-{suffix}-streaming.html");
            if let Some(book) = web::item::<Registration>(&href, title, None)
                && seen.insert(book.key.clone())
            {
                page.books.push(book);
            }
        }
    }
    if !recognized {
        return Err(Failure::InvalidResponse);
    }
    Ok(page)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selected_show_excludes_neighbours_cross_origin_and_duplicates() {
        let json = r#"{"results":{"series":[{"id":12456,"slug":"sample","title":"Sample"}],"movies":[{"id":"12345","title":"Missing slug"}]}}"#;
        let page = search_hits(json).expect("synthetic hits");
        assert_eq!(page.books.len(), 1);
        let link = |id: &str, n: &str| vec![Some(id.into()), Some(n.into())];
        let choices = episode_links(
            "12456",
            &[
                link("other-7777-124.html", "Another 3"),
                link("sample-12456-155.html", "Episode 2"),
                link(
                    "https://foreign.example.test/sample-12456-187.html",
                    "Wrong 1",
                ),
                link("sample-12456-011.html", "Episode 1"),
                link("/sample-12456-011.html", "Repeated 1"),
            ],
        );
        assert_eq!(choices.len(), 2);
        assert_eq!(choices[0].number, Some(1));
        assert_eq!(choices[1].target, "sample-12456-155.html");
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 3>);
