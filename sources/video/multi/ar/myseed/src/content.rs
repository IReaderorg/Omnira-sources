// SPDX-License-Identifier: Apache-2.0
use crate::{Registration, arabic};
use omnira_regional_video::web::{self, Episode, Result, Web, field};
use omnira_source_sdk::{capabilities::Failure, protocol::BookPage};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug)]
pub(crate) struct Item {
    pub root: String,
    pub series: bool,
    pub season: Option<u32>,
    pub episode: Option<u32>,
}

// Coordinate markers are part of the site's slug. Never merge different
// roots, including distinct dub and subtitle editions of the same show.
impl Item {
    pub fn parse(path: &str) -> Result<Self> {
        arabic::route(path)?;
        let path = web::form_value(path).ok_or(Failure::Permission)?.to_ascii_lowercase();
        let path = path.trim_end_matches('/');
        let series = path.starts_with("selary/");
        let slug = path.strip_prefix("selary/").unwrap_or(path);
        if slug.contains(['/', '.']) || slug.is_empty() || matches!(
            slug, "movies" | "series" | "selary" | "watch" | "download" | "recently" | "find"
                | "l" | "main" | "category" | "genre" | "quality" | "country" | "actor"
                | "actors" | "release-year" | "player" | "embed" | "dashboard" | "cart"
        ) {
            return Err(Failure::Permission);
        }
        let mut root = Vec::new();
        let mut season = None;
        let mut episode = None;
        let mut parts = slug.split(['-', '_']).filter(|s| !s.is_empty()).peekable();
        while let Some(word) = parts.next() {
            if let Some((s, e)) = arabic::coordinate(word) {
                season = arabic::compatible(season, Some(s))?;
                episode = arabic::compatible(episode, Some(e))?;
            } else if matches!(word, "الموسم" | "موسم" | "season" | "s") {
                let mut n = parts.next().ok_or(Failure::InvalidResponse)?;
                if n == "رقم" {
                    n = parts.next().ok_or(Failure::InvalidResponse)?;
                }
                let extra = parts.next_if_eq(&"عشر").unwrap_or_default();
                let n = arabic::digits(n)
                    .or_else(|| arabic::season(&format!("الموسم {n} {extra}")))
                    .ok_or(Failure::InvalidResponse)?;
                season = arabic::compatible(season, Some(n))?;
            } else if let Some(n) = word.strip_prefix('s').and_then(arabic::digits) {
                season = arabic::compatible(season, Some(n))?;
            } else if let Some(rest) = ["episode", "eps", "ep", "الحلقة", "الحلقه", "e"]
                .iter().find_map(|prefix| {
                    word.strip_prefix(*prefix).filter(|v| v.is_empty() || arabic::digits(v).is_some())
                })
            {
                let raw = if rest.is_empty() {
                    parts.next().ok_or(Failure::InvalidResponse)?
                } else {
                    rest
                };
                let n = arabic::digits(raw).ok_or(Failure::InvalidResponse)?;
                episode = arabic::compatible(episode, Some(n))?;
            } else if season.is_none() && episode.is_none() {
                root.push(word);
            } else {
                // Unknown trailing material could denote an alternate cut,
                // another episode or a range. It cannot identify this part.
                return Err(Failure::InvalidResponse);
            }
        }
        if root.is_empty() || (!series && season.is_some() && episode.is_none())
            || season.is_some_and(|n| n > 99) || episode.is_some_and(|n| n > 9999)
        {
            return Err(Failure::InvalidResponse);
        }
        Ok(Self { root: root.join("-"), series: series || episode.is_some(), season, episode })
    }
}

pub fn check_title(title: &str, item: &Item) -> Result<()> {
    let lower = title.trim().to_ascii_lowercase();
    if lower.starts_with("404") || lower.contains("page not found")
        || lower.contains("الصفحة غير موجودة") || lower.contains("لم يتم العثور على الصفحة")
    {
        return Err(Failure::Unavailable);
    }
    let episode = arabic::episode(&lower);
    let season = arabic::season(&lower);
    if episode != item.episode || (!item.series && (season.is_some() || lower.contains("مسلسل"))) {
        return Err(Failure::Stale);
    }
    arabic::compatible(season, item.season)?;
    Ok(())
}

pub fn cards(body: &str, filter: &str) -> Result<BookPage> {
    let mut result = web::empty();
    let mut seen = BTreeSet::new();
    let mut children = Vec::new();
    for row in web::rows(body, "a[href]", &[
        ("", "href"), ("h1,h2,h3,h4,.title,strong,b", ""), ("", "title"), ("img", "alt"),
        ("img", "data-src"), ("img", "src"), ("", ""),
    ], 512)? {
        let Some(image) = field(&row, 4).or_else(|| field(&row, 5)) else { continue };
        let Some(url) = field(&row, 0).and_then(arabic::url) else { continue };
        let Some(raw) = web::path::<Registration>(&url) else { continue };
        let Ok(item) = Item::parse(raw) else { continue };
        let accepts = match filter {
            "movies" => !item.series,
            "series" => item.series && item.episode.is_none(),
            "episodes" => item.episode.is_some(),
            "recently" => true,
            _ => false,
        };
        if !accepts {
            continue;
        }
        let Some(title) = [1, 2, 3, 6].into_iter().find_map(|n| field(&row, n)) else {
            continue;
        };
        if [1, 2, 3, 6].into_iter().filter_map(|n| field(&row, n)).any(arabic::blocked) {
            continue;
        }
        let Some(card) = web::item::<Registration>(&url, title, Some(image)) else { continue };
        if seen.insert(card.key.clone()) {
            if filter == "series" && item.season.is_some() {
                children.push(card);
            } else {
                result.books.push(card);
            }
        }
        if seen.len() == 128 {
            break;
        }
    }
    result.books.extend(children);
    Ok(result)
}

fn linked_episodes(
    body: &str,
    item: &Item,
    groups: &mut arabic::Episodes,
) -> Result<()> {
    let selector = ".episodes a[href],.episode-list a[href],.episodes-list a[href],\
        [class*='episodes'] a[href],[id*='episodes'] a[href]";
    let mut choices = web::rows(body, selector, &[("", "href"), ("", ""), ("", "title")], 512)?;
    if choices.is_empty() {
        choices = web::rows(body, "a[href]", &[("", "href"), ("", ""), ("", "title")], 512)?;
    }
    for row in choices {
        let Some(href) = field(&row, 0).and_then(arabic::url) else { continue };
        let Some(path) = web::path::<Registration>(&href) else { continue };
        let Ok(ep) = Item::parse(path) else { continue };
        let Some(n) = ep.episode else { continue };
        if ep.root != item.root || (item.season.is_some() && ep.season != item.season) {
            continue;
        }
        let title = field(&row, 1).or_else(|| field(&row, 2)).unwrap_or_default();
        if arabic::blocked(title) {
            continue;
        }
        arabic::compatible(ep.episode, arabic::episode(title).or_else(|| arabic::digits(title)))?;
        arabic::compatible(ep.season, arabic::season(title))?;
        groups.add(&href, title, ep.season, n)?;
    }
    Ok(())
}

pub fn episode_links(path: &str, body: &str, title: &str, item: &Item) -> Result<Vec<Episode>> {
    let mut groups = arabic::Episodes::default();
    if let Some(n) = item.episode {
        groups.add(path, title, item.season, n)?;
        return Ok(groups.finish());
    }
    linked_episodes(body, item, &mut groups)?;
    if item.season.is_some() {
        return Ok(groups.finish());
    }
    let mut seasons = BTreeMap::new();
    for row in web::rows(body, "a[href*='/selary/']", &[("", "href"), ("", "")], 128)? {
        let Some(url) = field(&row, 0).and_then(arabic::url) else { continue };
        let Some(child) = web::path::<Registration>(&url) else { continue };
        let Ok(part) = Item::parse(child) else { continue };
        let Some(n) = part.season else { continue };
        if part.episode.is_some() || part.root != item.root {
            continue;
        }
        if let Some(label) = field(&row, 1) {
            if arabic::blocked(label) {
                continue;
            }
            arabic::compatible(part.season, arabic::season(label))?;
        }
        if let Some(previous) = seasons.insert(n, url.clone()) && previous != url {
            return Err(Failure::Stale);
        }
    }
    if seasons.len() > 3 {
        return Err(Failure::Unavailable);
    }
    for url in seasons.into_values() {
        let child = web::path::<Registration>(&url).ok_or(Failure::InvalidResponse)?;
        let html = web::fetch::<Registration>(&url)?;
        Registration::details(child, &html)?;
        linked_episodes(&html, &Item::parse(child)?, &mut groups)?;
    }
    Ok(groups.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_coordinates_and_editions_are_never_collapsed() {
        let a = Item::parse("quiet-river-s2e3/").unwrap();
        let b = Item::parse("quiet-river-الموسم-الثاني-الحلقة-٣/").unwrap();
        assert_eq!((a.season, a.episode), (Some(2), Some(3)));
        assert_eq!((b.season, b.episode), (Some(2), Some(3)));
        assert_eq!(a.root, b.root);
        assert_ne!(a.root, Item::parse("quiet-river-dubbed-s2e3/").unwrap().root);
        assert!(check_title("Quiet River S2E4", &a).is_err());
        for bad in [
            "quiet-river-s2e3-4/", "quiet-river-s2e3-s3e3/", "l/item/",
            "quiet-river-s2e3/watch/", "movie%2Flogin/", "selary/login/",
        ] {
            assert!(Item::parse(bad).is_err());
        }
    }
}
