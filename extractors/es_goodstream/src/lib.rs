// SPDX-License-Identifier: GPL-3.0-or-later
//! Public, directly linked player documents only. No second site request,
//! frame navigation, session, header substitution or script evaluation.
use europe_video::{Fail, Result as Lookup, get};
use omnira_regional_video::{media, web};
use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{Capability, HTML_ROWS, RESOLVE, UTILITIES},
    content::{Page, Request, Track},
    protocol::SourceManifest,
    templates::{extractor, media::Edition, playback::Links},
};

const BASE: &str = "https://goodstream.one";
const NAME: &str = "Goodstream";

#[derive(Default)]
struct Player;
omnira_source_sdk::export_extended_source!(Player);

impl Source for Player {
    omnira_source_sdk::extractor_catalog!();

    fn manifest(&self) -> SourceManifest {
        SourceManifest {
            id: "org.omnira.es.goodstream".into(), name: NAME.into(), lang: "es".into(),
            version: 2, nsfw: false, base_urls: vec![BASE.into()], supports_latest: false,
            description: "Listas HLS declaradas en el reproductor público. Sin ejecutar scripts.".into(),
        }
    }
}

// Reverse only the exact route supplied by the catalog. A caller cannot
// nominate a server, an arbitrary directory or a query.
fn target(key: &str) -> Lookup<String> {
    let (mode, slug) = key.split_once('.').ok_or(Fail::Permission)?;
    if !(1..=128).contains(&slug.len())
        || !slug.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
    {
        return Err(Fail::Permission);
    }
    let route = match mode {
        "p" => slug.to_owned(),
        "h" => format!("{slug}.html"),
        "e" => format!("embed/{slug}"),
        _ => return Err(Fail::Permission),
    };
    web::route(&route).map_err(|_| Fail::Permission)?;
    Ok(format!("{BASE}/{route}"))
}

fn track(url: &str, height: Option<u32>) -> Lookup<Track> {
    if !url.strip_prefix(BASE).is_some_and(|path| path.starts_with('/') && !path.starts_with("//")) {
        return Err(Fail::Permission);
    }
    media::video(url, None, NAME, height, None, None, "main").ok_or(Fail::Unavailable)
}

// Only passive player data is accepted. Each literal row must have one file.
// Unknown attributes, concatenations, duplicate fields and packed scripts fail.
fn quoted(input: &str) -> Lookup<(&str, &str)> {
    let input = input.trim_start();
    let Some(quote @ ('"' | '\'')) = input.chars().next() else { return Err(Fail::Unavailable) };
    let (raw, rest) = input[1..].split_once(quote).ok_or(Fail::InvalidResponse)?;
    if raw.contains(['\\', '{', '}', '\n', '\r']) { return Err(Fail::InvalidResponse); }
    Ok((raw, rest.trim_start()))
}

fn row(input: &str) -> Lookup<(&str, Option<u32>, &str)> {
    let mut input = input.strip_prefix('{').ok_or(Fail::Unavailable)?.trim_start();
    let (mut file, mut label, mut mime) = (None, None, None);
    loop {
        let (key, rest) = input.split_once(':').ok_or(Fail::InvalidResponse)?;
        let (value, rest) = quoted(rest)?;
        let slot = match key.trim() {
            "file" | "\"file\"" | "'file'" => &mut file,
            "label" | "\"label\"" | "'label'" => &mut label,
            "type" | "\"type\"" | "'type'" => &mut mime,
            _ => return Err(Fail::Permission),
        };
        if slot.replace(value).is_some() { return Err(Fail::InvalidResponse); }
        if let Some(rest) = rest.strip_prefix('}') {
            if !matches!(mime, None | Some("hls" | "application/vnd.apple.mpegurl" | "application/x-mpegurl")) {
                return Err(Fail::Unavailable);
            }
            return Ok((file.ok_or(Fail::InvalidResponse)?, label.and_then(media::quality), rest.trim_start()));
        }
        input = rest.strip_prefix(',').ok_or(Fail::InvalidResponse)?.trim_start();
    }
}

fn entries(script: &str) -> Lookup<Option<Links>> {
    let Some((left, right)) = script.split_once("sources") else { return Ok(None) };
    if !left.trim_end().ends_with(['{', ',']) { return Ok(None); }
    if script.len() > 64 * 1024 || right.contains("sources") { return Err(Fail::InvalidResponse); }
    let lower = script.to_ascii_lowercase();
    if ["widevine", "encrypted", "protected", "drm", "license", "headers", "cookie", "eval(",
        "referer", "referrer", "preview", "requireslogin", "premium", "trailer", "authorization"]
        .iter().any(|v| lower.contains(*v))
    {
        return Err(Fail::Permission);
    }
    let mut pending = right.trim_start().strip_prefix(':').and_then(|s| s.trim_start().strip_prefix('['))
        .ok_or(Fail::Unavailable)?.trim_start();
    let mut links = Links::default();
    for _ in 0..16 {
        let (file, quality, tail) = row(pending)?;
        let asset = track(file, quality)?;
        if asset.format.as_deref() != Some("hls") { return Err(Fail::Unavailable); }
        if !links.add(asset)? { return Err(Fail::InvalidResponse); }
        if let Some(rest) = tail.strip_prefix(']') {
            if !rest.trim_start().starts_with([',', '}']) { return Err(Fail::InvalidResponse); }
            return Ok(Some(links));
        }
        pending = tail.strip_prefix(',').ok_or(Fail::InvalidResponse)?.trim_start();
    }
    Err(Fail::InvalidResponse)
}

fn extract(document: &str) -> Lookup<Links> {
    let mut chosen = None;
    for row in web::rows(document, "script:not([src])", &[("", "")], 64)? {
        if let Some(script) = web::field(&row, 0)
            && let Some(links) = entries(script)?
            && chosen.replace(links).is_some()
        {
            return Err(Fail::InvalidResponse);
        }
    }
    chosen.ok_or(Fail::Unavailable)
}

#[cfg(test)]
mod data_tests {
    use super::*;

    #[test]
    fn only_an_explicit_literal_playlist_is_eligible() {
        let src = format!("{BASE}/media/unit.m3u8");
        assert!(entries(&format!("{{sources: [{{file: '{src}'}}]}}")).unwrap().is_some());
        for bad in [
            format!("{{sources: [{{file: '{src}'+extra}}]}}"),
            format!("{{sources: [{{file: '{src}'}}],drm:true}}"),
            format!("{{sources: [{{file:'{src}',file:'{src}'}}]}}"),
            "{sources: [{file: unknown}]}".into(),
        ] { assert!(entries(&bad).is_err()); }
    }
}

impl ExtendedSource for Player {
    fn capabilities(&self) -> Vec<Capability> {
        let mut features = extractor::required();
        features.extend([RESOLVE.required(), UTILITIES.required(), HTML_ROWS.required()]);
        features
    }

    fn resolve(&self, request: &Request) -> Lookup<Page> {
        extractor::respond(request, |key, cursor| {
            if cursor.is_some() { return Err(Fail::Stale); }
            let document = get(&target(key)?)?;
            let links = extract(&document)?;
            let edition = Edition::video();
            let part = edition.part("selection", NAME, vec![links.segment(edition, "renditions")?]);
            Ok(edition.work(key, NAME, vec![part]).into())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_relative_public_embed_ids_round_trip() {
        assert_eq!(target("e.Sample_4").unwrap(), format!("{BASE}/embed/Sample_4"));
        assert_eq!(target("h.embed-X").unwrap(), format!("{BASE}/embed-X.html"));
        for key in ["p.admin", "p.id?x", "h.a.html", "e...", "e.x/y", "http.a", "e.."] {
            assert!(target(key).is_err());
        }
    }

    #[test]
    fn origin_confusion_and_html_links_do_not_become_video() {
        for path in ["@other.example.org/video.mp4", ".invalid/video.mp4", "//other/video.mp4", "/player.html"] {
            assert!(track(&format!("{BASE}{path}"), None).is_err());
        }
        let asset = track(&format!("{BASE}/movies/a.m3u8"), None).unwrap();
        assert!(asset.adaptive && !asset.download && !asset.cast);
    }
}
