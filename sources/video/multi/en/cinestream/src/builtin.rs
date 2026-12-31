// SPDX-License-Identifier: GPL-3.0-or-later
//! CSX v487 server dispatch. The catalog proposes a site and an opaque
//! identity. Only a reviewed load_links invocation receives a provider key.
mod anizone;
mod archive;
mod eligibility;
pub(super) mod resolvers;
mod vaplayer;

use crate::catalog;
use eligibility::coordinate;
use omnira_cloud_video::identity::Seasons;
use omnira_source_sdk::{
    capabilities::Failure,
    content::{MetadataValue, Track, Work},
    host::settings,
    templates::playback::Links,
};
use resolvers::registered;
use serde_json::Value;
use std::collections::BTreeMap;

struct ImdbTarget<'a> {
    imdb: &'a str,
    episode: Option<(u32, u32)>,
}

impl<'a> ImdbTarget<'a> {
    fn parse(id: &'a str) -> Option<Self> {
        Self::parse_for(id, Seasons::Regular)
    }

    fn parse_for(id: &'a str, seasons: Seasons) -> Option<Self> {
        if id.len() > 28 {
            return None;
        }
        let mut fields = id.split(':');
        let imdb = fields.next()?;
        if !catalog::imdb_title(imdb) {
            return None;
        }
        let episode = match (fields.next(), fields.next(), fields.next()) {
            (None, None, None) => None,
            (Some(s), Some(e), None) => Some(seasons.parse(s, e)?),
            _ => return None,
        };
        Some(Self { imdb, episode })
    }

    fn supports(&self, kind: &str) -> bool {
        match kind {
            "movie" => self.episode.is_none(),
            "series" => self.episode.is_some(),
            "anime" => true,
            _ => false,
        }
    }
}

pub(super) struct Providers<'a> {
    pub(super) enabled: bool,
    anime_title: Option<&'a str>,
    pub(super) offers: Option<resolvers::Offers<'a>>,
}

impl<'a> Providers<'a> {
    pub(super) fn new(enabled: bool, item: catalog::Title<'_>, meta: &'a Value) -> Self {
        let anime_title = if enabled && item.kind == "anime" {
            catalog::field(&meta["name"])
                .or_else(|| catalog::title(meta))
                .filter(|title| {
                    let lower = title.to_ascii_lowercase();
                    title.len() <= 256
                        && !title.contains('\\')
                        && !["//", "http:", "https:", "www."]
                            .iter()
                            .any(|s| lower.contains(*s))
                })
        } else {
            None
        };
        Self {
            enabled,
            anime_title: anime_title.filter(|_| meta["type"] != "movie"),
            offers: enabled
                .then(|| resolvers::Offers::new(item, meta, anime_title))
                .flatten(),
        }
    }

    pub(super) fn add(
        &self,
        tracks: &mut Vec<Track>,
        kind: &str,
        id: &str,
        mapped: Option<&str>,
        row: &Value,
    ) -> Result<(), Failure> {
        if !self.enabled {
            return Ok(());
        }
        if kind == "series"
            && ImdbTarget::parse_for(id, Seasons::WithSpecials)
                .is_some_and(|t| matches!(t.episode, Some((0, _))))
        {
            tracks.push(Track::playback_server(
                "archive",
                "video",
                archive::NAME,
                &format!("builtin.archive.series.{}", id.replace(':', ".")),
            )?);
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
        if let Some(imdb) =
            target.filter(|id| ImdbTarget::parse(id).is_some_and(|t| t.supports(kind)))
        {
            for (server, name) in [("vaplayer", "VaPlayer"), ("archive", archive::NAME)] {
                tracks.push(Track::playback_server(
                    server,
                    "video",
                    name,
                    &format!("builtin.{server}.{kind}.{}", imdb.replace(':', ".")),
                )?);
            }
        }
        if let Some(offers) = &self.offers {
            offers.add(tracks, kind, id, row, mapped)?;
        }
        Ok(())
    }

    pub(super) fn describe(&self, work: &mut Work) {
        if !self.enabled {
            return;
        }
        let servers = [
            ("vaplayer", vaplayer::ORIGIN, None),
            ("archive", archive::ORIGIN, None),
            ("anizone", anizone::ORIGIN, self.anime_title),
        ]
        .into_iter()
        .chain(self.offers.iter().flat_map(resolvers::Offers::descriptions));
        for (key, origin, title) in servers {
            if !work
                .parts
                .iter()
                .flat_map(|p| &p.segments)
                .flat_map(|s| &s.tracks)
                .any(|track| track.key == key)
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

/// Use only the provider's negotiated format. The host derives any
/// same-origin referrer from a successful lookup. No external site can
/// supply a header, guest cookie or unreviewed request origin.
pub(super) fn request_context(work: &mut Work) {
    if work
        .metadata
        .contains_key("omnira.playback.provider.vaplayer")
    {
        work.metadata.insert(
            "omnira.playback.context.vaplayer".into(),
            MetadataValue {
                version: 1,
                values: BTreeMap::from([
                    ("accept".into(), "json".into()),
                    ("referrer".into(), "same-origin".into()),
                ]),
            },
        );
    }
}

fn kitsu_episode(id: &str) -> Option<u32> {
    let (work, episode) = id.strip_prefix("kitsu:")?.split_once(':')?;
    if !(1..=12).contains(&work.len())
        || !work.bytes().all(|b| b.is_ascii_digit())
        || !(1..=6).contains(&episode.len())
        || !episode.bytes().all(|b| b.is_ascii_digit())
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
        "vaplayer" | "archive" => {
            let policy = if provider == "archive" && kind == "series" {
                Seasons::WithSpecials
            } else {
                Seasons::Regular
            };
            let target = ImdbTarget::parse_for(id, policy)
                .filter(|target| target.supports(kind))
                .ok_or(Failure::Unsupported)?;
            if provider == "archive" {
                archive::resolve(id, target.episode, links)
            } else {
                vaplayer::resolve(target, links)
            }
        }
        "anizone" if kind == "anime" => {
            let episode = kitsu_episode(id).ok_or(Failure::InvalidResponse)?;
            let name = settings::get("playback.title").ok_or(Failure::Permission)?;
            anizone::resolve(&name, episode, links)
        }
        _ => resolvers::resolve(provider, kind, id, links),
    }
}

fn get(url: &str) -> Result<String, Failure> {
    let response = catalog::anonymous_get(url).inspect_err(|_| unreachable_site::mark(url))?;
    // A moved site answers with a redirect, a missing page or a server
    // error. A normal page with no match is not a sign that it moved.
    if matches!(response.status, 300..=399 | 404 | 410 | 500..=599) {
        unreachable_site::mark(url);
    }
    catalog::body(response)
}

/// GETs in this invocation that failed the way a moved site's would.
pub(super) mod unreachable_site {
    use std::cell::RefCell;

    thread_local! {
        static FAILED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    pub(in crate::builtin) fn mark(url: &str) {
        FAILED.with(|failed| {
            let mut failed = failed.borrow_mut();
            if failed.len() < 16 {
                failed.push(url.to_owned());
            }
        });
    }

    pub(in crate::builtin) fn clear() {
        FAILED.with(|failed| failed.borrow_mut().clear());
    }

    /// Whether a failed GET went to `root` itself, never to a link page or
    /// file host it pointed at. Clears the record.
    pub(in crate::builtin) fn take(root: &str) -> bool {
        FAILED.with(|failed| {
            failed.take().iter().any(|url| {
                url.strip_prefix(root)
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with(['/', '?']))
            })
        })
    }
}

use crate::renditions::proposals as collect;

#[cfg(test)]
mod tests {
    use super::*;
    use omnira_source_sdk::templates::media::Edition;
    use serde_json::json;

    #[test]
    fn media_suggestions_are_bounded_and_do_not_authorize_any_requests() {
        let mut links = Links::default();
        collect(
            &[
                json!({"url":"https://127.0.0.1/test.m3u8"}),
                json!({"url":"https://internal.local/movie.mp4"}),
                json!({"url":"https://user@video.test/private.mp4"}),
                json!({"url":"https://video.test:8443/movie.mp4"}),
                json!({"url":"https://video.test/locked.mp4","drm":true}),
                json!({"url":"https://media.test/film.m3u8"}),
            ],
            &[json!({"url":"https://cc.test/film.vtt", "lang":"es"})],
            &mut links,
        )
        .unwrap();
        let tracks = links.segment(Edition::movie(), "selection").unwrap().tracks;
        assert_eq!(tracks.len(), 2);
        assert!(tracks[0].adaptive);
        assert_eq!(tracks[1].language.as_deref(), Some("es"));
        assert!(
            tracks
                .iter()
                .all(|t| !t.download && !t.cast && t.deferred_key.is_none())
        );
    }
}
