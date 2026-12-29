// SPDX-License-Identifier: Apache-2.0
use crate::{Registration, arabic, sites};
use omnira_regional_video::web::{self, Result, Web};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    templates::media::Edition,
};

pub(super) fn watching(path: &str) -> bool {
    path.trim_end_matches('/')
        .split('/')
        .any(|p| p == "watching")
        && !path.ends_with("watching/")
        && !path.ends_with("/watching")
}

pub(super) fn number(title: &str) -> Option<u32> {
    if arabic::blocked(title)
        || title.contains(['+', '/', '–'])
        || title.to_ascii_lowercase().contains("batch")
        || ['-', '.'].iter().any(|sep| {
            title.split_once(*sep).is_some_and(|(a, b)| {
                a.trim_end().ends_with(char::is_numeric)
                    && b.trim_start().starts_with(char::is_numeric)
            })
        })
    {
        return None;
    }
    arabic::episode(title).or_else(|| arabic::digits(title))
}

pub(super) fn bound(path: &str) -> Option<(Option<u32>, Option<u32>, &str)> {
    let (prefix, item) = path.split_once('/')?;
    if prefix == "film" {
        return watching(item).then_some((None, None, item));
    }
    let (s, n) = prefix.strip_prefix('e')?.split_once('-')?;
    let season = if s == "0" {
        None
    } else {
        Some(arabic::digits(s)?)
    };
    let episode = arabic::digits(n)?;
    if prefix != format!("e{}-{episode}", season.unwrap_or(0))
        || !watching(item) && Registration::kind(item).ok()? != "series"
    {
        return None;
    }
    Some((season, Some(episode), item))
}

pub(super) fn current(body: &str) -> Result<String> {
    for selector in ["div.loop-episode a.current[href]", "a.watch_player[href]"] {
        let rows = arabic::files(body, selector, "href")?;
        let mut selected = None;
        for row in rows {
            let url = web::field(&row, 0)
                .and_then(arabic::url)
                .ok_or(Failure::Permission)?;
            if !web::path::<Registration>(&url).is_some_and(watching) {
                return Err(Failure::Unavailable);
            }
            if selected.as_ref().is_some_and(|previous| previous != &url) {
                return Err(Failure::Stale);
            }
            selected = Some(url);
        }
        if let Some(url) = selected {
            return Ok(url);
        }
    }
    Err(Failure::Unavailable)
}

fn identity(
    body: &str,
    season: Option<u32>,
    episode: Option<u32>,
    intermediate: bool,
) -> Result<()> {
    let mut confirmed = false;
    if web::rows(body, "div.box-tags a", &[("", "")], 64)?
        .iter()
        .any(|r| web::field(r, 0).is_some_and(arabic::blocked))
    {
        return Err(Failure::Permission);
    }
    for row in web::rows(
        body,
        "div.loop-episode a.current, h1 span.title",
        &[("div.titlepisode", ""), ("", "")],
        64,
    )? {
        let label = web::field(&row, 0)
            .or_else(|| web::field(&row, 1))
            .unwrap_or_default();
        if arabic::blocked(label) {
            return Err(Failure::Permission);
        }
        if let Some(n) = number(label) {
            if episode != Some(n) {
                return Err(Failure::Stale);
            }
            confirmed = true;
        }
        arabic::compatible(season, arabic::season(label))?;
    }
    if intermediate && !confirmed {
        return Err(Failure::Stale);
    }
    Ok(())
}

pub(super) fn open(req: &Request, edition: Edition<'_>, key: &str) -> Result<Page> {
    let decoded = arabic::expand(key)?;
    let (season, episode, path) = bound(&decoded).ok_or(Failure::Permission)?;
    let kind = if episode.is_some() { "series" } else { "movie" };
    if edition.work_kind != kind {
        return Err(Failure::Permission);
    }

    let mut url = arabic::url(path).ok_or(Failure::Permission)?;
    let mut html = web::fetch::<Registration>(&url)?;
    if !watching(path) {
        identity(&html, season, episode, true)?;
        url = current(&html)?;
        html = web::fetch::<Registration>(&url)?;
    }
    identity(&html, season, episode, false)?;
    // Consume the provider-issued server identities, not the script and
    // emulated-header fallback in the reference player.
    let mut choices = arabic::files(&html, "ul.server-list-menu li[data-server]", "data-server")?;
    choices.retain(|row| web::field(row, 0).is_some_and(|v| v.starts_with("https://")));
    sites::registered(req, edition, &url, choices)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_work_coordinate_cannot_become_another_episode_or_movie() {
        assert_eq!(number("الموسم ٢ الحلقة ٣"), Some(3));
        assert_eq!(
            bound("e2-3/watching/west/"),
            Some((Some(2), Some(3), "watching/west/"))
        );
        assert!(bound("film/watch/other/").is_none());
        assert!(bound("e02-3/watching/west/").is_none());
        assert!(bound("e2-4/category/asian-movies/west/").is_none());
        assert_eq!(number("Episode 2 + 3"), None);
        assert_eq!(number("Season 2"), None);
    }
}
