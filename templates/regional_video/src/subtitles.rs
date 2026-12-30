// SPDX-License-Identifier: Apache-2.0
//! Optional Stremio subtitle resources. The host supplies a reviewed slot and
//! scopes both anonymous requests to that manifest and the exact selection.
use crate::{Failure, Page, Request, get, media};
use omnira_source_sdk::{
    content::{Track, Work, subtitles},
    host::settings,
};
use serde_json::Value;
use std::collections::BTreeSet;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Ids {
    None,
    Imdb,
    Kitsu,
}

fn slots() -> Vec<u8> {
    if !subtitles::FEATURE.supported() {
        return Vec::new();
    }
    (1..=2)
        .filter(|slot| {
            settings::get(&format!("playback.service.{slot}"))
                .is_some_and(|domain| (1..=253).contains(&domain.len()))
        })
        .collect()
}

fn number(raw: &str) -> bool {
    (1..=6).contains(&raw.len()) && !raw.starts_with('0') && raw.bytes().all(|b| b.is_ascii_digit())
}

fn title(id: &str) -> bool {
    id.strip_prefix("tt").is_some_and(|s| {
        (1..=12).contains(&s.len())
            && s.bytes().all(|b| b.is_ascii_digit())
            && s.bytes().any(|b| b != b'0')
    })
}

/// Use the validated catalog work and season group, not the video server's
/// handle (which may use an entirely different ID). Skip specials and
/// ambiguous groups without affecting any video choices.
pub fn imdb(work: &mut Work, id: &str) -> Result<(), Failure> {
    advertise_imdb(work, id, &slots(), None)
}

/// A mixed catalog can narrow a verified title to the playable entries
/// it matched against separate metadata. The display title is never an ID.
pub fn imdb_parts(work: &mut Work, id: &str, keys: &BTreeSet<String>) -> Result<(), Failure> {
    advertise_imdb(work, id, &slots(), Some(keys))
}

fn advertise_imdb(
    work: &mut Work,
    id: &str,
    slots: &[u8],
    keys: Option<&BTreeSet<String>>,
) -> Result<(), Failure> {
    if slots.is_empty() || !title(id) || (work.kind == "mixed" && keys.is_none()) {
        return Ok(());
    }
    for part in &mut work.parts {
        if keys.is_some_and(|keys| !keys.contains(&part.key) || part.segments.is_empty()) {
            continue;
        }
        let target = match (work.kind.as_str(), part.kind.as_str()) {
            ("movie" | "mixed", "movie") if part.collection_key.is_none() => format!("movie.{id}"),
            ("series" | "mixed", "episode") => {
                let (Some(group), Some(ep)) = (
                    &part.collection_key,
                    part.number.as_deref().filter(|n| number(n)),
                ) else {
                    continue;
                };
                let mut matches = work.collections.iter().filter(|c| &c.key == group);
                let Some(season) = matches
                    .next()
                    .filter(|c| c.kind == "season")
                    .and_then(|c| c.number)
                    .filter(|s| (1..=999_999).contains(s))
                else {
                    continue;
                };
                if matches.next().is_some() {
                    continue;
                }
                format!("series.{id}.{season}.{ep}")
            }
            _ => continue,
        };
        for &slot in slots {
            subtitles::advertise(part, slot, &target)?;
        }
    }
    Ok(())
}

pub(crate) fn kitsu(work: &mut Work, id: u32, count: u32) -> Result<(), Failure> {
    let slots = slots();
    if slots.is_empty() {
        return Ok(());
    }
    for part in &mut work.parts {
        let Some(n) = part.number.as_deref().filter(|n| number(n)) else {
            continue;
        };
        if part.kind != "episode" || !n.parse::<u32>().is_ok_and(|n| n <= count) {
            continue;
        }
        let target = format!("anime.kitsu.{id}.{n}");
        for &slot in &slots {
            subtitles::advertise(part, slot, &target)?;
        }
    }
    Ok(())
}

fn target(ids: Ids, handle: &str) -> Result<(&'static str, String), Failure> {
    let key = handle
        .strip_prefix("svc.1.subtitles.")
        .or_else(|| handle.strip_prefix("svc.2.subtitles."))
        .ok_or(Failure::Permission)?;
    let mut fields = key.split('.');
    let kind = fields.next();
    let first = fields.next();
    let second = fields.next();
    let third = fields.next();
    if fields.next().is_some() {
        return Err(Failure::InvalidResponse);
    }
    match (ids, kind, first, second, third) {
        (Ids::Imdb, Some("movie"), Some(id), None, None) if title(id) => Ok(("movie", id.into())),
        (Ids::Imdb, Some("series"), Some(id), Some(s), Some(ep))
            if title(id) && number(s) && number(ep) =>
        {
            Ok(("series", format!("{id}:{s}:{ep}")))
        }
        (Ids::Kitsu, Some("anime"), Some("kitsu"), Some(id), Some(ep))
            if crate::raghav::positive(id).is_some() && number(ep) =>
        {
            Ok(("anime", format!("kitsu:{id}:{ep}")))
        }
        _ => Err(Failure::InvalidResponse),
    }
}

fn check(doc: &Value) -> Result<(), Failure> {
    if !doc.is_object() {
        return Err(Failure::InvalidResponse);
    }
    for scope in [doc, &doc["behaviorHints"]] {
        for key in ["authenticationRequired", "configurationRequired"] {
            if scope.get(key).is_some_and(|v| v != false) {
                return Err(Failure::Authentication);
            }
        }
    }
    if let Some(error) = doc.get("error").filter(|v| !v.is_null() && *v != false) {
        let code = error.get("code").unwrap_or(error);
        return Err(match (code.as_u64(), code.as_str()) {
            (Some(401), _) | (_, Some("401" | "UNAUTHORIZED")) => Failure::Authentication,
            (Some(403), _) | (_, Some("403" | "FORBIDDEN")) => Failure::Permission,
            (Some(429), _) | (_, Some("429" | "RATE_LIMITED")) => Failure::RateLimited,
            _ => Failure::Unavailable,
        });
    }
    if !media::standalone(doc) {
        return Err(Failure::Permission);
    }
    Ok(())
}

// An object resource may narrow the global types and ID prefixes. Kitsu
// may be listed as "series" only with a matching explicit Kitsu prefix.
fn offers(doc: &Value, kind: &str, id: &str) -> bool {
    let Some(resources) = doc["resources"].as_array() else {
        return false;
    };
    resources.iter().take(64).any(|entry| {
        if entry.as_str().or_else(|| entry["name"].as_str()) != Some("subtitles")
            || entry.is_object() && check(entry).is_err()
        {
            return false;
        }
        let mut typed = false;
        let mut kitsu = false;
        for scope in [doc, entry] {
            for key in ["types", "idPrefixes"] {
                let Some(list) = scope.get(key) else { continue };
                let Some(list) = list.as_array().filter(|l| (1..=128).contains(&l.len())) else {
                    return false;
                };
                let mut accepted = false;
                for item in list {
                    let Some(token) = item.as_str().filter(|s| {
                        (1..=128).contains(&s.len())
                            && !s.chars().any(|c| c.is_control() || c.is_whitespace())
                    }) else {
                        return false;
                    };
                    if key == "types" {
                        accepted |= token == kind;
                        typed = true;
                    } else if id.starts_with(token) {
                        kitsu |= token == "kitsu" || token.starts_with("kitsu:");
                        accepted = true;
                    }
                }
                if !accepted {
                    return false;
                }
            }
        }
        typed && (kind != "series" || !id.starts_with("kitsu:") || kitsu)
    })
}

// Bind both the response and its rows to this lookup. A caption record's
// own ID may identify a translation. It is not a movie or episode ID.
fn caption_scope(
    value: &Value,
    id: &str,
    mut expires_at: Option<u64>,
) -> Result<Option<u64>, Failure> {
    check(value)?;
    for scope in [value, &value["behaviorHints"]] {
        if ["videoId", "video_id"]
            .iter()
            .any(|key| !scope[*key].is_null() && scope[*key] != id)
        {
            return Err(Failure::Stale);
        }
        // An independent service has no evidence of the selected cut or server.
        if [
            "videoHash",
            "videoSize",
            "edition",
            "cut",
            "filename",
            "server",
        ]
        .iter()
        .any(|key| !scope[*key].is_null())
        {
            return Err(Failure::Unavailable);
        }
        if let (Some(a), Some(b)) = (scope.get("expiresAt"), scope.get("expires_at"))
            && a != b
        {
            return Err(Failure::InvalidResponse);
        }
        if let Some(end) = media::expiration(scope).ok_or(Failure::InvalidResponse)? {
            expires_at = Some(expires_at.map_or(end, |limit| limit.min(end)));
        }
    }
    Ok(expires_at)
}

fn caption(row: &Value, id: &str, origins: &[String], limit: Option<u64>) -> Option<Track> {
    let expires_at = caption_scope(row, id, limit).ok()?;
    let url = row["url"].as_str()?;
    if !origins.iter().any(|site| {
        url.strip_prefix(site)
            .is_some_and(|path| path.starts_with('/'))
    }) {
        return None;
    }
    let language = ["lang", "language", "lang_code"]
        .iter()
        .find_map(|key| media::player_language(row[key].as_str()?))?;
    let mut track = media::caption(url, language, row["format"].as_str())?;
    track.expires_at = expires_at;
    Some(track)
}

fn lookup(
    manifest: &str,
    origins: &[String],
    kind: &str,
    id: &str,
    mut fetch: impl FnMut(&str) -> Result<String, Failure>,
) -> Result<Vec<Track>, Failure> {
    let origin = origins.first().ok_or(Failure::Permission)?;
    let prefix = manifest
        .strip_suffix("/manifest.json")
        .ok_or(Failure::Permission)?;
    let path = prefix.strip_prefix(origin).ok_or(Failure::Permission)?;
    if !origin.starts_with("https://")
        || origins.len() > 7
        || manifest.len() > 2048
        || (!path.is_empty()
            && (!path.starts_with('/')
                || path[1..].split('/').any(|segment| {
                    segment.is_empty()
                        || !segment
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
                })))
    {
        return Err(Failure::Permission);
    }
    let mut read =
        |url: &str| serde_json::from_str(&fetch(url)?).map_err(|_| Failure::InvalidResponse);
    let doc = read(manifest)?;
    check(&doc)?;
    let resource = if offers(&doc, kind, id) {
        kind
    } else if kind == "anime" && offers(&doc, "series", id) {
        "series"
    } else {
        return Err(Failure::Unavailable);
    };
    let response = read(&format!("{prefix}/subtitles/{resource}/{id}.json"))?;
    let limit = caption_scope(&response, id, None)?;
    let rows = response["subtitles"]
        .as_array()
        .ok_or(Failure::InvalidResponse)?;
    let mut seen = BTreeSet::new();
    let mut tracks = vec![];
    for row in rows.iter().take(128) {
        let Some(mut track) = caption(row, id, origins, limit) else {
            continue;
        };
        if !seen.insert(track.url.clone()) {
            continue;
        }
        track.key = format!("caption-{}", tracks.len() + 1);
        tracks.push(track);
        if tracks.len() == 64 {
            break;
        }
    }
    Ok(tracks)
}

pub fn resolve(ids: Ids, request: &Request, handle: &str) -> Result<Page, Failure> {
    if request.playback_links()? != Some(handle) {
        return Err(Failure::Permission);
    }
    if request.cursor.is_some() || !subtitles::FEATURE.supported() {
        return Err(Failure::Permission);
    }
    let (kind, id) = target(ids, handle)?;
    let manifest = settings::get("playback.manifest").ok_or(Failure::Permission)?;
    let grants = settings::get("playback.origins").ok_or(Failure::Permission)?;
    let origins: Vec<String> = serde_json::from_str(&grants).map_err(|_| Failure::Permission)?;
    let tracks = lookup(&manifest, &origins, kind, &id, get)?;
    subtitles::respond(request, tracks)
}

#[cfg(test)]
mod tests;
