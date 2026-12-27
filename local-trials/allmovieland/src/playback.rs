// SPDX-License-Identifier: GPL-3.0-or-later
//! v16 uses an array of choices for a movie and nested folders for a series.
//! Playback references here must already be authorized synthetic HLS files.
use super::*;
use nextreader_source_sdk::{
    content::Track,
    templates::media::{self, Edition},
};
use serde::Deserialize;
use std::collections::HashSet;

#[derive(Deserialize)]
struct Season {
    id: String,
    folder: Vec<Episode>,
}
#[derive(Deserialize)]
struct Episode {
    episode: String,
    title: Option<String>,
    folder: Vec<Choice>,
}
#[derive(Deserialize)]
struct Choice {
    id: String,
    title: Option<String>,
    file: String,
}

pub(super) fn title(key: &str) -> String {
    key.rsplit('/')
        .next()
        .unwrap_or_default()
        .trim_end_matches(".html")
        .replace('-', " ")
}

fn number(value: &str) -> Result<u32, Failure> {
    value
        .parse::<u32>()
        .ok()
        .filter(|n| n.to_string() == value)
        .ok_or(Failure::InvalidResponse)
}

fn choices(rows: Vec<Choice>, selected: Option<&str>) -> Result<Vec<Track>, Failure> {
    if !(1..=64).contains(&rows.len()) {
        return Err(Failure::InvalidResponse);
    }
    let mut seen = HashSet::new();
    let mut tracks = Vec::new();
    for row in rows {
        let key = row.id;
        if key.is_empty()
            || key.len() > 80
            || key == "main"
            || !key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
            || !seen.insert(key.clone())
        {
            return Err(Failure::InvalidResponse);
        }
        let path = relative(&row.file).map_err(|_| Failure::Permission)?;
        if !path.starts_with("media/") || !path.ends_with(".m3u8") {
            return Err(Failure::Permission);
        }
        let label = row
            .title
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .unwrap_or("Original");
        let mut track = if selected == Some(key.as_str()) {
            Track::file(&key, "video", label, format!("{BASE}/{path}"))
        } else {
            Track::deferred(&key, "video", label, key.clone())
        };
        track.format = Some("hls".into());
        track.adaptive = true;
        tracks.push(track);
    }
    if selected.is_some_and(|id| !seen.contains(id)) {
        return Err(Failure::Removed);
    }
    Ok(tracks)
}

pub(super) fn selection(request: &Request, data: &str) -> Result<Page, Failure> {
    let key = &request.work_key;
    let desired = request.part_key.as_deref();
    let selected = request.asset_key.as_deref();
    if kind(key)? == "movie" {
        if desired.is_some_and(|part| part != "movie") {
            return Err(Failure::Removed);
        }
        let edition = Edition::movie();
        let rows = serde_json::from_str(data).map_err(|_| Failure::InvalidResponse)?;
        let video = edition.segment("main", choices(rows, selected)?);
        let part = edition.part("movie", &title(key), vec![video]);
        return Ok(edition.work(key, &title(key), vec![part]).into());
    }
    let seasons: Vec<Season> = serde_json::from_str(data).map_err(|_| Failure::InvalidResponse)?;
    if seasons.is_empty() || seasons.len() > 128 {
        return Err(Failure::InvalidResponse);
    }
    let edition = Edition::series();
    let mut work = edition.work(key, &title(key), Vec::new());
    let mut unique = HashSet::new();
    for season in seasons {
        let n = number(&season.id)?;
        let collection = media::season(&format!("s{n}"), &format!("Season {n}"), Some(n));
        if !unique.insert(collection.key.clone()) || season.folder.is_empty() {
            return Err(Failure::InvalidResponse);
        }
        let mut used = false;
        for episode in season.folder {
            let part = format!("s{n}-e{}", number(&episode.episode)?);
            if !unique.insert(part.clone()) {
                return Err(Failure::InvalidResponse);
            }
            if desired.is_some_and(|key| key != part) {
                continue;
            }
            let video = edition.segment("main", choices(episode.folder, selected)?);
            let title = episode
                .title
                .filter(|value| !value.trim().is_empty())
                .unwrap_or_else(|| format!("Episode {}", episode.episode));
            work.parts.push(edition.part_in(
                &collection,
                &part,
                &title,
                Some(&episode.episode),
                vec![video],
            ));
            used = true;
        }
        if used {
            work.collections.push(collection);
        }
    }
    if work.parts.is_empty() {
        return Err(Failure::Removed);
    }
    if work.parts.len() > 256 {
        return Err(Failure::InvalidResponse);
    }
    Ok(work.into())
}
