// SPDX-License-Identifier: GPL-3.0-or-later
use crate::identity::Kind;
use omnira_source_sdk::{
    capabilities::{Failure, Feature},
    content::{Page, Request, Track},
    host::settings,
    templates::playback::{Links, load_links},
};

/// Published SDK 0.1.1 exposes generic feature negotiation. No capability
/// declaration, routing decision or returned track conveys an origin grant.
pub const EXTRACTOR_ROUTING: Feature = Feature::new("host.extractor_routing", 1);

/// Limited public multi-request lookup. Does not confer an origin grant.
pub const PLAYBACK_STEPS: Feature = Feature::new("host.playback_steps", 1);

pub(super) fn opaque(s: &str) -> bool {
    !matches!(s, "" | "." | "..")
        && s.len() <= 246
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}

pub(super) fn provider_key(s: &str) -> bool {
    (1..=32).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-'))
}

pub(super) fn host_name(host: &str) -> bool {
    host.len() <= 253
        && host.contains('.')
        && host.bytes().any(|b| b.is_ascii_lowercase())
        && ![
            ".local",
            ".internal",
            ".lan",
            ".home",
            ".home.arpa",
            ".localhost",
            ".onion",
        ]
        .iter()
        .any(|suffix| host.ends_with(suffix))
        && host.split('.').all(|part| {
            (1..=63).contains(&part.len())
                && !part.starts_with('-')
                && !part.ends_with('-')
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
}

/// Only produced after a matching selected-provider setting. The payload
/// must be parsed against that provider's exact work, episode and edition
/// rules, including the stable file ID when a server has several choices.
#[derive(Clone, Copy)]
pub struct Selected<'a> {
    pub provider: &'a str,
    pub kind: Kind,
    pub payload: &'a str,
    pub cursor: Option<&'a str>,
    handle: &'a str,
    stepped: bool,
    compact: bool,
}

fn parse<'a>(request: &'a Request, approved: Option<&str>) -> Result<Selected<'a>, Failure> {
    let selected = parse_handle(request, approved)?;
    if selected.stepped || selected.compact {
        return Err(Failure::Unsupported);
    }
    Ok(selected)
}

fn parse_handle<'a>(request: &'a Request, approved: Option<&str>) -> Result<Selected<'a>, Failure> {
    let handle = request.playback_links()?.ok_or(Failure::Unsupported)?;
    let (provider, target) = handle
        .strip_prefix("builtin.")
        .and_then(|tail| tail.split_once('.'))
        .ok_or(Failure::Permission)?;
    if !provider_key(provider) || approved != Some(provider) {
        return Err(Failure::Permission);
    }
    let stepped = target.strip_prefix("steps.");
    let (kind, payload) = stepped
        .unwrap_or(target)
        .split_once('.')
        .ok_or(Failure::InvalidResponse)?;
    let compact = matches!(kind, "m" | "s");
    let kind = match kind {
        "movie" | "m" => Kind::Movie,
        "series" | "s" => Kind::Series,
        "anime" => Kind::Anime,
        _ => return Err(Failure::Unsupported),
    };
    if !opaque(payload) {
        return Err(Failure::InvalidResponse);
    }
    let cursor = request.cursor.as_deref();
    if cursor.is_some_and(|v| !opaque(v)) {
        return Err(Failure::Stale);
    }
    Ok(Selected {
        provider,
        kind,
        payload,
        cursor,
        handle,
        compact,
        stepped: stepped.is_some(),
    })
}

pub fn selected(request: &Request) -> Result<Selected<'_>, Failure> {
    parse(request, settings::get("playback.provider").as_deref())
}

/// Apply the same provider-specific rule as Index::push_with_steps. A
/// forged steps prefix, a missing required prefix, or an older host must
/// never silently select a different path.
pub fn selected_for(
    request: &Request,
    requires_steps: impl FnOnce(&str, Kind, &str) -> bool,
) -> Result<Selected<'_>, Failure> {
    let choice = parse_handle(request, settings::get("playback.provider").as_deref())?;
    if choice.compact
        || choice.stepped != requires_steps(choice.provider, choice.kind, choice.payload)
        || (choice.stepped && !PLAYBACK_STEPS.supported())
    {
        return Err(Failure::Unsupported);
    }
    Ok(choice)
}

/// Preserve an existing video_listings m/s handle without rewriting the
/// work key. The caller still validates its registered resolver and exact
/// part and article path before opening the approved origin.
pub fn selected_listing(request: &Request, requires_steps: bool) -> Result<Selected<'_>, Failure> {
    let choice = parse_handle(request, settings::get("playback.provider").as_deref())?;
    if choice.stepped != requires_steps
        || !choice.compact
        || choice.cursor.is_some()
        || (requires_steps && !PLAYBACK_STEPS.supported())
    {
        return Err(Failure::Permission);
    }
    Ok(choice)
}

pub(super) fn same_selection(request: &Request, selection: &Selected<'_>) -> Result<(), Failure> {
    let expected = parse_handle(request, Some(selection.provider))?;
    if selection.handle != expected.handle
        || selection.kind != expected.kind
        || selection.stepped != expected.stepped
        || selection.payload != expected.payload
        || selection.cursor != expected.cursor
    {
        return Err(Failure::Permission);
    }
    Ok(())
}

/// Collect direct quality, audio and subtitle callbacks with the SDK's
/// duplicate handling and primary-track checks. No deferred track may enter.
pub fn collect(
    request: &Request,
    selection: &Selected<'_>,
    title: &str,
    load: impl FnOnce(&mut Links) -> Result<Option<String>, Failure>,
) -> Result<Page, Failure> {
    same_selection(request, selection)?;
    let page = load_links(request, selection.kind.edition(), title, |_, _, links| {
        let cursor = load(links)?;
        if cursor.as_deref().is_some_and(|s| !opaque(s)) {
            return Err(Failure::InvalidResponse);
        }
        Ok(cursor)
    })?;
    if page
        .work
        .parts
        .iter()
        .flat_map(|p| &p.segments)
        .flat_map(|s| &s.tracks)
        .any(|track| track.cast || track.download)
    {
        return Err(Failure::Permission);
    }
    Ok(page)
}

/// Use a reviewed installed source ID, or the exact lowercase DNS host of a
/// reviewed embed. An origin, URL, wildcard or arbitrary route is invalid.
#[derive(Clone, Copy)]
pub enum Extractor<'a> {
    Installed(&'a str),
    Host(&'a str),
}

impl Extractor<'_> {
    pub(super) fn reference(self, file: &str) -> Result<String, Failure> {
        if !opaque(file) {
            return Err(Failure::InvalidResponse);
        }
        let reference = match self {
            Self::Installed(id)
                if opaque(id)
                    && id.len() <= 120
                    && id != "host"
                    && id.as_bytes()[0].is_ascii_alphanumeric() =>
            {
                format!("extract/{id}/{file}")
            }
            Self::Host(host) if host_name(host) => format!("extract/host/{host}/{file}"),
            _ => return Err(Failure::Permission),
        };
        if reference.len() > 256 {
            return Err(Failure::InvalidResponse);
        }
        Ok(reference)
    }
}

/// The caller must have re-read the approved provider response and matched
/// the exact selected file before delegating. Reject older hosts, additional
/// pages, service handles and attempts to include any direct callback data.
pub fn handoff(
    request: &Request,
    selection: &Selected<'_>,
    extractor: Extractor<'_>,
    track_key: &str,
    label: &str,
    file: &str,
) -> Result<Page, Failure> {
    same_selection(request, selection)?;
    if !EXTRACTOR_ROUTING.supported() {
        return Err(Failure::Unsupported);
    }
    handoff_page(request, selection.kind, extractor, track_key, label, file)
}

fn handoff_page(
    request: &Request,
    kind: Kind,
    extractor: Extractor<'_>,
    key: &str,
    label: &str,
    file: &str,
) -> Result<Page, Failure> {
    if request.cursor.is_some()
        || !opaque(key)
        || matches!(key, "selection" | "handoff")
        || label.trim().is_empty()
        || label.len() > 256
        || label.contains(char::is_control)
    {
        return Err(Failure::InvalidResponse);
    }
    let edition = kind.edition();
    let track = Track::deferred(key, "video", label, extractor.reference(file)?);
    let segment = edition.segment("handoff", vec![track]);
    let part = edition.part("selection", label, vec![segment]);
    Ok(edition.work(&request.work_key, label, vec![part]).into())
}

#[cfg(test)]
#[path = "usage.rs"]
mod usage;
