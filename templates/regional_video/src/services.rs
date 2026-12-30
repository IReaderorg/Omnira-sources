// SPDX-License-Identifier: Apache-2.0
//! Opt-in Stremio stream resources. Only the chosen slot receives the
//! catalog's IMDb ID. Service and media origins are separate host grants.
use crate::{Failure, Page, Request, get, media};
use omnira_source_sdk::{
    content::Track,
    host::settings,
    templates::{media::Edition, playback::load_links},
};
use serde_json::Value;
use std::{
    collections::BTreeSet,
    hash::{DefaultHasher, Hasher},
};

/// During indexing the host discloses names, never a manifest URL.
pub fn configured() -> Vec<(u8, String)> {
    (1..=2)
        .filter_map(|slot| {
            let name = settings::get(&format!("playback.service.{slot}"))?;
            (1..=253).contains(&name.len()).then_some((slot, name))
        })
        .collect()
}

fn matches_video(row: &Value, id: &str) -> bool {
    let mut parts = id.split(':');
    let work = parts.next();
    let season = parts.next();
    let episode = parts.next();
    [
        ("videoId", Some(id)),
        ("video_id", Some(id)),
        ("imdbId", work),
        ("imdb_id", work),
        ("season", season),
        ("episode", episode),
    ]
    .iter()
    .all(|&(key, want)| {
        let value = &row[key];
        value.is_null()
            || want.is_some_and(|s| {
                value.as_str() == Some(s) || value.as_u64().is_some_and(|n| n.to_string() == s)
            })
    })
}

fn public(row: &Value, id: &str) -> bool {
    media::standalone(row)
        && matches_video(row, id)
        && row.get("available").is_none_or(|v| v == true)
        && (row["error"].is_null() || row["error"] == false)
        && [row, &row["behaviorHints"]].iter().all(|scope| {
            [
                "adult",
                "isAdult",
                "is_adult",
                "nsfw",
                "private",
                "restricted",
                "encrypted",
                "isLocked",
                "isProtected",
                "authenticationRequired",
                "configurationRequired",
                "requiresCookie",
                "requiresHeaders",
                "requiresToken",
                "requiresSubscription",
                "requiresCaptcha",
            ]
            .iter()
            .all(|k| scope[k].is_null() || scope[k] == false)
                && [
                    "token",
                    "signature",
                    "keySystem",
                    "drmInfo",
                    "proxy",
                    "signedUrl",
                    "expires",
                ]
                .iter()
                .all(|k| scope[k].is_null())
        })
}

fn plain<'a>(row: &'a Value, id: &str, origins: &[String]) -> Option<&'a str> {
    let url = row["url"].as_str()?;
    (public(row, id)
        && url.len() <= 2048
        && origins
            .iter()
            .any(|origin| url.strip_prefix(origin).is_some_and(|s| s.starts_with('/')))
        && !url.contains(['?', '#', '%', '@', '\\', '|'])
        && !url.to_ascii_lowercase().split('/').any(|part| {
            matches!(
                part,
                "." | ".." | "preview" | "trailer" | "embed" | "proxy" | "redirect" | "login"
            )
        }))
    .then_some(url)
}

// Identically labelled renditions on two approved mirrors must not shadow
// one another. A rotating media path never participates in identity.
fn mirror(track: &mut Track) {
    if let Some((site, _)) = track
        .url
        .as_deref()
        .and_then(|s| s.strip_prefix("https://"))
        .and_then(|s| s.split_once('/'))
    {
        let mut id = DefaultHasher::new();
        id.write(site.as_bytes());
        track.key.push_str(&format!(":mirror-{:x}", id.finish()));
        track.server = Some(site.to_owned());
    }
}

fn language(row: &Value) -> (Option<&str>, bool) {
    if let Some(list) = row["languages"].as_array() {
        match list.as_slice() {
            [one] => {
                let name = one.as_str().or_else(|| one["name"].as_str());
                if let Some(name) = name.filter(|s| s.len() <= 256) {
                    if let Some(tag) = media::player_language(name) {
                        return (Some(tag), false);
                    }
                    return media::audio_hint(name);
                }
            }
            [] => {}
            _ => return (None, true),
        }
    }
    for key in ["lang", "languages", "language", "name", "title"] {
        if let Some(text) = row[key].as_str().filter(|s| s.len() <= 256) {
            if !matches!(key, "name" | "title")
                && let Some(tag) = media::player_language(text)
            {
                return (Some(tag), false);
            }
            let hint = media::audio_hint(text);
            if hint != (None, false) {
                return hint;
            }
        }
    }
    (None, false)
}

fn rendition(row: &Value, id: &str, origins: &[String]) -> Option<Track> {
    let url = plain(row, id, origins)?;
    let dimensions = row["width"]
        .as_u64()
        .zip(row["height"].as_u64())
        .filter(|(w, h)| (1..=65536).contains(w) && (1..=65536).contains(h))
        .map(|(w, h)| (w as u32, h as u32));
    let quality = ["quality", "name", "title", "description"]
        .iter()
        .filter_map(|k| row[k].as_str().filter(|s| s.len() <= 1024))
        .find_map(media::quality)
        .or_else(|| media::quality(url.rsplit('/').next()?));
    let (audio, multi) = language(row);
    let choice = row["id"].as_str().filter(|s| {
        s.len() <= 48
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    });
    let mut track = media::video(
        url,
        row["format"].as_str(),
        "Stremio",
        quality,
        dimensions,
        audio,
        choice.unwrap_or_default(),
    )?;
    if multi {
        track.edition = Some("Multi".into());
        track.key.push_str(":multi");
    }
    mirror(&mut track);
    track.seekable = row["seekable"].as_bool() == Some(true);
    track.expires_at = media::expiration(row)?;
    Some(track)
}

fn caption(row: &Value, id: &str, origins: &[String]) -> Option<Track> {
    let url = plain(row, id, origins)?;
    // File-specific cues cannot be attached to other renditions in the segment.
    if ["videoHash", "videoSize", "edition", "cut", "filename"]
        .iter()
        .any(|k| !row[k].is_null())
    {
        return None;
    }
    let lang = ["lang", "language", "lang_code"]
        .iter()
        .find_map(|k| media::player_language(row[k].as_str()?))?;
    let mut track = media::caption(url, lang, row["format"].as_str())?;
    mirror(&mut track);
    track.expires_at = media::expiration(row)?;
    Some(track)
}

pub(crate) fn target(handle: &str) -> Option<&str> {
    handle
        .strip_prefix("svc.1.")
        .or_else(|| handle.strip_prefix("svc.2."))
        .filter(|s| s.starts_with("movie.") || s.starts_with("series."))
}

pub(crate) fn resolve(request: &Request) -> Result<Page, Failure> {
    let manifest = settings::get("playback.manifest").ok_or(Failure::Permission)?;
    let scope = settings::get("playback.origins").ok_or(Failure::Permission)?;
    let origins: Vec<String> = serde_json::from_str(&scope).map_err(|_| Failure::Permission)?;
    selected(request, &manifest, &origins, get)
}

fn coordinates(key: &str) -> Result<(&str, String), Failure> {
    let mut fields = key.split('.');
    let kind = fields.next().ok_or(Failure::Permission)?;
    let title = fields
        .next()
        .filter(|s| {
            s.strip_prefix("tt").is_some_and(|n| {
                (7..=12).contains(&n.len())
                    && n.bytes().all(|b| b.is_ascii_digit())
                    && n.bytes().any(|b| b != b'0')
            })
        })
        .ok_or(Failure::Permission)?;
    let ordinal = |n: &str| {
        (1..=6).contains(&n.len()) && !n.starts_with('0') && n.bytes().all(|b| b.is_ascii_digit())
    };
    match (kind, fields.next(), fields.next(), fields.next()) {
        ("movie", None, None, None) => Ok((kind, title.to_owned())),
        ("series", Some(s), Some(e), None) if ordinal(s) && ordinal(e) => {
            Ok((kind, format!("{title}:{s}:{e}")))
        }
        _ => Err(Failure::Permission),
    }
}

// A resource can narrow a manifest's title types and ID prefixes. Never
// send the selected IMDb ID until both scopes agree on a stream lookup.
fn offers(doc: &Value, kind: &str, id: &str) -> bool {
    let Some(list) = doc["resources"].as_array().filter(|l| l.len() <= 64) else {
        return false;
    };
    list.iter().any(|entry| {
        if entry != "stream" && (entry["name"] != "stream" || !public(entry, id)) {
            return false;
        }
        let mut typed = false;
        for scope in [doc, entry] {
            for field in ["types", "idPrefixes"] {
                let Some(value) = scope.get(field) else {
                    continue;
                };
                let Some(values) = value.as_array().filter(|l| l.len() <= 128) else {
                    return false;
                };
                let mut matched = false;
                for item in values {
                    let Some(s) = item.as_str().filter(|v| (1..=128).contains(&v.len())) else {
                        return false;
                    };
                    if field == "types" {
                        typed = true;
                        matched |= s == kind;
                    } else {
                        matched |= id.starts_with(s);
                    }
                }
                if !matched {
                    return false;
                }
            }
        }
        typed
    })
}

fn response(raw: &str, id: &str) -> Result<Value, Failure> {
    let doc: Value = serde_json::from_str(raw).map_err(|_| Failure::InvalidResponse)?;
    if !doc.is_object() {
        return Err(Failure::InvalidResponse);
    }
    if !matches_video(&doc, id) {
        return Err(Failure::Stale);
    }
    if [&doc, &doc["behaviorHints"]].iter().any(|scope| {
        scope["authenticationRequired"] == true || scope["configurationRequired"] == true
    }) {
        return Err(Failure::Authentication);
    }
    let error = &doc["error"];
    if !error.is_null() && error.as_bool() != Some(false) {
        let code = error.get("code").unwrap_or(error);
        return Err(match (code.as_u64(), code.as_str()) {
            (Some(401), _) | (_, Some("401" | "UNAUTHORIZED")) => Failure::Authentication,
            (Some(403), _) | (_, Some("403" | "FORBIDDEN")) => Failure::Permission,
            (Some(429), _) | (_, Some("429" | "RATE_LIMITED")) => Failure::RateLimited,
            _ => Failure::Unavailable,
        });
    }
    if !public(&doc, id) {
        return Err(Failure::Permission);
    }
    Ok(doc)
}

fn selected(
    request: &Request,
    manifest: &str,
    origins: &[String],
    mut fetch: impl FnMut(&str) -> Result<String, Failure>,
) -> Result<Page, Failure> {
    let key = request
        .playback_links()?
        .and_then(target)
        .filter(|_| request.cursor.is_none())
        .ok_or(Failure::Permission)?;
    let (kind, id) = coordinates(key)?;
    let site = origins.first().ok_or(Failure::Permission)?;
    let prefix = manifest
        .strip_suffix("/manifest.json")
        .ok_or(Failure::Permission)?;
    let path = prefix.strip_prefix(site).ok_or(Failure::Permission)?;
    if origins.len() > 7
        || !site.starts_with("https://")
        || manifest.len() > 2048
        || (!path.is_empty()
            && (!path.starts_with('/')
                || path[1..].split('/').any(|s| {
                    s.is_empty() || !s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                })))
    {
        return Err(Failure::Permission);
    }
    let edition = if kind == "movie" {
        Edition::movie()
    } else {
        Edition::series()
    };
    load_links(request, edition, "Stremio", |_, _, links| {
        let advertised = response(&fetch(manifest)?, &id)?;
        if !offers(&advertised, kind, &id) {
            return Err(Failure::Unavailable);
        }
        let doc = response(&fetch(&format!("{prefix}/stream/{kind}/{id}.json"))?, &id)?;
        let until = media::expiration(&doc).ok_or(Failure::InvalidResponse)?;
        let rows = doc["streams"]
            .as_array()
            .filter(|s| s.len() <= 256)
            .ok_or(Failure::InvalidResponse)?;
        let mut urls = BTreeSet::new();
        let mut captions = Vec::new();
        let mut count = 0;
        for row in rows {
            let Some(mut track) = rendition(row, &id, origins) else {
                continue;
            };
            let expires = until.into_iter().chain(track.expires_at).min();
            track.expires_at = expires;
            if !urls.insert(track.url.clone()) || !links.add(track)? {
                continue;
            }
            if let Some(subs) = row["subtitles"].as_array() {
                captions.push((subs, expires));
            }
            count += 1;
            if count == 64 {
                break;
            }
        }
        if count == 0 {
            return Err(Failure::Unavailable);
        }
        // Inline captions only. An independent subtitle lookup requires
        // a new explicit selection and cannot fall through to this path.
        if let Some(subs) = doc["subtitles"].as_array() {
            captions.push((subs, until));
        }
        let mut added = 0;
        for (row, limit) in captions
            .into_iter()
            .flat_map(|(subs, limit)| subs.iter().map(move |row| (row, limit)))
            .take(256)
        {
            let Some(mut track) = caption(row, &id, origins) else {
                continue;
            };
            track.expires_at = limit.into_iter().chain(track.expires_at).min();
            if urls.insert(track.url.clone()) && links.add(track)? {
                added += 1;
                if added == 64 {
                    break;
                }
            }
        }
        Ok(None)
    })
}

#[cfg(test)]
mod tests;
