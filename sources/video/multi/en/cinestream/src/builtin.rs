// SPDX-License-Identifier: GPL-3.0-or-later
//! CSX v487 server dispatch. The catalog proposes a site and an opaque
//! identity. Only a reviewed load_links invocation receives a provider key.
mod anizone;
mod vaplayer;

use crate::{catalog, renditions};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{MetadataValue, Track, Work},
    host::settings,
    templates::playback::Links,
};
use serde_json::Value;
use std::collections::BTreeMap;

pub(super) struct Providers<'a> {
    enabled: bool,
    anime_title: Option<&'a str>,
}

impl<'a> Providers<'a> {
    pub(super) fn new(enabled: bool, item: catalog::Title<'_>, meta: &'a Value) -> Self {
        let anime_title = if enabled && item.kind == "anime" && meta["type"] != "movie" {
            catalog::field(&meta["name"])
                .or_else(|| catalog::title(meta))
                .filter(|title| {
                    let lower = title.to_ascii_lowercase();
                    title.len() <= 256
                        && !title.contains('\\')
                        && !["//", "http:", "https:", "www."].iter().any(|s| lower.contains(*s))
                })
        } else {
            None
        };
        Self { enabled, anime_title }
    }

    pub(super) fn add(
        &self,
        tracks: &mut Vec<Track>,
        kind: &str,
        id: &str,
        mapped: Option<&str>,
    ) -> Result<(), Failure> {
        if !self.enabled {
            return Ok(());
        }
        if kind == "anime" && self.anime_title.is_some() && kitsu_episode(id).is_some() {
            tracks.push(Track::playback_server(
                "anizone",
                "video",
                "AniZone",
                &format!("builtin.anizone.anime.{}", id.replace(':', ".")),
            )?);
        }
        // A Kitsu number is never an IMDb number. In particular, a series
        // IMDb id does not map an absolute episode to a TV season.
        let target = if kind == "anime" { mapped } else { Some(id) };
        if let Some(imdb) = target.filter(|imdb| vaplayer::supports(kind, imdb)) {
            tracks.push(Track::playback_server(
                "vaplayer",
                "video",
                "VaPlayer",
                &format!("builtin.vaplayer.{kind}.{}", imdb.replace(':', ".")),
            )?);
        }
        Ok(())
    }

    pub(super) fn describe(&self, work: &mut Work) {
        if !self.enabled {
            return;
        }
        for (key, origin, title) in [
            ("vaplayer", vaplayer::ORIGIN, None),
            ("anizone", anizone::ORIGIN, self.anime_title),
        ] {
            if !work.parts.iter().flat_map(|p| &p.segments)
                .flat_map(|s| &s.tracks).any(|track| track.key == key)
            {
                continue;
            }
            let mut values = BTreeMap::from([("origin".into(), origin.to_owned())]);
            if let Some(name) = title {
                values.insert("title".into(), name.to_owned());
            }
            work.metadata.insert(
                format!("omnira.playback.provider.{key}"),
                MetadataValue { version: 1, values },
            );
        }
    }
}

fn kitsu_episode(id: &str) -> Option<u32> {
    let (work, episode) = id.strip_prefix("kitsu:")?.split_once(':')?;
    if !(1..=12).contains(&work.len()) || !work.bytes().all(|b| b.is_ascii_digit())
        || !(1..=6).contains(&episode.len()) || !episode.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    episode.parse().ok().filter(|n| *n > 0)
}

pub(super) fn resolve(
    provider: &str,
    kind: &str,
    id: &str,
    links: &mut Links,
) -> Result<(), Failure> {
    if settings::get("playback.provider").as_deref() != Some(provider) {
        return Err(Failure::Permission);
    }
    match provider {
        "vaplayer" if vaplayer::supports(kind, id) => vaplayer::resolve(id, links),
        "anizone" if kind == "anime" => {
            let episode = kitsu_episode(id).ok_or(Failure::InvalidResponse)?;
            let name = settings::get("playback.title").ok_or(Failure::Permission)?;
            anizone::resolve(&name, episode, links)
        }
        _ => Err(Failure::Unsupported),
    }
}

fn get(url: &str) -> Result<String, Failure> {
    catalog::body(catalog::anonymous_get(url)?)
}

// These strings are candidates only. They never become guest HTTP grants.
// The host validates them again and asks about the chosen media destination.
fn candidate(row: &Value) -> Option<&str> {
    let raw = row["url"].as_str()?;
    if raw.len() > 4096 {
        return None;
    }
    let (domain, _) = raw.strip_prefix("https://")?.split_once('/')?;
    if domain.len() > 253
        || !domain.contains('.')
        || domain.ends_with(".local")
        || domain.ends_with(".localhost")
        || !domain.rsplit('.').next()?.bytes().any(|b| b.is_ascii_lowercase())
        || domain.split('.').any(|s| {
            !(1..=63).contains(&s.len())
                || s.starts_with('-')
                || s.ends_with('-')
                || !s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
    {
        return None;
    }
    Some(&raw[.."https://".len() + domain.len()])
}

fn collect(streams: &[Value], captions: &[Value], links: &mut Links) -> Result<(), Failure> {
    let origins = streams.iter().take(128).chain(captions.iter().take(128))
        .filter_map(candidate)
        .collect::<Vec<_>>();
    renditions::collect(streams, captions, &origins, links)
}

#[cfg(test)]
mod tests {
    use super::*;
    use omnira_source_sdk::templates::media::Edition;
    use serde_json::json;

    #[test]
    fn media_suggestions_are_bounded_and_do_not_authorize_any_requests() {
        let mut links = Links::default();
        collect(&[
            json!({"url":"https://127.0.0.1/test.m3u8"}),
            json!({"url":"https://internal.local/movie.mp4"}),
            json!({"url":"https://user@video.test/private.mp4"}),
            json!({"url":"https://video.test:8443/movie.mp4"}),
            json!({"url":"https://video.test/locked.mp4","drm":true}),
            json!({"url":"https://media.test/film.m3u8"}),
        ], &[json!({"url":"https://cc.test/film.vtt", "lang":"es"})], &mut links).unwrap();
        let tracks = links.segment(Edition::movie(), "selection").unwrap().tracks;
        assert_eq!(tracks.len(), 2);
        assert!(tracks[0].adaptive);
        assert_eq!(tracks[1].language.as_deref(), Some("es"));
        assert!(tracks.iter().all(|t| !t.download && !t.cast && t.deferred_key.is_none()));
    }
}
