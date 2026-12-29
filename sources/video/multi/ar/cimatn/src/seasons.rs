// SPDX-License-Identifier: Apache-2.0
//! Follow the season and episode controls rather than matching feed titles.
use crate::{Registration as Site, arabic, excluded};
use omnira_regional_video::web::{self, Episode, Result, Web};
use omnira_source_sdk::{capabilities::Failure, protocol::BookDetails};
use std::collections::{BTreeMap, BTreeSet};

const SEASONS: &str = ".allseasonss .Small--Box.Season a[href]";
const EPISODES: &str = ".allepcont .row a[href]";

pub(super) fn film(title: &str, html: &str) -> Result<()> {
    if arabic::episode(title).is_some()
        || html.contains("const episodeLinks")
        || html.contains("const watchPageSlug")
        || !web::rows(
            html,
            &format!("{SEASONS}, {EPISODES}"),
            &[("", "href")],
            512,
        )?
        .is_empty()
    {
        return Err(Failure::Stale);
    }
    Ok(())
}

// A literal ordered array is the only script data used as an episode
// identity. Do not evaluate code, accept an expression, or renumber a gap.
fn constant<'a>(html: &'a str, key: &str) -> Result<Option<&'a str>> {
    let Some((_, rest)) = html.split_once(key) else {
        return Ok(None);
    };
    if rest.contains(key) {
        return Err(Failure::Stale);
    }
    let value = rest
        .trim_start()
        .strip_prefix('=')
        .and_then(|s| s.split_once(';'))
        .map(|p| p.0.trim())
        .ok_or(Failure::InvalidResponse)?;
    if value.len() > 128 * 1024 {
        return Err(Failure::InvalidResponse);
    }
    Ok(Some(value))
}

fn links(value: &str) -> Result<Vec<&str>> {
    let items = value
        .strip_prefix('[')
        .and_then(|v| v.strip_suffix(']'))
        .ok_or(Failure::InvalidResponse)?
        .trim();
    if items.is_empty() {
        return Ok(vec![]);
    }
    let mut paths = Vec::new();
    for item in items.split(',') {
        let item = item.trim();
        let raw = item
            .strip_prefix('"')
            .and_then(|v| v.strip_suffix('"'))
            .or_else(|| item.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')))
            .filter(|v| v.starts_with("https://") && !v.contains(['"', '\'', '\\']))
            .ok_or(Failure::InvalidResponse)?;
        if paths.len() >= 512 {
            return Err(Failure::InvalidResponse);
        }
        paths.push(raw);
    }
    Ok(paths)
}

fn number(label: &str) -> Result<u32> {
    if label.split_whitespace().any(|token| {
        let mut words = token.split(['-', '.', '/', '+']);
        words.next().and_then(arabic::digits).is_some()
            && words.next().and_then(arabic::digits).is_some()
    }) {
        return Err(Failure::InvalidResponse);
    }
    arabic::episode(label)
        .or_else(|| arabic::digits(label))
        .ok_or(Failure::InvalidResponse)
}

fn append(all: &mut arabic::Episodes, season: u32, html: &str) -> Result<()> {
    let ordered = constant(html, "const episodeLinks")?
        .map(links)
        .transpose()?
        .unwrap_or_default();
    let mut listed = BTreeSet::new();
    let mut put = |href: &str, title: &str, episode: u32| -> Result<()> {
        let url = arabic::url(href).ok_or(Failure::Permission)?;
        let path = web::path::<Site>(&url).ok_or(Failure::Permission)?;
        if Site::kind(path)? != "series" || excluded(title) || title.len() > 512 {
            return Err(Failure::Permission);
        }
        let slug = web::form_value(path)
            .ok_or(Failure::Permission)?
            .replace(['-', '_', '/'], " ");
        arabic::compatible(Some(episode), arabic::episode(&slug))?;
        arabic::compatible(Some(season), arabic::season(&slug))?;
        arabic::compatible(Some(season), arabic::season(title))?;
        all.add(&url, title, Some(season), episode)?;
        listed.insert(episode);
        Ok(())
    };
    if ordered.is_empty() {
        for row in web::rows(
            html,
            EPISODES,
            &[("", "href"), ("h2", ""), ("", "title")],
            512,
        )? {
            let Some(url) = web::field(&row, 0).filter(|s| *s != "#") else {
                continue;
            };
            let label = web::field(&row, 1)
                .or_else(|| web::field(&row, 2))
                .ok_or(Failure::InvalidResponse)?;
            put(url, label, number(label)?)?;
        }
    } else {
        for (i, url) in ordered.into_iter().enumerate() {
            let n = u32::try_from(i + 1).map_err(|_| Failure::InvalidResponse)?;
            put(url, &format!("الحلقة {n}"), n)?;
        }
    }
    if listed.is_empty() {
        return Err(Failure::Unavailable);
    }
    if let Some(value) = constant(html, "const totalEpisodes")? {
        let n = arabic::digits(value).ok_or(Failure::InvalidResponse)?;
        if listed.len() != n as usize || listed.last() != Some(&n) {
            return Err(Failure::Stale);
        }
    }
    Ok(())
}

pub(super) fn list(info: &BookDetails, html: &str) -> Result<Vec<Episode>> {
    let current = arabic::url(&info.key).ok_or(Failure::Permission)?;
    let mut seasons = BTreeMap::new();
    for row in web::rows(html, SEASONS, &[("", "href"), ("", "title"), ("", "")], 32)? {
        let url = web::field(&row, 0)
            .and_then(arabic::url)
            .ok_or(Failure::Permission)?;
        let title = web::field(&row, 1)
            .or_else(|| web::field(&row, 2))
            .ok_or(Failure::InvalidResponse)?;
        if excluded(title) {
            return Err(Failure::Permission);
        }
        let n = arabic::season(title)
            .or_else(|| arabic::digits(title))
            .ok_or(Failure::Unavailable)?;
        if let Some(old) = seasons.insert(n, url.clone())
            && old != url
        {
            return Err(Failure::Stale);
        }
    }
    if seasons.is_empty() {
        if html.contains("const feedURL") {
            return Err(Failure::Unavailable);
        }
        seasons.insert(arabic::season(&info.title).unwrap_or(1), current.clone());
    }
    if seasons.values().filter(|v| *v != &current).count() > 1 {
        return Err(Failure::Unavailable);
    }
    let mut all = arabic::Episodes::default();
    for (n, link) in seasons {
        if link == current {
            arabic::compatible(Some(n), arabic::season(&info.title))?;
            append(&mut all, n, html)?;
        } else {
            let path = web::path::<Site>(&link).ok_or(Failure::Permission)?;
            if Site::kind(path)? != "series" {
                return Err(Failure::Permission);
            }
            let page = web::fetch::<Site>(&link)?;
            let next = Site::details(path, &page)?;
            arabic::compatible(Some(n), arabic::season(&next.title))?;
            append(&mut all, n, &page)?;
        }
    }
    let mut entries = all.finish();
    if entries.is_empty() {
        return Err(Failure::Unavailable);
    }
    for item in &mut entries {
        let s = item.season.as_ref().ok_or(Failure::InvalidResponse)?.0;
        let n = item.number.ok_or(Failure::InvalidResponse)?;
        item.target = format!("e{s}-{n}/{}", item.target);
        web::route(&item.target)?;
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_literal_unbroken_episode_slots_are_numbered() {
        let text = "const episodeLinks = ['https://public.example.org/p/first.html'];";
        let value = constant(text, "const episodeLinks")
            .expect("valid literal assignment")
            .expect("episodeLinks is present");
        assert_eq!(
            links(value).expect("ordered HTTPS episode links"),
            vec!["https://public.example.org/p/first.html"]
        );
        assert!(links("['https://public.example.org/p/one.html',, 'https://public.example.org/p/three.html']").is_err());
        assert!(links("[player('/p/one.html')]").is_err());
        assert_eq!(number("الحلقة ٢"), Ok(2));
        assert_eq!(number("Episode 2-3"), Err(Failure::InvalidResponse));
    }
}
