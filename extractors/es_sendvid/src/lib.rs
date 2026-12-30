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

const BASE: &str = "https://sendvid.com";
const NAME: &str = "Sendvid";

#[derive(Default)]
struct Player;
omnira_source_sdk::export_extended_source!(Player);

impl Source for Player {
    omnira_source_sdk::extractor_catalog!();

    fn manifest(&self) -> SourceManifest {
        SourceManifest {
            id: "org.omnira.es.sendvid".into(), name: NAME.into(), lang: "es".into(),
            version: 3, nsfw: false, base_urls: vec![BASE.into()], supports_latest: false,
            description: "Vídeo público del reproductor elegido. Solo archivos seguros del mismo origen.".into(),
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

fn extract(document: &str) -> Lookup<Links> {
    let denied = web::rows(document,
        "form[action*='login'], [data-private='true'], [data-protected='true'], [data-drm], [data-trailer='true'], [data-preview='true'], meta[property='og:restrictions:age']",
        &[("", "content")], 1)?;
    if !denied.is_empty() { return Err(Fail::Permission); }
    let rows = web::rows(document, "head meta[property='og:video:secure_url']", &[("", "content")], 2)?;
    let candidate = match rows.as_slice() {
        [] => return Err(Fail::Unavailable),
        [row] => web::field(row, 0).ok_or(Fail::InvalidResponse)?,
        _ => return Err(Fail::InvalidResponse),
    };
    let mut links = Links::default();
    links.add(track(candidate, None)?)?;
    Ok(links)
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
