// SPDX-License-Identifier: GPL-3.0-or-later
//! Public Stremio preset. Like a saved service, this is consulted only when
//! the user selects the named server. The two GETs never fetch a media file.
use crate::{addon, catalog::endpoint_get, renditions};
use omnira_source_sdk::{capabilities::Failure, templates::playback::Links};
use serde_json::{Value, json};
use std::hash::{DefaultHasher, Hasher};

pub(super) const ORIGIN: &str = "https://archive-addon.onrender.com";
pub(super) const NAME: &str = "Internet Archive";
const MEDIA: &str = "https://archive.org";

pub(super) fn resolve(
    id: &str,
    episode: Option<(u32, u32)>,
    links: &mut Links,
) -> Result<(), Failure> {
    let kind = if episode.is_some() { "series" } else { "movie" };
    addon::resolve_with(
        &format!("{ORIGIN}/manifest.json"),
        id,
        kind,
        None,
        &[ORIGIN, MEDIA],
        links,
        |origin, path| {
            if path.starts_with("/subtitles/") {
                // Built-ins have two requests. Inline subtitles remain available.
                return Err(Failure::Unsupported);
            }
            let mut doc = endpoint_get(origin, path)?;
            if path.starts_with("/stream/") {
                if let Some(streams) = doc.get_mut("streams").and_then(Value::as_array_mut) {
                    streams.truncate(128);
                    let mut seen = std::collections::BTreeSet::new();
                    streams.retain_mut(|stream| {
                        prepare(stream, episode)
                            && stream["id"].as_u64().is_some_and(|id| seen.insert(id))
                    });
                    // Prefer the widely decodable files on older devices.
                    streams.sort_by_key(|v| !is_mp4(v["url"].as_str().unwrap_or_default()));
                }
                filter_captions(&mut doc);
            }
            Ok(doc)
        },
    )
}

fn is_mp4(path: &str) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("mp4"))
}

// A stream response cannot expand this preset to include a playback proxy,
// an external site, a private session or an unrelated path on the same host.
fn file(row: &Value) -> Option<&str> {
    if !renditions::direct(row)
        || row["behaviorHints"]
            .get("notWebReady")
            .is_some_and(|x| x != false)
    {
        return None;
    }
    let path = row["url"]
        .as_str()?
        .strip_prefix("https://archive.org/download/")?;
    if path.len() > 2048 || path.contains(['#', '?', '\\']) || !path.contains('/') {
        return None;
    }
    let lower = path.to_ascii_lowercase();
    if lower.split('/').any(|p| matches!(p, "" | "." | ".."))
        || ["%2f", "%5c", "%2e", "%25"]
            .iter()
            .any(|s| lower.contains(s))
    {
        return None;
    }
    Some(path)
}

fn filter_captions(item: &mut Value) {
    if let Some(subs) = item.get_mut("subtitles").and_then(Value::as_array_mut) {
        subs.truncate(32);
        subs.retain(|row| file(row).is_some());
    }
}

fn prepare(row: &mut Value, episode: Option<(u32, u32)>) -> bool {
    let Some(path) = file(row) else { return false };
    let title = row["title"].as_str().unwrap_or_default();
    if title.len() > 1024 || !matches_selection(title, path, episode) {
        return false;
    }
    // Different copies at the same resolution are distinct failover choices.
    // Never use a callback ordinal or expose a filename as a label.
    let mut id = DefaultHasher::new();
    id.write(path.as_bytes());
    // Source names often contain the original encode's resolution. The last
    // quality token describes the actual delivery file, including derivatives.
    let quality = title
        .split(|c: char| !c.is_ascii_alphanumeric())
        .rev()
        .find(|word| {
            matches!(*word, "4K" | "4k" | "8K" | "8k")
                || word.strip_suffix(['p', 'P']).is_some_and(|n| {
                    (3..=4).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit())
                })
        })
        .map(str::to_owned);
    // Display only validated delivery fields, never the title, the raw
    // path, arbitrary uploader text, or the transient match score.
    let mut fields = title.split(['·', '•', '\n']).map(str::trim);
    let size = fields
        .clone()
        .find(|field| {
            field.split_once(' ').is_some_and(|(number, unit)| {
                matches!(unit, "MB" | "GB")
                    && (1..=6).contains(&number.len())
                    && number.bytes().all(|b| b.is_ascii_digit())
            })
        })
        .map(str::to_owned);
    let codec = fields
        .find(|v| matches!(*v, "H.264" | "H.265" | "AV1" | "VP9"))
        .map(str::to_owned);
    row["id"] = json!(id.finish());
    if let Some(size) = size {
        row["edition"] = Value::String(size);
    }
    if let Some(codec) = codec {
        row["codec"] = Value::String(codec);
    }
    row["server"] = json!(NAME);
    if let Some(quality) = quality {
        row["quality"] = Value::String(quality);
    }
    if row.get("seekable").is_none() {
        row["seekable"] = Value::Bool(true);
    }
    filter_captions(row);
    true
}

// These listings can contain multiple seasons. Require the requested
// episode in the response and reject any conflicting file coordinates.
fn matches_selection(title: &str, path: &str, expected: Option<(u32, u32)>) -> bool {
    let mut matched = false;
    for input in [title, path] {
        for raw in input.split(|c: char| !c.is_ascii_alphanumeric()) {
            let word = raw.to_ascii_lowercase();
            if matches!(
                word.as_str(),
                "preview" | "trailer" | "teaser" | "sampleclip"
            ) {
                return false;
            }
            let Some((s, e)) = word.strip_prefix('s').and_then(|s| s.split_once('e')) else {
                continue;
            };
            if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            let (Some(s), Some(e)) = (super::coordinate(s), super::coordinate(e)) else {
                return false;
            };
            if Some((s, e)) != expected {
                return false;
            }
            matched = true;
        }
    }
    matched == expected.is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delivery_labels_and_mirror_identity_are_independent_of_the_filename() {
        let mut stream = json!({
            "url":"https://archive.org/download/example/show.S02E03.1080p.mp4",
            "title":"Show S02E03 1080p\n◈ 32m · 181 MB · MP4\n◆ 480p · H.264\n◐ English",
            "behaviorHints": { "notWebReady": false }
        });
        assert!(prepare(&mut stream, Some((2, 3))));
        assert_eq!(stream["quality"], "480p");
        assert_eq!(stream["edition"], "181 MB");
        assert_eq!(stream["codec"], "H.264");
        let mut mirror = stream.clone();
        mirror["url"] = json!("https://archive.org/download/copy/show.S02E03.1080p.mp4");
        assert!(prepare(&mut mirror, Some((2, 3))));
        assert_ne!(stream["id"], mirror["id"]);
        assert!(!prepare(&mut mirror, Some((3, 3))));
    }
}
