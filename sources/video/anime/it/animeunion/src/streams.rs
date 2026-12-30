// SPDX-License-Identifier: GPL-3.0-or-later
use europe_video::{Fail, Result, format_from_url, https};
use omnira_cloud_video::renditions;
use omnira_regional_video::{
    episode,
    web::{self, Web},
};
use omnira_source_sdk::{content::Track, templates::playback::Links};
use serde_json::{Deserializer, Map, Value};
use std::collections::BTreeSet;

// AnimeUnion publishes a flat array with identifier keys and JSON scalar
// values. Reject scripts, calls, duplicate fields and nested expressions.
fn row(input: &mut &str) -> Result<Value> {
    let mut map = Map::new();
    let mut rest = input.strip_prefix('{').ok_or(Fail::InvalidResponse)?;
    loop {
        let (key, value) = rest.split_once(':').ok_or(Fail::InvalidResponse)?;
        let key = key.trim();
        let key = key
            .strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
            .unwrap_or(key);
        if map.len() >= 32
            || !(1..=48).contains(&key.len())
            || !key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            || map.contains_key(key)
        {
            return Err(Fail::InvalidResponse);
        }
        let value = value.trim_start();
        if value.starts_with(['{', '[']) {
            return Err(Fail::InvalidResponse);
        }
        let mut parsed = Deserializer::from_str(value).into_iter::<Value>();
        let data = parsed
            .next()
            .and_then(|r| r.ok())
            .ok_or(Fail::InvalidResponse)?;
        map.insert(key.to_owned(), data);
        let tail = value[parsed.byte_offset()..].trim_start();
        if let Some(end) = tail.strip_prefix('}') {
            *input = end.trim_start();
            return Ok(Value::Object(map));
        }
        rest = tail.strip_prefix(',').ok_or(Fail::InvalidResponse)?;
    }
}

pub(super) fn literal(html: &str) -> Result<Option<Vec<Value>>> {
    // Recognize both JSON and the site's flat JS object literal. A
    // declared but malformed list must not enable the HTML5 fallback.
    let mut found = None;
    for (index, name) in html.match_indices("streamLinks") {
        let before = html[..index].trim_end();
        let mut rest = &html[index + name.len()..];
        let prefix = if let Some(unquoted) = before.strip_suffix('"') {
            let Some(after) = rest.strip_prefix('"') else {
                continue;
            };
            rest = after;
            unquoted.trim_end()
        } else {
            before
        };
        if prefix.ends_with(|c: char| c.is_alphanumeric() || c == '_') {
            continue;
        }
        let Some(value) = rest.trim_start().strip_prefix(':') else {
            continue;
        };
        let tail = value
            .trim_start()
            .strip_prefix('[')
            .ok_or(Fail::InvalidResponse)?;
        if found.replace(tail).is_some() {
            return Err(Fail::Stale);
        }
    }
    let Some(tail) = found else {
        return Ok(None);
    };
    let bytes = tail.floor_char_boundary(tail.len().min(128 * 1024));
    let mut rest = tail[..bytes].trim_start();
    let mut streams = vec![];
    while !rest.starts_with(']') {
        if streams.len() >= 64 {
            return Err(Fail::InvalidResponse);
        }
        streams.push(row(&mut rest)?);
        if let Some(next) = rest.strip_prefix(',') {
            rest = next.trim_start();
        } else if !rest.starts_with(']') {
            return Err(Fail::InvalidResponse);
        }
    }
    Ok(Some(streams))
}

fn eligible(v: &Value) -> bool {
    let Some(url) = v["url"].as_str().and_then(https) else {
        return false;
    };
    (v["isActive"].is_null() || v["isActive"] == true)
        && [
            "locked",
            "requiresAuth",
            "requiresLogin",
            "premium",
            "paid",
            "protected",
            "isDrm",
            "isAdult",
            "adult",
            "isEncrypted",
            "token",
            "referrer",
        ]
        .iter()
        .all(|key| v[*key].is_null() || v[*key] == false)
        && renditions::direct(v)
        && matches!(format_from_url(url), Some("hls" | "mp4"))
}

fn localized(label: &str) -> Option<episode::Coordinates> {
    let lower = label.to_ascii_lowercase();
    if !lower.contains("episodi") && !lower.contains("stagione") {
        return Some((None, None));
    }
    let normalized = lower
        .replace("episodio", "episode")
        .replace("episodi", "episode")
        .replace("stagione", "season")
        .replace(" e ", " and ")
        .replace(" o ", " or ")
        .replace(" al ", " to ")
        .replace(" a ", " to ");
    episode::explicit(&normalized)
}

fn player(page: &str, body: &str, number: u32) -> Result<web::EpisodeMedia> {
    web::html5_for_episode(page, body, super::Union::NAME, "video", number, localized)
}

pub(super) fn native(page: &str, body: &str, number: u32) -> Result<Vec<Track>> {
    let tracks = player(page, body, number)?.tracks;
    if !tracks.iter().any(|track| track.kind == "video") {
        return Err(Fail::Unavailable);
    }
    Ok(tracks)
}

// A page may repeat its literal stream in a native video with sidecars.
// Only one explicitly matching file can supply captions. Do not borrow
// from another player, a different episode or a competing audio cut.
fn captions(tracks: Vec<Track>, row: &Value) -> Vec<Value> {
    let mut videos = tracks.iter().filter(|t| t.kind == "video");
    let Some(video) = videos.next() else {
        return vec![];
    };
    if videos.next().is_some()
        || video.url.as_deref() != row["url"].as_str()
        || video.edition.is_some()
        || video
            .language
            .as_deref()
            .is_some_and(|lang| match row["language"].as_str() {
                Some("DUB_ITA") => lang != "it",
                Some("SUB_ITA") => lang == "it",
                _ => true,
            })
    {
        return vec![];
    }
    tracks
        .into_iter()
        .filter(|t| t.kind == "subtitle")
        .filter_map(|t| {
            let url = t.url?;
            let lang = t.language?;
            Some(serde_json::json!({"url":url,"lang":lang}))
        })
        .collect()
}

pub(super) fn collect(
    mut streams: Vec<Value>,
    page: &str,
    body: &str,
    number: u32,
    links: &mut Links,
) -> Result<()> {
    // A second row without the access flag cannot make the same file
    // public. Keep independent renditions, even on the same CDN.
    let blocked: BTreeSet<_> = streams
        .iter()
        .filter(|row| !eligible(row))
        .filter_map(|row| row["url"].as_str()?.split('?').next().map(str::to_owned))
        .collect();
    streams.retain(|row| {
        eligible(row)
            && row["url"]
                .as_str()
                .and_then(|url| url.split('?').next())
                .is_some_and(|path| !blocked.contains(path))
    });
    // An unrelated or restricted player cannot supply captions. A visible
    // conflict on the same URL also disqualifies that literal stream.
    let media = if !streams.is_empty() {
        match player(page, body, number) {
            Ok(media) => Some(media),
            Err(Fail::Unavailable) => None,
            Err(error) => return Err(error),
        }
    } else {
        None
    };
    // Check every occurrence before sub-first sorting could pick a winner.
    let mut conflicts = BTreeSet::new();
    let mut dubbed = BTreeSet::new();
    let mut subtitled = BTreeSet::new();
    for row in &streams {
        let Some(url) = row["url"].as_str() else {
            continue;
        };
        let labels = [
            row["title"].as_str().unwrap_or_default(),
            row["label"].as_str().unwrap_or_default(),
            episode::filename(url),
        ];
        if labels
            .into_iter()
            .try_fold((None, Some(number)), |scope, value| {
                episode::merge(episode::include(scope, value)?, localized(value)?)
            })
            .is_none()
        {
            conflicts.insert(url.to_owned());
        }
        match row["language"].as_str() {
            Some("DUB_ITA") => {
                dubbed.insert(url.to_owned());
            }
            Some("SUB_ITA") => {
                subtitled.insert(url.to_owned());
            }
            _ => (),
        }
    }
    streams.retain(|row| {
        row["url"].as_str().is_some_and(|url| {
            !conflicts.contains(url)
                && media.as_ref().is_none_or(|m| !m.conflicts.contains(url))
                && (!dubbed.contains(url) || !subtitled.contains(url))
        })
    });
    if let [only] = streams.as_mut_slice()
        && let Some(media) = media
    {
        let sidecars = captions(media.tracks, only);
        if !sidecars.is_empty() {
            only["subtitles"] = Value::Array(sidecars);
        }
    }
    streams.sort_by_key(|row| row["language"] != "SUB_ITA");
    let mut seen = BTreeSet::new();
    streams.retain(|v| seen.insert(v["url"].as_str().unwrap_or_default().to_owned()));
    for stream in &mut streams {
        let version = stream["language"].take();
        match version.as_str() {
            Some("DUB_ITA") => {
                stream["lang"] = "it".into();
                stream["edition"] = "Dub ITA".into();
            }
            Some("SUB_ITA") => stream["edition"] = "Sub ITA".into(),
            _ => (),
        }
        if stream["quality"]
            .as_str()
            .is_some_and(|q| q.split('_').any(|part| part.eq_ignore_ascii_case("2K")))
        {
            stream["height"] = 1440.into();
        }
    }
    renditions::proposals(&streams, &[], links)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn italian_controls_preserve_episode_and_reject_ranges() {
        assert_eq!(
            localized("Stagione 2 • Episodio 3"),
            Some((Some(2), Some(3)))
        );
        assert_eq!(localized("Episodio 1 - 720p"), Some((None, Some(1))));
        assert!(localized("Episodi 1 e 2").is_none());
        assert!(localized("Episodio 1 al 3").is_none());
        assert_eq!(localized("Italiano 1080p"), Some((None, None)));
    }

    #[test]
    fn static_escaped_values_stay_bound_to_their_row() {
        let mut rows = literal(r#"streamLinks:[{isActive:true,url:"https:\u002F\u002Fcdn.example.org\/one.mp4",language:"DUB_ITA",server:"one, two"},{isActive:false,url:"https://cdn.example.org/two.m3u8"}]"#).expect("parse the escaped streamLinks literal").expect("find the declared streamLinks array");
        rows.retain(eligible);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["url"], "https://cdn.example.org/one.mp4");
    }

    #[test]
    fn json_or_spaced_property_never_hides_a_protected_list() {
        for value in [
            r#"{"streamLinks": [{"url":"https://cdn.example.org/one.mp4","drm":true}]}"#,
            r#"{streamLinks : [{url:"https://cdn.example.org/one.mp4",drm:true}]}"#,
        ] {
            let data = literal(value).expect("flat data").expect("declared list");
            assert_eq!(data.len(), 1);
            assert!(!eligible(&data[0]));
        }
        assert!(literal(r#"{streamLinks:[], "streamLinks": []}"#).is_err());
        assert!(literal("streamLinks : resolve()").is_err());
    }

    #[test]
    fn no_dynamic_or_ambiguous_data() {
        for raw in [
            "streamLinks:[{url:play()}]",
            "streamLinks:[{url:3,url:4}]",
            "streamLinks:[{url:2",
            "streamLinks:[] streamLinks:[]",
            "streamLinks:[{url:3+1}]",
        ] {
            assert!(literal(raw).is_err());
        }
    }
}
