// SPDX-License-Identifier: Apache-2.0
//! Additional evidence from the selected CloudX-V2 page. The public control
//! collector and installed extractor registry remain authoritative for URLs.
use super::{BASE, Registration, part_path};
use omnira_regional_video::{
    episode, media,
    web::{self, Result},
};
use omnira_source_sdk::{capabilities::Failure, content::Track};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn canonical(body: &str, target: &str) -> Result<()> {
    for row in web::rows(
        body,
        "link[rel=canonical], meta[property='og:url']",
        &[("", "href"), ("", "content")],
        4,
    )? {
        let url = web::field(&row, 0)
            .or_else(|| web::field(&row, 1))
            .ok_or(Failure::Stale)?;
        let base = url.split_once('?').map_or(url, |(path, _)| path);
        if web::path::<Registration>(base) != Some(target) {
            return Err(Failure::Stale);
        }
    }
    Ok(())
}

fn spoken(label: &str) -> Option<&str> {
    match label.trim().to_ascii_lowercase().as_str() {
        "indonesian" | "bahasa indonesia" | "indonesia" => Some("id"),
        "english" => Some("en"),
        "japanese" => Some("ja"),
        "korean" => Some("ko"),
        _ => media::language(label)
            .filter(|tag| tag.len() == 2 && tag.bytes().all(|c| c.is_ascii_alphabetic())),
    }
}

const BLOCKED: &str = concat!(
    "[data-requires-login],[data-login-required],[data-locked],[data-private],[data-paid],",
    "[data-protected],[data-premium],[data-drm],[data-headers],[data-license],[data-cookie],",
    "[data-key],[data-encrypted],[hidden],[disabled],[aria-disabled=true],.locked,.premium"
);

// Use the same DOM snapshot for denials and metadata. A repeated public
// control cannot override a restriction on the same media address.
fn denied(body: &str, page: &str) -> Result<BTreeSet<String>> {
    let mut denied = BTreeSet::new();
    for selector in [
        format!(":is({BLOCKED}) :is(video,video source,video track,ul.gmr-download-list a)"),
        format!(":is(video,video source,video track,ul.gmr-download-list a):is({BLOCKED})"),
    ] {
        for row in web::rows(
            body,
            &selector,
            &[
                ("", "src"),
                ("", "data-src"),
                ("", "data-lazy-src"),
                ("", "href"),
            ],
            128,
        )? {
            for raw in row.iter().flatten() {
                if let Some(url) = web::direct_url(page, raw) {
                    denied.insert(url);
                }
            }
        }
    }
    Ok(denied)
}

pub(super) fn retain(body: &str, target: &str, tracks: &mut Vec<Track>) -> Result<()> {
    if !tracks.iter().any(|t| t.url.is_some()) {
        return Ok(());
    }
    let page = format!("{BASE}/{target}");
    let scope = part_path(target).map_or((None, None), |(_, season, n)| (season, Some(n)));
    let denied = denied(body, &page)?;
    let mut controls = BTreeMap::<String, Vec<_>>::new();
    let rows = web::rows(
        body,
        "video, video source, video track, ul.gmr-download-list li a[href]",
        &[
            ("", "src"),
            ("", "data-src"),
            ("", "data-lazy-src"),
            ("", "href"),
            ("", "label"),
            ("", "title"),
            ("", "lang"),
            ("", "data-audio-language"),
            ("", "data-language"),
        ],
        256,
    )?;
    for row in &rows {
        let Some(raw) = (0..4).find_map(|i| web::field(row, i)) else {
            continue;
        };
        if let Some(url) = web::direct_url(&page, raw) {
            controls.entry(url).or_default().push(row);
        }
    }
    tracks.retain_mut(|track| {
        let Some(url) = track.url.as_deref() else {
            return true;
        };
        if denied.contains(url) {
            return false;
        }
        let name = episode::filename(url);
        let Some(mut bound) = episode::include(scope, name) else {
            return false;
        };
        let mut language = track.language.clone();
        for row in controls.get(url).into_iter().flatten() {
            for label in row[4..6].iter().flatten() {
                let Some(next) = episode::include(bound, label) else {
                    return false;
                };
                bound = next;
            }
            if track.kind == "video" && track.edition.is_none() {
                for tag in row[6..].iter().flatten().filter_map(|v| spoken(v)) {
                    if language.as_deref().is_some_and(|prev| prev != tag) {
                        return false;
                    }
                    language = Some(tag.to_owned());
                }
            }
        }
        if track.kind == "video" {
            track.language = language;
            if media::quality(&track.label).is_none()
                && let Some(h) = media::quality(name)
            {
                track.label = format!("{h}p");
            }
        }
        true
    });
    if !tracks.iter().any(|t| t.kind == "video" && t.url.is_some()) {
        tracks.retain(|t| t.kind == "video");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn spoken_language_is_explicit() {
        assert_eq!(super::spoken("Bahasa Indonesia"), Some("id"));
        assert_eq!(super::spoken("ja"), Some("ja"));
        assert_eq!(super::spoken("Sub Indo"), None);
        assert_eq!(super::spoken("720p"), None);
    }
}
