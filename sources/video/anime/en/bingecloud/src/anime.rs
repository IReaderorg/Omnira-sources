// SPDX-License-Identifier: GPL-3.0-or-later
//! FLUMMOX public anime catalogs. Selecting AniZone is a distinct reader
//! decision. No catalog request contacts it or confers playback access.
#[path = "../../../../multi/en/cinestream/src/builtin/anizone.rs"]
mod anizone;
#[path = "../../../../multi/en/cinestream/src/builtin/eligibility.rs"]
mod eligibility;
use film_controls::services as registered;

use crate::{
    catalog::{field, get},
    renditions,
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{MetadataValue, Page, Request, Track},
    host::settings,
    templates::{
        media::{Edition, season},
        playback::{Links, load_links},
    },
};
use serde_json::Value;
use std::collections::BTreeMap;

pub fn kind(_: &str) -> &'static str {
    "anime"
}

pub fn cover(value: &str) -> Option<String> {
    let path = value.strip_prefix("https://s4.anilist.co/")?;
    (!path.is_empty()
        && value.len() <= 2048
        && !value.contains(['\\', '#', '?'])
        && !value.contains(char::is_whitespace)
        && !value.contains(char::is_control)
        && !path.split('/').any(|s| matches!(s, "" | "." | "..")))
    .then(|| value.to_owned())
}

pub fn title(titles: &Value) -> Option<&str> {
    ["english", "romaji", "native"]
        .into_iter()
        .find_map(|key| field(&titles[key]))
}

pub fn provider_title(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    !s.is_empty()
        && s.len() <= 256
        && s.trim() == s
        && !s.contains(char::is_control)
        && !s.contains('\\')
        && !["//", "http:", "https:", "www."]
            .iter()
            .any(|p| lower.contains(p))
}

fn review(title: &str) -> MetadataValue {
    MetadataValue {
        version: 1,
        values: BTreeMap::from([
            ("origin".into(), anizone::ORIGIN.into()),
            ("title".into(), title.into()),
        ]),
    }
}

fn choice(provider: &str, label: &str, id: &str, episode: u32) -> Result<Track, Failure> {
    let mut server = Track::playback_server(
        provider,
        "video",
        label,
        &format!("builtin.{provider}.anime.{id}.{episode}"),
    )?;
    server.seekable = true;
    Ok(server)
}

/// Keep the v2 part key for existing library entries. AniZoneApi.resolve
/// explicitly skips films: a namesake's first episode is not the film.
pub fn film(req: &Request, title: &str) -> Result<Page, Failure> {
    if req.cursor.is_some() {
        return Err(Failure::Stale);
    }
    let film = Edition::movie().part("s1-e1", title, vec![]);
    Ok(Edition::anime()
        .work(&req.work_key, title, vec![film])
        .into())
}

pub struct Sequel<'a> {
    pub id: String,
    pub title: &'a str,
    pub after: u32,
    pub aired: u32,
}

// AniListApi.Title.all returns distinct names for this exact work. The
// two-request budget covers one lookup, so expose alternatives explicitly.
fn lookups<'a>(
    name: &'a str,
    titles: Option<&'a Value>,
) -> Vec<(&'static str, &'static str, &'a str)> {
    let mut names = vec![("anizone", "AniZone", name)];
    if let Some(titles) = titles {
        for (field_name, key, label) in [
            ("english", "anizone-english", "AniZone · English title"),
            ("native", "anizone-native", "AniZone · Native title"),
        ] {
            let Some(alias) = field(&titles[field_name]).filter(|s| provider_title(s)) else {
                continue;
            };
            if let Some(normalized) = anizone::normalized(alias)
                && !names
                    .iter()
                    .any(|(_, _, prior)| anizone::normalized(prior).as_ref() == Some(&normalized))
            {
                names.push((key, label, alias));
            }
        }
    }
    names
}

pub fn guide(
    req: &Request,
    id: &str,
    name: &str,
    season_no: u32,
    mut episodes: impl ExactSizeIterator<Item = (u32, String)>,
    titles: Option<&Value>,
    sequel: Option<&Sequel<'_>>,
) -> Result<Page, Failure> {
    let total = episodes.len();
    if !provider_title(name) || total == 0 {
        return Err(Failure::Unavailable);
    }
    if total > 999_999 {
        return Err(Failure::InvalidResponse);
    }
    // Once a page reaches the seam, a different sequel or a changed
    // offset must not silently continue with another episode.
    let position = |number| match sequel {
        Some(next) if number >= next.after => format!("{id}.{number}.{}.{}", next.id, next.after),
        _ => format!("{id}.{number}"),
    };
    let (start, mut previous) = match req.cursor.as_deref() {
        None => (0, 0),
        Some(cursor) => {
            let (offset, prev) = cursor.split_once('.').ok_or(Failure::Stale)?;
            let n = offset.parse::<usize>().map_err(|_| Failure::Stale)?;
            if n == 0 || n >= total || n % 128 != 0 || n.to_string() != offset {
                return Err(Failure::Stale);
            }
            // Check the preceding real episode, including gaps in the Otakutsu list.
            let (number, _) = episodes.nth(n - 1).ok_or(Failure::Stale)?;
            if prev != position(number) {
                return Err(Failure::Stale);
            }
            (n, number)
        }
    };
    let end = (start + 128).min(total);
    let names = lookups(name, titles);
    let edition = Edition::anime();
    let group = season(
        &format!("season-{season_no}"),
        &format!("Season {season_no}"),
        Some(season_no),
    );
    let mut parts = Vec::with_capacity(end - start);
    for (episode, label) in episodes.take(end - start) {
        if episode <= previous || episode > 999_999 {
            return Err(Failure::InvalidResponse);
        }
        previous = episode;
        let mut tracks = Vec::with_capacity(names.len());
        for &(key, label, _) in &names {
            tracks.push(choice(key, label, id, episode)?);
        }
        // Some listings use combined numbering, others start Part 2 at 1.
        // Each selection authorizes only its own title and episode.
        let key = if let Some(next) = sequel.filter(|s| episode > s.after) {
            let local = episode - next.after;
            if local > next.aired {
                return Err(Failure::InvalidResponse);
            }
            tracks.push(choice(
                "anizone-part2",
                "AniZone · Part 2",
                &next.id,
                local,
            )?);
            format!("part2-{}-e{local}", next.id)
        } else {
            format!("s{season_no}-e{episode}")
        };
        parts.push(edition.part_in(
            &group,
            &key,
            &label,
            Some(&episode.to_string()),
            vec![edition.segment("main", tracks)],
        ));
    }
    let mut work = edition.work(&req.work_key, name, parts);
    work.collections.push(group);
    for (key, _, lookup) in names {
        work.metadata
            .insert(format!("omnira.playback.provider.{key}"), review(lookup));
    }
    if let Some(next) = sequel.filter(|s| previous > s.after) {
        work.metadata.insert(
            "omnira.playback.provider.anizone-part2".into(),
            review(next.title),
        );
    }
    Ok(Page {
        work,
        next_cursor: (end < total).then(|| format!("{end}.{}", position(previous))),
    })
}

pub fn resolve(req: &Request, handle: &str) -> Result<Page, Failure> {
    let (provider, target) = handle
        .strip_prefix("builtin.")
        .and_then(|s| s.split_once('.'))
        .filter(|(key, _)| crate::ANIZONE_KEYS.contains(key))
        .ok_or(Failure::Permission)?;
    let (id, ep) = target
        .strip_prefix("anime.")
        .and_then(|s| s.split_once('.'))
        .ok_or(Failure::Permission)?;
    crate::identify(&format!("anime/{id}"))?;
    let episode = ep
        .parse::<u32>()
        .ok()
        .filter(|n| (1..=999_999).contains(n) && n.to_string() == ep)
        .ok_or(Failure::InvalidResponse)?;
    if settings::get("playback.provider").as_deref() != Some(provider) {
        return Err(Failure::Permission);
    }
    let title = settings::get("playback.title")
        .filter(|s| provider_title(s))
        .ok_or(Failure::Permission)?;
    load_links(req, Edition::anime(), "AniZone", |_, cursor, links| {
        if cursor.is_some() {
            return Err(Failure::Stale);
        }
        anizone::resolve(&title, episode, links)?;
        Ok(None)
    })
}

// Candidate media origins are suggestions, never a catalog HTTP grant.
// The host reviews the chosen destination separately from the provider.
fn candidate(row: &Value) -> Option<&str> {
    let url = row["url"].as_str()?;
    let (host, _) = url.strip_prefix("https://")?.split_once('/')?;
    if url.len() > 4096
        || host.len() > 253
        || !host.contains('.')
        || host.ends_with(".local")
        || host.ends_with(".localhost")
        || !host
            .rsplit('.')
            .next()?
            .bytes()
            .all(|b| b.is_ascii_lowercase())
        || host.split('.').any(|s| {
            !(1..=63).contains(&s.len())
                || s.starts_with('-')
                || s.ends_with('-')
                || !s
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
    {
        return None;
    }
    Some(&url[..8 + host.len()])
}

fn collect(streams: &[Value], captions: &[Value], links: &mut Links) -> Result<(), Failure> {
    let origins: Vec<_> = streams
        .iter()
        .take(128)
        .chain(captions.iter().take(128))
        .filter_map(candidate)
        .collect();
    if !renditions::offered(streams, &origins) {
        return Err(Failure::Unavailable);
    }
    renditions::collect(streams, captions, &origins, links)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn episode_window_retains_coordinates_without_granting_an_origin() {
        let mut req = Request {
            work_key: "anime/12".into(),
            ..Request::default()
        };
        let mut episodes: Vec<_> = (1..=129).map(|n| (n, format!("Episode {n}"))).collect();
        let page = guide(
            &req,
            "12",
            "Example",
            2,
            episodes.iter().cloned(),
            None,
            None,
        )
        .unwrap();
        assert_eq!(page.work.parts.len(), 128);
        let t = &page.work.parts[0].segments[0].tracks[0];
        assert_eq!(
            t.deferred_key.as_deref(),
            Some("links.v1.builtin.anizone.anime.12.1")
        );
        assert!(!t.download && !t.cast);
        req.cursor = page.next_cursor;
        let last = guide(
            &req,
            "12",
            "Example",
            2,
            episodes.iter().cloned(),
            None,
            None,
        )
        .unwrap();
        assert_eq!(last.work.parts[0].key, "s2-e129");
        assert!(last.next_cursor.is_none());
        episodes.remove(0);
        assert_eq!(
            guide(
                &req,
                "12",
                "Example",
                2,
                episodes.iter().cloned(),
                None,
                None
            )
            .err(),
            Some(Failure::Stale)
        );
    }

    #[test]
    fn local_or_authenticated_candidates_do_not_become_tracks() {
        for url in [
            "https://127.0.0.1/v.mp4",
            "https://example.local/a",
            "https://bad@media.test/a",
            "https://media.test:99/movie.mp4",
            "http://media.test/movie.mp4",
        ] {
            assert!(candidate(&json!({"url":url})).is_none());
        }
        assert!(!provider_title("https://not-a-title.test"));
    }
}
