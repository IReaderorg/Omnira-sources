// SPDX-License-Identifier: GPL-3.0-or-later
//! Direct responses for one selected, authorized server. Omnira validates
//! the resulting tracks again against that installation's active grants.
use omnira_source_sdk::{
    capabilities::Failure,
    content::Track,
    templates::{media::subtitle, playback::Links},
};
use serde_json::Value;
use std::hash::{DefaultHasher, Hasher};

const MAX_ROWS: usize = 128;
const MAX_TRACKS_PER_KIND: usize = 32;

// No headers, credentials, external player, torrent or license exchanges.
// Skip a rejected callback without losing other renditions from this server.
pub fn direct(row: &Value) -> bool {
    if ["type", "kind", "role"].iter().any(|key| {
        row[*key].as_str().is_some_and(|value| {
            value.eq_ignore_ascii_case("trailer") || value.eq_ignore_ascii_case("preview")
        })
    }) {
        return false;
    }
    [row, &row["behaviorHints"]].into_iter().all(|object| {
        object.is_null()
            || object.as_object().is_some_and(|fields| {
                fields.iter().all(|(name, value)| {
                    value.is_null()
                        || value.as_bool() == Some(false)
                        || !matches!(
                            name.to_ascii_lowercase().as_str(),
                            "infohash"
                                | "torrent"
                                | "externalurl"
                                | "ytid"
                                | "headers"
                                | "trailer"
                                | "preview"
                                | "istrailer"
                                | "ispreview"
                                | "proxyheaders"
                                | "referer"
                                | "useragent"
                                | "cookies"
                                | "drm"
                                | "drminfo"
                                | "license"
                                | "licenseurl"
                                | "keysystem"
                                | "widevine"
                                | "clearkey"
                                | "encrypted"
                        )
                })
            })
    })
}

fn format_hint(raw: &str, caption: bool) -> Option<&'static str> {
    if raw.len() > 128 {
        return None;
    }
    let value = raw.split(';').next()?.trim().to_ascii_lowercase();
    match (caption, value.as_str()) {
        (false, "mp4" | "video/mp4") => Some("mp4"),
        (false, "m4v") => Some("m4v"),
        (false, "webm" | "video/webm") => Some("webm"),
        (
            false,
            "m3u8"
            | "hls"
            | "application/vnd.apple.mpegurl"
            | "application/x-mpegurl"
            | "application/mpegurl"
            | "audio/mpegurl"
            | "audio/x-mpegurl",
        ) => Some("hls"),
        (false, "mpd" | "dash" | "application/dash+xml") => Some("dash"),
        (true, "srt" | "application/x-subrip" | "application/srt" | "text/srt") => Some("srt"),
        (true, "vtt" | "webvtt" | "text/vtt") => Some("vtt"),
        (true, "ass" | "text/x-ass") => Some("ass"),
        (true, "ssa" | "text/x-ssa") => Some("ssa"),
        _ => None,
    }
}

/// Some documented HLS endpoints are handlers or opaque locators. Require
/// an explicit provider format and let the host validate MIME and playlist
/// bytes before the player sees a track. Do not infer from a URL query.
pub fn playlist_endpoint(url: &str) -> bool {
    let Some((_, rest)) = url
        .strip_prefix("https://")
        .and_then(|rest| rest.split_once('/'))
    else {
        return false;
    };
    let path = rest.split('?').next().unwrap_or_default();
    if path.is_empty() {
        return false;
    }
    let leaf = path.rsplit('/').next().unwrap_or_default();
    let Some((_, ext)) = leaf.rsplit_once('.') else {
        return true;
    };
    if format_hint(ext, false).is_some() || format_hint(ext, true).is_some() {
        return false;
    }
    // Recognized non-video resources cannot become streams by adding a hint.
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "php" | "aspx" | "ashx" | "cgi" | "do" | "jsp"
    ) || leaf.to_ascii_lowercase().contains(".m3u8.")
        && ext
            .strip_prefix('v')
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
        || (6..=512).contains(&ext.len())
            && ext.bytes().any(|b| b.is_ascii_digit())
            && ext
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

#[derive(Clone, Copy)]
enum Origins<'a> {
    Approved(&'a [&'a str]),
    Proposed,
}

fn file<'a>(
    row: &'a Value,
    origins: Origins<'_>,
    caption: bool,
) -> Option<(&'a str, &'static str, Option<u64>)> {
    let url = row["url"].as_str()?;
    if !direct(row) {
        return None;
    }
    let (authority, path) = url.strip_prefix("https://")?.split_once('/')?;
    let origin = &url[..url.len() - path.len() - 1];
    // Check each accepted stream and sidecar independently. Proposed URLs
    // still require host review and never contribute to an approved list.
    match origins {
        Origins::Approved(list) => {
            if !safe_url(url)
                || authority.is_empty()
                || authority.contains(['@', '?', '%'])
                || !list.contains(&origin)
            {
                return None;
            }
        }
        Origins::Proposed => {
            candidate(url)?;
        }
    }
    let path = path.split('?').next()?;
    let name = path.rsplit('/').next()?;
    let ext = name
        .rsplit_once('.')
        .map(|(_, ext)| ext)
        .unwrap_or_default();
    let declared = ["format", "mimeType", "contentType", "type"]
        .iter()
        .find_map(|key| format_hint(row[*key].as_str()?, caption));
    let format = match format_hint(ext, caption) {
        Some("m4v") if declared == Some("mp4") => "m4v",
        Some(format) if declared.is_none_or(|hint| hint == format) => format,
        None if declared == Some("hls") && playlist_endpoint(url) => "hls",
        None if !name.is_empty() && !name.contains('.') => declared?,
        _ => return None,
    };
    // Preserve an explicit Unix deadline. The host owns the clock, refuses
    // expired media and intersects it with the selected server's deadline.
    let expires = match row.get("expiresAt").or_else(|| row.get("expires_at")) {
        None | Some(Value::Null) => None,
        Some(raw) => Some(raw.as_u64().filter(|v| (1..=253_402_300_799).contains(v))?),
    };
    Some((url, format, expires))
}

fn text(value: &Value) -> Option<&str> {
    value
        .as_str()
        .filter(|s| s.len() <= 48 && !s.is_empty() && *s == s.trim())
        .filter(|s| {
            s.chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ' '))
        })
}

/// Human-readable caption variant. Reject links, bidi controls and free-form
/// metadata. The language tag and stable source identity remain independent.
pub fn caption_label(label: &str) -> Option<&str> {
    let label = label.trim();
    (label.len() <= 64
        && label.chars().any(char::is_alphanumeric)
        && label
            .chars()
            .all(|c| c.is_alphanumeric() || " -_()[]+".contains(c)))
    .then_some(label)
}

// Allow a public provider name paired with its server code. A URL, a
// filesystem path or free-form response data must never become a label.
fn server_name(value: &Value) -> Option<&str> {
    text(value).or_else(|| {
        let raw = value.as_str().filter(|s| s.len() <= 64)?;
        let (left, right) = raw.split_once(" / ")?;
        [left, right].iter().all(|part| {
            (1..=40).contains(&part.len())
                && part.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        }).then_some(raw)
    })
}

fn language(row: &Value) -> Option<&str> {
    ["lang", "language", "lang_code"].iter().find_map(|key| {
        text(&row[*key]).filter(|s| {
            s.split(['-', '_']).all(|p| {
                (1..=12).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_alphanumeric())
            })
        })
    })
}

// Bind re-resolution to operator IDs and rendition properties. A reordered
// list or a new signed URL must never swap the selected quality by ordinal.
fn key(row: &Value, kind: &str, format: &str, label: &str, discriminator: Option<&str>) -> String {
    let id = &row["id"];
    let id = if let Some(number) = id.as_u64() {
        number.to_string()
    } else if let Some(name) = text(id) {
        name.to_owned()
    } else if let Some(value) = discriminator {
        // Preserve the discriminator used by prior VaPlayer versions.
        // This is a choice key only. It never authorizes a request.
        let mut tag = DefaultHasher::new();
        tag.write(value.as_bytes());
        tag.finish().to_string()
    } else {
        String::new()
    };
    let lang = language(row).unwrap_or_default();
    let edition = text(&row["edition"]).unwrap_or_default();
    let server = text(&row["server"]).unwrap_or_default();
    format!("{kind}:{format}:{lang}:{edition}:{server}:{label}:{id}")
}

fn dimension(v: &Value) -> Option<u32> {
    let n = v.as_u64().or_else(|| v.as_str()?.parse().ok())?;
    (1..=65536).contains(&n).then_some(n as u32)
}

fn dimensions(row: &Value) -> Option<(u32, u32)> {
    if let (Some(w), Some(h)) = (dimension(&row["width"]), dimension(&row["height"])) {
        return Some((w, h));
    }
    let (w, h) = row["resolution"].as_str()?.split_once(['x', 'X'])?;
    let pair = (w.parse().ok()?, h.parse().ok()?);
    matches!(pair, (1..=65536, 1..=65536)).then_some(pair)
}

fn quality(row: &Value) -> Option<String> {
    let height = dimension(&row["height"])
        .or_else(|| dimensions(row).map(|(_, h)| h))
        .or_else(|| dimension(&row["quality"]));
    if let Some(height) = height {
        return Some(format!("{height}p"));
    }
    for key in ["quality", "resolution", "name", "title", "description"] {
        let Some(raw) = row[key].as_str().filter(|s| s.len() <= 1024) else {
            continue;
        };
        // Extract a quality token only. Never show a server's free-form text,
        // which may contain a private link or an account-specific filename.
        for word in raw.split(|c: char| !c.is_ascii_alphanumeric()) {
            if matches!(word, "4K" | "4k" | "8K" | "8k") {
                return Some(word.to_ascii_uppercase());
            }
            if let Some(height) = word.strip_suffix(['p', 'P'])
                && (3..=4).contains(&height.len())
                && height.bytes().all(|c| c.is_ascii_digit())
                && !height.starts_with('0')
            {
                return Some(format!("{height}p"));
            }
        }
    }
    None
}

/// Only advertise a direct server when at least one callback can play.
pub fn offered(streams: &[Value], origins: &[&str]) -> bool {
    streams
        .iter()
        .take(MAX_ROWS)
        .any(|row| file(row, Origins::Approved(origins), false).is_some())
}

pub fn collect(
    streams: &[Value],
    subtitles: &[Value],
    allowed_origins: &[&str],
    links: &mut Links,
) -> Result<(), Failure> {
    collect_tracks(
        streams,
        subtitles,
        Origins::Approved(allowed_origins),
        links,
    )
}

fn collect_tracks(
    streams: &[Value],
    subtitles: &[Value],
    origins: Origins<'_>,
    links: &mut Links,
) -> Result<(), Failure> {
    // Only eligible streams can affect each other's identity. Keep references
    // into the bounded callback list, never a second copy of the JSON or URLs.
    let playable: Vec<_> = streams.iter().take(MAX_ROWS).filter_map(|row| {
        let (url, format, expires) = file(row, origins, false)?;
        let (_, path) = url.strip_prefix("https://")?.split_once('/')?;
        Some((row, url, format, expires, &url[..url.len() - path.len() - 1]))
    }).collect();
    let Some(first) = playable.first() else {
        return Err(Failure::Unavailable);
    };
    let mirrors = playable.iter().any(|item| item.4 != first.4);
    let mut nested = Vec::new();
    let mut accepted = Vec::new();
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
        if links.add(track)? {
            accepted.push(url);
        } else if !accepted.contains(&url) {
            // Suppressed alternate URLs cannot contribute sidecars.
            continue;
        }
        if let Some(group) = row["subtitles"].as_array() {
            nested.push(group);
        }
        if accepted.len() == MAX_TRACKS_PER_KIND {
            break;
        }
    }
    if accepted.is_empty() {
        return Err(Failure::Unavailable);
    }
    let embedded = nested
        .into_iter()
        .flat_map(|group| group.iter().take(MAX_TRACKS_PER_KIND));
    let mut count = 0;
    for row in subtitles.iter().take(MAX_ROWS).chain(embedded) {
        let Some((url, format, expires)) = file(row, origins, true) else {
            continue;
        };
        let lang = language(row).unwrap_or("und");
        let display = row["label"].as_str().and_then(caption_label);
        // Stremio-style callbacks can provide separate full, forced and
        // captioned tracks in one language without an operator track ID.
        // Keep the original identity for explicit IDs and anonymous languages.
        let variant = display.filter(|name| !name.eq_ignore_ascii_case(lang));
        let id = key(row, "caption", format, "cc", variant);
        let mut track = subtitle(&id, lang, format, url.to_owned());
        if let Some(label) = display {
            track.label = label.to_owned();
        }
        track.expires_at = expires;
        if links.add(track)? {
            count += 1;
            if count == MAX_TRACKS_PER_KIND {
                break;
            }
        }
    }
    Ok(())
}

/// Only a proposal for the native player. Never a guest HTTP grant.
// The host validates them again and asks about the chosen media destination.
fn safe_url(raw: &str) -> bool {
    raw.len() <= 4096
        && !raw.contains(['#', '\\'])
        && !raw.contains(char::is_whitespace)
        && !raw.contains(char::is_control)
        && !raw.as_bytes().windows(3).any(|s| {
            s[0] == b'%'
                && (matches!(s[1], b'0' | b'1')
                    || (s[1] == b'7' && s[2].eq_ignore_ascii_case(&b'f'))
                    || (s[1] == b'5' && s[2].eq_ignore_ascii_case(&b'c')))
        })
}

pub fn candidate(raw: &str) -> Option<&str> {
    if !safe_url(raw) {
        return None;
    }
    let (domain, _) = raw.strip_prefix("https://")?.split_once('/')?;
    if domain.len() > 253
        || !domain.contains('.')
        || domain.ends_with(".local")
        || domain.ends_with(".localhost")
        || !domain
            .rsplit('.')
            .next()?
            .bytes()
            .any(|b| b.is_ascii_lowercase())
        || domain.split('.').any(|s| {
            !(1..=63).contains(&s.len())
                || s.starts_with('-')
                || s.ends_with('-')
                || !s
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
    {
        return None;
    }
    Some(&raw[.."https://".len() + domain.len()])
}

pub fn proposals(streams: &[Value], captions: &[Value], links: &mut Links) -> Result<(), Failure> {
    collect_tracks(streams, captions, Origins::Proposed, links)
}
