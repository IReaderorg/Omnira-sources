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
                        // Validate before de-duplicating the path. A stale row
                        // must never shadow the matching copy of the file.
                        addon::resource_binding(stream, id).is_ok()
                            && super::eligibility::deadline(&[stream]).is_ok()
                            && prepare(stream, episode)
                            && stream["id"].as_u64().is_some_and(|id| seen.insert(id))
                    });
                    // Prefer the widely decodable files on older devices.
                    streams.sort_by_key(|v| !is_mp4(v["url"].as_str().unwrap_or_default()));
                }
                filter_captions(&mut doc, episode);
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

fn filter_captions(item: &mut Value, episode: Option<(u32, u32)>) {
    if let Some(subs) = item.get_mut("subtitles").and_then(Value::as_array_mut) {
        subs.truncate(32);
        subs.retain(|row| {
            file(row).is_some_and(|path| {
                let title = row["title"].as_str().unwrap_or_default();
                let label = row["label"].as_str().unwrap_or_default();
                title.len() <= 1024
                    && label.len() <= 256
                    && selection_evidence(&format!("{title} {label}"), path, episode, true)
            })
        });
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
    filter_captions(row, episode);
    true
}

// These listings can contain multiple seasons. Require the requested
// episode in the response and reject any conflicting file coordinates.
fn matches_selection(title: &str, path: &str, expected: Option<(u32, u32)>) -> bool {
    selection_evidence(title, path, expected, false)
}

fn selection_evidence(
    title: &str,
    path: &str,
    expected: Option<(u32, u32)>,
    caption: bool,
) -> bool {
    let special = matches!(expected, Some((0, _)));
    // The generic coordinate reader intentionally excludes season zero.
    // Specials keep the stricter filename-only rule below. Ordinary
    // sidecars may inherit their parent, never contradict it.
    if !special {
        use omnira_regional_video::episode;
        let Some(coords) = episode::explicit(title).and_then(|v| episode::include(v, path)) else {
            return false;
        };
        match expected {
            Some((s, e)) if episode::merge((Some(s), Some(e)), coords).is_some() => {
                if !caption && coords != (Some(s), Some(e)) {
                    return false;
                }
            }
            None if coords == (None, None) => {}
            _ => return false,
        }
    }
    let mut matched = false;
    let (dir, name) = path.rsplit_once('/').unwrap_or(("", path));
    if special && (name.contains('%') || title.len() > 1024) {
        return false;
    }
    for (input, filename) in [(title, false), (dir, false), (name, true)] {
        // Do not let the directory or title identify an unnumbered special.
        if special && filename {
            matched = false;
        }
        let mut after_marker = false;
        for raw in input
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|w| !w.is_empty())
        {
            let word = raw.to_ascii_lowercase();
            if matches!(
                word.as_str(),
                "preview" | "trailer" | "teaser" | "sampleclip"
            ) {
                return false;
            }
            if special {
                let n = word.bytes().take_while(u8::is_ascii_digit).count();
                if matches!(
                    word.as_str(),
                    "promo" | "sample" | "clip" | "through" | "to" | "pack"
                ) || ["ep", "e", "s"].iter().any(|prefix| {
                    word.strip_prefix(*prefix).is_some_and(|v| {
                        v.starts_with(|c: char| c.is_ascii_digit()) && !v.contains('e')
                    })
                }) || after_marker && n > 0 && !matches!(&word[n..], "p" | "k" | "bit")
                {
                    return false;
                }
            }
            after_marker = false;
            let Some((s, e)) = word.strip_prefix('s').and_then(|s| s.split_once('e')) else {
                continue;
            };
            if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
                continue;
            }
            let Some(pair) = super::Seasons::WithSpecials.parse(s, e) else {
                return false;
            };
            if Some(pair) != expected {
                return false;
            }
            matched = true;
            after_marker = true;
        }
    }
    !special || matched
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn specials_require_the_exact_file_and_scoped_captions() {
        let selected = Some((0, 3));
        for path in [
            "S01E03.mp4",
            "S00E03-04.mp4",
            "S00E03.5.mp4",
            "S00E03/clip.mp4",
            "S00E03-E04.mp4",
            "episode.mp4",
        ] {
            assert!(!matches_selection("S00E03", path, selected), "{path}");
        }
        let mut row = json!({
            "url":"https://archive.org/download/show/S00E03.720p.mp4",
            "subtitles":[
                {"url":"https://archive.org/download/show/S01E03.en.vtt"},
                {"url":"https://archive.org/download/show/S00E03.en.vtt"}
            ]
        });
        assert!(prepare(&mut row, selected));
        assert_eq!(row["subtitles"].as_array().unwrap().len(), 1);
        assert!(!matches_selection("S01E03", "S00E03.mp4", selected));
    }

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
