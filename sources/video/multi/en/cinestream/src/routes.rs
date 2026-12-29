// SPDX-License-Identifier: GPL-3.0-or-later
//! CineStreamProvider.load/loadLinks. Browsing and the offline descriptor
//! never require a player. Only the selected server resolves actual URLs.
use crate::{
    PROVIDERS, SERVICES, UTILITIES, addon, builtin,
    catalog::{self, Title},
    renditions,
};
use omnira_source_sdk::{
    capabilities::{Failure, PLAYBACK_LINKS},
    content::{Page, Request, Segment, Track, Work},
    host::settings,
    templates::{
        media::{Edition, season},
        playback::load_links,
    },
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[path = "anime_index.rs"]
mod anime_index;

const CATALOG_ORIGINS: &[&str] = &[catalog::META, catalog::HOME, catalog::ANIME, catalog::KITSU];
const MAX_ROWS: usize = 4096;
const COMPACT_BATCH: usize = 512;
const PAGE_PARTS: usize = 256;
const PAGE_SEASONS: usize = 128;
const MAX_CHOICES: usize = 1024;

fn edition(kind: &str) -> Result<Edition<'static>, Failure> {
    match kind {
        "movie" => Ok(Edition::movie()),
        "series" => Ok(Edition::series()),
        "anime" => Ok(Edition::anime()),
        _ => Err(Failure::Unsupported),
    }
}

fn rows<'a>(item: &'a Value, key: &str) -> &'a [Value] {
    item[key].as_array().map(Vec::as_slice).unwrap_or_default()
}

fn number(v: &Value) -> Option<u32> {
    let n = match v {
        Value::Number(n) => u32::try_from(n.as_u64()?).ok()?,
        Value::String(s) if (1..=6).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit()) => {
            s.parse().ok()?
        }
        _ => return None,
    };
    (1..=999_999).contains(&n).then_some(n)
}

fn work_id(item: Title<'_>) -> String {
    if item.kind == "anime" {
        format!("kitsu:{}", item.id)
    } else {
        item.id.to_owned()
    }
}

// Use only episode coordinates from the selected work. A separate IMDb
// identifier on a Kitsu episode is not an implicit season translation.
fn coordinates(item: Title<'_>, row: &Value) -> Option<(u32, u32)> {
    episode_coordinates(
        item,
        &row["id"],
        &row["season"],
        &row["episode"],
        &row["number"],
    )
}

fn episode_coordinates(
    item: Title<'_>,
    id: &Value,
    season: &Value,
    episode: &Value,
    fallback: &Value,
) -> Option<(u32, u32)> {
    let season = match season {
        Value::Null if item.kind == "anime" => 1,
        value => number(value)?,
    };
    let n = number(if episode.is_null() { fallback } else { episode })?;
    // A provider can give a video its own opaque ID as well. If the ID
    // uses this protocol's namespace it must agree with the parent and
    // coordinates. Never substitute an ordinal or match by translated name.
    if let Some(raw) = catalog::field(id) {
        let decoded;
        let raw = if raw.contains('%') {
            decoded = raw.replace("%3A", ":").replace("%3a", ":");
            decoded.as_str()
        } else {
            raw
        };
        if (raw.starts_with("kitsu:") || raw.starts_with("tt") && raw.contains(':'))
            && raw != episode_id(item, season, n)
        {
            return None;
        }
    }
    if item.kind == "anime" && season > 1 && id.is_null() {
        return None;
    }
    Some((season, n))
}

fn episode_id(item: Title<'_>, season: u32, number: u32) -> String {
    if item.kind == "anime" {
        format!("kitsu:{}:{number}", item.id)
    } else {
        format!("{}:{season}:{number}", item.id)
    }
}

fn imdb_title(value: &Value) -> Option<&str> {
    let title = value.as_str()?;
    let digits = title.strip_prefix("tt")?;
    ((1..=12).contains(&digits.len()) && digits.bytes().all(|c| c.is_ascii_digit()))
        .then_some(title)
}

/// An absolute Kitsu episode and a seasonal TV episode can have different
/// numbers. Never translate between the two without explicit coordinates.
fn anime_mapping(meta: &Value, ep: Option<&Value>) -> Option<String> {
    let Some(ep) = ep else {
        return imdb_title(&meta["imdb_id"]).map(str::to_owned);
    };
    let work = imdb_title(&ep["imdb_id"]).or_else(|| imdb_title(&meta["imdb_id"]))?;
    let season = number(&ep["imdbSeason"])?;
    let episode = number(&ep["imdbEpisode"])?;
    Some(format!("{work}:{season}:{episode}"))
}

fn is_film(item: Title<'_>, meta: &Value) -> bool {
    item.kind == "movie" || (item.kind == "anime" && meta["type"] == "movie")
}

fn film_row<'a>(item: Title<'_>, meta: &'a Value) -> &'a Value {
    // The full-length video can be on the work or its exact child video.
    // Never use the first trailer or a similarly named video as a fallback.
    if renditions::offered(rows(meta, "streams"), CATALOG_ORIGINS) {
        return meta;
    }
    let id = work_id(item);
    rows(meta, "videos")
        .iter()
        .take(128)
        .find(|row| {
            catalog::field(&row["id"]) == Some(id.as_str())
                && row["episode"].is_null()
                && row["season"].is_null()
                && !row["type"].as_str().is_some_and(|ty| {
                    ty.eq_ignore_ascii_case("trailer") || ty.eq_ignore_ascii_case("preview")
                })
                && renditions::offered(rows(row, "streams"), CATALOG_ORIGINS)
        })
        .unwrap_or(meta)
}

fn servers() -> Vec<(u8, String)> {
    (1..=2)
        .filter_map(|slot| {
            let name = settings::get(&format!("playback.service.{slot}"))?;
            (!name.is_empty() && name.len() <= 253).then_some((slot, name))
        })
        .collect()
}

fn tracks(
    providers: &builtin::Providers<'_>,
    services: &[(u8, String)],
    kind: &str,
    id: &str,
    imdb: Option<String>,
    row: &Value,
) -> Result<Vec<Track>, Failure> {
    let mut target = format!("{kind}.{}", id.replace(':', "."));
    let mut tracks = Vec::new();
    if renditions::offered(rows(row, "streams"), CATALOG_ORIGINS) {
        tracks.push(Track::playback_server(
            "direct",
            "video",
            "Direct",
            &format!("direct.{target}"),
        )?);
    }
    providers.add(&mut tracks, kind, id, imdb.as_deref(), row)?;
    if let Some(mapped) = imdb {
        target.push_str(".alt.");
        target.push_str(&mapped.replace(':', "."));
    }
    for (slot, name) in services {
        tracks.push(Track::playback_server(
            &format!("service-{slot}"),
            "video",
            name,
            &format!("svc.{slot}.{target}"),
        )?);
    }
    for track in &mut tracks {
        // The resolver must opt into seeking as well. No casting or file
        // downloads are implied by a playback service.
        track.seekable = true;
    }
    Ok(tracks)
}

pub fn index(request: &Request, online: bool) -> Result<Page, Failure> {
    if !online && request.cursor.is_some()
        || request.part_key.is_some()
        || request.asset_key.is_some()
    {
        return Err(Failure::Unsupported);
    }
    let key = &request.work_key;
    let item = Title::parse(key)?;
    let stable = format!("CineStream {key}");
    if !online {
        return Ok(Work::playback_catalog(key.clone(), item.kind, stable).into());
    }
    if !PLAYBACK_LINKS.supported() {
        return Err(Failure::Unavailable);
    }
    let services = SERVICES.supported();
    let providers =
        services && PROVIDERS.supported() && (item.kind != "anime" || UTILITIES.supported());
    let cursor = request.cursor.as_deref();
    let mut page = if item.kind == "anime" && services {
        let text = item.fetch(&anime_index::fields())?;
        anime_index::page(item, &text, &servers(), providers, cursor)?
    } else {
        let meta = item.load(catalog::INDEX_FIELDS)?;
        index_page(item, &meta, &servers(), services, providers, cursor)?
    };
    if providers && crate::CONTEXT.supported() {
        builtin::request_context(&mut page.work);
    }
    Ok(page)
}

// Keep the continuation tied to a real episode, even if a season spans pages.
fn offset(
    cursor: Option<&str>,
    len: usize,
    matches: impl FnOnce(usize, &str) -> bool,
) -> Result<usize, Failure> {
    let Some(cursor) = cursor else {
        return Ok(0);
    };
    let (n, key) = cursor.split_once('.').ok_or(Failure::Stale)?;
    let n = n.parse::<usize>().map_err(|_| Failure::Stale)?;
    if n == 0 || n >= len || !matches(n - 1, key) {
        return Err(Failure::Stale);
    }
    Ok(n)
}

fn window(mut page: Page, cursor: Option<&str>) -> Result<Page, Failure> {
    let parts = &mut page.work.parts;
    let offset = offset(cursor, parts.len(), |at, key| parts[at].key == key)?;
    let mut groups = BTreeSet::new();
    let mut end = offset;
    for part in parts.iter().skip(offset).take(PAGE_PARTS) {
        if let Some(key) = &part.collection_key {
            if groups.len() == PAGE_SEASONS && !groups.contains(key) {
                break;
            }
            groups.insert(key.clone());
        }
        end += 1;
    }
    if end < parts.len() {
        page.next_cursor = Some(format!("{end}.{}", parts[end - 1].key));
        parts.truncate(end);
    }
    parts.drain(..offset);
    page.work
        .collections
        .retain(|group| groups.contains(&group.key));
    Ok(page)
}

fn segments(edition: &Edition<'_>, tracks: Vec<Track>) -> Vec<Segment> {
    if tracks.is_empty() {
        Vec::new()
    } else {
        vec![edition.segment("main", tracks)]
    }
}

fn index_page(
    item: Title<'_>,
    meta: &Value,
    services: &[(u8, String)],
    allow_listings: bool,
    allow_providers: bool,
    cursor: Option<&str>,
) -> Result<Page, Failure> {
    // Films and compact titles fit in one host response even if every
    // episode is in a different season. Preserve the original projection.
    if is_film(item, meta) || rows(meta, "videos").len() <= PAGE_SEASONS {
        return window(
            build_index(item, meta, services, allow_listings, allow_providers)?,
            cursor,
        );
    }
    project(
        item,
        meta,
        services,
        allow_listings,
        allow_providers,
        cursor,
        true,
    )
}

fn build_index(
    item: Title<'_>,
    meta: &Value,
    services: &[(u8, String)],
    allow_listings: bool,
    allow_providers: bool,
) -> Result<Page, Failure> {
    // Even a direct request for a compact batch must not materialize a
    // whole long-running series. Larger inputs use the first bounded page.
    let paged = rows(meta, "videos").len() > COMPACT_BATCH;
    project(
        item,
        meta,
        services,
        allow_listings,
        allow_providers,
        None,
        paged,
    )
}

fn project(
    item: Title<'_>,
    meta: &Value,
    services: &[(u8, String)],
    allow_listings: bool,
    allow_providers: bool,
    cursor: Option<&str>,
    paged: bool,
) -> Result<Page, Failure> {
    let edition = edition(item.kind)?;
    let providers = builtin::Providers::new(allow_providers, item, meta);
    let mut parts = Vec::new();
    let mut seasons = BTreeMap::new();
    let mut next_cursor = None;
    if is_film(item, meta) {
        let mapped = (item.kind == "anime")
            .then(|| anime_mapping(meta, None))
            .flatten();
        let tracks = tracks(
            &providers,
            services,
            item.kind,
            &work_id(item),
            mapped,
            film_row(item, meta),
        )?;
        if allow_listings || !tracks.is_empty() {
            let title = catalog::title(meta).ok_or(Failure::InvalidResponse)?;
            parts.push(edition.part("film", title, segments(&edition, tracks)));
        }
    } else {
        let videos = rows(meta, "videos");
        if videos.len() > MAX_ROWS {
            return Err(Failure::InvalidResponse);
        }
        // Sort borrowed rows, not whole Parts or resolver tracks. The IMDb
        // identity includes the season. Kitsu numbers are absolute, so an
        // alternate season for the same episode cannot introduce a new key.
        let mut ordered = Vec::with_capacity(videos.len());
        let mut identities = BTreeSet::new();
        for ep in videos {
            let Some((s, n)) = coordinates(item, ep) else {
                continue;
            };
            if !allow_listings
                && services.is_empty()
                && !allow_providers
                && !renditions::offered(rows(ep, "streams"), CATALOG_ORIGINS)
            {
                continue;
            }
            if item.kind != "anime" || identities.insert(n) {
                ordered.push((s, n, ep));
            }
        }
        ordered.sort_by_key(|&(s, n, _)| (s, n));
        ordered.dedup_by_key(|row| (row.0, row.1));
        let start = offset(cursor, ordered.len(), |at, key| {
            let (s, n, _) = ordered[at];
            key == format!("s{s}-e{n}")
        })?;
        let total = ordered.len();
        let mut count = 0;
        for (s, n, ep) in ordered.into_iter().skip(start) {
            if paged
                && (parts.len() == PAGE_PARTS
                    || seasons.len() == PAGE_SEASONS && !seasons.contains_key(&s))
            {
                break;
            }
            let id = episode_id(item, s, n);
            let mapped = (item.kind == "anime")
                .then(|| anime_mapping(meta, Some(ep)))
                .flatten();
            let tracks = tracks(&providers, services, item.kind, &id, mapped, ep)?;
            if !allow_listings && tracks.is_empty() {
                continue;
            }
            // End the page before this episode. Never cut some of its
            // choices simply because earlier episodes had more servers.
            if paged && count + tracks.len() > MAX_CHOICES {
                break;
            }
            count += tracks.len();
            let group = seasons
                .entry(s)
                .or_insert_with(|| season(&format!("season-{s}"), &format!("Season {s}"), Some(s)));
            let title = catalog::field(&ep["title"])
                .or_else(|| catalog::field(&ep["name"]))
                .map(str::to_owned)
                .unwrap_or_else(|| format!("Episode {n}"));
            let part = edition.part_in(
                group,
                &format!("s{s}-e{n}"),
                &title,
                Some(&n.to_string()),
                segments(&edition, tracks),
            );
            parts.push(part);
        }
        let end = start + parts.len();
        if end < total {
            let last = parts.last().ok_or(Failure::Unavailable)?;
            next_cursor = Some(format!("{end}.{}", last.key));
        }
        // Retain the compact unpaged budget for older callers. Paged
        // catalogs above always continue before this limit.
        if count > MAX_CHOICES {
            for part in parts.iter_mut().rev() {
                let Some(main) = part.segments.first_mut() else {
                    continue;
                };
                while count > MAX_CHOICES && main.tracks.len() > 1 {
                    let Some(i) = main.tracks.iter().rposition(|t| {
                        t.deferred_key
                            .as_deref()
                            .is_some_and(|key| key.starts_with("links.v1.builtin."))
                    }) else {
                        break;
                    };
                    main.tracks.remove(i);
                    count -= 1;
                }
                if count <= MAX_CHOICES {
                    break;
                }
            }
            if count > MAX_CHOICES {
                return Err(Failure::InvalidResponse);
            }
        }
    }
    if parts.is_empty() {
        return Err(Failure::Unavailable);
    }
    let key = item.path();
    let mut work = edition.work(&key, &format!("CineStream {key}"), parts);
    work.collections = seasons.into_values().collect();
    providers.describe(&mut work);
    Ok(Page { work, next_cursor })
}

fn inline<'a>(item: Title<'_>, id: &str, meta: &'a Value) -> Result<&'a Value, Failure> {
    if is_film(item, meta) && work_id(item) == id {
        return Ok(film_row(item, meta));
    }
    rows(meta, "videos")
        .iter()
        .take(MAX_ROWS)
        .find(|row| {
            coordinates(item, row).is_some_and(|(s, n)| episode_id(item, s, n) == id)
                && renditions::offered(rows(row, "streams"), CATALOG_ORIGINS)
        })
        .ok_or(Failure::Stale)
}

pub fn resolve(request: &Request, handle: &str) -> Result<Page, Failure> {
    enum Route<'a> {
        Direct,
        Addon,
        Provider(&'a str),
    }
    let (route, target) = match handle.split_once('.') {
        Some(("direct", target)) => (Route::Direct, target),
        Some(("builtin", tail)) => {
            let (name, target) = tail.split_once('.').ok_or(Failure::InvalidResponse)?;
            (Route::Provider(name), target)
        }
        Some(("svc", tail)) => match tail.split_once('.') {
            Some(("1" | "2", target)) => (Route::Addon, target),
            _ => return Err(Failure::Permission),
        },
        _ => return Err(Failure::Unsupported),
    };
    let (kind, raw) = target.split_once('.').ok_or(Failure::InvalidResponse)?;
    let (raw, imdb_id) = match raw.split_once(".alt.") {
        Some((native, mapped)) if matches!(route, Route::Addon) && kind == "anime" => {
            (native, Some(mapped.replace('.', ":")))
        }
        Some(_) => return Err(Failure::InvalidResponse),
        None => (raw, None),
    };
    let id = raw.replace('.', ":");
    let edition = edition(kind)?;
    load_links(request, edition, "CineStream", |_, cursor, links| {
        if cursor.is_some() {
            return Err(Failure::Stale);
        }
        if let Route::Provider(name) = route {
            builtin::resolve(name, kind, &id, links)?;
        } else if matches!(route, Route::Addon) {
            // These are ephemeral host inputs for this one approved choice.
            // No catalog or other service can supply this manifest.
            let manifest = settings::get("playback.manifest").ok_or(Failure::Permission)?;
            let raw = settings::get("playback.origins").ok_or(Failure::Permission)?;
            let origins: Vec<String> =
                serde_json::from_str(&raw).map_err(|_| Failure::Permission)?;
            let allowed: Vec<_> = origins.iter().map(String::as_str).collect();
            addon::resolve(&manifest, &id, kind, imdb_id.as_deref(), &allowed, links).map_err(
                |error| match error {
                    // A service without this title type is a catalog miss,
                    // not a missing playback operation on the installation.
                    Failure::Unsupported => Failure::Unavailable,
                    other => other,
                },
            )?;
        } else {
            // Reload the exact row for a fresh signed URL. Do not retain
            // transport URLs in a work, part, choice or resume key.
            let mut fields = id.split(':');
            let root = fields.next().ok_or(Failure::InvalidResponse)?;
            let path = match (kind, root) {
                ("anime", "kitsu") => {
                    let key = fields.next().ok_or(Failure::InvalidResponse)?;
                    format!("anime/{key}/")
                }
                ("movie" | "series", _) => format!("meta/{kind}/{root}.json"),
                _ => return Err(Failure::InvalidResponse),
            };
            let item = Title::parse(&path)?;
            let meta = item.load(catalog::DIRECT_FIELDS)?;
            let row = inline(item, &id, &meta)?;
            renditions::collect(
                rows(row, "streams"),
                rows(row, "subtitles"),
                CATALOG_ORIGINS,
                links,
            )?;
        }
        Ok(None)
    })
}

#[cfg(test)]
#[path = "route_tests.rs"]
mod tests;

#[cfg(test)]
mod paging {
    use super::*;
    use serde_json::json;

    #[test]
    fn projected_anime_catalog_keeps_exact_mapping_and_late_episode_titles() {
        let item = Title::parse("anime/990012/").unwrap();
        let mut videos: Vec<_> = (1..=1421)
            .rev()
            .map(|n| {
                json!({
                    "id":format!("kitsu:990012:{n}"), "number":n,
                    "title":format!("Episode title {n}"), "overview":"unused"
                })
            })
            .collect();
        videos[0]["imdb_id"] = json!("tt888");
        videos[0]["imdbSeason"] = json!(32);
        videos[0]["imdbEpisode"] = json!(11);
        videos.push(json!({"id":"kitsu:990013:1422","number":1422}));
        for row in &mut videos {
            row.as_object_mut().unwrap().retain(|key, _| {
                catalog::INDEX_FIELDS
                    .iter()
                    .any(|path| path.strip_prefix("meta.videos.") == Some(key.as_str()))
            });
        }
        let meta = json!({"id":"kitsu:990012", "type":"series", "name":"Show", "videos":videos});
        let services = [(1, "server.test".to_owned())];
        let page = index_page(item, &meta, &services, true, false, Some("1280.s1-e1280")).unwrap();
        assert_eq!(page.work.parts.len(), 141);
        assert!(page.next_cursor.is_none());
        let late = page.work.parts.last().unwrap();
        assert_eq!(late.key, "s1-e1421");
        assert_eq!(late.title, "Episode title 1421");
        assert_eq!(
            late.segments[0].tracks[0].deferred_key.as_deref(),
            Some("links.v1.svc.1.anime.kitsu.990012.1421.alt.tt888.32.11")
        );
    }

    #[test]
    fn long_series_preserves_sparse_late_seasons_and_exact_server_keys() {
        let item = Title::parse("meta/series/tt421.json").unwrap();
        let mut videos: Vec<_> = (1..=1421)
            .rev()
            .map(|n| json!({"season":1,"episode":n}))
            .collect();
        videos.extend([
            json!({"season":1,"episode":257}),
            json!({"season":12,"episode":19,"id":"tt421:12:19"}),
            json!({"season":12,"episode":20,"id":"tt999:12:20"}),
        ]);
        let meta = json!({"videos":videos});
        let mut cursor = None;
        let mut keys = Vec::new();
        loop {
            let page = index_page(item, &meta, &[], true, true, cursor.as_deref()).unwrap();
            assert!((1..=256).contains(&page.work.parts.len()));
            for part in page.work.parts {
                let tracks = &part.segments[0].tracks;
                assert_eq!(tracks.len(), 2);
                if part.key == "s12-e19" {
                    assert_eq!(
                        tracks[0].deferred_key.as_deref(),
                        Some("links.v1.builtin.vaplayer.series.tt421.12.19")
                    );
                }
                keys.push(part.key);
            }
            cursor = page.next_cursor;
            if cursor.is_none() {
                break;
            }
            assert!(keys.len() < 1422);
        }
        let mut expected: Vec<_> = (1..=1421).map(|i| format!("s1-e{i}")).collect();
        expected.push("s12-e19".to_owned());
        assert_eq!(keys, expected);
        assert!(matches!(
            index_page(item, &meta, &[], true, true, Some("256.s1-e255")),
            Err(Failure::Stale)
        ));
    }

    #[test]
    fn maximum_rows_can_reach_the_last_sparse_season_but_cannot_overflow() {
        let item = Title::parse("meta/series/tt4096.json").unwrap();
        let mut meta = json!({
            "videos": (1..=MAX_ROWS)
                .map(|s| json!({"season":s,"episode":17}))
                .collect::<Vec<_>>()
        });
        let first = index_page(item, &meta, &[], true, false, None).unwrap();
        assert_eq!(first.work.collections.len(), PAGE_SEASONS);
        assert_eq!(first.next_cursor.as_deref(), Some("128.s128-e17"));
        let last = index_page(item, &meta, &[], true, false, Some("3968.s3968-e17")).unwrap();
        assert_eq!(last.work.parts.len(), PAGE_SEASONS);
        assert_eq!(last.work.parts.last().unwrap().key, "s4096-e17");
        assert!(last.next_cursor.is_none());
        meta["videos"].as_array_mut().unwrap().push(Value::Null);
        assert!(matches!(
            index_page(item, &meta, &[], true, false, None),
            Err(Failure::InvalidResponse)
        ));
    }

    #[test]
    fn choice_bound_moves_the_whole_episode_including_its_mapped_services() {
        let item = Title::parse("anime/25/").unwrap();
        let services = [(1, "one.test".into()), (2, "two.test".into())];
        let meta = json!({
            "name":"Show", "imdb_id":"tt701",
            "videos": (1..=300).map(|n| json!({
                "episode":n, "imdbSeason":2, "imdbEpisode":n
            })).collect::<Vec<_>>()
        });
        let first = index_page(item, &meta, &services, true, true, None).unwrap();
        let per_episode = first.work.parts[0].segments[0].tracks.len();
        assert_eq!(per_episode, 5);
        assert_eq!(first.work.parts.len(), MAX_CHOICES / per_episode);
        let next = index_page(
            item,
            &meta,
            &services,
            true,
            true,
            first.next_cursor.as_deref(),
        )
        .unwrap();
        let first_on_next = &next.work.parts[0];
        assert_eq!(first_on_next.key, "s1-e205");
        assert_eq!(first_on_next.segments[0].tracks.len(), per_episode);
        assert!(
            first_on_next.segments[0]
                .tracks
                .iter()
                .any(|track| track.deferred_key.as_deref()
                    == Some("links.v1.svc.2.anime.kitsu.25.205.alt.tt701.2.205"))
        );
        assert_eq!(first.work.parts.len() + next.work.parts.len(), 300);
        assert!(next.next_cursor.is_none());
    }
}
