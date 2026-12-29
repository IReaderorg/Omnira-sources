// SPDX-License-Identifier: Apache-2.0
//! Public media controls inside a selected CloudX player. Neither a tab
//! nor an iframe is permission to fetch the next site.
use super::{excluded, reference};
use omnira_regional_video::{media, routing, web::{self, Result}};
use omnira_source_sdk::{
    capabilities::Failure, content::Track, host::html::Node, templates::media::Edition,
};
use std::hash::{DefaultHasher, Hasher};

const CLEAR: &str = concat!(
    ":not([hidden]):not([srcdoc]):not([onclick]):not([aria-hidden=true])",
    ":not([data-drm]):not([data-headers]):not([data-referer]):not([data-license])",
    ":not([data-cookie]):not([data-encrypted]):not([data-key]):not([data-password])",
    ":not([data-premium]):not([data-locked]):not([data-protected]):not([data-auth])",
    ":not([data-referrer]):not([data-token]):not(.trailer):not(.ad)"
);

pub fn add(out: &mut Vec<Track>, track: Track) {
    if let Some(old) = out.iter_mut().find(|old| {
        old.key == track.key || old.deferred_key.is_some() && old.deferred_key == track.deferred_key
    }) {
        old.expires_at = old.expires_at.into_iter().chain(track.expires_at).min();
    } else if track.deferred_key.is_some() {
        if out.iter().filter(|t| t.deferred_key.is_some()).count() < 16 {
            out.push(track);
        }
    } else if out.iter().filter(|t| t.deferred_key.is_none()).count() < 64 {
        out.push(track);
    }
}

// A server may shorten the containing player's lifetime, never extend it.
// Accept only absolute Unix seconds. The host checks the clock.
fn expiry(node: &Node, parent: Option<u64>) -> Option<Option<u64>> {
    let mut end = parent;
    for attr in ["expires", "data-expiry", "data-expires", "data-expires-at"] {
        if let Some(value) = node.attr(attr) {
            let seconds = value.parse::<u64>().ok()?;
            if !(1..=253_402_300_799).contains(&seconds) || seconds.to_string() != value {
                return None;
            }
            end = Some(end.map_or(seconds, |outer| outer.min(seconds)));
        }
    }
    Some(end)
}

fn clear(node: &Node) -> bool {
    ["title", "class", "aria-label", "label"].iter()
        .all(|key| node.attr(key).is_none_or(|v| !excluded(&v)))
}

fn direct(page: &str, raw: &str) -> Option<String> {
    if raw.starts_with("//") || raw.contains(['?', '#', '%', '@', '\\']) || excluded(raw)
        || raw.split('/').any(|s| matches!(s, "." | ".."))
    {
        return None;
    }
    let url = web::direct_url(page, raw)?;
    (!reference::named(&url)).then_some(url)
}

fn file(
    node: &Node, page: &str, name: &str, caption: bool, parent: Option<u64>,
) -> Option<Track> {
    if !clear(node) { return None; }
    let url = direct(page, &node.attr("src")?)?;
    let mime = node.attr("type");
    let mut hash = DefaultHasher::new();
    hash.write(url.as_bytes());
    let id = format!("{:x}", hash.finish());
    let mut track = if caption {
        if !matches!(node.attr("kind").as_deref(), Some("subtitles" | "captions") | None) {
            return None;
        }
        let mut cc = media::caption(&url, &node.attr("srclang")?, mime.as_deref())?;
        cc.key.push_str(&format!(":{id}"));
        cc
    } else {
        let label = node.attr("label").or_else(|| node.attr("title")).unwrap_or_default();
        let quality = ["size", "data-quality", "res"].iter().filter_map(|key| node.attr(key))
            .find_map(|s| media::quality(&s).or_else(|| s.parse().ok().filter(|v| (1..=65536).contains(v))))
            .or_else(|| media::quality(&label));
        let (audio, multi) = media::audio_hint(&label);
        let mut video = media::video(&url, mime.as_deref(), name, quality, None, audio, &id)?;
        if multi { video.edition = Some("Multi Audio".into()); }
        video
    };
    track.expires_at = expiry(node, parent)?;
    Some(track)
}

fn nodes(root: &Node, selector: &str, left: &mut usize) -> Result<Vec<Node>> {
    let nodes = root.select(selector).map_err(|_| Failure::InvalidResponse)?;
    *left = left.checked_sub(nodes.len()).ok_or(Failure::InvalidResponse)?;
    Ok(nodes)
}

// Order is the upstream precedence for one iframe's lazy-loading attributes.
// A rejected preferred URL never causes a different attribute to be tried.
fn frame(
    raw: &str, label: &str, edition: Edition<'_>, expires_at: Option<u64>,
) -> Option<Track> {
    if excluded(raw) || excluded(label) { return None; }
    let mut track = reference::frame_for(raw, edition)?;
    media::describe_choice(&mut track, label, "Multi Audio");
    track.expires_at = expires_at;
    Some(track)
}

pub fn collect(
    body: &str, page: &str, name: &str, edition: Edition<'_>,
    containers: &str, attributes: &[&str], out: &mut Vec<Track>,
) -> Result<()> {
    let root = Node::parse(body).map_err(|_| Failure::InvalidResponse)?;
    let routing = routing::ROUTING.supported();
    let mut left = 128;
    for container in containers.split(", ") {
        for player in nodes(&root, &format!("{container}{CLEAR}"), &mut left)? {
            let Some(until) = expiry(&player, None) else { continue };
            if !clear(&player) { continue; }
            for video in nodes(&player, &format!("video{CLEAR}"), &mut left)? {
                let Some(end) = expiry(&video, until) else { continue };
                if !clear(&video) { continue; }
                // HTML's src takes precedence over nested fallback sources.
                let mut offered = false;
                if video.attr("src").is_some() {
                    if let Some(track) = file(&video, page, name, false, end) {
                        add(out, track);
                        offered = true;
                    }
                } else {
                    for source in nodes(&video, &format!("source[src]{CLEAR}"), &mut left)? {
                        if let Some(track) = file(&source, page, name, false, end) {
                            add(out, track);
                            offered = true;
                        }
                    }
                }
                if offered {
                    for cc in nodes(&video, &format!("track[srclang][src]{CLEAR}"), &mut left)? {
                        if let Some(track) = file(&cc, page, name, true, end) {
                            add(out, track);
                        }
                    }
                }
            }
            if !routing { continue; }
            for node in nodes(&player, &format!("iframe{CLEAR}"), &mut left)? {
                let Some(end) = expiry(&node, until) else { continue };
                if !clear(&node) { continue; }
                let Some(url) = attributes.iter().filter_map(|field| node.attr(field))
                    .find(|s| !s.trim().is_empty()) else { continue };
                let title = node.attr("title").unwrap_or_default();
                if let Some(track) = frame(url.trim(), &title, edition, end) {
                    add(out, track);
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_is_never_promoted_to_a_file_and_expiry_never_moves_later() {
        let series = Edition::series();
        assert!(frame("https://elsewhere.example.org/movie.mp4", "", series, None).is_none());
        let url = "https://sendvid.com/embed/River456";
        assert!(direct("https://example.org/", url).is_none());
        assert!(frame(url, "trailer", series, None).is_none());
        let mut offers = Vec::new();
        for end in [Some(1_900_000_001), None, Some(1_900_000_000)] {
            add(&mut offers, frame(url, "720p", series, end).unwrap());
        }
        assert_eq!(offers.len(), 1);
        assert_eq!(offers[0].expires_at, Some(1_900_000_000));
    }
}
