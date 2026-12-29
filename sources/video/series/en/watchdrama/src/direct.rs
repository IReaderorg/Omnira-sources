// SPDX-License-Identifier: GPL-3.0-or-later
//! Public direct tracks. A selected provider can re-read its own page,
//! but a returned CDN URL is never a grant for the source to contact it.
use crate::{NAME, ORIGINS, PROVIDER, catalog, renditions};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{MetadataValue, Page, Request, Track},
    host::settings,
    templates::{
        media::{Edition, season},
        playback::{Links, load_links},
    },
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub fn slug(s: &str, max: usize) -> bool {
    (1..=max).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

pub fn home_href(raw: &str) -> Option<String> {
    let path = raw.strip_prefix(ORIGINS[0]).unwrap_or(raw);
    if !path.starts_with('/')
        || path.len() > 2048
        || path.contains("//")
        || path.contains(['#', '\\', '?'])
        || path.contains(char::is_control)
        || path.contains(char::is_whitespace)
        || path.split('/').any(|s| matches!(s, "." | ".."))
    {
        return None;
    }
    Some(format!("{}{path}", ORIGINS[0]))
}

fn origin(raw: &str) -> Option<&str> {
    let (host, path) = raw.strip_prefix("https://")?.split_once('/')?;
    if raw.len() > 4096
        || host.len() > 253
        || !host.contains('.')
        || host.ends_with(".local")
        || host.ends_with(".localhost")
        || !host
            .rsplit('.')
            .next()?
            .bytes()
            .all(|b| b.is_ascii_lowercase())
        || host.split('.').any(|s| {
            !(1..=63).contains(&s.len())
                || s.starts_with('-')
                || s.ends_with('-')
                || !s
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
        || path.is_empty()
        || path
            .split('?')
            .next()?
            .split('/')
            .any(|s| matches!(s, "." | ".."))
    {
        return None;
    }
    Some(&raw[..8 + host.len()])
}

pub fn public(row: &Value) -> bool {
    renditions::direct(row)
        && row.as_object().is_some_and(|fields| {
            fields
                .iter()
                .all(|(name, v)| match name.to_ascii_lowercase().as_str() {
                    "locked"
                    | "islocked"
                    | "paid"
                    | "ispaid"
                    | "ispremium"
                    | "premium"
                    | "vip"
                    | "isvip"
                    | "needslogin"
                    | "requireslogin"
                    | "requirespayment"
                    | "authenticationrequired"
                    | "requiresauth"
                    | "subscribersonly"
                    | "price"
                    | "restricted"
                    | "isrestricted"
                    | "isdrm" => v.is_null() || v == false || v == 0,
                    "free" | "isfree" | "ispublic" | "isavailable" => v == true || v == 1,
                    _ => true,
                })
        })
}

pub fn stream(raw: &str) -> Option<Value> {
    let url = if raw.starts_with('/') && !raw.starts_with("//") {
        format!("{}{raw}", ORIGINS[0])
    } else {
        raw.to_owned()
    };
    let site = origin(&url)?;
    let mut value = json!({"url":url,"seekable":true});
    if let Some(quality) = url
        .split('?')
        .next()?
        .split(|c: char| !c.is_ascii_alphanumeric())
        .find(|part| {
            part.strip_suffix('p').is_some_and(|h| {
                (3..=4).contains(&h.len()) && h.bytes().all(|b| b.is_ascii_digit())
            })
        })
    {
        value["quality"] = quality.into();
    }
    renditions::offered(std::slice::from_ref(&value), &[site]).then_some(value)
}

pub struct Item {
    pub key: String,
    pub label: String,
    pub season: u32,
    pub number: u32,
    pub handle: String,
}

fn edition(kind: &str) -> Result<Edition<'static>, Failure> {
    match kind {
        "series" => Ok(Edition::series()),
        "anime" => Ok(Edition::anime()),
        "movie" => Ok(Edition::movie()),
        _ => Err(Failure::Unsupported),
    }
}

pub fn page(
    key: &str,
    items: Vec<Item>,
    next_cursor: Option<String>,
    origin: &str,
) -> Result<Page, Failure> {
    if !ORIGINS.contains(&origin) {
        return Err(Failure::Permission);
    }
    let family = crate::kind(key);
    let edition = edition(family)?;
    if items.is_empty() {
        return Err(Failure::Unavailable);
    }
    if items.len() > 256 || (family == "movie" && items.len() != 1) {
        return Err(Failure::InvalidResponse);
    }
    let mut groups = BTreeMap::new();
    let mut parts = Vec::with_capacity(items.len());
    for item in items {
        let mut track = Track::playback_server(
            PROVIDER,
            "video",
            NAME,
            &format!("builtin.{PROVIDER}.{}", item.handle),
        )?;
        track.seekable = true;
        let segments = vec![edition.segment("main", vec![track])];
        let part = if family == "movie" || item.number == 0 {
            edition.part(&item.key, &item.label, segments)
        } else {
            let s = item.season;
            let group = groups
                .entry(s)
                .or_insert_with(|| season(&format!("season-{s}"), &format!("Season {s}"), Some(s)));
            edition.part_in(
                group,
                &item.key,
                &item.label,
                Some(&item.number.to_string()),
                segments,
            )
        };
        parts.push(part);
    }
    let mut work = edition.work(key, &catalog::label(key), parts);
    work.collections = groups.into_values().collect();
    work.metadata.insert(
        format!("omnira.playback.provider.{PROVIDER}"),
        MetadataValue {
            version: 1,
            values: BTreeMap::from([("origin".into(), origin.to_owned())]),
        },
    );
    Ok(Page { work, next_cursor })
}

pub fn selected(
    req: &Request,
    handle: &str,
    kind: &str,
    fetch: impl FnOnce(&str, &mut Links) -> Result<(), Failure>,
) -> Result<Page, Failure> {
    let suffix = handle
        .strip_prefix("builtin.")
        .and_then(|s| s.strip_prefix(PROVIDER))
        .and_then(|s| s.strip_prefix('.'))
        .ok_or(Failure::Permission)?;
    if settings::get("playback.provider").as_deref() != Some(PROVIDER) {
        return Err(Failure::Permission);
    }
    load_links(req, edition(kind)?, NAME, |_, cursor, links| {
        if cursor.is_some() {
            return Err(Failure::Stale);
        }
        fetch(suffix, links)?;
        Ok(None)
    })
}

pub fn emit(streams: &[Value], captions: &[Value], links: &mut Links) -> Result<(), Failure> {
    let origins: Vec<_> = streams
        .iter()
        .chain(captions)
        .take(256)
        .filter_map(|v| origin(v["url"].as_str()?))
        .collect();
    renditions::collect(streams, captions, &origins, links)
}
