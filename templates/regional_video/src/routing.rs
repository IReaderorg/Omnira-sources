// SPDX-License-Identifier: Apache-2.0
//! SDK 0.1.1 link collectors accept only direct files. The public content
//! page wire also supports reviewed standalone services when negotiated.
use crate::web::Result;
use omnira_source_sdk::{
    capabilities::{Failure, Feature},
    content::{Page, Request, Track},
    templates::media::Edition,
};

pub const ROUTING: Feature = Feature::new("host.extractor_routing", 1);
pub const CHOICES: Feature = Feature::new("host.extractor_choices", 1);

fn opaque(word: &str) -> bool {
    !matches!(word, "" | "." | "..")
        && word.len() <= 246
        && word
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
}

fn valid_host(host: &str) -> bool {
    host.len() <= 253
        && host.contains('.')
        && host.rsplit('.').next().is_some_and(|s| {
            s.len() >= 2
                && s.bytes().all(|b| b.is_ascii_lowercase())
                && !matches!(
                    s,
                    "internal"
                        | "local"
                        | "localhost"
                        | "home"
                        | "lan"
                        | "onion"
                        | "invalid"
                        | "test"
                        | "arpa"
                )
        })
        && host.split('.').all(|s| {
            !s.is_empty()
                && s.len() <= 63
                && !s.starts_with('-')
                && !s.ends_with('-')
                && s.bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        })
}

fn reference(value: &str) -> bool {
    if value.len() > 256 {
        return false;
    }
    let Some((target, rest)) = value
        .strip_prefix("extract/")
        .and_then(|v| v.split_once('/'))
    else {
        return false;
    };
    if target == "host" {
        return rest
            .split_once('/')
            .is_some_and(|(host, asset)| valid_host(host) && opaque(asset));
    }
    target.len() <= 120
        && opaque(target)
        && target.as_bytes()[0].is_ascii_alphanumeric()
        && opaque(rest)
}

/// The selected page contains the path. This function never constructs
/// or rewrites a provider URL. The caller supplies the approved host from
/// its own fixed registry, not an arbitrary origin from the document.
pub fn file_link(origin: &str, url: &str) -> Option<String> {
    let path = url.strip_prefix(origin)?.strip_prefix('/')?;
    let (prefix, id) = path.split_once('/')?;
    if !matches!(prefix, "file" | "drive" | "d" | "video") || !public_id(id) {
        return None;
    }
    Some(format!("csx1.{prefix}.{id}"))
}

/// Only an individual public file ID, never a URL, route or account selector.
pub fn public_id(id: &str) -> bool {
    (3..=96).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        && id.bytes().any(|b| b.is_ascii_alphanumeric())
        && !id.to_ascii_lowercase().split(['-', '_']).any(|part| {
            matches!(
                part,
                "private"
                    | "premium"
                    | "locked"
                    | "paid"
                    | "login"
                    | "logout"
                    | "registration"
                    | "register"
                    | "access"
                    | "secret"
                    | "session"
                    | "account"
                    | "auth"
                    | "oauth"
                    | "user"
                    | "admin"
                    | "password"
                    | "token"
                    | "invite"
                    | "billing"
                    | "trial"
                    | "xxx"
                    | "adult"
                    | "explicit"
                    | "nsfw"
                    | "trailer"
                    | "preview"
                    | "teaser"
                    | "sample"
                    | "drm"
                    | "encrypted"
                    | "license"
            )
        })
}

/// Only encode a real anchor from a selected item. Some public link pages
/// have a single slug instead of a file prefix. Keep its exact path shape,
/// including the trailing slash, without passing a URL to another service.
pub fn relay_link(origin: &str, url: &str) -> Option<String> {
    if !valid_host(origin.strip_prefix("https://")?) {
        return None;
    }
    if let Some(asset) = file_link(origin, url) {
        return Some(asset);
    }
    let path = url.strip_prefix(origin)?.strip_prefix('/')?;
    let (shape, slug) = if let Some(slug) = path.strip_suffix('/') {
        ("d", slug)
    } else if let Some(slug) = path.strip_suffix(".html") {
        ("h", slug)
    } else {
        ("p", path)
    };
    if !public_id(slug)
        || slug.to_ascii_lowercase().split(['-', '_']).any(|s| {
            matches!(
                s,
                "register"
                    | "sign"
                    | "signup"
                    | "signin"
                    | "settings"
                    | "invite"
                    | "profile"
                    | "subscribe"
                    | "payment"
                    | "dashboard"
                    | "api"
                    | "admin"
                    | "hidden"
                    | "captcha"
                    | "redirect"
                    | "callback"
                    | "verify"
                    | "wordpress"
                    | "wp"
                    | "support"
                    | "privacy"
                    | "contact"
                    | "about"
                    | "search"
                    | "home"
                    | "category"
                    | "post"
                    | "archive"
                    | "download"
                    | "confirm"
                    | "access"
                    | "reset"
                    | "trial"
                    | "unlock"
            )
        })
    {
        return None;
    }
    Some(format!("relay1.{shape}.{slug}"))
}

/// Inverse of relay_link, scoped to an already selected guest origin.
/// Re-encoding rejects extra delimiters or an alternative representation.
pub fn relay_page(origin: &str, key: &str) -> Result<String> {
    let (form, tail) = key.split_once('.').ok_or(Failure::Permission)?;
    let (shape, id) = tail.split_once('.').ok_or(Failure::Permission)?;
    let page = match (form, shape) {
        ("relay1", "p") => format!("{origin}/{id}"),
        ("relay1", "d") => format!("{origin}/{id}/"),
        ("relay1", "h") => format!("{origin}/{id}.html"),
        ("csx1", "file" | "video" | "drive" | "d") => format!("{origin}/{shape}/{id}"),
        _ => return Err(Failure::Permission),
    };
    if relay_link(origin, &page).as_deref() != Some(key) {
        return Err(Failure::Permission);
    }
    Ok(page)
}

/// Call only for a listed, exact origin and an item validated by that site's
/// grammar. The host confers no permissions until the reader approves it.
pub fn by_origin(key: &str, label: &str, origin: &str, asset: &str) -> Result<Track> {
    let host = origin.strip_prefix("https://").ok_or(Failure::Permission)?;
    let value = format!("extract/host/{host}/{asset}");
    if !opaque(key)
        || key == "handoff"
        || !valid_host(host)
        || !opaque(asset)
        || !reference(&value)
        || crate::media::label(label).is_none()
    {
        return Err(Failure::Permission);
    }
    let mut track = Track::deferred(key, "video", label, value);
    track.server = Some(label.to_owned());
    track.seekable = true;
    Ok(track)
}

/// Return the direct files and individual service choices read for a single
/// selected episode. Never fetch or merge a different episode in this helper.
/// A host supporting only the original contract keeps the direct files, or
/// one unambiguous service when there are no such files.
pub fn selected(
    request: &Request,
    edition: Edition<'_>,
    label: &str,
    tracks: Vec<Track>,
) -> Result<Page> {
    let routing = tracks.iter().any(|track| track.deferred_key.is_some()) && ROUTING.supported();
    let choices = routing && tracks.len() > 1 && CHOICES.supported();
    assemble(request, edition, label, tracks, routing, choices)
}

pub fn handoff(request: &Request, edition: Edition<'_>, track: Track) -> Result<Page> {
    if track.deferred_key.is_none() {
        return Err(Failure::Permission);
    }
    let label = track.label.clone();
    selected(request, edition, &label, vec![track])
}

fn proposal(track: Track) -> Result<Track> {
    if !opaque(&track.key)
        || track.url.is_some()
        || track.kind != "video"
        || crate::media::label(&track.label).is_none()
        || track
            .server
            .as_deref()
            .is_some_and(|s| crate::media::label(s).is_none())
        || track
            .language
            .as_deref()
            .is_some_and(|s| crate::media::language(s).is_none())
        || track
            .edition
            .as_deref()
            .is_some_and(|s| s.len() > 64 || s.contains([':', '/', '?']))
    {
        return Err(Failure::Permission);
    }
    let value = track
        .deferred_key
        .filter(|v| reference(v))
        .ok_or(Failure::Permission)?;
    let mut next = Track::deferred(&track.key, "video", &track.label, value);
    next.server = track.server.or(Some(track.label));
    next.seekable = track.seekable;
    next.expires_at = track.expires_at;
    next.language = track.language;
    next.edition = track.edition;
    Ok(next)
}

fn assemble(
    request: &Request,
    edition: Edition<'_>,
    title: &str,
    tracks: Vec<Track>,
    routing: bool,
    choices: bool,
) -> Result<Page> {
    use omnira_source_sdk::templates::{extractor, playback::Links};
    use std::collections::BTreeSet;

    let (key, cursor) = request.extraction()?;
    if cursor.is_some()
        || !opaque(key)
        || key.starts_with("links.v1.svc.")
        || !matches!(edition.work_kind, "movie" | "series" | "anime")
        || edition.primary != "video"
        || title.trim().is_empty()
        || title.len() > 256
    {
        return Err(Failure::Permission);
    }
    let mut keys = BTreeSet::new();
    let mut services = Vec::new();
    let mut direct = Vec::new();
    for track in tracks {
        if track.cast || track.download {
            return Err(Failure::Permission);
        }
        if matches!(track.key.as_str(), "selection" | "handoff" | "renditions")
            || !keys.insert(track.key.clone())
        {
            return Err(Failure::InvalidResponse);
        }
        if track.deferred_key.is_some() {
            services.push(proposal(track)?);
        } else {
            if !matches!(track.kind.as_str(), "video" | "subtitle")
                || track.key.is_empty()
                || track.key.len() > 256
                || track.label.trim().is_empty()
                || track.label.len() > 256
                || track
                    .url
                    .as_deref()
                    .is_none_or(|s| !s.starts_with("https://") || s.len() > 4096)
                || direct.len() >= 64
            {
                return Err(Failure::InvalidResponse);
            }
            direct.push(track);
        }
    }

    let has_video = direct.iter().any(|v| v.kind == "video");
    if !routing || !choices {
        if has_video {
            services.clear();
        } else if routing && services.len() == 1 {
            // Legacy handoff has no slots for unrelated or orphan captions.
            direct.clear();
        } else {
            return Err(Failure::Unavailable);
        }
    }
    // Keep direct renditions in their original order. Additional mirrors
    // never displace a working track or an attached caption.
    services.truncate(16.min(64 - direct.len()));
    if services.is_empty() {
        return extractor::respond(request, |work, _| {
            let mut links = Links::default();
            for track in direct {
                links.add(track)?;
            }
            let segment = links.segment(edition, "renditions")?;
            let part = edition.part("selection", title, vec![segment]);
            Ok(edition.work(work, title, vec![part]).into())
        });
    }
    if services.len() == 1 && direct.is_empty() {
        let label = services[0].label.clone();
        let segment = edition.segment("handoff", services);
        let part = edition.part("selection", &label, vec![segment]);
        return Ok(edition.work(key, &label, vec![part]).into());
    }
    direct.extend(services);
    let segment = edition.segment("renditions", direct);
    let part = edition.part("selection", title, vec![segment]);
    Ok(edition.work(key, title, vec![part]).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn service_and_public_host_references_are_both_strictly_scoped() {
        assert!(reference(
            "extract/org.omnira.en.sendnowpublic/public1.River09"
        ));
        let t = by_origin(
            "film-3",
            "File",
            "https://files.example.org",
            "csx1.file.River09",
        )
        .expect("valid public file reference");
        assert_eq!(
            t.deferred_key.as_deref(),
            Some("extract/host/files.example.org/csx1.file.River09")
        );
        assert!(t.url.is_none() && !t.download && !t.cast);
        for v in [
            "extract/org.omnira.en.sendnowpublic/https://files.example.org/item",
            "extract/host/files.example.org/../secret",
            "extract/host/127.0.0.1/asset",
            "extract/host/files.example.org:8443/asset",
            "extract/host/LOCAL/asset",
            "extract/host/files.example.org/asset?x=1",
            "extract/host/public.example.org/",
            "extract/host/files.example.org/.",
            "extract/host/files.example.org/a/b",
        ] {
            assert!(!reference(v));
        }
        assert!(!reference(&format!(
            "extract/org.omnira.one/{}",
            "x".repeat(240)
        )));
        assert!(by_origin("handoff", "File", "https://files.example.org", "asset").is_err());
    }

    #[test]
    fn one_published_anchor_retains_its_exact_public_shape() {
        let origin = "https://files.example.org";
        for (path, key) in [
            ("River09", "relay1.p.River09"),
            ("River09/", "relay1.d.River09"),
            ("River09.html", "relay1.h.River09"),
            ("file/River09", "csx1.file.River09"),
        ] {
            assert_eq!(
                relay_link(origin, &format!("{origin}/{path}")).as_deref(),
                Some(key)
            );
            assert_eq!(
                relay_page(origin, key).expect("listed public link"),
                format!("{origin}/{path}")
            );
        }
        for path in [
            "",
            "River09?x=1",
            "../River09",
            "River09/login",
            "login",
            "wp-admin",
            "private-item",
            "oauth",
            "River09.js",
            "River%2f09",
            "River09//",
            "api/name",
        ] {
            assert!(relay_link(origin, &format!("{origin}/{path}")).is_none());
        }
    }

    fn server(n: usize) -> Track {
        let mut item = by_origin(
            &format!("server-{n}"),
            "Mirror",
            "https://files.example.org",
            &format!("csx1.file.River{n}"),
        )
        .expect("explicit public reference");
        item.expires_at = Some(1_900_000_000);
        item
    }

    fn track() -> Track {
        Track::file(
            "direct",
            "video",
            "720p",
            "https://cdn.example.org/quiet.mp4".into(),
        )
    }

    fn request() -> Request {
        Request {
            work_key: "links.v1.builtin.demo.series.s1e3".into(),
            ..Request::default()
        }
    }

    #[test]
    fn negotiated_choices_keep_direct_video_caption_and_reviewable_mirrors() {
        let caption = Track::file(
            "cc",
            "subtitle",
            "en",
            "https://cc.example.org/quiet.vtt".into(),
        );
        let rows = vec![server(1), track(), caption, server(2)];
        let p = assemble(&request(), Edition::series(), "Title", rows, true, true)
            .expect("selected alternatives");
        assert_eq!(p.work.key, request().work_key);
        assert!(p.next_cursor.is_none());
        let part = &p.work.parts[0];
        assert_eq!(part.key, "selection");
        let tracks = &part.segments[0].tracks;
        assert_eq!(
            tracks.iter().map(|t| t.key.as_str()).collect::<Vec<_>>(),
            ["direct", "cc", "server-1", "server-2"]
        );
        assert_eq!(tracks[2].expires_at, Some(1_900_000_000));
        assert!(tracks[2].url.is_none() && !tracks[2].cast && !tracks[2].download);
    }

    #[test]
    fn legacy_clients_keep_direct_or_single_handoff_without_choosing_among_servers() {
        let direct = assemble(
            &request(),
            Edition::movie(),
            "Title",
            vec![server(1), track(), server(2)],
            true,
            false,
        )
        .expect("legacy direct");
        assert_eq!(direct.work.parts[0].segments[0].tracks.len(), 1);
        assert_eq!(direct.work.parts[0].segments[0].tracks[0].key, "direct");
        let single = assemble(
            &request(),
            Edition::movie(),
            "Title",
            vec![server(1)],
            true,
            false,
        )
        .expect("single review");
        assert_eq!(single.work.parts[0].segments[0].key, "handoff");
        for (routing, choices) in [(false, false), (true, false), (false, true)] {
            assert!(matches!(
                assemble(
                    &request(),
                    Edition::movie(),
                    "Title",
                    vec![server(1), server(2)],
                    routing,
                    choices
                ),
                Err(Failure::Unavailable)
            ));
        }
    }

    #[test]
    fn no_cross_scope_duplicate_or_rights_broadening() {
        let mut q = request();
        let offer =
            |req: &Request, rows| assemble(req, Edition::anime(), "Title", rows, true, true);
        assert!(offer(&q, vec![server(1), server(1)]).is_err());
        let mut illegal = server(1);
        illegal.download = true;
        assert!(offer(&q, vec![track(), illegal]).is_err());
        let mut illegal = server(1);
        illegal.url = Some("https://files.example.org/another.mp4".into());
        assert!(offer(&q, vec![illegal]).is_err());
        assert_eq!(
            offer(&q, (0..17).map(server).collect())
                .expect("bounded")
                .work
                .parts[0]
                .segments[0]
                .tracks
                .len(),
            16
        );
        q.cursor = Some("more".into());
        assert!(offer(&q, vec![server(1)]).is_err());
        q.cursor = None;
        q.work_key = "links.v1.svc.private".into();
        assert!(offer(&q, vec![track(), server(1)]).is_err());
    }
}
