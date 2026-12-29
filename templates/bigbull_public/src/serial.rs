// SPDX-License-Identifier: GPL-3.0-or-later
use crate::{Channel, Provider, kind, permitted, title_valid};
use omnira_regional_video::{
    episode,
    web::{self, Episode, Result, field, rows},
};
use omnira_source_sdk::capabilities::Failure;
use std::collections::BTreeMap;

type Position = (Option<u32>, u32);

fn n(s: &str) -> Option<u32> {
    if s.len() > 6 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    episode::number(s)
}

fn atom<'a>(iter: &mut impl Iterator<Item = &'a str>, word: &str, tags: &[&str]) -> Option<u32> {
    let tail = tags.iter().find_map(|s| word.strip_prefix(*s))?;
    if tail.is_empty() {
        n(iter.next()?)
    } else {
        n(tail)
    }
}

// Both "2-sezon-3-bolum" and "season/2/episode-3" occur. Do not recover
// an episode from a year, array offset or a similarly prefixed title.
fn position(s: &str) -> Option<Position> {
    let mut words = s.trim_matches(['/', '-', '_']).split(['/', '-', '_']);
    let word = words.next()?;
    let (season, ep) = if let Some(a) = n(word) {
        match words.next()? {
            "sezon" | "season" => {
                let e = n(words.next()?)?;
                if !matches!(words.next()?, "bolum" | "episode") {
                    return None;
                }
                (Some(a), e)
            }
            "bolum" | "episode" => (None, a),
            _ => return None,
        }
    } else {
        let (s, e) = if let Some(a) = atom(&mut words, word, &["sezon", "season"]) {
            (Some(a), words.next()?)
        } else {
            (None, word)
        };
        (s, atom(&mut words, e, &["bolum", "episode"])?)
    };
    if words.any(|v| {
        !matches!(
            v,
            "izle" | "hd" | "turkce" | "dublaj" | "altyazili" | "dublajli"
        )
    }) {
        return None;
    }
    Some((season, ep))
}

pub(crate) fn has_marker(s: &str) -> bool {
    s.split(['-', '/', '_']).any(|part| {
        ["bolum", "episode", "sezon", "season"].iter().any(|m| {
            part.strip_prefix(*m)
                .is_some_and(|t| t.bytes().all(|b| b.is_ascii_digit()))
        })
    })
}

fn tail_position(s: &str) -> Option<Position> {
    let mut matched: Option<Position> = None;
    for (i, _) in s.match_indices(['-', '_', '/']) {
        if let Some(found) = position(&s[i + 1..]) {
            if let Some((prior, ep)) = matched {
                if ep != found.1 || (prior.is_some() && found.0.is_some() && prior != found.0) {
                    return None;
                }
                continue;
            }
            matched = Some(found);
        }
    }
    matched
}

fn suffix<'a>(path: &'a str, base: &str) -> Option<&'a str> {
    let tail = path.strip_prefix(base)?;
    tail.starts_with(['-', '_', '/']).then_some(tail)
}

fn under(root: &str, path: &str) -> Option<Position> {
    let root = root.trim_end_matches('/');
    if let Some(p) = suffix(path, root).and_then(position) {
        return Some(p);
    }
    let slug = root.rsplit('/').next()?;
    let short = slug.strip_suffix("-izle").unwrap_or(slug);
    for prefix in ["bolum/", "dizi/", "diziler/", "episode/", ""] {
        if let Some(ep) = path
            .strip_prefix(prefix)
            .and_then(|p| suffix(p, slug).or_else(|| suffix(p, short)))
            .and_then(position)
        {
            return Some(ep);
        }
    }
    None
}

fn season_query(raw: &str) -> Option<(u32, u32)> {
    let (s, e) = raw.strip_prefix("sezon=")?.split_once("&bolum=")?;
    Some((n(s)?, n(e)?))
}

pub(crate) fn target<T: Provider>(raw: &str) -> Option<(String, &'static str)> {
    web::route(raw).ok()?;
    let (mode, path) = raw.split_once('/')?;
    match mode {
        "film" if kind::<T>(path).ok()? == "movie" => Some((path.into(), "movie")),
        "ep" if permitted::<T>(path)
            && tail_position(path).is_some()
            && !path.starts_with("film/")
            && !path.starts_with("filmler/") =>
        {
            let series = if T::PREFIXES.iter().any(|v| v.1 == "anime") {
                "anime"
            } else {
                "series"
            };
            if !T::PREFIXES.iter().any(|v| v.1 == series) {
                return None;
            }
            Some((path.into(), series))
        }
        "query" if T::EPISODE_QUERY => {
            let (s, rest) = path.split_once('/')?;
            let (e, base) = rest.split_once('/')?;
            if kind::<T>(base).ok()? != "series"
                || has_marker(base)
                || n(s)?.to_string() != s
                || n(e)?.to_string() != e
            {
                return None;
            }
            Some((format!("{base}?sezon={s}&bolum={e}"), "series"))
        }
        _ => None,
    }
}

fn entry(at: Position, label: Option<&str>, target: String) -> Episode {
    let (season, number) = at;
    Episode {
        target,
        title: label
            .filter(|s| title_valid(s))
            .map_or_else(|| format!("{number}. Bölüm"), str::to_owned),
        number: Some(number),
        season: season.map(|s| (s, format!("{s}. Sezon"))),
    }
}

pub(crate) fn entries<T: Provider>(path: &str, body: &str, title: String) -> Result<Vec<Episode>> {
    let role = kind::<T>(path)?;
    if role != "movie"
        && let Some(slot) = tail_position(path)
    {
        return Ok(vec![entry(slot, Some(&title), format!("ep/{path}"))]);
    }
    let mut found = BTreeMap::new();
    let selector = "a[href*='bolum'], a[href*='episode'], a[href*='sezon=']";
    for row in rows(
        body,
        selector,
        &[("", "href"), ("", ""), ("", "title")],
        512,
    )? {
        let Some(raw) = field(&row, 0) else { continue };
        let name = field(&row, 1).or_else(|| field(&row, 2));
        if name.is_some_and(|s| !title_valid(s)) {
            continue;
        }
        let (pos, id) = if let Some((link, q)) = raw.split_once('?') {
            if !T::EPISODE_QUERY {
                continue;
            }
            let Some((s, ep)) = season_query(q) else {
                continue;
            };
            if !link.is_empty() && web::path::<Channel<T>>(link) != Some(path) {
                continue;
            }
            ((Some(s), ep), format!("query/{s}/{ep}/{path}"))
        } else {
            let Some(link) = web::path::<Channel<T>>(raw) else {
                continue;
            };
            let Some(at) = under(path, link) else {
                continue;
            };
            if tail_position(link) != Some(at) {
                continue;
            }
            (at, format!("ep/{link}"))
        };
        if role == "movie" {
            return Err(Failure::Stale);
        }
        if target::<T>(&id).is_none() {
            continue;
        }
        let ep = entry(pos, name, id.clone());
        if found.insert(pos, ep).is_some_and(|old| old.target != id) {
            return Err(Failure::Stale);
        }
    }
    if role == "movie" {
        return Ok(vec![Episode {
            target: format!("film/{path}"),
            title,
            number: None,
            season: None,
        }]);
    }
    Ok(found.into_values().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bind_title_and_coordinate_together() {
        assert_eq!(
            under("dizi/nehir/", "bolum/nehir-2-sezon-3-bolum"),
            Some((Some(2), 3))
        );
        assert_eq!(
            under("dizi/nehir", "dizi/nehir/sezon-1/bolum-3/"),
            Some((Some(1), 3))
        );
        assert_eq!(under("dizi/nehir", "nehir-3-bolum"), Some((None, 3)));
        for path in [
            "dizi/nehirler-3-bolum",
            "dizi/nehir-3-bolum-4-bolum",
            "bolum/nehir-sezon-0-bolum-1",
            "dizi/nehir-2026",
            "dizi/nehir-3-bolum-fragman",
        ] {
            assert!(under("dizi/nehir", path).is_none());
        }
    }

    #[test]
    fn never_infer_distribution_or_copy_non_episode_query() {
        assert_eq!(season_query("sezon=2&bolum=5"), Some((2, 5)));
        for query in [
            "id=7",
            "sezon=2&bolum=5&bolum=6",
            "sezon=2&bolum=5#extra",
            "sezon=0&bolum=3",
        ] {
            assert!(season_query(query).is_none());
        }
    }
}
