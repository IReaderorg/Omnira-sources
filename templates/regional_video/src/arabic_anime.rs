// SPDX-License-Identifier: Apache-2.0
//! Public series and season pages shared by the two Arabic anime guests.
//! Season and episode references must stay within the selected edition.
use crate::web::{self, Episode, Result, Web};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    protocol::BookPage,
    templates::playback::Links,
};
use std::collections::{BTreeMap, BTreeSet};

pub fn catalog<T: Web>(
    url: &str,
    rows: &str,
    fields: &[web::Field],
    page: u32,
) -> Result<BookPage> {
    let html = web::fetch::<T>(url)?;
    let paginate = !web::rows(
        &html,
        &format!(
            "a.next, a[rel=next], .pagination .next a, a[href$='/page/{}/']",
            page + 1
        ),
        &[("", "href")],
        64,
    )?
    .is_empty();
    web::catalog::<T>(&html, rows, fields, paginate)
}

pub fn target(path: &str) -> Option<(&str, &str)> {
    let (kind, slug) = path.trim_end_matches('/').split_once('/')?;
    if slug.is_empty() || slug.contains('/') || matches!(slug, "page" | "feed") {
        return None;
    }
    Some((kind, slug))
}

fn belongs(work: &str, item: &str) -> bool {
    item == work
        || item
            .strip_prefix(work)
            .is_some_and(|rest| rest.starts_with('-'))
}

pub fn episodes<T: Web>(
    path: &str,
    html: &str,
    season_route: &str,
    episode_route: &str,
    episode_rows: &str,
) -> Result<Vec<Episode>> {
    let (route, slug) = target(path).ok_or(Failure::InvalidResponse)?;
    if T::playable(path) {
        return web::film::<T>(path, &T::details(path, html)?.title);
    }
    if route.eq_ignore_ascii_case(season_route) {
        return entries::<T>(html, episode_rows, episode_route, None);
    }
    entries::<T>(html, episode_rows, episode_route, Some(slug))
}

// The host admits four anonymous requests per catalog page. Always read
// the selected series again first, then follow at most three season links.
pub fn season_page<T: Web>(req: &Request, html: &str, season_route: &str) -> Result<Page> {
    let path = &req.work_key;
    let (route, slug) = target(path).ok_or(Failure::InvalidResponse)?;
    let inline = || web::index::<T>(req, T::episodes(path, html)?);
    if T::playable(path) || route.eq_ignore_ascii_case(season_route) {
        return inline();
    }

    let selector = format!("a[href*='/{season_route}/'], option[value*='/{season_route}/']");
    let links = web::rows(
        html,
        &selector,
        &[("", "href"), ("", "value"), ("", ""), ("", "title")],
        128,
    )?;
    let mut seasons = BTreeMap::new();
    for row in links {
        let Some(url) = web::field(&row, 0)
            .or_else(|| web::field(&row, 1))
            .and_then(web::path::<T>)
        else {
            continue;
        };
        let Some((kind, id)) = target(url) else {
            continue;
        };
        if !kind.eq_ignore_ascii_case(season_route) || !belongs(slug, id) {
            continue;
        }
        let Some(title) = web::field(&row, 2)
            .or_else(|| web::field(&row, 3))
            .filter(|title| title.len() <= 256)
        else {
            continue;
        };
        let number = web::ordinal(title, &["الموسم", "موسم", "season"])
            .or_else(|| web::ordinal(id, &["season"]))
            .or_else(|| title.parse().ok());
        let Some(number) = number.filter(|n| *n > 0 && *n <= 999_999) else {
            continue;
        };
        if let Some((previous, _)) = seasons.insert(number, (url.to_owned(), title.to_owned()))
            && previous != url
        {
            return Err(Failure::Stale);
        }
    }
    if seasons.is_empty() {
        return inline();
    }
    if seasons.len() > 12 {
        return Err(Failure::InvalidResponse);
    }
    let groups = seasons.into_iter().collect::<Vec<_>>();
    let (start, after) = match req.cursor.as_deref() {
        None => (0, None),
        Some(cursor) => {
            let (first, after) = cursor.split_once(':').ok_or(Failure::Stale)?;
            let position = groups
                .iter()
                .position(|(_, (p, _))| p == first)
                .ok_or(Failure::Stale)?;
            if position % 3 != 0 {
                return Err(Failure::Stale);
            }
            (position, (!after.is_empty()).then(|| after.to_owned()))
        }
    };
    let mut all = vec![];
    let mut keys = BTreeSet::new();
    for (n, (route, title)) in groups.iter().skip(start).take(3) {
        let html = web::fetch::<T>(&format!("{}/{route}", T::BASE))?;
        let part = T::episodes(route, &html)?;
        if part.is_empty() {
            return Err(Failure::Unavailable);
        }
        for mut episode in part {
            let (_, id) = target(&episode.target).ok_or(Failure::InvalidResponse)?;
            if !belongs(slug, id) || !keys.insert(episode.target.clone()) {
                return Err(Failure::Stale);
            }
            episode.season = Some((*n, title.clone()));
            all.push(episode);
        }
    }
    let mut page = web::index::<T>(
        &Request {
            cursor: after,
            ..req.clone()
        },
        all,
    )?;
    page.next_cursor = match page.next_cursor {
        Some(key) => Some(format!("{}:{key}", groups[start].1.0)),
        None => groups.get(start + 3).map(|(_, (url, _))| format!("{url}:")),
    };
    Ok(page)
}

fn entries<T: Web>(
    html: &str,
    selector: &str,
    expected: &str,
    slug: Option<&str>,
) -> Result<Vec<Episode>> {
    let rows = web::rows(
        html,
        selector,
        &[("", "href"), ("", "title"), ("", "")],
        1024,
    )?;
    let mut entries = vec![];
    let mut seen = BTreeSet::new();
    for row in rows {
        let Some(url) = web::field(&row, 0).and_then(web::path::<T>) else {
            continue;
        };
        let Some((role, id)) = target(url) else {
            continue;
        };
        if !role.eq_ignore_ascii_case(expected)
            || slug.is_some_and(|slug| !belongs(slug, id))
            || !seen.insert(url.to_owned())
        {
            continue;
        }
        let Some(name) = web::field(&row, 1).or_else(|| web::field(&row, 2)) else {
            continue;
        };
        let number = web::ordinal(name, &["الحلقة", "حلقة", "episode", "ep"])
            .or_else(|| web::ordinal(id, &["episode", "ep"]))
            .or_else(|| name.parse().ok());
        if let Some(item) = web::episode::<T>(url, name, number) {
            entries.push(item);
        }
    }
    if entries.iter().all(|item| item.number.is_some()) {
        entries.sort_by_key(|item| item.number);
    }
    Ok(entries)
}

pub fn player<T: Web>(
    page: &str,
    html: &str,
    selector: &str,
    fields: &[web::Field],
    links: &mut Links,
) -> Result<()> {
    let video = web::rows(html, "video", &[("", "id")], 16)?;
    if !video.is_empty() {
        return web::html5(page, html, T::NAME, T::PLAYER, links);
    }
    let choices = web::rows(html, selector, fields, 64)?;
    web::option_files(page, &choices, T::NAME, links)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn avoid_index_and_unrelated_slug_matches() {
        assert!(target("episodes/page/2/").is_none());
        assert!(target("seasons/feed/").is_none());
        assert!(belongs("work-2", "work-2-season-1"));
        assert!(!belongs("work-2", "work-23-episode-1"));
    }
}
