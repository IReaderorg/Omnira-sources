// SPDX-License-Identifier: GPL-3.0-or-later
//! Collect rows before entering SDK Links, which keeps only the first key.
//! The host still filters expired tracks against its own clock.
use super::{
    Failure, Links, MAX_ROWS, MAX_TRACKS_PER_KIND, Origins, Track, Value, caption_label,
    dimensions, file, key, legacy_language, quality, server_name, subtitle, text,
};
use crate::factory::publication::variant;
use std::collections::BTreeMap;

struct Entry<'a> {
    track: Track,
    variant: u64,
    sources: Vec<&'a Value>,
}

fn language(row: &Value) -> Option<&str> {
    let lang = legacy_language(row)?;
    if lang.split(['-', '_']).next()?.len() <= 3 {
        return Some(lang);
    }
    // VaPlayer can send the full display name and a separate code.
    row["lang_code"]
        .as_str()
        .filter(|code| {
            code.len() <= 32
                && code.split(['-', '_']).all(|part| {
                    (1..=12).contains(&part.len())
                        && part.bytes().all(|c| c.is_ascii_alphanumeric())
                })
        })
        .or(Some(lang))
}

fn discriminator(track: &Track, row: &Value) -> u64 {
    let publisher = row["id"].as_str().filter(|id| {
        id.len() <= 96
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    });
    // Keep the established keys for service IDs and caption labels. Only
    // otherwise indistinguishable video files may need a public basename.
    let name = if track.kind == "video" && row["id"].is_null() {
        track
            .url
            .as_deref()
            .and_then(|s| s.split('?').next()?.rsplit('/').next())
            .filter(|s| {
                s.len() <= 96
                    && s.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            })
    } else {
        None
    };
    let role = if track.kind == "subtitle" {
        row["kind"]
            .as_str()
            .filter(|name| matches!(*name, "captions" | "subtitles" | "forced"))
    } else {
        None
    };
    let group = format!(
        "{}:{}",
        track.server.as_deref().unwrap_or_default(),
        role.unwrap_or_default()
    );
    variant(track, publisher.or(name), Some(&group))
}

fn stage<'a>(rows: &mut Vec<Entry<'a>>, row: &'a Value, track: Track) {
    let id = discriminator(&track, row);
    let same = rows
        .iter_mut()
        .find(|v| v.track.key == track.key && v.variant == id);
    if let Some(old) = same {
        if old.track.url == track.url {
            // A repeated URL may add subtitles. Prefer the latest explicit
            // publisher response, never manufacture an open-ended lifetime.
            if track.expires_at > old.track.expires_at {
                old.track = track;
                old.sources.clear();
            } else if track.expires_at.is_some() && track.expires_at < old.track.expires_at {
                return;
            }
            old.sources.push(row);
        } else if old.track.expires_at.is_some()
            && (track.expires_at.is_none() || track.expires_at > old.track.expires_at)
        {
            // A newly issued rendition supersedes the earlier URL for
            // this exact identity. Its sidecars must be refreshed too.
            old.track = track;
            old.sources.clear();
            old.sources.push(row);
        }
        return;
    }
    if rows.len() < MAX_TRACKS_PER_KIND {
        rows.push(Entry {
            track,
            variant: id,
            sources: vec![row],
        });
    }
}

fn stable_keys(rows: &mut [Entry<'_>]) {
    let mut primary = BTreeMap::<String, u64>::new();
    for row in rows.iter() {
        let first = primary.entry(row.track.key.clone()).or_insert(row.variant);
        *first = (*first).min(row.variant);
    }
    for row in rows {
        if primary[&row.track.key] != row.variant {
            // No URL, ordinal, key material or free-form title in the key.
            let suffix = format!(":alt-{:016x}", row.variant);
            if row.track.key.len() + suffix.len() <= 256 {
                row.track.key.push_str(&suffix);
            } else {
                use std::hash::{DefaultHasher, Hasher};
                let mut digest = DefaultHasher::new();
                digest.write(row.track.key.as_bytes());
                row.track.key = format!("{}:{:016x}{suffix}", row.track.kind, digest.finish());
            }
        }
    }
}

fn videos<'a>(streams: &'a [Value], origins: Origins<'_>) -> Vec<Entry<'a>> {
    let playable: Vec<_> = streams
        .iter()
        .take(MAX_ROWS)
        .filter_map(|row| {
            let (url, format, expires) = file(row, origins, false)?;
            let (_, path) = url.strip_prefix("https://")?.split_once('/')?;
            Some((
                row,
                url,
                format,
                expires,
                &url[..url.len() - path.len() - 1],
            ))
        })
        .collect();
    let mut rows = Vec::new();
    let Some(first) = playable.first() else {
        return rows;
    };
    let mirrors = playable.iter().any(|item| item.4 != first.4);
    for (row, url, format, expires, origin) in playable {
        let label = quality(row).unwrap_or_else(|| format.to_ascii_uppercase());
        let id = key(row, "video", format, &label, mirrors.then_some(origin));
        let mut track = Track::file(&id, "video", &label, url.to_owned());
        track.format = Some(format.into());
        track.adaptive = matches!(format, "hls" | "dash");
        track.seekable = row["seekable"].as_bool() == Some(true);
        track.expires_at = expires;
        track.language = language(row).map(str::to_owned);
        track.edition = text(&row["edition"]).map(str::to_owned);
        track.server = server_name(&row["server"]).map(str::to_owned);
        track.bitrate = row["bitrate"]
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .filter(|n| *n > 0);
        track.codec = row["codec"]
            .as_str()
            .filter(|s| !s.is_empty() && s.len() <= 64)
            .filter(|s| {
                s.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
            })
            .map(str::to_owned);
        if let Some((w, h)) = dimensions(row) {
            track.width = Some(w);
            track.height = Some(h);
        }
        stage(&mut rows, row, track);
    }
    stable_keys(&mut rows);
    rows
}

struct Parent<'a> {
    edition: Option<String>,
    server: Option<String>,
    expires_at: Option<u64>,
    sources: Vec<&'a Value>,
}

fn caption(
    row: &Value,
    origins: Origins<'_>,
    accepted: &[Parent<'_>],
    parent: Option<&Parent<'_>>,
) -> Option<Track> {
    let requested = text(&row["edition"]);
    let named = server_name(&row["server"]);
    if (!row["edition"].is_null() && requested.is_none())
        || (!row["server"].is_null() && named.is_none())
    {
        return None;
    }
    let mut compatible = accepted.iter().filter(|item| {
        parent.is_none_or(|owner| std::ptr::eq(*item, owner))
            && requested.is_none_or(|cut| item.edition.as_deref() == Some(cut))
            && named.is_none_or(|name| item.server.as_deref() == Some(name))
    });
    let first = compatible.next()?;
    // A caption without a parent cannot be shared implicitly between
    // distinct audio cuts. Never infer the cut from the caption language.
    if compatible.any(|item| item.edition != first.edition) {
        return None;
    }
    let mut track = caption_track(row, origins)?;
    track.edition = first.edition.clone();
    track.server = named
        .or_else(|| parent.and_then(|p| p.server.as_deref()))
        .map(str::to_owned);
    track.expires_at = track
        .expires_at
        .into_iter()
        .chain(parent.and_then(|p| p.expires_at))
        .min();
    Some(track)
}

fn caption_track(row: &Value, origins: Origins<'_>) -> Option<Track> {
    let (url, format, expires) = file(row, origins, true)?;
    let lang = language(row).unwrap_or("und");
    let display = row["label"].as_str().and_then(caption_label);
    let variant = display.filter(|name| !name.eq_ignore_ascii_case(lang));
    let id = key(row, "caption", format, "cc", variant);
    let mut track = subtitle(&id, lang, format, url.to_owned());
    if let Some(label) = display {
        track.label = label.to_owned();
    }
    track.expires_at = expires;
    Some(track)
}

/// Results of a separate, approved subtitle lookup for one episode. There is
/// no selected cut or server in this reply to match an explicit restriction.
pub fn standalone_captions(rows: &[Value], origins: &[&str]) -> Result<Vec<Track>, Failure> {
    let mut captions = Vec::new();
    for row in rows.iter().take(MAX_ROWS) {
        if row["edition"].is_null()
            && row["server"].is_null()
            && let Some(track) = caption_track(row, Origins::Approved(origins))
        {
            stage(&mut captions, row, track);
        }
    }
    if captions.is_empty() {
        return Err(Failure::Unavailable);
    }
    stable_keys(&mut captions);
    Ok(captions.into_iter().map(|entry| entry.track).collect())
}

pub(super) fn collect(
    streams: &[Value],
    subtitles: &[Value],
    origins: Origins<'_>,
    links: &mut Links,
) -> Result<(), Failure> {
    let mut accepted = Vec::new();
    let rows = videos(streams, origins);
    if rows.is_empty() {
        return Err(Failure::Unavailable);
    }
    for Entry { track, sources, .. } in rows {
        let parent = Parent {
            edition: track.edition.clone(),
            server: track.server.clone(),
            expires_at: track.expires_at,
            sources,
        };
        if links.add(track)? {
            accepted.push(parent);
        }
    }
    if accepted.is_empty() {
        // Another callback already published these keys. Do not erase
        // its success or attach sidecars without matching its source.
        return Ok(());
    }
    let mut captions = Vec::new();
    for row in subtitles.iter().take(MAX_ROWS) {
        if let Some(track) = caption(row, origins, &accepted, None) {
            stage(&mut captions, row, track);
        }
    }
    for parent in &accepted {
        for source in &parent.sources {
            let Some(rows) = source["subtitles"].as_array() else {
                continue;
            };
            for row in rows.iter().take(MAX_TRACKS_PER_KIND) {
                if let Some(track) = caption(row, origins, &accepted, Some(parent)) {
                    stage(&mut captions, row, track);
                }
            }
        }
    }
    stable_keys(&mut captions);
    for entry in captions {
        links.add(entry.track)?;
    }
    Ok(())
}
