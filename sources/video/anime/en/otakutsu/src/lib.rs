// SPDX-License-Identifier: GPL-3.0-or-later
//! See NOTICE for the upstream mapping and authorization limits.
#[path = "../../bingecloud/src/anime.rs"]
mod anime;
#[path = "../../bingecloud/src/catalog.rs"]
mod catalog;
use omnira_cloud_video::renditions;
#[cfg(test)]
mod tests;

use anime::{cover, guide, kind, resolve, title};
use catalog::field;
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    protocol::*,
};
use serde_json::Value;

omnira_source_sdk::export_extended_source!(catalog::Video<4>);

const LINKS: Option<catalog::Links> = Some(resolve);
const ANIZONE_KEYS: &[&str] = &["anizone"];
const ID: &str = "org.omnira.en.otakutsu";
const NAME: &str = "Otakutsu";
const LANG: &str = "en";
const NSFW: bool = false;
const ORIGINS: &[&str] = &["https://otakutsu.cc"];
const DESCRIPTION: &str = "Browse Otakutsu and its published episode lists. Native session playback is unavailable. AniZone is a separate optional provider for matching titles.";

use omnira_source_sdk::{host::utilities::html_rows, simple::encode_query_component};
use std::collections::{BTreeMap, BTreeSet};

const SECTIONS: &[(&str, &str)] = &[
    ("trending", "Top 10 Trending"),
    ("weekend", "Short & Complete"),
    ("movies", "Movies"),
    ("beyond", "Donghua"),
    ("underrated", "Underrated"),
    ("classics", "Timeless Classics"),
];

fn identify(path: &str) -> Result<&str, Failure> {
    let id = path
        .strip_prefix("anime/")
        .ok_or(Failure::InvalidResponse)?;
    if (id.len() == 24
        && id
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
        || id
            .strip_prefix("al-")
            .is_some_and(|s| s.parse::<u32>().is_ok_and(|n| n > 0 && n.to_string() == s))
    {
        return Ok(id);
    }
    Err(Failure::InvalidResponse)
}

fn book(id: &str, title: &str, poster: Option<&str>) -> Option<BookItem> {
    identify(&format!("anime/{id}")).ok()?;
    Some(BookItem {
        key: format!("{}/anime/{id}", ORIGINS[0]),
        title: catalog::text(title)?.to_owned(),
        author: None,
        cover_url: poster.and_then(cover),
    })
}

fn search_results(body: &str) -> Result<BookPage, Failure> {
    let data: Value = serde_json::from_str(body).map_err(|_| Failure::InvalidResponse)?;
    let rows = data["results"]
        .as_array()
        .filter(|rows| rows.len() <= 30)
        .ok_or(Failure::InvalidResponse)?;
    let mut seen = BTreeSet::new();
    let books: Vec<_> = rows
        .iter()
        .filter_map(|row| {
            if ["isAdult", "is_adult", "nsfw"]
                .iter()
                .any(|&flag| row.get(flag).is_some_and(|v| v != false))
            {
                return None;
            }
            let id = field(&row["id"])?;
            let hit = book(
                id,
                title(&row["title"])?,
                field(&row["cover_image"]["large"]),
            )?;
            seen.insert(id).then_some(hit)
        })
        .collect();
    if !rows.is_empty() && books.is_empty() {
        return Err(Failure::InvalidResponse);
    }
    Ok(BookPage {
        books,
        has_next_page: rows.len() == 30,
    })
}

fn list(section: &str, search: Option<&str>, page: u32) -> Result<BookPage, Failure> {
    if let Some(s) = search {
        let url = format!(
            "{}/api/feed/search?query={}&per_page=30&page={page}&sort=popularity",
            ORIGINS[0],
            encode_query_component(s)
        );
        let mut result = search_results(&catalog::get(&url)?)?;
        result.has_next_page &= page < 500;
        return Ok(result);
    }
    if page != 1 {
        return Err(Failure::Unsupported);
    }
    let page = catalog::get(&format!("{}/", ORIGINS[0]))?;
    let rows = html_rows(
        &page,
        &format!("section#{section} a[href^='/anime/']"),
        &[("", "href"), (".hc-title", ""), ("img", "src")],
        128,
    )
    .map_err(|_| Failure::InvalidResponse)?;
    let mut seen = BTreeSet::new();
    let books: Vec<_> = rows
        .iter()
        .filter_map(|row| {
            let [Some(href), Some(label), poster] = row.as_slice() else {
                return None;
            };
            let id = href.strip_prefix("/anime/")?;
            let hit = book(id, label, poster.as_deref())?;
            seen.insert(id).then_some(hit)
        })
        .collect();
    if books.is_empty() {
        return Err(Failure::Unavailable);
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

fn details(key: &str, _: &str) -> Result<BookDetails, Failure> {
    let html = catalog::get(key)?;
    let rows = html_rows(
        &html,
        "body",
        &[
            ("h1", ""),
            ("p.line-clamp-3", ""),
            ("img[src^='https://s4.anilist.co/']", "src"),
        ],
        1,
    )
    .map_err(|_| Failure::InvalidResponse)?;
    let [Some(name), plot, poster] = rows.first().ok_or(Failure::InvalidResponse)?.as_slice()
    else {
        return Err(Failure::InvalidResponse);
    };
    let genres = html_rows(&html, "a[href^='/browse?genre=']", &[("", "")], 64)
        .map_err(|_| Failure::InvalidResponse)?
        .into_iter()
        .filter_map(|r| Some(catalog::text(r.first()?.as_deref()?)?.to_owned()))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .take(8)
        .collect();
    Ok(BookDetails {
        key: key.into(),
        title: catalog::text(name).ok_or(Failure::InvalidResponse)?.into(),
        author: None,
        cover_url: poster.as_deref().and_then(cover),
        description: plot.as_deref().map(|s| s.chars().take(4096).collect()),
        status: None,
        genres,
    })
}

fn episode(id: &str, href: &str) -> Option<u32> {
    let path = href.strip_prefix(ORIGINS[0]).unwrap_or(href);
    let n = path
        .strip_prefix("/watch/")?
        .strip_prefix(id)?
        .strip_prefix("?ep=")?;
    n.parse::<u32>()
        .ok()
        .filter(|n0| (1..=999_999).contains(n0) && n0.to_string() == n)
}

fn season_number(name: &str) -> u32 {
    let lower = name.to_ascii_lowercase();
    let mut words = lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty());
    while let Some(word) = words.next() {
        let candidate = if matches!(word, "season" | "s") {
            words.next()
        } else {
            word.strip_prefix('s')
        };
        if let Some(n) = candidate
            .and_then(|s| s.parse::<u32>().ok())
            .filter(|n| (1..=9999).contains(n))
        {
            return n;
        }
    }
    1
}

fn index(req: &Request, id: &str) -> Result<Page, Failure> {
    let item = details(&format!("{}/anime/{id}", ORIGINS[0]), id)?;
    let html = catalog::get(&format!("{}/watch/{id}?ep=1", ORIGINS[0]))?;
    let rows = html_rows(
        &html,
        &format!("a[href*='/watch/{id}?ep=']"),
        &[("", "href"), ("p.text-sm.font-medium", "")],
        10_000,
    )
    .map_err(|_| Failure::InvalidResponse)?;
    // The provider also has films with a watch page and no episode anchors.
    // Confirm this exact record on the movie rail before listing a film.
    // Never turn a broken series page into a film.
    if rows.is_empty() {
        if req.cursor.is_some() {
            return Err(Failure::Stale);
        }
        let films = list("movies", None, 1)?;
        if !films
            .books
            .iter()
            .any(|card| card.key == item.key && card.title == item.title)
        {
            return Err(Failure::Unavailable);
        }
        return anime::film(req, &item.title);
    }
    published(req, id, &item.title, rows)
}

fn published(
    req: &Request,
    id: &str,
    title: &str,
    rows: Vec<Vec<Option<String>>>,
) -> Result<Page, Failure> {
    let mut episodes = BTreeMap::new();
    for row in &rows {
        let [Some(href), label] = row.as_slice() else {
            continue;
        };
        let Some(n) = episode(id, href) else {
            continue;
        };
        episodes.entry(n).or_insert_with(|| {
            label
                .as_deref()
                .and_then(catalog::text)
                .map(str::to_owned)
                .unwrap_or_else(|| format!("Episode {n}"))
        });
    }
    guide(
        req,
        id,
        title,
        season_number(title),
        episodes.into_iter(),
        None,
        None,
    )
}
