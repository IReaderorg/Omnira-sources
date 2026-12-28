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

const CATALOG_ORIGINS: &[&str] = &[catalog::META, catalog::HOME, catalog::ANIME, catalog::KITSU];
const MAX_EPISODES: usize = 512;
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
fn episode(item: Title<'_>, row: &Value) -> Option<(u32, u32, String)> {
    let season = match &row["season"] {
        Value::Null if item.kind == "anime" => 1,
        value => number(value)?,
    };
    let n = number(
        row.get("episode")
            .filter(|v| !v.is_null())
            .unwrap_or(&row["number"]),
    )?;
    let parent = work_id(item);
    let id = if item.kind == "anime" {
        format!("{parent}:{n}")
    } else {
        format!("{parent}:{season}:{n}")
    };
    // A provider can give a video its own opaque ID as well. If the ID
    // uses this protocol's namespace it must agree with the parent and
    // coordinates. Never substitute an ordinal or match by translated name.
    if let Some(raw) = catalog::field(&row["id"]) {
        let raw = raw.replace("%3A", ":").replace("%3a", ":");
        if (raw.starts_with("kitsu:") || raw.starts_with("tt") && raw.contains(':')) && raw != id {
            return None;
        }
    }
    if item.kind == "anime" && season > 1 && row.get("id").is_none_or(Value::is_null) {
        return None;
    }
    Some((season, n, id))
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
    providers.add(&mut tracks, kind, id, imdb.as_deref())?;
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
    let meta = item.load()?;
    let services = SERVICES.supported();
    let providers =
        services && PROVIDERS.supported() && (item.kind != "anime" || UTILITIES.supported());
    let mut page = build_index(item, &meta, &servers(), services, providers)?;
    if providers && crate::CONTEXT.supported() {
        builtin::request_context(&mut page.work);
    }
    window(page, request.cursor.as_deref())
}

// A host page admits at most 256 parts and 128 collections. Keep the
// continuation tied to a real episode, even when a season spans pages.
fn window(mut page: Page, cursor: Option<&str>) -> Result<Page, Failure> {
    let parts = &mut page.work.parts;
    let offset = match cursor {
        None => 0,
        Some(cursor) => {
            let (n, key) = cursor.split_once('.').ok_or(Failure::Stale)?;
            let n = n.parse::<usize>().map_err(|_| Failure::Stale)?;
            if n == 0 || n >= parts.len() || parts[n - 1].key != key {
                return Err(Failure::Stale);
            }
            n
        }
    };
    let mut groups = BTreeSet::new();
    let mut end = offset;
    for part in parts.iter().skip(offset).take(256) {
        if let Some(key) = &part.collection_key {
            if groups.len() == 128 && !groups.contains(key) {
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

fn build_index(
    item: Title<'_>,
    meta: &Value,
    services: &[(u8, String)],
    allow_listings: bool,
    allow_providers: bool,
) -> Result<Page, Failure> {
    let edition = edition(item.kind)?;
    let providers = builtin::Providers::new(allow_providers, item, meta);
    let mut parts = Vec::new();
    let mut seasons = BTreeMap::new();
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
        if videos.len() > 4096 {
            return Err(Failure::InvalidResponse);
        }
        let mut ordered = BTreeMap::new();
        let mut identities = BTreeSet::new();
        let mut count = 0;
        for ep in videos {
            let Some((s, n, id)) = episode(item, ep) else {
                continue;
            };
            if ordered.contains_key(&(s, n)) || identities.contains(&id) {
                continue;
            }
            let mapped = (item.kind == "anime")
                .then(|| anime_mapping(meta, Some(ep)))
                .flatten();
            let tracks = tracks(&providers, services, item.kind, &id, mapped, ep)?;
            if !allow_listings && tracks.is_empty() {
                continue;
            }
            count += tracks.len();
            if ordered.len() >= MAX_EPISODES {
                return Err(Failure::InvalidResponse);
            }
            identities.insert(id);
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
            ordered.insert((s, n), part);
        }
        // Adding optional servers must not make a previously playable long
        // series exceed the reader's total choice limit. Preserve explicit
        // services, direct tracks and at least one choice per playable row.
        if count > MAX_CHOICES {
            for part in ordered.values_mut().rev() {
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
        parts.extend(ordered.into_values());
    }
    if parts.is_empty() {
        return Err(Failure::Unavailable);
    }
    let key = item.path();
    let mut work = edition.work(&key, &format!("CineStream {key}"), parts);
    work.collections = seasons.into_values().collect();
    providers.describe(&mut work);
    Ok(work.into())
}

fn inline<'a>(item: Title<'_>, id: &str, meta: &'a Value) -> Result<&'a Value, Failure> {
    if is_film(item, meta) && work_id(item) == id {
        return Ok(film_row(item, meta));
    }
    rows(meta, "videos")
        .iter()
        .take(4096)
        .find(|row| {
            episode(item, row).is_some_and(|(_, _, key)| key == id)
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
            let meta = item.load()?;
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
