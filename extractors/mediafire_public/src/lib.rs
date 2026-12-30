// SPDX-License-Identifier: Apache-2.0
//! Independent resolver for visibly linked public videos. The caller grants
//! only the file-page origin. The reader reviews the CDN before playback.
mod page;
mod reference;

use omnira_regional_video::{
    episode, media,
    web::{self, Result as WebResult, field},
};
use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{Capability, Failure, HTML_ROWS, RESOLVE, UTILITIES},
    content::{Page, Request, Track},
    protocol::SourceManifest,
    templates::{extractor, media::Edition},
};
use reference::{BASE, LABEL, PublicFile, SERVICE};

#[derive(Default)]
struct PublicMediaFire;
omnira_source_sdk::export_extended_source!(PublicMediaFire);

impl Source for PublicMediaFire {
    omnira_source_sdk::extractor_catalog!();

    fn manifest(&self) -> SourceManifest {
        SourceManifest {
            id: SERVICE.into(),
            name: LABEL.into(),
            lang: "en".into(),
            version: 3,
            nsfw: false,
            base_urls: vec![BASE.to_owned()],
            supports_latest: false,
            description: "Resolve a selected public MediaFire video from its visible file button."
                .into(),
        }
    }
}

fn direct(file: &PublicFile<'_>, href: &str, label: &str) -> WebResult<Track> {
    let (host, path) = href
        .strip_prefix("https://")
        .and_then(|s| s.split_once('/'))
        .ok_or(Failure::Permission)?;
    let suffix = host
        .strip_prefix("download")
        .and_then(|h| h.strip_suffix(".mediafire.com"))
        .ok_or(Failure::Permission)?;
    if suffix.len() > 6
        || !suffix.bytes().all(|b| b.is_ascii_digit())
        || path.len() > 1024
        || path.contains(['?', '#', '%', '\\'])
        || path.split('/').any(|part| {
            part.is_empty()
                || matches!(part, "." | "..")
                || !part
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.'))
        })
    {
        return Err(Failure::Permission);
    }
    let mut parts = path.rsplit('/');
    let name = parts.next().ok_or(Failure::InvalidResponse)?;
    if parts.next() != Some(file.id)
        || file.name.is_some_and(|expected| expected != name)
        || !episode::agrees((None, None), &[name, label])
    {
        return Err(Failure::Stale);
    }
    if !reference::permitted_name(name) {
        return Err(Failure::Unavailable);
    }
    let quality = media::quality(name)
        .or_else(|| media::quality(label))
        .or_else(|| {
            if name.ends_with("_h.mp4") {
                Some(720)
            } else if name.ends_with("_s.mp4") {
                Some(480)
            } else {
                None
            }
        });
    let mut track = media::video(href, None, LABEL, quality, None, None, file.id)
        .ok_or(Failure::Unavailable)?;
    track.seekable = true;
    Ok(track)
}

fn selected(key: &str) -> WebResult<Page> {
    let file = reference::selected(key)?;
    let html = page::request_page(BASE, &file.page)?;
    let locked = concat!(
        "form input[type=password],#downloadButton[data-scrambled-url],",
        "#downloadButton[data-drm],#downloadButton[data-license],",
        "#downloadButton[data-key],#downloadButton[data-encrypted],",
        "#downloadButton[data-referer],#downloadButton[data-headers]",
    );
    if !web::rows(&html, locked, &[("", "id")], 2)?.is_empty() {
        return Err(Failure::Permission);
    }
    let controls = web::rows(
        &html,
        "a#downloadButton[href]:not([hidden]):not([disabled]):not([onclick]):not([aria-disabled=true])",
        &[("", "href"), ("", "")],
        2,
    )?;
    let [button] = controls.as_slice() else {
        return Err(Failure::Unavailable);
    };
    let label = web::rows(&html, "div.dl-btn-label", &[("", "")], 1)?;
    let title = label
        .first()
        .and_then(|v| field(v, 0))
        .or_else(|| field(button, 1))
        .unwrap_or_default();
    let track = direct(&file, field(button, 0).ok_or(Failure::Unavailable)?, title)?;
    let edition = Edition::video();
    let part = edition.part(
        "selection",
        LABEL,
        vec![edition.segment("renditions", vec![track])],
    );
    Ok(edition.work(key, LABEL, vec![part]).into())
}

impl ExtendedSource for PublicMediaFire {
    fn capabilities(&self) -> Vec<Capability> {
        let mut list = extractor::required();
        list.extend([
            RESOLVE.required(),
            UTILITIES.required(),
            HTML_ROWS.required(),
        ]);
        list
    }

    fn resolve(&self, request: &Request) -> WebResult<Page> {
        extractor::respond(request, |key, cursor| {
            if cursor.is_some() {
                return Err(Failure::Unsupported);
            }
            selected(key)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_same_item_public_cdn_files_preserve_the_parent_rights() {
        let item = reference::selected("mf1f.River09.example_720p.webm").unwrap();
        let url = "https://download9.mediafire.com/public/River09/example_720p.webm";
        let track = direct(&item, url, "").unwrap();
        let anon = reference::selected("mf1.River09").unwrap();
        let stale = url.replace("example_720p", "Quiet.S01E08");
        assert!(matches!(
            direct(&anon, &stale, "Quiet S1E7"),
            Err(Failure::Stale)
        ));
        assert_eq!(track.format.as_deref(), Some("webm"));
        assert_eq!(track.label, "720p");
        assert!(!track.download && !track.cast);
        assert!(!track.key.contains("example_720p"));
        for other in [
            url.replace("download9.", "redirect."),
            url.replace(".com/", ".com.invalid/"),
            url.replace("River09", "River10"),
            url.replace("720p", "480p"),
            format!("{url}?other=1"),
        ] {
            assert!(direct(&item, &other, "").is_err());
        }
    }
}
