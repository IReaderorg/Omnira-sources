// SPDX-License-Identifier: GPL-3.0-or-later
//! Selected public Stremio HTTP add-on, after the reader's service review.
//! Keep both the origin and the path prefix pinned to that manifest.
use crate::{builtin::resolvers::film::deadline, catalog::endpoint_get, renditions};
use omnira_source_sdk::{capabilities::Failure, content::Track, templates::playback::Links};
use serde_json::Value;

const MAX_ROWS: usize = 128;

fn valid_target(kind: &str, id: &str) -> bool {
    let digits = |n: &str| (1..=12).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit());
    let imdb = |v: &str| v.strip_prefix("tt").is_some_and(digits);
    if id.len() > 64 {
        return false;
    }
    let mut fields = id.split(':');
    let first = fields.next().unwrap_or_default();
    let second = fields.next();
    let third = fields.next();
    if fields.next().is_some() {
        return false;
    }
    match (kind, first, second, third) {
        ("movie", work, None, None) => imdb(work),
        ("series", work, Some(s), Some(e)) => imdb(work) && digits(s) && digits(e),
        ("anime", "kitsu", Some(work), episode) => {
            digits(work)
                && episode.is_none_or(|n| digits(n) && n.len() <= 6 && n.bytes().any(|b| b != b'0'))
        }
        _ => false,
    }
}

fn check(body: &Value) -> Result<(), Failure> {
    if !body.is_object() {
        return Err(Failure::InvalidResponse);
    }
    for settings in [body, &body["behaviorHints"]] {
        for key in ["configurationRequired", "authenticationRequired"] {
            match settings.get(key) {
                None | Some(Value::Bool(false)) => {}
                Some(Value::Bool(true)) => return Err(Failure::Authentication),
                Some(_) => return Err(Failure::InvalidResponse),
            }
        }
    }
    if let Some(error) = body
        .get("error")
        .filter(|e| !e.is_null() && e.as_bool() != Some(false))
    {
        let code = error.get("code").unwrap_or(error);
        return Err(match (code.as_u64(), code.as_str()) {
            (Some(401), _) | (_, Some("401" | "UNAUTHORIZED" | "AUTHENTICATION_REQUIRED")) => {
                Failure::Authentication
            }
            (Some(403), _) | (_, Some("403" | "FORBIDDEN")) => Failure::Permission,
            (Some(429), _) | (_, Some("429" | "RATE_LIMITED")) => Failure::RateLimited,
            _ => Failure::Unavailable,
        });
    }
    Ok(())
}

fn allows(list: &Value, matches: impl Fn(&str) -> bool) -> bool {
    let Some(values) = list.as_array().filter(|v| (1..=128).contains(&v.len())) else {
        return false;
    };
    let mut matched = false;
    for value in values {
        let Some(token) = value.as_str() else {
            return false;
        };
        if token.is_empty()
            || token.len() > 128
            || token.contains(char::is_control)
            || token.contains(char::is_whitespace)
        {
            return false;
        }
        matched |= matches(token);
    }
    matched
}

fn advertises(doc: &Value, resource: &str, kind: &str, id: &str, alternate: bool) -> bool {
    let Some(resources) = doc["resources"].as_array() else {
        return false;
    };
    resources.iter().take(64).any(|entry| {
        // A resource may narrow the manifest constraints. Only an omitted
        // prefix list allows every valid ID in the selected native namespace.
        if entry.as_str().or_else(|| entry["name"].as_str()) != Some(resource) {
            return false;
        }
        let mut typed = false;
        let mut prefixed = false;
        for scope in [doc, entry] {
            if let Some(types) = scope.get("types") {
                if !allows(types, |value| value == kind) {
                    return false;
                }
                typed = true;
            }
            if let Some(prefixes) = scope.get("idPrefixes") {
                if !allows(prefixes, |prefix| {
                    id.starts_with(prefix)
                        && (!alternate || prefix == "kitsu" || prefix.starts_with("kitsu:"))
                }) {
                    return false;
                }
                prefixed = true;
            }
        }
        typed && (!alternate || prefixed)
    })
}

// A validated Kitsu identity includes the episode component only for series.
fn anime_kind(id: &str) -> &'static str {
    if id.matches(':').count() == 2 {
        "series"
    } else {
        "movie"
    }
}

fn resource_type<'a>(doc: &Value, resource: &str, kind: &'a str, id: &str) -> Option<&'a str> {
    if advertises(doc, resource, kind, id, false) {
        return Some(kind);
    }
    // Keep the original Kitsu identity. Never translate episode numbers,
    // query unrelated namespaces or look up a similar title on another site.
    if kind == "anime" {
        let alternate = anime_kind(id);
        return advertises(doc, resource, alternate, id, true).then_some(alternate);
    }
    None
}

fn rows(body: &mut Value, key: &str) -> Option<Vec<Value>> {
    let Value::Array(mut values) = body.as_object_mut()?.remove(key)? else {
        return None;
    };
    values.truncate(MAX_ROWS);
    Some(values)
}

pub(super) fn resolve(
    manifest: &str,
    id: &str,
    kind: &str,
    imdb_id: Option<&str>,
    allowed_origins: &[&str],
    links: &mut Links,
) -> Result<(), Failure> {
    if kind == "series" && !regular_series(id) {
        return Err(Failure::InvalidResponse);
    }
    resolve_with(
        manifest,
        id,
        kind,
        imdb_id,
        allowed_origins,
        links,
        endpoint_get,
    )
}

fn regular_series(id: &str) -> bool {
    let mut fields = id.split(':');
    let (Some(_), Some(s), Some(e), None) =
        (fields.next(), fields.next(), fields.next(), fields.next())
    else {
        return false;
    };
    omnira_cloud_video::identity::Seasons::Regular
        .parse(s, e)
        .is_some()
}

type Target<'a> = (&'a str, &'a str);

struct Lookup<'a> {
    origin: &'a str,
    prefix: &'a str,
    stream: Option<Target<'a>>,
    caption: Option<Target<'a>>,
}

fn lookup<'a>(
    manifest: &'a str,
    id: &'a str,
    kind: &'a str,
    imdb_id: Option<&'a str>,
    allowed_origins: &[&'a str],
    get: &mut impl FnMut(&str, &str) -> Result<Value, Failure>,
) -> Result<Lookup<'a>, Failure> {
    if !valid_target(kind, id) {
        return Err(Failure::InvalidResponse);
    }
    // The catalog owns the mapping. Never derive an IMDb episode number
    // from a Kitsu number, title, display order or a default season.
    let mapped = if let Some(target) = imdb_id {
        if kind != "anime"
            || !valid_target(anime_kind(id), target)
            || anime_kind(id) == "series" && !regular_series(target)
        {
            return Err(Failure::InvalidResponse);
        }
        Some((anime_kind(id), target))
    } else {
        None
    };
    let (&origin, _) = allowed_origins.split_first().ok_or(Failure::Permission)?;
    let path = manifest.strip_prefix(origin).ok_or(Failure::Permission)?;
    let prefix = path
        .strip_suffix("/manifest.json")
        .ok_or(Failure::Permission)?;
    if path.len() > 1536 || !path.starts_with('/') || path.contains(':') {
        return Err(Failure::Permission);
    }
    // endpoint_get validates HTTPS, DNS authority syntax and path components,
    // rejects credentials, queries and redirects, and caps each JSON response.
    {
        let doc = get(origin, path)?;
        check(&doc)?;
        // Decide both routes from one manifest, before any stream request.
        // A failure on the chosen route never triggers a second provider call.
        let choose = |resource: &str| {
            resource_type(&doc, resource, kind, id)
                .map(|ty| (ty, id))
                .or_else(|| {
                    mapped.filter(|&(ty, target)| advertises(&doc, resource, ty, target, false))
                })
        };
        Ok(Lookup {
            origin,
            prefix,
            stream: choose("stream"),
            caption: choose("subtitles"),
        })
    }
}

// Compare against the resource actually requested. Native Kitsu and mapped
// IMDb requests may use different episode numbers on the very same service.
// A subtitle record's own "id" is not a work or episode identifier.
pub(super) fn resource_binding(row: &Value, target: &str) -> Result<(), Failure> {
    check(row)?;
    for scope in [row, &row["behaviorHints"]] {
        if ["videoId", "video_id"]
            .iter()
            .any(|key| !scope[*key].is_null() && scope[*key] != target)
        {
            return Err(Failure::Stale);
        }
    }
    Ok(())
}

// Inline captions use the stream namespace even if a separate subtitle
// request uses a mapped ID. Apply the response lifetime to every child.
fn bind_row(row: &mut Value, target: &str, limit: Option<u64>) -> Result<(), Failure> {
    resource_binding(row, target)?;
    let own = deadline(&[row])?;
    if let Some(end) = own.into_iter().chain(limit).min() {
        row["expiresAt"] = end.into();
    }
    Ok(())
}

fn caption_binding(row: &Value, target: &str) -> Result<(), Failure> {
    resource_binding(row, target)?;
    for scope in [row, &row["behaviorHints"]] {
        // An independent lookup has no evidence of the selected file or cut.
        if ["videoHash", "videoSize", "filename", "cut"]
            .iter()
            .any(|key| !scope[*key].is_null())
        {
            return Err(Failure::Unavailable);
        }
    }
    // Row-level edition and server constraints remain with the rendition
    // collector. It can match them for an inline request, never a standalone
    // one. Do not silently drop constraints hidden inside behavior hints.
    if !row["behaviorHints"]["edition"].is_null() || !row["behaviorHints"]["server"].is_null() {
        return Err(Failure::Unavailable);
    }
    Ok(())
}

fn caption_rows(mut body: Value, target: &str) -> Result<Vec<Value>, Failure> {
    caption_binding(&body, target)?;
    if !renditions::direct(&body) || !body["edition"].is_null() || !body["server"].is_null() {
        return Err(Failure::Unavailable);
    }
    let expiry = deadline(&[&body])?;
    let mut captions = rows(&mut body, "subtitles").ok_or(Failure::InvalidResponse)?;
    captions.retain_mut(|row| {
        if caption_binding(row, target).is_err() {
            return false;
        }
        // Never extend an item lifetime or replace a malformed deadline.
        if let Some(limit) = expiry {
            let Ok(own) = deadline(&[row]) else {
                return false;
            };
            row["expiresAt"] = own.map_or(limit, |end| end.min(limit)).into();
        }
        true
    });
    Ok(captions)
}

pub(super) fn subtitles_with(
    manifest: &str,
    id: &str,
    kind: &str,
    imdb_id: Option<&str>,
    allowed_origins: &[&str],
    mut get: impl FnMut(&str, &str) -> Result<Value, Failure>,
) -> Result<Vec<Track>, Failure> {
    if kind == "series" && !regular_series(id) {
        return Err(Failure::InvalidResponse);
    }
    let lookup = lookup(manifest, id, kind, imdb_id, allowed_origins, &mut get)?;
    let (ty, target) = lookup.caption.ok_or(Failure::Unavailable)?;
    let body = get(
        lookup.origin,
        &format!("{}/subtitles/{ty}/{target}.json", lookup.prefix),
    )?;
    let rows = caption_rows(body, target)?;
    renditions::standalone_captions(&rows, allowed_origins)
}

// Catalog streams and selected HTTP services both carry an explicit
// video identity. Consume only the chosen row and keep its sidecars local.
pub(super) fn bound_media(
    body: &mut Value,
    stream_id: &str,
    expiry: Option<u64>,
    allowed_origins: &[&str],
) -> Result<(Vec<Value>, Vec<Value>), Failure> {
    let mut streams = rows(body, "streams").ok_or(Failure::InvalidResponse)?;
    streams.retain_mut(|row| {
        if bind_row(row, stream_id, expiry).is_err() {
            return false;
        }
        if let Some(subtitles) = row.get_mut("subtitles").and_then(Value::as_array_mut) {
            subtitles.truncate(MAX_ROWS);
            subtitles.retain_mut(|sub| bind_row(sub, stream_id, expiry).is_ok());
        }
        true
    });
    if !renditions::offered(&streams, allowed_origins) {
        return Err(Failure::Unavailable);
    }
    let mut inline = rows(body, "subtitles").unwrap_or_default();
    inline.retain_mut(|row| bind_row(row, stream_id, expiry).is_ok());
    Ok((streams, inline))
}

pub(super) fn resolve_with(
    manifest: &str,
    id: &str,
    kind: &str,
    imdb_id: Option<&str>,
    allowed_origins: &[&str],
    links: &mut Links,
    mut get: impl FnMut(&str, &str) -> Result<Value, Failure>,
) -> Result<(), Failure> {
    let Lookup {
        origin,
        prefix,
        stream,
        caption,
    } = lookup(manifest, id, kind, imdb_id, allowed_origins, &mut get)?;
    let (stream_type, stream_id) = stream.ok_or(Failure::Unsupported)?;
    let (streams, mut captions) = {
        let mut body = get(
            origin,
            &format!("{prefix}/stream/{stream_type}/{stream_id}.json"),
        )?;
        resource_binding(&body, stream_id)?;
        if !renditions::direct(&body) {
            return Err(Failure::Unavailable);
        }
        let expiry = deadline(&[&body])?;
        bound_media(&mut body, stream_id, expiry, allowed_origins)?
    };
    // Caption discovery is optional. Its failure cannot erase a successfully
    // resolved stream or any inline captions returned alongside it.
    if let Some((ty, caption_id)) = caption
        && captions.len() < MAX_ROWS
        && let Ok(body) = get(
            origin,
            &format!("{prefix}/subtitles/{ty}/{caption_id}.json"),
        )
        && let Ok(more) = caption_rows(body, caption_id)
    {
        captions.extend(more.into_iter().take(MAX_ROWS - captions.len()));
    }
    renditions::collect(&streams, &captions, allowed_origins, links)
}

#[cfg(test)]
#[path = "resolver_tests.rs"]
mod tests;
