// SPDX-License-Identifier: Apache-2.0
//! One public film / episode page. Never follow an embedded player here.
//! The selected site's server and the installed extractor are separate grants.
use super::Registration;
use omnira_regional_video::{
    episode, media,
    players::public_hint,
    routing,
    web::{self, Result, Web},
};
use omnira_source_sdk::{
    capabilities::Failure, content::Track, host::html::Node, templates::media::Edition,
};
use std::hash::{DefaultHasher, Hasher};

#[path = "../../../id/indomax/src/controls.rs"]
pub mod controls;
#[path = "../../../id/indomax/src/player_reference.rs"]
pub mod reference;

fn excluded(label: &str) -> bool {
    !public_hint(label) || label.contains("للكبار") || label.contains("١٨+")
}

fn bounded(root: &Node, selector: &str, max: usize) -> Result<Vec<Node>> {
    let rows = root
        .select(selector)
        .map_err(|_| Failure::InvalidResponse)?;
    if rows.len() > max {
        return Err(Failure::InvalidResponse);
    }
    Ok(rows)
}

fn bind(selected: episode::Coordinates, row: &Node) -> Option<episode::Coordinates> {
    let mut coordinate = selected;
    for name in ["title", "aria-label", "label", "class"] {
        if let Some(label) = row.attr(name) {
            if excluded(&label) {
                return None;
            }
            if name != "class" {
                coordinate = episode::include(coordinate, &label)?;
            }
        }
    }
    Some(coordinate)
}

// Keep the existing HTML5 media parser and track identities. Reconcile its
// output with the expiry and the selected episode of the actual control.
fn candidates(
    root: &Node,
    body: &str,
    page: &str,
    selected: &mut episode::Coordinates,
) -> Result<Vec<Track>> {
    let selector = format!("video{}", controls::CLEAR);
    let videos = bounded(root, &selector, 16)?;
    let [video] = videos.as_slice() else {
        return Ok(Vec::new());
    };
    let Some(parent) = reference::expiry(video, None) else {
        return Ok(Vec::new());
    };
    let Some(scope) = bind(*selected, video) else {
        return Ok(Vec::new());
    };
    let files = match web::html5_tracks(page, body, Registration::NAME, "video") {
        Ok(files) => files,
        Err(Failure::Unavailable) => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let sources = bounded(video, &format!("source{}", controls::CLEAR), 63)?;
    let captions = bounded(video, &format!("track[srclang]{}", controls::CLEAR), 63)?;
    let mut out = Vec::new();
    for (row, caption) in std::iter::once(video)
        .chain(&sources)
        .map(|v| (v, false))
        .chain(captions.iter().map(|v| (v, true)))
    {
        let Some(end) = reference::expiry(row, parent) else {
            continue;
        };
        let Some(bound) = bind(scope, row) else {
            continue;
        };
        let Some(url) = ["src", "data-src", "data-lazy-src"]
            .iter()
            .filter_map(|k| row.attr(k))
            .find(|url| !url.trim().is_empty() && url != "about:blank")
            .and_then(|src| web::direct_url(page, &src))
        else {
            continue;
        };
        if reference::named(&url) || excluded(&url) {
            continue;
        }
        let Some(item) = files
            .iter()
            .find(|t| (t.kind == "subtitle") == caption && t.url.as_deref() == Some(url.as_str()))
        else {
            continue;
        };
        let Some(coord) = episode::include(bound, episode::filename(&url)) else {
            continue;
        };
        if !caption {
            *selected = episode::merge(*selected, coord).ok_or(Failure::Stale)?;
        } else if episode::merge(*selected, coord).is_none() {
            continue;
        }
        let mut track = item.clone();
        track.expires_at = end;
        controls::add(&mut out, track);
    }
    if !out.iter().any(|track| track.kind == "video") {
        out.clear();
    }
    Ok(out)
}

fn file(url: &str, label: &str) -> Option<Track> {
    if reference::named(url)
        || excluded(url)
        || url.contains(['?', '%', '#', '@', '\\'])
        || url.split('/').any(|s| matches!(s, "." | ".."))
    {
        return None;
    }
    let (lang, multi) = media::audio_hint(label);
    let mut track = media::video(
        url,
        None,
        Registration::NAME,
        media::quality(label).or_else(|| media::quality(url)),
        None,
        lang,
        "",
    )?;
    if multi {
        track.edition = Some("Multi Audio".into());
    }
    Some(track)
}

pub(super) fn offers(
    target: &str,
    body: &str,
    edition: Edition<'_>,
    local_file: Option<fn(&Node) -> Option<String>>,
) -> Result<Vec<Track>> {
    let root = Node::parse(body).map_err(|_| Failure::InvalidResponse)?;
    let mut selected = episode::explicit(target).ok_or(Failure::Stale)?;
    for header in bounded(&root, "h1", 4)? {
        let name = header.text();
        if excluded(&name) {
            return Err(Failure::Permission);
        }
        selected = episode::include(selected, &name).ok_or(Failure::Stale)?;
    }

    let page = format!("{}/{target}", Registration::BASE);
    let mut out = candidates(&root, body, &page, &mut selected)?;
    let public = format!("iframe[src]{}", controls::CLEAR);
    let mut frames = bounded(&root, &public, 32)?;
    if local_file.is_some() && body.contains("data-embed-id") {
        let buttons = format!("[data-embed-id]:not([src]){}", controls::CLEAR);
        frames.extend(bounded(&root, &buttons, 32)?);
    }
    for frame in frames {
        let Some(end) = reference::expiry(&frame, None) else {
            continue;
        };
        let mut title = frame.attr("title").unwrap_or_default();
        let Some(mut bound) = bind(selected, &frame) else {
            continue;
        };
        if frame.attr("src").is_none() {
            let Some(data) = frame.attr("data-embed-id") else {
                continue;
            };
            let name = data.split_once(':').map_or("", |(prefix, _)| prefix);
            let text = frame.text();
            if excluded(name) || excluded(&text) {
                continue;
            }
            let Some(key) = episode::include(bound, name).and_then(|v| episode::include(v, &text))
            else {
                continue;
            };
            bound = key;
            if title.is_empty() {
                title = text;
            }
        }
        let mut track = if let Some(raw) = local_file.and_then(|read| read(&frame)) {
            let Some(mut file) = file(&raw, &title) else {
                continue;
            };
            let Some(key) = episode::include(bound, episode::filename(&raw)) else {
                continue;
            };
            bound = key;
            if let Some(existing) = out
                .iter_mut()
                .find(|t| t.url.as_deref() == Some(raw.as_str()))
            {
                existing.expires_at = existing.expires_at.into_iter().chain(end).min();
                continue;
            }
            // Preserve the original public video_url track key for the
            // first server. A second mirror of that quality needs its own ID.
            if out.iter().any(|t| t.key == file.key) {
                let mut hash = DefaultHasher::new();
                hash.write(raw.as_bytes());
                file.key
                    .push_str(&format!(":mirror-{:016x}", hash.finish()));
            }
            file
        } else {
            let Some(src) = frame.attr("src") else {
                continue;
            };
            if !routing::ROUTING.supported() || excluded(&src) {
                continue;
            }
            let Some(mut candidate) = reference::frame_for(src.trim(), edition) else {
                continue;
            };
            media::describe_choice(&mut candidate, &title, "Multi Audio");
            candidate
        };
        selected = bound;
        track.expires_at = end;
        controls::add(&mut out, track);
    }
    if !out.iter().any(|t| t.kind == "video") {
        return Err(Failure::Unavailable);
    }
    Ok(out)
}
