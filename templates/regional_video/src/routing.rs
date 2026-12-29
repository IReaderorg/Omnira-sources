// SPDX-License-Identifier: Apache-2.0
//! The published SDK 0.1.1 has direct-only link collectors. A single
//! reviewed resolver handoff uses a separate content page, never Links.
use crate::web::Result;
use omnira_source_sdk::{
    capabilities::{Failure, Feature},
    content::{Page, Request, Track},
    templates::media::Edition,
};

pub const ROUTING: Feature = Feature::new("host.extractor_routing", 1);

fn opaque(word: &str) -> bool {
    !matches!(word, "" | "." | "..")
        && word.len() <= 246
        && word.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
}

fn valid_host(host: &str) -> bool {
    host.len() <= 253 && host.contains('.')
        && host.rsplit('.').next().is_some_and(|s| {
            s.len() >= 2 && s.bytes().all(|b| b.is_ascii_lowercase())
                && !matches!(s, "internal" | "local" | "localhost" | "home" | "lan" | "onion"
                    | "invalid" | "test" | "arpa")
        })
        && host.split('.').all(|s| {
            !s.is_empty() && s.len() <= 63 && !s.starts_with('-') && !s.ends_with('-')
                && s.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        })
}

fn reference(value: &str) -> bool {
    if value.len() > 256 {
        return false;
    }
    let Some((target, rest)) = value.strip_prefix("extract/").and_then(|v| v.split_once('/'))
        else { return false };
    if target == "host" {
        return rest.split_once('/').is_some_and(|(host, asset)| valid_host(host) && opaque(asset));
    }
    target.len() <= 120 && opaque(target) && target.as_bytes()[0].is_ascii_alphanumeric()
        && opaque(rest)
}

/// The selected page contains the path. This function never constructs
/// or rewrites a provider URL. The caller supplies the approved host from
/// its own fixed registry, not an arbitrary origin from the document.
pub fn file_link(origin: &str, url: &str) -> Option<String> {
    let path = url.strip_prefix(origin)?.strip_prefix('/')?;
    let (prefix, id) = path.split_once('/')?;
    if !matches!(prefix, "file" | "drive" | "d" | "video") || !(3..=96).contains(&id.len())
        || !id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        || !id.bytes().any(|b| b.is_ascii_alphanumeric())
        || id.to_ascii_lowercase().split(['-', '_']).any(|part| matches!(
            part,
            "private" | "premium" | "locked" | "paid" | "login" | "logout" | "registration"
                | "register" | "access" | "secret" | "session" | "account" | "auth" | "oauth"
                | "user" | "admin" | "password" | "token" | "invite" | "billing" | "trial"
                | "xxx" | "adult" | "explicit" | "nsfw" | "trailer" | "preview" | "teaser"
                | "sample" | "drm" | "encrypted" | "license"
        ))
    {
        return None;
    }
    Some(format!("csx1.{prefix}.{id}"))
}

/// Call only for a listed, exact origin and an item validated by that site's
/// grammar. The host confers no permissions until the reader approves it.
pub fn by_origin(key: &str, label: &str, origin: &str, asset: &str) -> Result<Track> {
    let host = origin.strip_prefix("https://").ok_or(Failure::Permission)?;
    let value = format!("extract/host/{host}/{asset}");
    if !opaque(key) || key == "handoff" || !valid_host(host) || !opaque(asset)
        || !reference(&value) || crate::media::label(label).is_none()
    {
        return Err(Failure::Permission);
    }
    let mut track = Track::deferred(key, "video", label, value);
    track.server = Some(label.to_owned());
    track.seekable = true;
    Ok(track)
}

/// For a selected installed extractor or a selected built-in with the
/// negotiated feature. Preserve the caller's selected movie/series/anime
/// shape. Discard no direct siblings to construct a mixed handoff.
pub fn handoff(request: &Request, edition: Edition<'_>, track: Track) -> Result<Page> {
    let (key, cursor) = request.extraction()?;
    if cursor.is_some() || !opaque(key) || key.starts_with("links.v1.svc.")
        || !matches!(edition.work_kind, "movie" | "series" | "anime")
        || edition.primary != "video" || track.kind != "video"
        || !opaque(&track.key) || track.key == "handoff" || track.url.is_some()
        || track.cast || track.download || track.expires_at.is_some()
        || crate::media::label(&track.label).is_none()
    {
        return Err(Failure::Permission);
    }
    let value = track.deferred_key.filter(|v| reference(v)).ok_or(Failure::Permission)?;
    if !ROUTING.supported() {
        return Err(Failure::Unavailable);
    }
    let label = track.label;
    let mut next = Track::deferred(&track.key, "video", &label, value);
    next.server = Some(label.clone());
    next.seekable = track.seekable;
    let segment = edition.segment("handoff", vec![next]);
    let part = edition.part("selection", &label, vec![segment]);
    Ok(edition.work(key, &label, vec![part]).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn service_and_public_host_references_are_both_strictly_scoped() {
        assert!(reference("extract/org.omnira.en.sendnowpublic/public1.River09"));
        let t = by_origin("film-3", "File", "https://files.example.org", "csx1.file.River09")
            .expect("valid public file reference");
        assert_eq!(t.deferred_key.as_deref(), Some("extract/host/files.example.org/csx1.file.River09"));
        assert!(t.url.is_none() && !t.download && !t.cast);
        for v in [
            "extract/org.omnira.en.sendnowpublic/https://files.example.org/item",
            "extract/host/files.example.org/../secret", "extract/host/127.0.0.1/asset",
            "extract/host/files.example.org:8443/asset", "extract/host/LOCAL/asset",
            "extract/host/files.example.org/asset?x=1", "extract/host/public.example.org/",
            "extract/host/files.example.org/.", "extract/host/files.example.org/a/b",
        ] {
            assert!(!reference(v));
        }
        assert!(!reference(&format!("extract/org.omnira.one/{}", "x".repeat(240))));
        assert!(by_origin("handoff", "File", "https://files.example.org", "asset").is_err());
    }
}
