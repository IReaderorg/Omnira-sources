// SPDX-License-Identifier: GPL-3.0-or-later
//! A version describes an audio and subtitle combination carried by a
//! master playlist. It is not a separate downloadable sidecar or URL.
use super::protected;
use europe_video::{Result, identifier, language, text, video};
use omnira_source_sdk::content::Track;
use serde_json::Value;
use std::collections::BTreeSet;

fn version_label(version: &Value, audio: Option<&str>) -> String {
    let mut parts = Vec::new();
    if let Some(label) = ["shortLabel", "label", "code"]
        .into_iter()
        .find_map(|field| text(version[field].as_str()?, 48))
    {
        parts.push(label);
    }
    if let Some(code) = audio {
        parts.push(code);
    }
    if version["audioDescription"] == true {
        parts.push("AD");
    }
    let mut name = parts.join(" ");
    if let Some(code) = version["subtitleLanguage"]
        .as_str()
        .and_then(language)
        .filter(|s| !matches!(*s, "und" | "none"))
    {
        name.push_str(&format!(" [{code}]"));
    }
    if version["closedCaptioning"] == true {
        name.push_str(" CC");
    }
    name.trim().to_owned()
}

pub(super) fn master(stream: &Value, slot: u64, kind: &str, url: &str) -> Result<Option<Track>> {
    let versions = stream["versions"].as_array().map_or(&[][..], Vec::as_slice);
    if versions.len() > 64 || versions.iter().any(protected) {
        return Ok(None);
    }
    let mut label = stream["mainQuality"]["label"]
        .as_str()
        .and_then(|v| text(v, 48))
        .unwrap_or(kind)
        .to_owned();
    let mut names = BTreeSet::new();
    let mut codes = BTreeSet::new();
    let mut audio = BTreeSet::new();
    let mut complete = true;
    for version in versions {
        let lang = version["audioLanguage"].as_str().and_then(language);
        if let Some(lang) = lang {
            audio.insert(lang);
        } else {
            complete = false;
        }
        let name = version_label(version, lang);
        if !name.is_empty() && label.len() + name.len() + 4 <= 256 && names.insert(name.clone()) {
            label.push_str(" · ");
            label.push_str(&name);
        }
        if let Some(code) = version["code"]
            .as_str()
            .filter(|s| identifier(s) && s.len() <= 16)
        {
            codes.insert(code);
        }
    }
    let codes = codes.into_iter().take(4).collect::<Vec<_>>().join("-");
    let stable = format!("stream-{slot}-{kind}-{codes}");
    let mut track = video(&stable, &label, url, kind)?;
    if complete && audio.len() == 1 {
        track.language = audio.first().map(|s| (*s).to_owned());
    }
    Ok(Some(track))
}
