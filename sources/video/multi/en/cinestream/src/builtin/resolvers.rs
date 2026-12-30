// SPDX-License-Identifier: GPL-3.0-or-later
//! Conditional CSX choices. Only a reviewed server gets a scoped lookup.
pub(crate) mod anime_choices;
mod anime_direct;
mod anime_steps;
mod anineko;
pub(crate) mod film;
pub(crate) mod just4anime;
mod mapped_anime;
mod mapped_release;
mod primesrc;
mod projectfreetv;
mod regional;
mod tokyoinsider;

// Film and anime use the same public player identities. These codecs
// produce proposals only and include no extractor entry points or grants.
#[path = "../../../../../../../extractors/mediafire_public/src/reference.rs"]
mod mediafire;
#[path = "../../../../../../../extractors/sendnow_public/src/routes.rs"]
mod registered;

use super::{ImdbTarget, anizone, collect, coordinate, get, kitsu_episode};
use crate::catalog;
use omnira_source_sdk::{
    capabilities::Failure, content::Track, host::settings, templates::playback::Links,
};
use serde_json::Value;

// Only for captions the selected episode explicitly shares across its
// renditions. Unscoped callbacks from unrelated cuts still use collect().
fn collect_episode(
    streams: &[Value],
    captions: &[Value],
    links: &mut Links,
) -> Result<(), Failure> {
    let mixed = streams
        .windows(2)
        .any(|p| p[0]["edition"] != p[1]["edition"]);
    if !mixed || captions.is_empty() {
        return collect(streams, captions, links);
    }
    collect(streams, &[], links)?;
    let origins: Vec<_> = captions
        .iter()
        .take(128)
        .filter_map(|row| crate::renditions::candidate(row["url"].as_str()?))
        .collect();
    // As for all proposals, the host reviews each asset origin separately.
    match crate::renditions::standalone_captions(captions, &origins) {
        Ok(tracks) => {
            for track in tracks {
                links.add(track)?;
            }
        }
        Err(Failure::Unavailable) => (),
        Err(error) => return Err(error),
    }
    Ok(())
}

// AniZone supplies an absolute episode, with no TV season crosswalk.
// A generic player file can inherit that episode, a conflicting one cannot.
pub(super) fn episode_media(url: &str, episode: u32) -> bool {
    if film::player_origin(url) || film::named_page(url) {
        return false;
    }
    let file = url
        .split('?')
        .next()
        .unwrap_or_default()
        .rsplit('/')
        .next()
        .unwrap_or_default();
    let stem = file.rsplit_once('.').map_or(file, |(name, _)| name);
    stem.eq_ignore_ascii_case("episode") || anime_direct::same_episode(file, Some(episode))
}

pub(crate) struct Offers<'a> {
    project: Option<projectfreetv::Lookup<'a>>,
    regional_title: Option<String>,
    indian_production: Option<bool>,
    anime_year: Option<u16>,
    mapped_catalog: Option<&'a Value>,
    pub(crate) mapping: crate::crosswalk::Mapping,
    anime: Option<&'a str>,
}

impl<'a> Offers<'a> {
    pub(super) fn new(
        item: catalog::Title<'_>,
        meta: &'a Value,
        anime: Option<&'a str>,
    ) -> Option<Self> {
        // A display alias alone cannot identify an IMDb release. The
        // opt-in mapping is available only after this index is constructed.
        let id = meta["id"].as_str()?;
        if item.kind == "anime" {
            if id.strip_prefix("kitsu:") != Some(item.id) {
                return None;
            }
            return Some(Self {
                project: None,
                regional_title: regional::public_title(meta),
                mapped_catalog: Some(meta),
                indian_production: None,
                mapping: Default::default(),
                anime_year: ["year", "releaseInfo", "released", "firstAired"]
                    .iter()
                    .find_map(|field| projectfreetv::date(&meta[*field])),
                anime,
            });
        }
        if item.id != id {
            return None;
        }
        Some(Self {
            project: projectfreetv::Lookup::new(item.kind, meta),
            regional_title: regional::public_title(meta),
            indian_production: regional::indian_production(meta),
            anime_year: None,
            mapped_catalog: None,
            mapping: Default::default(),
            anime: None,
        })
    }

    pub(super) fn add(
        &self,
        tracks: &mut Vec<Track>,
        kind: &str,
        id: &str,
        row: &Value,
        mapped: Option<&str>,
    ) -> Result<(), Failure> {
        let server = |key: &str, name: &str| {
            Track::playback_server(
                key,
                "video",
                name,
                &format!("builtin.{key}.{kind}.{}", id.replace(':', ".")),
            )
        };
        if let Some(track) = primesrc::offer(kind, id, mapped)? {
            tracks.push(track);
        }
        if kind == "anime" {
            if let Some(title) = self.anime {
                if tokyoinsider::supports(title, id) {
                    tracks.push(server("tokyoinsider", tokyoinsider::NAME)?);
                }
                if kitsu_episode(id).is_some() {
                    // A separate caption-bearing group and extractor menu
                    // require the negotiated editions handle. Keep the old
                    // selection readable for saved requests and older hosts.
                    tracks.push(if crate::STEPS.supported() && crate::EDITIONS.supported() {
                        Track::playback_server(
                            "anineko",
                            "video",
                            anineko::NAME,
                            &format!("builtin.anineko.steps.anime.{}", id.replace(':', ".")),
                        )?
                    } else {
                        server("anineko", anineko::NAME)?
                    });
                    if let Some(year) = self.anime_year.filter(|_| crate::STEPS.supported()) {
                        let target = id.replace(':', ".");
                        for (key, name) in [("anidb", "AniDB"), ("anikoto", "Anikoto")] {
                            tracks.push(Track::playback_server(
                                key,
                                "video",
                                name,
                                &format!("builtin.{key}.steps.anime.{target}.y{year}"),
                            )?);
                        }
                    }
                }
            }
            if let Some(anilist) = self.mapping.anilist.filter(|_| kitsu_episode(id).is_some()) {
                let target = id.replace(':', ".");
                for (key, name) in [("just4anime", "Just4Anime"), ("reanime", "Reanime")] {
                    let route = if key == "just4anime"
                        && crate::STEPS.supported()
                        && crate::EDITIONS.supported()
                    {
                        "steps.anime.many"
                    } else {
                        "anime"
                    };
                    tracks.push(Track::playback_server(
                        key,
                        "video",
                        name,
                        &format!("builtin.{key}.{route}.{target}.anilist.{anilist}"),
                    )?);
                }
            }
            if let Some(mapped) =
                kitsu_episode(id).and_then(|episode| self.mapping.episode(episode))
            {
                let target = id.replace(':', ".");
                tracks.push(Track::playback_server(
                    "animetoshohttp",
                    "video",
                    "AnimeTosho HTTP",
                    &format!("builtin.animetoshohttp.anime.{target}.anizipeid.{mapped}"),
                )?);
            }
        }
        let Some(identity) = (if kind == "anime" { mapped } else { Some(id) }) else {
            return Ok(());
        };
        let Some(target) = ImdbTarget::parse(identity).filter(|t| t.supports(kind)) else {
            return Ok(());
        };
        if let Some(project) = &self.project
            && let Some(track) = project.track(kind, identity, row)?
        {
            tracks.push(track);
        }
        // Apply only to title-dependent offers. A missing or conflicting
        // title must not discard ID-only servers or native anime choices.
        let titled = self.regional_title.as_deref().is_some_and(|label| {
            if kind != "anime" {
                return true;
            }
            self.mapped_catalog
                .zip(self.mapping.imdb.as_deref())
                .is_some_and(|(meta, checked)| {
                    mapped_release::match_release(meta, checked, id, row, &target, label).is_some()
                })
        });
        for site in regional::SITES {
            if !site.supports(kind)
                || !site.eligible(kind, self.indian_production)
                || (site.needs_title() && !titled)
                || (site == regional::MOD
                    && kind == "anime"
                    && (self.mapping.imdb.as_deref() != Some(target.imdb)
                        || self.mapped_catalog.is_none_or(|meta| {
                            mapped_release::identity(meta, target.imdb, id, row, &target).is_none()
                        })))
                || (site.key == "moviesdrive"
                    && target.episode.is_none()
                    && !omnira_regional_video::routing::ROUTING.supported())
            {
                continue;
            }
            let marker = if site.stepped(kind) { "steps." } else { "" };
            let handle = format!(
                "builtin.{}.{marker}{kind}.{}",
                site.key,
                identity.replace(':', ".")
            );
            tracks.push(Track::playback_server(
                site.key, "video", site.name, &handle,
            )?);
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
            (primesrc::KEY, primesrc::ORIGIN, None),
            ("just4anime", just4anime::ORIGIN, None),
            ("reanime", mapped_anime::REANIME, None),
            ("anidb", mapped_anime::ANIDB, self.anime),
            ("animetoshohttp", mapped_anime::TOSHO, None),
            ("anikoto", anime_steps::ANIKOTO, self.anime),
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

/// A larger request budget is valid only for the selected multi-step
/// branch. The host independently binds it to the complete approved key.
pub(crate) fn target<'a>(provider: &str, input: &'a str) -> Result<&'a str, Failure> {
    let plain = input.strip_prefix("steps.");
    let target = plain.unwrap_or(input);
    let (kind, id) = target.split_once('.').ok_or(Failure::InvalidResponse)?;
    let stepped = match provider {
        primesrc::KEY => id.starts_with("many."),
        "just4anime" => kind == "anime" && id.starts_with("many.") && crate::EDITIONS.supported(),
        "anidb" | "anikoto" => kind == "anime" && id.contains(".y"),
        "anineko" => plain.is_some() && kind == "anime" && crate::EDITIONS.supported(),
        _ => regional::SITES
            .iter()
            .any(|site| site.key == provider && site.stepped(kind)),
    };
    if plain.is_some() != stepped || (stepped && !crate::STEPS.supported()) {
        return Err(Failure::Unsupported);
    }
    Ok(target)
}

pub(crate) fn film_choices(provider: &str) -> bool {
    matches!(provider, projectfreetv::KEY | primesrc::KEY)
        || (provider != "akwam" && regional::SITES.iter().any(|site| site.key == provider))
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
        primesrc::KEY => primesrc::resolve(kind, id, links),
        key if regional::SITES.iter().any(|s| s.key == key) => {
            regional::resolve(provider, kind, id, links)
        }
        "anidb" | "anikoto" if kind == "anime" && id.contains(":y") => {
            anime_steps::resolve(provider, id, &title()?, links)
        }
        "anidb" | "reanime" | "animetoshohttp" if kind == "anime" => {
            mapped_anime::resolve(provider, id, links)
        }
        "tokyoinsider" if kind == "anime" => tokyoinsider::resolve(&title()?, id, links),
        "anineko" if kind == "anime" => anineko::resolve(&title()?, id, links),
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
    fn only_mapped_kitsu_episodes_can_use_anilist_servers() {
        let item = catalog::Title::parse("anime/42/").unwrap();
        let meta = json!({"id":"kitsu:42","type":"series"});
        let mut offers = Offers::new(item, &meta, None).unwrap();
        let mut tracks = Vec::new();
        offers
            .add(&mut tracks, "anime", "kitsu:42:2", &Value::Null, None)
            .unwrap();
        assert!(tracks.is_empty());
        offers.mapping.anilist = Some(7300);
        offers
            .add(&mut tracks, "anime", "kitsu:42", &Value::Null, None)
            .unwrap();
        assert!(tracks.is_empty());
        offers
            .add(&mut tracks, "anime", "kitsu:42:2", &Value::Null, None)
            .unwrap();
        assert_eq!(tracks.len(), 2);
        for (track, key) in tracks.iter().zip(["just4anime", "reanime"]) {
            let route =
                if key == "just4anime" && crate::STEPS.supported() && crate::EDITIONS.supported() {
                    "steps.anime.many"
                } else {
                    "anime"
                };
            let handle = format!("links.v1.builtin.{key}.{route}.kitsu.42.2.anilist.7300");
            assert_eq!(track.deferred_key.as_deref(), Some(handle.as_str()));
        }
    }

    #[test]
    fn missing_title_context_keeps_native_anime_and_independent_id_callbacks() {
        let item = catalog::Title::parse("anime/17/").unwrap();
        let meta = json!({"id":"kitsu:17","imdb_id":"tt420","type":"series","name":"River"});
        let row = json!({"id":"kitsu:17:51","episode":51,"imdbSeason":4,"imdbEpisode":3});
        let mut providers = Providers::new(true, item, &meta);
        providers.offers.as_mut().unwrap().mapping.imdb = Some("tt420".into());
        let mut tracks = Vec::new();
        providers
            .add(&mut tracks, "anime", "kitsu:17:51", Some("tt420:4:3"), &row)
            .unwrap();
        assert!(tracks.iter().any(|t| t.key == "anizone"));
        assert!(tracks.iter().any(|t| t.key == "vaplayer"
            && t.deferred_key.as_deref() == Some("links.v1.builtin.vaplayer.anime.tt420.4.3")));
        assert!(tracks.iter().all(|track| {
            !regional::SITES
                .iter()
                .any(|site| site.needs_title() && site.key == track.key)
        }));
    }

    #[test]
    fn reviewed_id_only_articles_retain_shifted_tv_coordinates_without_a_title() {
        let meta = json!({"id":"kitsu:17","type":"series"});
        let mut row = json!({"id":"kitsu:17:51","episode":51,"season":1,
                             "imdbSeason":4,"imdbEpisode":3});
        let target = ImdbTarget::parse("tt420:4:3").unwrap();
        let exact = |row: &Value| {
            mapped_release::identity(&meta, "tt420", "kitsu:17:51", row, &target).is_some()
        };
        assert!(exact(&row));
        row["imdbEpisode"] = json!(51);
        assert!(!exact(&row));
        row["imdbEpisode"] = json!(3);
        row["imdbSeason"] = json!(0);
        assert!(!exact(&row));
        row["imdbSeason"] = json!(4);
        row["imdb_id"] = json!("tt421");
        assert!(!exact(&row));
    }

    #[test]
    fn request_budget_cannot_be_reassigned_to_another_branch() {
        assert!(target("vaplayer", "steps.movie.tt41").is_err());
        assert!(target("primesrc", "steps.series.tt43.2.3").is_err());
        assert!(target("primesrc", "series.many.tt43.2.3").is_err());
        assert!(target("anikoto", "anime.kitsu.41.3.y2024").is_err());
        assert!(target("moviesdrive", "series.tt43.2.3").is_err());
        assert!(target("topmovies", "movie.tt43").is_err());
        assert!(target("moviesmod", "anime.tt43.2.3").is_err());
        assert_eq!(target("primesrc", "movie.tt41"), Ok("movie.tt41"));
    }

    #[test]
    fn offers_are_per_kind_and_do_not_convert_kitsu_to_anilist() {
        let film = json!({"id":"tt41","name":"Signal","year":2022});
        assert_eq!(
            keys("meta/movie/tt41.json", &film, "tt41"),
            [
                "vaplayer",
                "archive",
                "primesrc",
                "projectfreetv",
                "skymovies",
                "mlsbd",
                "bollyflix"
            ]
        );
        assert_eq!(
            keys("meta/series/tt41.json", &film, "tt41:2:8"),
            [
                "vaplayer",
                "archive",
                "primesrc",
                "projectfreetv",
                "skymovies"
            ]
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
