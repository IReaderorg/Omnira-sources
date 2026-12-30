// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::{Channel, Provider, api, shelves};
use omnira_regional_video::{
    Guest, episode,
    web::{self, Episode, Hosted, Result, Web, field, rows},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    protocol::{BookDetails, BookPage},
    templates::media::Edition,
};
use std::collections::BTreeMap;

fn more(label: &str, page: u32) -> bool {
    let Some((left, right)) = label.split_once('/') else {
        return false;
    };
    let current = left
        .trim_end()
        .rsplit(|c: char| !c.is_ascii_digit())
        .next()
        .and_then(|s| s.parse::<u32>().ok());
    let total = right
        .trim_start()
        .split(|c: char| !c.is_ascii_digit())
        .next()
        .and_then(|s| s.parse::<u32>().ok());
    current == Some(page) && total.is_some_and(|last| page < last)
}

struct Registration;

impl Provider for Registration {
    const ID: &'static str = "org.omnira.tr.asyafanatikleri";
    const KEY: &'static str = "asyafanatikleri";
    const BASE: &'static str = "https://asyafanatikleri.vip";
    const NAME: &'static str = "AsyaFanatikleri";
    const INFO: &'static str = "Ülkelere göre Asya dizileri ve film arşivi.";
    const PREFIXES: &'static [(&'static str, &'static str)] =
        &[("dizi/", "series"), ("film/", "movie")];
    const SEARCH: (&'static str, &'static str) = ("ara", "q");

    shelves!(
        "kr", "Kore Dizileri", "kore-dizileri-izle-dq";
        "cn", "Çin Dizileri", "cin-dizileri";
        "jp", "Japon Dizileri", "japon-dizileri";
        "th", "Tayland Dizileri", "tayland-dizileri";
        "series", "Tüm Diziler", "dizi-arsivi";
        "movies", "Filmler", "filmler";
    );

    fn list(section: &str, n: u32) -> Result<BookPage> {
        let i = Self::LISTS
            .iter()
            .position(|x| x.0 == section)
            .ok_or(Failure::Unsupported)?;
        let url = format!("{}/{}", Self::BASE, Self::PATHS[i]);
        let url = if n == 1 {
            url
        } else {
            format!("{url}/sayfa/{n}")
        };
        let html = web::fetch::<Channel<Self>>(&url)?;
        let mut items = web::empty();
        let mut seen = std::collections::BTreeSet::new();
        for row in rows(
            &html,
            "a.poster-card[href]",
            &[
                ("", "href"),
                (".poster-card-title", ""),
                ("img", "alt"),
                ("img", "src"),
                ("img", "data-src"),
            ],
            512,
        )? {
            let Some(path) = web::field(&row, 0).and_then(web::path::<Channel<Self>>) else {
                continue;
            };
            let Some(title) = web::field(&row, 1)
                .or_else(|| web::field(&row, 2))
                .and_then(api::name)
            else {
                continue;
            };
            let image = web::field(&row, 4).or_else(|| web::field(&row, 3));
            if let Some(book) = web::item::<Channel<Self>>(path, title, image)
                && seen.insert(book.key.clone())
            {
                items.books.push(book);
            }
        }
        let pager = rows(&html, ".page-info", &[("", "")], 4)?;
        items.has_next_page = !items.books.is_empty()
            && pager
                .first()
                .and_then(|row| web::field(row, 0))
                .is_some_and(|label| more(label, n));
        Ok(items)
    }

    fn search(query: &str, n: u32) -> Result<BookPage> {
        if n > 1 {
            return Ok(web::empty());
        }
        let url = web::query(&format!("{}/ara", Self::BASE), "q", query)?;
        let reply = api::parse(&web::fetch::<Channel<Self>>(&url)?)?;
        let entries = reply["items"]
            .as_array()
            .filter(|v| v.len() <= 256)
            .ok_or(Failure::InvalidResponse)?;
        let mut output = web::empty();
        let mut seen = std::collections::BTreeSet::new();
        for row in entries {
            if !api::public(row) {
                continue;
            }
            let Some(title) = row["title"].as_str().and_then(api::name) else {
                continue;
            };
            let Some(href) = row["url"].as_str().and_then(web::path::<Channel<Self>>) else {
                continue;
            };
            if (row["type"] == "movie") != href.starts_with("film/") {
                continue;
            }
            if let Some(book) = web::item::<Channel<Self>>(href, title, row["poster"].as_str())
                && seen.insert(book.key.clone())
            {
                output.books.push(book);
            }
        }
        Ok(output)
    }
}

type Site = Channel<Registration>;

fn label_number(label: &str) -> Option<u32> {
    let lower = label.to_lowercase();
    let text = lower.trim();
    let value = text
        .strip_suffix("bölüm")
        .map(|s| s.trim_end().trim_end_matches('.'))
        .or_else(|| text.strip_prefix("bölüm"))
        .unwrap_or(text);
    episode::number(value.trim())
}

// The provider stores the season on the enclosing grid. Bind it only to
// targets already checked for origin, series ownership and playable path.
fn apply_grids(html: &str, entries: &mut [Episode]) -> Result<()> {
    let mut targets: BTreeMap<_, _> = entries
        .iter_mut()
        .filter_map(|e| {
            Some((
                e.target.strip_prefix("ep/")?,
                (&mut e.season, e.number, &mut e.title),
            ))
        })
        .collect();
    let mut season = None;
    // Read both kinds of nodes in document order in one bounded projection.
    for row in rows(
        html,
        "div.yd-ep-grid[data-season], div.yd-ep-grid[data-season] a.yd-ep-link[href]",
        &[("", "data-season"), ("", "href"), (".yd-ep-sub", "")],
        512,
    )? {
        let Some(raw) = field(&row, 1) else {
            season = field(&row, 0).and_then(episode::number);
            continue;
        };
        let Some((collection, number, title)) =
            web::path::<Site>(raw).and_then(|path| targets.get_mut(path))
        else {
            continue;
        };
        let label = field(&row, 2).and_then(api::name);
        let existing = (collection.as_ref().map(|s| s.0), *number);
        let (s, _) = episode::merge(existing, (season, label.and_then(label_number)))
            .ok_or(Failure::Stale)?;
        if let Some(n) = s {
            **collection = Some((n, format!("{n}. Sezon")));
        }
        if let Some(name) = label {
            **title = name.into();
        }
    }
    let position = |e: &Episode| (e.season.as_ref().map(|s| s.0), e.number);
    entries.sort_by_key(position);
    if entries
        .windows(2)
        .any(|pair| position(&pair[0]) == position(&pair[1]))
    {
        return Err(Failure::Stale);
    }
    Ok(())
}

struct Catalog;
impl Web for Catalog {
    const ID: &'static str = Site::ID;
    const KEY: &'static str = Site::KEY;
    const NAME: &'static str = Site::NAME;
    const LANG: &'static str = Site::LANG;
    const BASE: &'static str = Site::BASE;
    const INFO: &'static str = Site::INFO;
    const LISTS: &'static [(&'static str, &'static str)] = Site::LISTS;
    const EXTRACTOR_ROUTING: bool = Site::EXTRACTOR_ROUTING;
    const EXTRACTOR_CHOICES: bool = Site::EXTRACTOR_CHOICES;

    fn list(section: &str, n: u32) -> Result<BookPage> {
        Site::list(section, n)
    }
    fn search(query: &str, n: u32) -> Result<BookPage> {
        Site::search(query, n)
    }
    fn kind(path: &str) -> Result<&'static str> {
        Site::kind(path)
    }
    fn details(path: &str, html: &str) -> Result<BookDetails> {
        Site::details(path, html)
    }
    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        let mut entries = Site::episodes(path, html)?;
        if html.contains("yd-ep-grid") && Site::kind(path)? == "series" {
            apply_grids(html, &mut entries)?;
        }
        Ok(entries)
    }
    fn playable(path: &str) -> bool {
        Site::playable(path)
    }
    fn selection(req: &Request, edition: Edition<'_>, path: &str) -> Result<Page> {
        Site::selection(req, edition, path)
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Catalog>, 5>);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_explicit_episode_labels_supply_numbers() {
        assert_eq!(label_number("3. Bölüm"), Some(3));
        assert_eq!(label_number("BÖLÜM 03"), Some(3));
        assert_eq!(label_number("1080p"), None);
        assert_eq!(label_number("2024 Fragman"), None);
    }

    #[test]
    fn pager_checks_the_requested_page() {
        assert!(more("Sayfa 2 / 12 sayfa", 2));
        assert!(!more("Sayfa 3 / 12", 2));
        assert!(!more("Sayfa 12 / 12", 12));
        assert!(!more("2 / ?", 2));
    }
}
