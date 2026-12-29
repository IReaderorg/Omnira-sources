// SPDX-License-Identifier: Apache-2.0
//! Page a series by its own season cards. A single index request may
//! read the series and the selected season, never every season at once.
use crate::{Registration, arabic};
use omnira_regional_video::web::{self, Episode, Result, Web};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    hash::{DefaultHasher, Hash, Hasher},
};

type Group = (Option<u32>, String);

fn season_links(html: &str) -> Result<Vec<Group>> {
    let mut by_url = BTreeMap::new();
    let mut used = BTreeSet::new();
    let mut groups = vec![];
    for row in web::rows(
        html,
        ".SeasonBx .Title a[href]",
        &[("", "href"), ("", "")],
        64,
    )? {
        let link = web::field(&row, 0)
            .and_then(arabic::url)
            .ok_or(Failure::Permission)?;
        let text = web::field(&row, 1).unwrap_or_default();
        if arabic::blocked(text) {
            return Err(Failure::Permission);
        }
        let number = arabic::season(text).or_else(|| arabic::digits(text));
        if let Some(old) = by_url.insert(link.clone(), number) {
            if old != number {
                return Err(Failure::Stale);
            }
            continue;
        }
        if let Some(n) = number
            && !used.insert(n)
        {
            return Err(Failure::Stale);
        }
        groups.push((number, link));
    }
    if groups.is_empty() {
        return Err(Failure::Unavailable);
    }
    if groups.iter().all(|g| g.0.is_some()) {
        groups.sort_by_key(|g| g.0);
    }
    Ok(groups)
}

pub(super) fn entries(title: &str, html: &str) -> Result<Vec<Episode>> {
    let season = arabic::season(title)
        .filter(|n| (1..=999_999).contains(n))
        .ok_or(Failure::Unavailable)?;
    let mut episodes = arabic::Episodes::default();
    for row in web::rows(
        html,
        ".TPTblCn table tr",
        &[
            (".Num", ""),
            (".MvTbTtl a", "href"),
            (".MvTbTtl a", ""),
            ("a[href]", "href"),
        ],
        512,
    )? {
        let Some(href) = web::field(&row, 1).or_else(|| web::field(&row, 3)) else {
            continue;
        };
        let url = arabic::url(href).ok_or(Failure::Permission)?;
        let n = web::field(&row, 0)
            .and_then(arabic::digits)
            .ok_or(Failure::InvalidResponse)?;
        let label = web::field(&row, 2).unwrap_or_default();
        if arabic::blocked(label) {
            continue;
        }
        arabic::compatible(Some(n), arabic::episode(label))?;
        arabic::compatible(Some(season), arabic::season(label))?;
        episodes.add(&url, label, Some(season), n)?;
    }
    let mut entries = episodes.finish();
    if entries.is_empty() {
        return Err(Failure::Unavailable);
    }
    for e in &mut entries {
        let number = e.number.ok_or(Failure::InvalidResponse)?;
        e.target = format!("e{season}-{number}/{}", e.target);
        web::route(&e.target)?;
    }
    Ok(entries)
}

fn fingerprint(path: &str, groups: &[Group]) -> u64 {
    let mut state = DefaultHasher::new();
    path.hash(&mut state);
    groups.hash(&mut state);
    state.finish()
}

fn cursor(raw: &str, signature: u64) -> Result<(usize, Option<String>)> {
    let (mark, tail) = raw.split_once(':').ok_or(Failure::Stale)?;
    let (position, after) = tail.split_once(':').ok_or(Failure::Stale)?;
    let i = position.parse::<usize>().map_err(|_| Failure::Stale)?;
    if mark != format!("{signature:016x}") || position != i.to_string() || after.contains(':') {
        return Err(Failure::Stale);
    }
    Ok((i, (!after.is_empty()).then(|| after.into())))
}

pub(super) fn page(req: &Request) -> Result<Page> {
    let path = Registration::catalog_path(&req.work_key)?;
    let kind = Registration::kind(path)?;
    let root = format!("{}/{path}", Registration::BASE);
    let html = web::fetch::<Registration>(&root)?;
    if kind == "movie" {
        return Registration::episode_page(req, &html);
    }
    Registration::details(path, &html)?;
    let groups = season_links(&html)?;
    let signature = fingerprint(path, &groups);
    let (i, after) = match req.cursor.as_deref() {
        Some(raw) => cursor(raw, signature)?,
        None => (0, None),
    };
    let (expected, link) = groups.get(i).ok_or(Failure::Stale)?;
    if link == &root {
        return Err(Failure::Stale);
    }
    let body = web::fetch::<Registration>(link)?;
    let mut page = Registration::episode_page(
        &Request {
            cursor: after,
            ..req.clone()
        },
        &body,
    )?;
    if page.work.collections.len() != 1
        || expected.is_some_and(|n| page.work.collections[0].key != format!("s{n}"))
    {
        return Err(Failure::Stale);
    }
    page.next_cursor = match page.next_cursor {
        Some(after) => Some(format!("{signature:016x}:{i}:{after}")),
        None if i + 1 < groups.len() => Some(format!("{signature:016x}:{}:", i + 1)),
        None => None,
    };
    Ok(page)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn continuation_never_silently_migrates_to_another_show_or_season() {
        let groups = vec![(Some(2), "second".into()), (Some(4), "fourth".into())];
        let mark = fingerprint("serie/river", &groups);
        let next = format!("{mark:016x}:1:d.e4-2.part");
        assert_eq!(cursor(&next, mark), Ok((1, Some("d.e4-2.part".into()))));
        assert!(cursor(&next, fingerprint("serie/lake", &groups)).is_err());
        assert!(cursor(&next, fingerprint("serie/river", &groups[1..])).is_err());
    }
}
