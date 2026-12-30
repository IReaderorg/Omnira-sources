// SPDX-License-Identifier: Apache-2.0
//! Follow only the selected show's numbered season links. Never follow a
//! player, an extra show or a recommendation while building the index.
use super::{Failure, Registration, Result, field, flight, number, pair, web};
use serde_json::Value;
use std::collections::BTreeSet;

pub(super) fn check_page(path: &str, body: &str) -> Result<()> {
    for row in web::rows(body, "link[rel='canonical']", &[("", "href")], 2)? {
        if field(&row, 0).and_then(web::path::<Registration>) != Some(path) {
            return Err(Failure::Stale);
        }
    }
    Ok(())
}

type Episodes = BTreeSet<(u32, u32)>;

fn insert(episodes: &mut Episodes, entry: (u32, u32)) -> Result<()> {
    episodes.insert(entry);
    if episodes.len() > 512 {
        return Err(Failure::InvalidResponse);
    }
    Ok(())
}

fn links(
    body: &str,
    path: &str,
    season: Option<u32>,
    episodes: &mut Episodes,
) -> Result<BTreeSet<u32>> {
    let prefix = format!("/{path}/");
    let mut seasons = BTreeSet::new();
    let mut add = |href: &str| -> Result<()> {
        let Some(part) = href.strip_prefix(&prefix) else {
            return Ok(());
        };
        if let Some(entry) = pair(part)
            && season.is_none_or(|expected| entry.0 == expected)
        {
            insert(episodes, entry)?;
        } else if season.is_none()
            && let Some(n) = number(part)
        {
            seasons.insert(n);
            if seasons.len() > 3 {
                return Err(Failure::Unavailable);
            }
        }
        Ok(())
    };
    for row in web::rows(
        body,
        "a[href^='/show/']:not([hidden]):not([data-premium]):not([data-locked])",
        &[("", "href")],
        512,
    )? {
        if let Some(href) = field(&row, 0) {
            add(href)?;
        }
    }
    flight::records(body, &["href"], |row| {
        if let Some(href) = row["href"].as_str() {
            add(href)?;
        }
        Ok(())
    })?;
    Ok(seasons)
}

pub(super) fn refs(path: &str, body: &str) -> Result<Episodes> {
    check_page(path, body)?;
    let mut episodes = Episodes::new();
    flight::records(body, &["episodeRefs"], |value| {
        if value
            .get("slug")
            .is_some_and(|slug| slug.as_str() != path.strip_prefix("show/"))
        {
            return Ok(());
        }
        for entry in value["episodeRefs"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter_map(pair)
        {
            insert(&mut episodes, entry)?;
        }
        Ok(())
    })?;
    if !episodes.is_empty() {
        return Ok(episodes);
    }

    let seasons = links(body, path, None, &mut episodes)?;
    let mut first_error = None;
    for season in seasons {
        match season_episodes(path, season) {
            Ok(entries) => {
                for entry in entries {
                    insert(&mut episodes, entry)?;
                }
            }
            Err(error) if web::steps::missing(&error) => {
                first_error.get_or_insert(error);
            }
            Err(error) => return Err(error),
        }
    }
    if episodes.is_empty()
        && let Some(error) = first_error
    {
        return Err(error);
    }
    Ok(episodes)
}

fn season_episodes(path: &str, season: u32) -> Result<Episodes> {
    let route = format!("{path}/{season}");
    let url = format!("{}/{route}", <Registration as web::Web>::BASE);
    let page = web::fetch::<Registration>(&url)?;
    check_page(&route, &page)?;
    // Stage both HTML and Flight links. A malformed second representation
    // must not leave a partially parsed season in the combined list.
    let mut entries = Episodes::new();
    links(&page, path, Some(season), &mut entries)?;
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn episode_limit_applies_across_seasons_and_after_deduplication() {
        let mut entries = Episodes::new();
        for episode in 1..=512 {
            insert(&mut entries, (1, episode)).unwrap();
        }
        insert(&mut entries, (1, 512)).unwrap();
        assert!(insert(&mut entries, (2, 1)).is_err());
    }
}
