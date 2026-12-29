// SPDX-License-Identifier: GPL-3.0-or-later
use europe_video::{Fail, Result, format_from_url, https};
use omnira_cloud_video::renditions;
use omnira_source_sdk::templates::playback::Links;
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
    let Some((_, tail)) = html.split_once("streamLinks:[") else {
        return Ok(None);
    };
    if tail.contains("streamLinks:[") {
        return Err(Fail::Stale);
    }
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

pub(super) fn collect(mut streams: Vec<Value>, links: &mut Links) -> Result<()> {
    streams.retain(eligible);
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
            .is_some_and(|q| q.eq_ignore_ascii_case("2K") || q == "Q_2K")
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
    fn static_escaped_values_stay_bound_to_their_row() {
        let mut rows = literal(r#"streamLinks:[{isActive:true,url:"https:\u002F\u002Fcdn.example.org\/one.mp4",language:"DUB_ITA",server:"one, two"},{isActive:false,url:"https://cdn.example.org/two.m3u8"}]"#).expect("parse the escaped streamLinks literal").expect("find the declared streamLinks array");
        rows.retain(eligible);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["url"], "https://cdn.example.org/one.mp4");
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
