// SPDX-License-Identifier: GPL-3.0-only
// NginxProvider's NFO sibling matching adapted for the ABI 1 playback index.
use super::*;
use std::collections::BTreeMap;

fn number(value: &str) -> Option<u32> {
    if value.is_empty() || value.len() > 5 || !value.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    value.parse().ok().filter(|&n| n > 0)
}

pub(super) fn season_number(name: &str) -> Option<u32> {
    number(name.strip_prefix("Season%20")?)
}

fn episode(stem: &str, season: u32) -> Option<u32> {
    // Reading an NFO for every episode would exceed the host's request cap.
    let name = decode(stem)?;
    let mut number_found = None;
    for word in name.split(|c: char| !c.is_ascii_alphanumeric()) {
        let Some((s, e)) = word.strip_prefix('S').and_then(|v| v.split_once('E')) else {
            continue;
        };
        if number(s) != Some(season) || number_found.is_some() {
            return None;
        }
        number_found = Some(number(e)?);
    }
    number_found
}

pub(super) fn tracks(dir: &str, stem: &str, names: &[String]) -> Result<Vec<Track>, Failure> {
    let mut video = Vec::new();
    let mut captions = Vec::new();
    for name in names {
        let Some(suffix) = name.strip_prefix(stem).and_then(|s| s.strip_prefix('.')) else {
            continue;
        };
        let (tag, ext) = suffix.rsplit_once('.').unwrap_or(("", suffix));
        let path = format!("{dir}{name}");
        if matches!(ext, "mp4" | "m4v" | "webm") {
            let label = if suffix == ext {
                "Original"
            } else if tag.strip_suffix('p').and_then(number).is_some() {
                tag
            } else {
                continue;
            };
            let mut track = Track::file(name, "video", label, path);
            track.format = Some(ext.into());
            track.seekable = true;
            video.push(track);
        } else if matches!(ext, "vtt" | "srt") {
            let language = if suffix == ext {
                "und"
            } else if tag.len() <= 32
                && tag.split('-').all(|part| {
                    (1..=8).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_alphanumeric())
                })
                && tag.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
            {
                tag
            } else {
                continue;
            };
            captions.push(media::subtitle(name, language, ext, path));
        }
        if video.len() + captions.len() > 32 {
            return Err(Failure::InvalidResponse);
        }
    }
    if video.is_empty() {
        return Err(Failure::Unavailable);
    }
    video.extend(captions);
    Ok(video)
}

pub(super) fn index(
    req: &Request,
    mut list: impl FnMut(&str) -> Result<Vec<String>, Failure>,
) -> Result<Page, Failure> {
    // Only static same-origin files appear in this user-approved index.
    // No second resolver, authenticated session or media bytes in the guest.
    if req.part_key.is_some() || req.asset_key.is_some() {
        return Err(Failure::Unsupported);
    }
    let key = &req.work_key;
    let (category, title) = item(key)?;
    let offset = match req.cursor.as_deref() {
        None => 0,
        Some("2") if category == "Series/" => 2,
        Some("4") if category == "Series/" => 4,
        Some("6") if category == "Series/" => 6,
        _ => return Err(Failure::InvalidResponse),
    };
    let entries = folder(key, &mut list)?;
    let file = nfo(&entries, category)?;
    if category == "Movies/" {
        let edition = Edition::movie();
        let stem = file.strip_suffix(".nfo").ok_or(Failure::InvalidResponse)?;
        let segment = edition.segment("main", tracks(key, stem, &entries)?);
        let part = edition.part("movie", &title, vec![segment]);
        return Ok(edition.work(key, &title, vec![part]).into());
    }

    let mut seasons = BTreeMap::new();
    for name in &entries {
        let Some(n) = name.strip_suffix('/').and_then(season_number) else {
            continue;
        };
        if seasons.insert(n, name).is_some() {
            return Err(Failure::InvalidResponse);
        }
    }
    if seasons.len() > 8 {
        return Err(Failure::Unsupported);
    }
    if offset >= seasons.len() {
        return Err(Failure::Removed);
    }
    // Each page rechecks category membership and the show's own directory.
    // This leaves two anonymous directory reads per four-request operation.
    let edition = Edition::series();
    let mut work = edition.work(key, &title, Vec::new());
    let next_cursor = (offset + 2 < seasons.len()).then(|| (offset + 2).to_string());
    for (season, name) in seasons.into_iter().skip(offset).take(2) {
        let dir = format!("{key}{name}");
        let mut files = list(&dir)?;
        files.sort_unstable();
        let mut episodes = BTreeMap::new();
        for file in &files {
            let Some(stem) = file.strip_suffix(".nfo") else {
                continue;
            };
            let Some(n) = episode(stem, season) else {
                continue;
            };
            if episodes.insert(n, stem).is_some() {
                return Err(Failure::InvalidResponse);
            }
        }
        if episodes.is_empty() || work.parts.len() + episodes.len() > 256 {
            return Err(Failure::InvalidResponse);
        }
        let group = media::season(
            &format!("s{season}"),
            &format!("Season {season}"),
            Some(season),
        );
        for (n, stem) in episodes {
            let prefix = format!("{stem}.");
            let start = files.partition_point(|f| f < &prefix);
            let count = files[start..]
                .iter()
                .take_while(|f| f.starts_with(&prefix))
                .count();
            let rows = tracks(&dir, stem, &files[start..start + count])?;
            let label = decode(stem).ok_or(Failure::InvalidResponse)?;
            let segment = edition.segment("main", rows);
            work.parts.push(edition.part_in(
                &group,
                &format!("s{season}-e{n}"),
                &label,
                Some(&n.to_string()),
                vec![segment],
            ));
        }
        work.collections.push(group);
    }
    Ok(Page { work, next_cursor })
}
