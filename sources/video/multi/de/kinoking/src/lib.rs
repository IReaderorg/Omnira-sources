// SPDX-License-Identifier: GPL-3.0-or-later
//! GermanProviders/KinoKing v2. The four upstream episode groups are
//! individually selected. Browsing never opens a mirror or another provider.
mod catalog;
#[path = "../../../../../../extractors/meinecloud_click/src/reference.rs"]
pub mod reference;
mod series;

use europe_video::{Fail, Result, text};
use film_controls::coordinate::excluded;
use omnira_cloud_video::{embedded, renditions};
use omnira_regional_video::{
    routing,
    web::{self, field, rows},
};
use omnira_source_sdk::{
    capabilities::{Feature, HTML_ROWS, UTILITIES},
    content::{Page, Request, Track},
    protocol::BookPage,
    simple::encode_query_component,
};
use reference::Part;
use serde_json::Value;
use video_listings::{Catalog, Entries, ListingDetails, Listings, Offers, Resolver, Selection};

const BASE: &str = "https://kinoking.cc";
struct KinoKing;
type Guest = Listings<KinoKing>;
omnira_source_sdk::export_extended_source!(Guest);

#[derive(Clone, Copy)]
struct Title<'a> {
    kind: &'a str,
    id: &'a str,
}

impl<'a> Title<'a> {
    fn parse(path: &'a str) -> Result<Self> {
        let (kind, id) = path.split_once('/').ok_or(Fail::Permission)?;
        if !matches!(kind, "movie" | "series") || !number(id) {
            return Err(Fail::Permission);
        }
        Ok(Self { kind, id })
    }
}

fn number(s: &str) -> bool {
    (1..=14).contains(&s.len()) && !s.starts_with('0') && s.bytes().all(|b| b.is_ascii_digit())
}

fn public_text(s: &str) -> Option<&str> {
    text(s, 256).filter(|s| !s.contains("://") && !excluded(s))
}

fn public(row: &Value) -> bool {
    row.is_object()
        && renditions::direct(row)
        && [
            "adult",
            "isAdult",
            "nsfw",
            "locked",
            "expired",
            "private",
            "restricted",
            "protected",
            "premium",
            "paid",
            "token",
            "requiresLogin",
            "geoBlocked",
        ]
        .iter()
        .all(|key| matches!(row[*key], Value::Null | Value::Bool(false)))
}

#[derive(Default)]
struct Bindings {
    servers: Option<Value>,
    episodes: Option<Value>,
    imdb: Option<String>,
    tmdb: Option<String>,
}

impl Bindings {
    fn from_page(body: &str) -> Result<Self> {
        let mut found = Self::default();
        for row in rows(body, "script:not([src])", &[("", "")], 64)? {
            if let Some(script) = field(&row, 0) {
                found.read(script)?;
            }
        }
        Ok(found)
    }

    // Read a leading block of literal declarations only. Never search
    // through executable text, evaluate expressions or decode a player.
    fn read(&mut self, mut script: &str) -> Result<()> {
        while let Some(rest) = script.trim_start().strip_prefix("const ") {
            let Some((name, rhs)) = rest.split_once('=') else {
                break;
            };
            let name = name.trim();
            match name {
                "SERVERS" | "allEpisodesData" => {
                    let target = if name == "SERVERS" {
                        &mut self.servers
                    } else {
                        &mut self.episodes
                    };
                    if target.is_some() {
                        return Err(Fail::Stale);
                    }
                    let (value, rest) = rhs
                        .find("];")
                        .map_or((rhs, ""), |n| (&rhs[..=n], &rhs[n + 2..]));
                    if !value.trim().starts_with('[') {
                        return Err(Fail::InvalidResponse);
                    }
                    *target = Some(embedded::literal(value.trim())?);
                    script = rest;
                }
                "imdbId" | "TMDB_SERIES_ID" => {
                    let target = if name == "imdbId" {
                        &mut self.imdb
                    } else {
                        &mut self.tmdb
                    };
                    if target.is_some() {
                        return Err(Fail::Stale);
                    }
                    let (value, rest) = rhs.split_once(';').ok_or(Fail::InvalidResponse)?;
                    let value = value
                        .trim()
                        .strip_prefix('\'')
                        .and_then(|v| v.strip_suffix('\''))
                        .filter(|v| v.len() <= 16 && v.bytes().all(|b| b.is_ascii_alphanumeric()))
                        .ok_or(Fail::InvalidResponse)?;
                    *target = Some(value.to_owned());
                    script = rest;
                }
                _ => break,
            }
        }
        Ok(())
    }
}

fn mirrors(part: Part, groups: &Value, choices: &mut Vec<Track>) -> Result<()> {
    let (title, options) = match part {
        Part::Film => ("name", "mirrors"),
        Part::Episode(..) => ("host", "urls"),
    };
    let groups = groups
        .as_array()
        .filter(|a| a.len() <= 64)
        .ok_or(Fail::InvalidResponse)?;
    for group in groups.iter().filter(|g| public(g)) {
        let Some(hint) = group[title].as_str().and_then(public_text) else {
            continue;
        };
        let Some(links) = group[options].as_array() else {
            continue;
        };
        for link in links
            .iter()
            .take(64)
            .filter_map(Value::as_str)
            .filter(|s| s.len() <= 1024)
        {
            if matches!(part, Part::Episode(..)) && link.contains("\\/") {
                part.offer(choices, hint, &link.replace("\\/", "/"));
            } else {
                part.offer(choices, hint, link);
            }
            if choices.len() == 16 {
                return Ok(());
            }
        }
    }
    if choices.is_empty() {
        return Err(Fail::Unavailable);
    }
    Ok(())
}

fn article(path: &str, playback: bool) -> Result<(ListingDetails, Option<Offers>)> {
    let title = Title::parse(path)?;
    let (details, html) = catalog::load(title)?;
    let mut offers = Offers::new();
    let entries = if title.kind == "movie" {
        let key = format!("film-{}", title.id);
        if playback {
            let data = Bindings::from_page(&html)?
                .servers
                .ok_or(Fail::Unavailable)?;
            mirrors(
                Part::Film,
                &data,
                &mut offers.entry(key.clone()).or_default().extractors,
            )?;
        }
        Entries::Film(key)
    } else if playback {
        let data = Bindings::from_page(&html)?;
        let episodes = data.episodes(title.id)?;
        for entry in &episodes {
            offers
                .entry(entry.id.clone())
                .or_default()
                .providers
                .extend(KinoKing::RESOLVERS.iter().map(|provider| provider.key));
        }
        Entries::Series(episodes)
    } else {
        Entries::Series(vec![])
    };
    Ok((ListingDetails { details, entries }, Some(offers)))
}

impl Catalog for KinoKing {
    const ID: &'static str = "org.omnira.de.kinoking";
    const NAME: &'static str = "KinoKing";
    const LANGUAGE: &'static str = "de";
    const DESCRIPTION: &'static str = "Filme und Serien mit einzeln wählbaren Wiedergabequellen.";
    const ORIGINS: &'static [&'static str] = &[BASE];
    const SECTIONS: &'static [(&'static str, &'static str, &'static str)] =
        &[("movies", "Filme", "movie"), ("series", "Serien", "series")];
    const FEATURES: &'static [Feature] = &[UTILITIES, HTML_ROWS];
    const ROUTE_EXTRACTORS: bool = true;
    const PLAYBACK_FEATURES: &'static [Feature] = &[routing::CHOICES];
    const RESOLVERS: &'static [Resolver] = &[
        series::provider("huhu", "KinoKing HUHU"),
        series::provider("fp", "KinoKing FP"),
        series::provider("aw", "KinoKing AW"),
        series::provider("kk", "KinoKing KK"),
    ];

    fn browse(kind: &str, page: u32) -> Result<BookPage> {
        if page != 1 {
            return Ok(web::empty());
        }
        let selector = match kind {
            "movie" => "#moviesRef > div",
            "series" => "#seriesRef > div",
            _ => return Err(Fail::Unsupported),
        };
        catalog::list(&format!("{BASE}/index.php"), selector, Some(kind))
    }

    fn search(query: &str, page: u32) -> Result<BookPage> {
        if page != 1 {
            return Ok(web::empty());
        }
        catalog::list(
            &format!("{BASE}/index.php?search={}", encode_query_component(query)),
            "main div#ajax-grid-container > div",
            None,
        )
    }

    fn validate(path: &str) -> Result<()> {
        Title::parse(path).map(|_| ())
    }

    fn load(path: &str) -> Result<ListingDetails> {
        article(path, false).map(|a| a.0)
    }

    fn load_playback(path: &str, routing: bool) -> Result<(ListingDetails, Option<Offers>)> {
        if !routing {
            return Err(Fail::Unsupported);
        }
        article(path, true)
    }

    fn resolve_selected(
        request: &Request,
        provider: &Resolver,
        item: Selection<'_>,
    ) -> Result<Page> {
        series::selected(request, provider, item)
    }
}

#[cfg(test)]
mod tests;
