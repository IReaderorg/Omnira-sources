// SPDX-License-Identifier: GPL-3.0-or-later
use crate::{Feed, Portal, coordinate::{Slot, excluded, kind}, registry};
use omnira_regional_video::{
    media, routing,
    web::{self, Result, field, rows},
};
use omnira_source_sdk::{capabilities::Failure, content::Track};
use std::collections::{BTreeMap, BTreeSet};

const PASSIVE: &str = concat!(
    ":not([onclick]):not([hidden]):not([download]):not([data-drm]):not([data-license])",
    ":not([data-key]):not([data-cookie]):not([data-referer]):not([data-headers])",
    ":not([data-encrypted]):not([aria-disabled=true]):not([rel=sponsored])"
);

pub(crate) struct Offer {
    url: String,
    hint: String,
    directory: bool,
}

fn local<T: Portal>(url: &str) -> Option<String> {
    if !T::DIRECTORY || url.starts_with("//") {
        return None;
    }
    let path = web::path::<Feed<T>>(url)?;
    let slug = path.strip_prefix("view/")?;
    if !routing::public_id(slug.strip_suffix('/').unwrap_or(slug)) || excluded(slug) {
        return None;
    }
    Some(format!("{}/{path}", T::BASE))
}

fn reference<T: Portal>(url: &str) -> Option<Track> {
    let track = registry::proposed(url)?;
    T::PLAYERS.contains(&track.label.as_str()).then_some(track)
}

pub(crate) fn group<T: Portal>(
    path: &str,
    title: &str,
    body: &str,
) -> Result<BTreeMap<Slot, Vec<Offer>>> {
    let kind = kind(path)?;
    let base = Slot::parse(path).and_then(|slot| slot.constrain(Slot::parse(title)?))
        .ok_or(Failure::Stale)?;
    if kind == "movie" && !base.matches(kind) {
        return Err(Failure::Stale);
    }
    let links = format!("{}{PASSIVE}", T::ANCHORS);
    let selector = match T::HEADINGS {
        Some(headers) => format!("{headers},{links}"),
        None => links,
    };
    let mut current = Some(base);
    let mut section = base;
    let mut hint = String::new();
    let mut groups = BTreeMap::<Slot, Vec<Offer>>::new();
    let mut owners = BTreeMap::<String, Slot>::new();
    let mut ambiguous = BTreeSet::new();
    for row in rows(body, &selector, &[("", "href"), ("", "")], 512)? {
        let label = field(&row, 1).unwrap_or("");
        let Some(url) = field(&row, 0) else {
            // A fresh heading interrupts a previous episode. A repeated
            // quality or language heading can only refine an active group.
            if T::HEADINGS.is_none() {
                continue;
            }
            hint.clear();
            let Some(place) = Slot::parse(label) else {
                current = None;
                section = base;
                continue;
            };
            if place.season.is_some() {
                section = base;
                if let Some(new) = base.constrain(Slot { episode: None, ..place }) {
                    section = new;
                } else {
                    current = None;
                    continue;
                }
            }
            if place != Slot::default() {
                current = section.constrain(place);
            } else if media::quality(label).is_none() && media::audio_hint(label) == (None, false) {
                current = Some(section);
            }
            if label.len() <= 256 {
                hint.push_str(label);
            }
            continue;
        };
        let Some(tag) = Slot::parse(label) else { continue };
        let Some(slot) = current.and_then(|bound| bound.constrain(tag)) else { continue };
        if !slot.matches(kind) {
            continue;
        }
        let local = local::<T>(url);
        let directory = local.is_some();
        let url = if let Some(url) = local {
            url
        } else if (!label.is_empty() || T::HEADINGS.is_some()) && reference::<T>(url).is_some() {
            url.to_owned()
        } else {
            continue;
        };
        if let Some(previous) = owners.insert(url.clone(), slot) {
            if previous != slot {
                ambiguous.insert(url);
            }
            continue;
        }
        groups.entry(slot).or_default().push(Offer {
            url,
            directory,
            hint: format!("{hint} {label}"),
        });
    }
    groups.retain(|_, offers| {
        offers.retain(|v| !ambiguous.contains(&v.url));
        !offers.is_empty()
    });
    Ok(groups)
}

fn push<T: Portal>(choices: &mut Vec<Track>, url: &str, text: &str) {
    if choices.len() == 16 {
        return;
    }
    let Some(mut track) = reference::<T>(url) else { return };
    if choices.iter().any(|v| v.deferred_key == track.deferred_key) {
        return;
    }
    media::describe_choice(&mut track, text, "Multi Audio");
    let stem = track.label.clone();
    let mut index = 1;
    while choices.iter().any(|prior| prior.label == track.label) {
        index += 1;
        track.label = format!("{stem} {index}");
    }
    choices.push(track);
}

pub(crate) fn choices<T: Portal>(slot: Slot, offers: Vec<Offer>) -> Result<Vec<Track>> {
    let mut tracks = Vec::new();
    for offer in offers.iter().filter(|v| !v.directory) {
        push::<T>(&mut tracks, &offer.url, &offer.hint);
    }
    // Never spend a second request on a third-party link. One explicit
    // same-origin directory may supplement a selection. Do not scan mirrors.
    if tracks.len() < 16 && let Some(dir) = offers.iter().find(|v| v.directory) {
        let body = match web::fetch::<Feed<T>>(&dir.url) {
            Ok(body) => body,
            Err(Failure::Unavailable | Failure::Network | Failure::Removed) if !tracks.is_empty() => {
                return Ok(tracks);
            }
            Err(e) => return Err(e),
        };
        let selector = format!("a[href^='https://']{PASSIVE}");
        for row in rows(&body, &selector, &[("", "href"), ("", "")], 128)? {
            let label = field(&row, 1).unwrap_or("");
            if let Some(url) = field(&row, 0)
                && Slot::parse(label).and_then(|tag| slot.constrain(tag)) == Some(slot)
            {
                push::<T>(&mut tracks, url, &format!("{} {label}", dir.hint));
            }
        }
    }
    if tracks.is_empty() {
        return Err(Failure::Unavailable);
    }
    Ok(tracks)
}
