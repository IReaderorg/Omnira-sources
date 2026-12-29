// SPDX-License-Identifier: GPL-3.0-or-later
//! Optional IMDb search context for the existing CSX film adapters. No
//! lookup or identity translation happens during the selected callback.
use super::{ImdbTarget, catalog, projectfreetv, regional};
use omnira_cloud_video::identity::{Episode, Ids, Kind, MappedRelease, Namespace, Selection};
use serde_json::Value;

fn number(raw: &Value) -> Option<u32> {
    match raw {
        Value::String(s) => super::coordinate(s),
        Value::Number(n) => u32::try_from(n.as_u64()?)
            .ok()
            .filter(|n| (1..=999_999).contains(n)),
        _ => None,
    }
}

fn native_video(row: &Value, expected: &str) -> bool {
    row["id"]
        .as_str()
        .is_some_and(|value| value.replace("%3A", ":").replace("%3a", ":") == expected)
        && !row["type"]
            .as_str()
            .is_some_and(|s| s.eq_ignore_ascii_case("trailer") || s.eq_ignore_ascii_case("preview"))
}

/// ID-only handlers do not require a display title or infer a season from it.
pub(super) fn identity(
    meta: &Value,
    reviewed: &str,
    native: &str,
    row: &Value,
    requested: &ImdbTarget<'_>,
) -> Option<(Selection, Selection)> {
    let parent = meta["id"].as_str()?;
    let work = parent.strip_prefix("kitsu:")?;
    let alias = if meta["imdb_id"].is_null() {
        reviewed
    } else {
        meta["imdb_id"].as_str()?
    };
    if !catalog::imdb_title(alias)
        || alias != reviewed
        || requested.imdb != reviewed
        || !native_video(row, native)
        || (!row["imdb_id"].is_null() && row["imdb_id"].as_str() != Some(alias))
    {
        return None;
    }
    let (source, kind, target) = match meta["type"].as_str()? {
        "movie"
            if native == parent
                && requested.episode.is_none()
                && ["season", "episode", "number", "imdbSeason", "imdbEpisode"]
                    .iter()
                    .all(|key| row[*key].is_null()) =>
        {
            (Episode::Movie, Kind::Movie, Episode::Movie)
        }
        "series" => {
            let absolute = super::kitsu_episode(native)?;
            if native != format!("{parent}:{absolute}")
                || (row["episode"].is_null() && row["number"].is_null())
                || ["episode", "number"]
                    .iter()
                    .any(|key| !row[*key].is_null() && number(&row[*key]) != Some(absolute))
            {
                return None;
            }
            // Season in the source listing may be a presentation rank.
            // Only the provider's own pair attests the shifted episode.
            let season = number(&row["imdbSeason"])?;
            let episode = number(&row["imdbEpisode"])?;
            if requested.episode != Some((season, episode)) {
                return None;
            }
            (
                Episode::Absolute(absolute),
                Kind::Series,
                Episode::Season { season, episode },
            )
        }
        _ => return None,
    };
    let mut ids = Ids::one(Namespace::Kitsu, work).ok()?;
    ids.insert(Namespace::Imdb, alias).ok()?;
    let native = Selection::new(Kind::Anime, ids, source, None).ok()?;
    let mapped = Selection::new(
        kind,
        Ids::one(Namespace::Imdb, reviewed).ok()?,
        target,
        None,
    )
    .ok()?;
    Some((native, mapped))
}

// Do not use a Kitsu display alias, MAL number, AniDB episode ID or the
// episode's own title as a substitute for a mapped IMDb work.
pub(super) fn match_release(
    meta: &Value,
    reviewed: &str,
    native: &str,
    row: &Value,
    requested: &ImdbTarget<'_>,
    label: &str,
) -> Option<()> {
    if meta["imdb_id"].as_str() != Some(reviewed) {
        return None;
    }
    let (native, mapped) = identity(meta, reviewed, native, row, requested)?;
    let kind = mapped.kind;
    let (title, stamp) = regional::split_title(label)?;
    let release_year = stamp.parse::<u16>().ok()?;
    let name = catalog::field(&meta["name"]).or_else(|| catalog::field(&meta["title"]))?;
    let plain = |s: &str| s == title || s == label;
    if !plain(name)
        || (!meta["title"].is_null() && !plain(catalog::field(&meta["title"])?))
        || (!meta["name"].is_null() && !plain(catalog::field(&meta["name"])?))
    {
        return None;
    }
    let mut year = None;
    for key in ["year", "releaseInfo", "released", "firstAired"] {
        if !meta[key].is_null() {
            let current = projectfreetv::date(&meta[key])?;
            if current != release_year {
                return None;
            }
            year = Some(current);
        }
    }
    let canonical = regional::split_title(name).map_or(name, |(base, _)| base);
    let release = MappedRelease::new(native, mapped, canonical, year, None).ok()?;
    let requested_episode = match requested.episode {
        Some((season, episode)) => Episode::Season { season, episode },
        None => Episode::Movie,
    };
    let wanted = Selection::new(
        kind,
        Ids::one(Namespace::Imdb, requested.imdb).ok()?,
        requested_episode,
        None,
    )
    .ok()?;
    release
        .matches(&wanted, title, Some(release_year), None)
        .then_some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn eligible(meta: &Value, mapped: &str, native: &str, video: &Value, target: &str) -> bool {
        let Some(label) = regional::public_title(meta) else {
            return false;
        };
        let Some(requested) = ImdbTarget::parse(target) else {
            return false;
        };
        match_release(meta, mapped, native, video, &requested, &label).is_some()
    }

    #[test]
    fn release_needs_a_corroborated_alias_and_one_title_and_year() {
        let movie = json!({"id":"kitsu:17","imdb_id":"tt420","type":"movie",
                           "name":"River","year":2021,"releaseInfo":"2021"});
        assert!(eligible(&movie, "tt420", "kitsu:17", &movie, "tt420"));
        assert!(!eligible(&movie, "tt421", "kitsu:17", &movie, "tt420"));
        assert!(!eligible(&movie, "tt420", "kitsu:17", &movie, "tt420:1:1"));
        for (key, value) in [
            ("imdb_id", Value::Null),
            ("name", Value::Null),
            ("title", json!("Other")),
            ("releaseInfo", json!("1999")),
            ("type", json!("anime")),
        ] {
            let mut bad = movie.clone();
            bad[key] = value;
            assert!(!eligible(&bad, "tt420", "kitsu:17", &bad, "tt420"));
        }
        let mut missing = movie;
        missing["year"] = Value::Null;
        missing["releaseInfo"] = Value::Null;
        assert!(!eligible(&missing, "tt420", "kitsu:17", &missing, "tt420"));
    }

    #[test]
    fn a_ranked_season_never_overrides_the_explicit_provider_pair() {
        let series = json!({"id":"kitsu:17","imdb_id":"tt420","type":"series",
                            "name":"River","releaseInfo":"2021–2024"});
        let mut row = json!({"id":"kitsu:17:51","season":1,"episode":51,
                             "imdbSeason":4,"imdbEpisode":3,"title":"Episode name"});
        let ok = |video: &Value, id: &str| eligible(&series, "tt420", "kitsu:17:51", video, id);
        assert!(ok(&row, "tt420:4:3"));
        assert!(!ok(&row, "tt420:1:51"));
        assert!(!ok(&row, "tt420:4:4"));
        row["imdbSeason"] = Value::Null;
        assert!(!ok(&row, "tt420:4:3"));
        row["imdbSeason"] = json!(4);
        row["imdb_id"] = json!("tt999");
        assert!(!ok(&row, "tt420:4:3"));
        row["imdb_id"] = Value::Null;
        row["id"] = json!("kitsu:17:50");
        assert!(!ok(&row, "tt420:4:3"));
    }
}
