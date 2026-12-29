// SPDX-License-Identifier: GPL-3.0-or-later
//! Explicit local replay builds only. The shipping guest cannot announce
//! these origins or dispatch these resolvers until their live gates pass.
mod anime_direct;
mod anineko;
mod just4anime;
mod projectfreetv;
mod regional;
mod tokyoinsider;

use super::{ImdbTarget, anizone, collect, coordinate, get, kitsu_episode};
use crate::catalog;
use omnira_source_sdk::{
    capabilities::Failure, content::Track, host::settings, templates::playback::Links,
};
use serde_json::Value;

pub(super) struct Offers<'a> {
    project: Option<projectfreetv::Lookup<'a>>,
    regional_title: Option<String>,
    anime: Option<&'a str>,
}

impl<'a> Offers<'a> {
    pub(super) fn new(
        item: catalog::Title<'_>,
        meta: &'a Value,
        anime: Option<&'a str>,
    ) -> Option<Self> {
        // Link only the catalog's native identity to new sites. A fallback
        // display title or a Kitsu-to-IMDb suggestion is not a second work.
        let id = meta["id"].as_str()?;
        if item.kind == "anime" {
            if id.strip_prefix("kitsu:") != Some(item.id) {
                return None;
            }
            return Some(Self {
                project: None,
                regional_title: None,
                anime,
            });
        }
        if item.id != id {
            return None;
        }
        Some(Self {
            project: projectfreetv::Lookup::new(item.kind, meta),
            regional_title: regional::public_title(meta),
            anime: None,
        })
    }

    pub(super) fn add(
        &self,
        tracks: &mut Vec<Track>,
        kind: &str,
        id: &str,
        row: &Value,
    ) -> Result<(), Failure> {
        let server = |key: &str, name: &str| {
            Track::playback_server(
                key,
                "video",
                name,
                &format!("builtin.{key}.{kind}.{}", id.replace(':', ".")),
            )
        };
        if kind == "anime" {
            if let Some(title) = self.anime {
                if tokyoinsider::supports(title, id) {
                    tracks.push(server("tokyoinsider", tokyoinsider::NAME)?);
                }
                if kitsu_episode(id).is_some() {
                    tracks.push(server("anineko", anineko::NAME)?);
                }
            }
            // Just4Anime needs a separately reviewed AniList mapping.
            // The Kitsu catalog alone cannot authorize that translation.
            return Ok(());
        }
        if !ImdbTarget::parse(id).is_some_and(|target| target.supports(kind)) {
            return Ok(());
        }
        if let Some(project) = &self.project
            && let Some(track) = project.track(kind, id, row)?
        {
            tracks.push(track);
        }
        for site in regional::SITES {
            if site.supports(kind) && (!site.needs_title() || self.regional_title.is_some()) {
                tracks.push(server(site.key, site.name)?);
            }
        }
        Ok(())
    }

    pub(super) fn descriptions(
        &self,
    ) -> impl Iterator<Item = (&'static str, &'static str, Option<&str>)> {
        [
            (
                projectfreetv::KEY,
                projectfreetv::ORIGIN,
                self.project.as_ref().map(|p| p.title),
            ),
            ("tokyoinsider", tokyoinsider::ORIGIN, self.anime),
            ("anineko", anineko::ORIGIN, self.anime),
        ]
        .into_iter()
        .chain(regional::SITES.into_iter().map(|site| {
            let title = if site.needs_title() {
                self.regional_title.as_deref()
            } else {
                None
            };
            (site.key, site.origin, title)
        }))
    }
}

pub(super) fn resolve(
    provider: &str,
    kind: &str,
    id: &str,
    links: &mut Links,
) -> Result<(), Failure> {
    let title = || settings::get("playback.title").ok_or(Failure::Permission);
    match provider {
        projectfreetv::KEY => projectfreetv::resolve(kind, id, links),
        "skymovies" | "mlsbd" | "bollyflix" => regional::resolve(provider, kind, id, links),
        "tokyoinsider" if kind == "anime" => tokyoinsider::resolve(&title()?, id, links),
        "anineko" if kind == "anime" => anineko::resolve(&title()?, id, links),
        "just4anime" if kind == "anime" => just4anime::resolve(id, links),
        _ => Err(Failure::Unsupported),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builtin::Providers;
    use serde_json::json;

    fn keys(path: &str, meta: &Value, id: &str) -> Vec<String> {
        let item = catalog::Title::parse(path).unwrap();
        let mut out = vec![];
        Providers::new(true, item, meta)
            .add(&mut out, item.kind, id, None, &Value::Null)
            .unwrap();
        assert!(
            out.iter()
                .all(|t| t.url.is_none() && !t.download && !t.cast)
        );
        out.into_iter().map(|t| t.key).collect()
    }

    #[test]
    fn trial_offers_are_per_kind_and_do_not_convert_kitsu_to_anilist() {
        let film = json!({"id":"tt41","name":"Signal","year":2022});
        assert_eq!(
            keys("meta/movie/tt41.json", &film, "tt41"),
            [
                "vaplayer",
                "archive",
                "projectfreetv",
                "skymovies",
                "mlsbd",
                "bollyflix"
            ]
        );
        assert_eq!(
            keys("meta/series/tt41.json", &film, "tt41:2:8"),
            ["vaplayer", "archive", "projectfreetv", "skymovies"]
        );
        assert_eq!(
            keys(
                "anime/41/",
                &json!({"id":"kitsu:41","name":"Signal"}),
                "kitsu:41:1"
            ),
            ["anizone", "tokyoinsider", "anineko"]
        );
        assert_eq!(
            keys(
                "anime/41/",
                &json!({"type":"movie","id":"kitsu:41","name":"Signal"}),
                "kitsu:41"
            ),
            ["tokyoinsider"]
        );
        assert_eq!(
            keys("meta/movie/tt43.json", &film, "tt43"),
            ["vaplayer", "archive"]
        );
    }
}
