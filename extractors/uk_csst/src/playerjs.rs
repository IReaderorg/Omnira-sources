// SPDX-License-Identifier: GPL-3.0-only
//! Flat public Playerjs literals from the pinned CSST and Uakino handlers.
//! This parser never fetches an embed, evaluates script or resolves a token.
use europe_video::{Fail, Result as Lookup, https};
use omnira_regional_video::media;
use omnira_source_sdk::content::Track;
use std::hash::{DefaultHasher, Hasher};

// Read only a flat, literal field in the selected player configuration.
// Escapes other than the optional JSON forward slash are not URL data.
fn literal<'a>(object: &'a str, name: &str) -> Lookup<Option<&'a str>> {
    let mut value = None;
    for (offset, _) in object.match_indices(name) {
        let prefix = object[..offset].trim_end_matches(['\'', '"']).trim_end();
        let rest = object[offset + name.len()..]
            .trim_start_matches(['\'', '"'])
            .trim_start();
        let Some(rest) = rest.strip_prefix(':') else {
            continue;
        };
        if !prefix.ends_with(['{', ',']) {
            continue;
        }
        let rest = rest.trim_start();
        let Some(quote @ ('\'' | '"')) = rest.chars().next() else {
            return Err(Fail::Unavailable);
        };
        let (raw, end) = rest[1..].split_once(quote).ok_or(Fail::InvalidResponse)?;
        if !end.trim_start().starts_with([',', '}']) || value.replace(raw).is_some() {
            return Err(Fail::InvalidResponse);
        }
    }
    Ok(value)
}

pub(super) fn sources(script: &str) -> Lookup<Option<(&str, &str)>> {
    if !script.contains("file") {
        return Ok(None);
    }
    // Never splice a subtitle or a quality from a second player, another
    // object on the same page, a comment or a dynamically-built expression.
    let (start, end) = (script.find('{'), script.rfind('}'));
    let (Some(start), Some(end)) = (start, end) else {
        return Ok(None);
    };
    if start >= end {
        return Err(Fail::InvalidResponse);
    }
    // Unrelated objects and identifiers such as "profile" carry no player.
    let object = &script[start..=end];
    let Some(raw) = literal(object, "file")? else {
        return Ok(None);
    };
    let suffix = script[end + 1..].trim().trim_end_matches(';').trim();
    if script[..start].contains(['/', '\'', '"', '}'])
        || script[start + 1..end].contains(['{', '}'])
        || !matches!(suffix, "" | ")")
    {
        return Err(Fail::InvalidResponse);
    }
    let lower: String = script
        .chars()
        .filter(|c| !c.is_whitespace() && !matches!(*c, '\'' | '"'))
        .map(|c| c.to_ascii_lowercase())
        .collect();
    if [
        "widevine",
        "keysystem",
        "license:",
        "licenseurl",
        "encrypted",
        "protected:",
        "drm:",
        "referer:",
        "referrer:",
        "headers:",
        "cookie:",
        "authorization:",
        "eval(",
        "premium:",
        "trailer:",
        "preview:",
        "requireslogin:",
        "requiresauth:",
        "password:",
        "token:",
        "keys:",
    ]
    .iter()
    .any(|key| lower.contains(*key))
    {
        return Err(Fail::Permission);
    }
    let subs = literal(object, "subtitle")?.unwrap_or_default();
    Ok(Some((raw, subs)))
}

pub(super) fn height(label: &str) -> Option<u32> {
    media::quality(label).or_else(|| match label {
        "240" | "360" | "480" | "576" | "720" | "1080" | "1440" | "2160" => label.parse().ok(),
        _ => None,
    })
}

pub(super) fn public_label(value: &str) -> bool {
    if !omnira_regional_video::players::public_hint(value) {
        return false;
    }
    let lower = value.to_lowercase();
    !["трейлер", "преміум", "за підпискою", "платний доступ"]
        .iter()
        .any(|marker| lower.contains(marker))
}

// Adjacent labelled tracks occur with or without a comma. An incomplete
// optional entry must not erase valid choices in the same literal.
pub(super) fn items(raw: &str, limit: usize) -> Lookup<Vec<(&str, String)>> {
    if raw.len() > 64 * 1024 || raw.split(',').count() > limit || raw.matches('[').count() > limit {
        return Err(Fail::InvalidResponse);
    }
    let mut out = Vec::new();
    for field in raw.split(',').map(str::trim) {
        if field.contains('[') && !field.starts_with('[') {
            continue;
        }
        for (i, part) in field.split('[').enumerate() {
            let (name, target) = if i == 0 {
                ("", part)
            } else if let Some(pair) = part.split_once(']') {
                pair
            } else {
                continue;
            };
            let target = target.trim();
            if !public_label(name)
                || target.is_empty()
                || target.contains(['?', '#', '@', '[', ']'])
            {
                continue;
            }
            let target = target.replace("\\/", "/");
            let url = if target.starts_with("//") {
                format!("https:{target}")
            } else {
                target
            };
            if https(&url).is_none() || url.matches("://").count() != 1 {
                continue;
            }
            if out.len() >= limit {
                return Err(Fail::InvalidResponse);
            }
            out.push((name.trim(), url));
        }
    }
    Ok(out)
}

pub(super) fn caption(label: &str, url: &str) -> Option<Track> {
    let display = if label.is_empty() {
        "Субтитри"
    } else {
        label
    };
    if display.len() > 64
        || !display
            .chars()
            .all(|c| c.is_alphanumeric() || " -_()[]+".contains(c))
    {
        return None;
    }
    let lang = match label.to_lowercase().as_str() {
        "uk" | "українська" | "українські" | "ukrainian" | "українська (форсовані)" => {
            "uk"
        }
        "en" | "англійська" | "english" | "english cc" | "english (forced)" => "en",
        _ => "und",
    };
    let mut track = media::caption(url, lang, None)?;
    track.label = display.into();
    let mut variant = DefaultHasher::new();
    variant.write(display.as_bytes());
    track.key = format!("{}:{:x}", track.key, variant.finish());
    Some(track)
}
