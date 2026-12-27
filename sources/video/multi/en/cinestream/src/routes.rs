// SPDX-License-Identifier: GPL-3.0-or-later
//! CineStreamProvider.load and loadLinks. Bind an edition to the complete
//! catalog identity before delegating to the selected, installed service.
use crate::catalog::{self, Title};
use nextreader_source_sdk::{
    capabilities::Failure,
    content::{Page, Request, Track, Work, extractor_reference},
    templates::media::{Edition, season},
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

struct Binding {
    work: &'static str,
    // None is exclusively for a film. Keep the provider's episode ID as
    // well as both numbers. Reordered episodes must never switch media.
    episode: Option<(&'static str, u32, u32)>,
    edition: &'static str,
    language: &'static str,
    server: &'static str,
    extractor: &'static str,
    handle: &'static str,
}

// No operator-issued media mapping accompanies CSX. This is deliberately
// empty. Never populate from a title match, a public catalog or a mirror.
const APPROVED: &[Binding] = &[];

pub fn has_work(key: &str) -> bool {
    APPROVED.iter().any(|entry| entry.work == key)
}

pub fn has_kind(kind: &str) -> bool {
    APPROVED
        .iter()
        .any(|entry| Title::parse(entry.work).is_ok_and(|work| work.kind == kind))
}

fn tracks(key: &str, episode: Option<(&str, u32, u32)>) -> Result<Vec<Track>, Failure> {
    let mut tracks = Vec::new();
    let mut seen = BTreeSet::new();
    for route in APPROVED
        .iter()
        .filter(|r| r.work == key && r.episode == episode)
    {
        let reference = extractor_reference(route.extractor, route.handle)
            .map_err(|_| Failure::InvalidResponse)?;
        let id = format!("{}-{}-{}", route.extractor, route.edition, route.language);
        if !seen.insert(id.clone()) || id.len() > 256 {
            return Err(Failure::InvalidResponse);
        }
        let mut track = Track::deferred(&id, "video", route.edition, reference);
        track.language = Some(route.language.into());
        track.server = Some(route.server.into());
        track.edition = Some(route.edition.into());
        track.seekable = true;
        tracks.push(track);
    }
    Ok(tracks)
}

fn number(raw: &Value) -> Result<u32, Failure> {
    raw.as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .ok_or(Failure::InvalidResponse)
}

pub fn index(request: &Request, online: bool) -> Result<Page, Failure> {
    if request.cursor.is_some() || request.part_key.is_some() || request.asset_key.is_some() {
        return Err(Failure::Unsupported);
    }
    let key = &request.work_key;
    let item = Title::parse(key)?;
    if !has_work(key) {
        return Err(Failure::Permission);
    }
    // The advertised descriptor and the selected index must match exactly,
    // even if the localized name changed between browse and selection.
    let stable = format!("CineStream {key}");
    if !online {
        return Ok(Work::playback_catalog(key.clone(), item.kind, stable).into());
    }
    let meta = item.load()?;
    let edition = match item.kind {
        "movie" => Edition::movie(),
        "anime" => Edition::anime(),
        "series" => Edition::series(),
        _ => return Err(Failure::Unsupported),
    };
    let mut parts = Vec::new();
    let mut seasons = BTreeMap::new();
    if item.kind == "movie" {
        let servers = tracks(key, None)?;
        if !servers.is_empty() {
            let title = catalog::title(&meta).ok_or(Failure::InvalidResponse)?;
            parts.push(edition.part("film", title, vec![edition.segment("main", servers)]));
        }
    } else {
        let videos = meta["videos"].as_array().ok_or(Failure::Unavailable)?;
        if videos.len() > 4096 {
            return Err(Failure::InvalidResponse);
        }
        let mut ordered = BTreeMap::new();
        let mut identities = BTreeSet::new();
        for ep in videos {
            let s = number(&ep["season"])?;
            if s == 0 {
                continue;
            }
            let n = number(&ep["episode"])?;
            let Some(id) = catalog::field(&ep["id"]) else {
                continue;
            };
            let servers = tracks(key, Some((id, s, n)))?;
            if servers.is_empty() {
                continue;
            }
            if !identities.insert(id) || ordered.len() >= 512 {
                return Err(Failure::InvalidResponse);
            }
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
                vec![edition.segment("main", servers)],
            );
            if ordered.insert((s, n), part).is_some() {
                return Err(Failure::InvalidResponse);
            }
        }
        parts.extend(ordered.into_values());
    }
    if parts.is_empty() {
        return Err(Failure::Removed);
    }
    let mut work = edition.work(key, &stable, parts);
    work.collections = seasons.into_values().collect();
    Ok(work.into())
}
