// SPDX-License-Identifier: Apache-2.0
//! Visible source controls for Krakenfiles, Userscloud and Hubu. A picture,
//! advertisement or another player cannot become the reviewed video.
use super::{
    HUBU, KRAKENFILES, Player, USERSCLOUD,
    literal::{Entry, Layout},
    page_scope, renditions,
};
use crate::{
    episode, media,
    web::{self, Result, field, rows},
};
use omnira_source_sdk::{capabilities::Failure, content::Track};
use std::collections::BTreeSet;

pub(super) const SAFE: &str = concat!(
    ":not([hidden]):not([disabled]):not([onclick]):not([aria-hidden=true])",
    ":not([data-drm]):not([data-license]):not([data-key]):not([data-encrypted])",
    ":not([data-token]):not([data-cookie]):not([data-headers]):not([data-referer])",
    ":not([data-private]):not([data-protected]):not(.premium):not(.ad):not(.preview)"
);

fn link(site: Player, page: &str, raw: &str) -> Option<String> {
    if raw.contains(['?', '#', '%', '@', '\\'])
        || raw.len() > 2048
        || raw.split('/').any(|s| matches!(s, "." | ".."))
    {
        return None;
    }
    if raw.starts_with("//") {
        // Krakenfiles also lists protocol-relative public CDN sources.
        return (site == KRAKENFILES && !raw.starts_with("///")).then(|| format!("https:{raw}"));
    }
    web::direct_url(page, raw)
}

pub(super) fn listed(site: Player, page: &str, body: &str) -> Result<Vec<Track>> {
    let mut scope = page_scope(body)?;
    let mut quality = None;
    let selector = if site == USERSCLOUD {
        for row in rows(body, "div.innerTB h2 b", &[("", "")], 4)? {
            let Some(title) = field(&row, 0) else {
                continue;
            };
            if title.len() > 512 || renditions::blocked(title) {
                return Err(Failure::Permission);
            }
            scope = episode::include(scope, title).ok_or(Failure::Stale)?;
            if let Some(height) = media::quality(title) {
                if quality.is_some_and(|known| known != height) {
                    return Err(Failure::InvalidResponse);
                }
                quality = Some(height);
            }
        }
        "video#vjsplayer"
    } else if matches!(site, KRAKENFILES | HUBU) {
        "video"
    } else {
        return Err(Failure::Permission);
    };
    let players = rows(body, selector, &[("", "id")], 2)?.len();
    let wrapped = players == 1;
    if !wrapped && (site == USERSCLOUD || players > 1) {
        return Err(Failure::Unavailable);
    }
    if wrapped && rows(body, &format!("{selector}{SAFE}"), &[("", "id")], 2)?.len() != 1 {
        return Err(Failure::Unavailable);
    }
    let excluded = concat!(
        "audio source,picture source,template source,noscript source,[hidden] source,",
        "[aria-hidden=true] source,[data-drm] source,[data-key] source,[data-encrypted] source,",
        "[data-license] source,[data-cookie] source,[data-headers] source,[data-token] source,",
        "[data-referer] source,[data-private] source,[data-protected] source,",
        ".ad source,.preview source,.trailer source,.premium source"
    );
    let denied = rows(body, excluded, &[("", "src")], 65)?;
    if denied.len() > 64 {
        return Err(Failure::InvalidResponse);
    }
    let parent = if wrapped {
        format!("{selector} ")
    } else {
        String::new()
    };
    let inherited = quality.map(|height| height.to_string());
    let model = renditions::Player {
        origin: site.origin,
        name: site.name,
        layout: Layout::Jw,
        scope,
        fallback_height: None,
    };
    let mut files = Vec::new();
    let mut ids = BTreeSet::new();
    for (kind, caption) in [("source", false), ("track", true)] {
        if caption && (!wrapped || files.is_empty()) {
            break;
        }
        let pattern = format!("{parent}{kind}[src]{SAFE}");
        let controls = rows(
            body,
            &pattern,
            &[
                ("", "src"),
                ("", "type"),
                ("", "label"),
                ("", "res"),
                ("", "data-quality"),
                ("", "lang"),
                ("", "srclang"),
                ("", "kind"),
            ],
            65,
        )?;
        if controls.len() > 64 {
            return Err(Failure::InvalidResponse);
        }
        for row in controls {
            let Some(raw) = field(&row, 0) else { continue };
            if denied.iter().any(|skip| field(skip, 0) == Some(raw)) {
                continue;
            }
            let Some(url) = link(site, page, raw) else {
                continue;
            };
            let fallback = inherited.as_deref().filter(|_| {
                !caption
                    && field(&row, 2).and_then(media::quality).is_none()
                    && media::quality(episode::filename(&url)).is_none()
            });
            let entry = Entry::listed(&[
                ("file", Some(url.as_str())),
                ("type", field(&row, 1)),
                ("label", field(&row, 2)),
                (
                    "res",
                    field(&row, 3).or_else(|| field(&row, 4)).or(fallback),
                ),
                ("lang", field(&row, 5)),
                ("srclang", field(&row, 6)),
                (
                    "kind",
                    field(&row, 7).or_else(|| caption.then_some("subtitles")),
                ),
            ]);
            let Some(track) = model.track(&entry, caption) else {
                continue;
            };
            if renditions::same_item(&mut scope, &entry, &track)?
                && ids.insert((track.kind.clone(), url, track.language.clone()))
            {
                if files.len() == 64 {
                    return Err(Failure::InvalidResponse);
                }
                files.push(track);
            }
        }
    }
    Ok(files)
}
