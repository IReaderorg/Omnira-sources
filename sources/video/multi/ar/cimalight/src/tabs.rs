// SPDX-License-Identifier: Apache-2.0
//! Season numbers are display data, not DOM ids. Keep them attached
//! to the selected episode and recheck them on the player page.
use crate::{Registration as Site, arabic, grid::Layout};
use omnira_regional_video::web::{self, Episode, Result};
use omnira_source_sdk::capabilities::Failure;
use std::collections::BTreeMap;

pub(super) fn groups(layout: Layout, html: &str) -> Result<bool> {
    let selector = match layout {
        Layout::CimaLight => ".SeasonsBox,div.SeasonsEpisodesMain div.tabcontent",
        Layout::Elif => ".serie_eps,#Season0,.tabcontent",
    };
    Ok(!web::rows(html, selector, &[("", "id")], 1)?.is_empty())
}

fn described(value: &str) -> Option<u32> {
    arabic::season(value).or_else(|| arabic::digits(value))
}

fn season_labels(html: &str) -> Result<BTreeMap<String, u32>> {
    let mut labels = BTreeMap::new();
    for row in web::rows(html, "button[onclick]", &[("", "onclick"), ("", "")], 128)? {
        let Some(n) = web::field(&row, 1).and_then(described) else {
            continue;
        };
        let Some(call) = web::field(&row, 0).filter(|s| s.len() <= 240) else {
            continue;
        };
        // Compare only complete quoted ids. The click action is never run.
        for id in call.split(['\'', '"']).skip(1).step_by(2) {
            if id.is_empty()
                || !id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            {
                continue;
            }
            if labels.insert(id.to_owned(), n).is_some_and(|old| old != n) {
                return Err(Failure::Stale);
            }
        }
    }
    Ok(labels)
}

fn number(title: &str) -> Result<Option<u32>> {
    if title.contains(['+', '/', '–', '٫'])
        || ['.', '-'].into_iter().any(|sep| {
            title.split_once(sep).is_some_and(|(a, b)| {
                a.trim_end().ends_with(char::is_numeric)
                    && b.trim_start().starts_with(char::is_numeric)
            })
        })
    {
        return Err(Failure::InvalidResponse);
    }
    Ok(arabic::episode(title).or_else(|| arabic::digits(title)))
}

pub(super) fn list(layout: Layout, path: &str, html: &str, title: &str) -> Result<Vec<Episode>> {
    let selector = match layout {
        Layout::CimaLight => concat!(
            "div.SeasonsEpisodesMain div.tabcontent,",
            "div.SeasonsEpisodesMain div.tabcontent ul a[href]"
        ),
        Layout::Elif => "#Season0,.tabcontent,#Season0 a[href],.tabcontent a[href]",
    };
    let rows = web::rows(
        html,
        selector,
        &[("", "id"), ("", "href"), ("", "title"), ("", "")],
        512,
    )?;
    if rows.len() >= 512 {
        return Err(Failure::InvalidResponse);
    }
    let count = rows.iter().filter(|r| web::field(r, 1).is_none()).count();
    let labels = if count > 0 {
        season_labels(html)?
    } else {
        BTreeMap::new()
    };
    let mut out = arabic::Episodes::default();
    let mut group = None;
    let mut awaiting = false;
    if rows.is_empty() && layout == Layout::CimaLight {
        let n = number(title)?.ok_or(Failure::Unavailable)?;
        out.add(path, title, Some(arabic::season(title).unwrap_or(1)), n)?;
    }
    for row in rows {
        let Some(link) = web::field(&row, 1) else {
            if awaiting {
                return Err(Failure::Unavailable);
            }
            group = web::field(&row, 0).and_then(|id| labels.get(id)).copied();
            awaiting = true;
            continue;
        };
        let href = arabic::url(link).ok_or(Failure::Permission)?;
        let path = web::path::<Site>(&href).ok_or(Failure::Permission)?;
        let slug = web::form_value(path)
            .ok_or(Failure::Permission)?
            .replace(['-', '_'], " ");
        let a = web::field(&row, 2).unwrap_or_default();
        let b = web::field(&row, 3).unwrap_or_default();
        if arabic::blocked(a) || arabic::blocked(b) {
            continue;
        }
        let n = arabic::compatible(number(a)?, number(b)?)?;
        let n = arabic::compatible(n, arabic::episode(&slug))?.ok_or(Failure::InvalidResponse)?;
        let s = arabic::compatible(arabic::season(a), arabic::season(b))?;
        let s = arabic::compatible(group, arabic::compatible(s, arabic::season(&slug))?)?
            .or_else(|| (count <= 1).then_some(1))
            .ok_or(Failure::InvalidResponse)?;
        out.add(&href, if a.is_empty() { b } else { a }, Some(s), n)?;
        awaiting = false;
    }
    let mut episodes = out.finish();
    if awaiting || episodes.is_empty() {
        return Err(Failure::Unavailable);
    }
    for item in &mut episodes {
        let s = item.season.as_ref().ok_or(Failure::InvalidResponse)?.0;
        let n = item.number.ok_or(Failure::InvalidResponse)?;
        item.target = format!("e{s}-{n}/{}", item.target);
        web::route(&item.target)?;
    }
    Ok(episodes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_range_does_not_become_one_episode() {
        assert_eq!(number("الحلقة ٢"), Ok(Some(2)));
        assert_eq!(number("Episode 3-4"), Err(Failure::InvalidResponse));
        assert_eq!(number("Episode 1.5"), Err(Failure::InvalidResponse));
    }
}
