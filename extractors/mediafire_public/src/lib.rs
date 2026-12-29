// SPDX-License-Identifier: Apache-2.0
//! Independent resolver for visibly linked public videos. The caller grants
//! only the file-page origin. The reader reviews the CDN before playback.
mod reference;

use omnira_regional_video::{
    media,
    web::{self, Result, field},
};
use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{Capability, Failure, HTML_ROWS, RESOLVE, UTILITIES},
    content::{Page, Request, Track},
    host::http,
    protocol::{HostHttpRequest, SourceManifest},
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
            version: 1,
            nsfw: false,
            base_urls: vec![BASE.to_owned()],
            supports_latest: false,
            description: "Resolve a selected public MediaFire video from its visible file button.".into(),
        }
    }
}

fn request_page(file: &PublicFile<'_>) -> Result<String> {
    let mut request = HostHttpRequest::get(&file.page);
    request.allow_redirects = false;
    request.use_cookies = false;
    let reply = http::request(&request).map_err(|code| match code.as_str() {
        "source.permission" => Failure::Permission,
        "source.verification" => Failure::Verification,
        "source.authentication" => Failure::Authentication,
        "source.subscription" => Failure::Subscription,
        "source.region" => Failure::Region,
        "source.rate_limited" => Failure::RateLimited,
        "source.removed" => Failure::Removed,
        "source.invalid_response" => Failure::InvalidResponse,
        "source.unavailable" => Failure::Unavailable,
        "source.stale" => Failure::Stale,
        _ => Failure::Network,
    })?;
    if reply.final_url != file.page {
        return Err(Failure::Permission);
    }
    if reply.headers.iter().any(|(k, v)| {
        k.eq_ignore_ascii_case("cf-mitigated") && v.eq_ignore_ascii_case("challenge")
    }) || reply.body.contains("<title>Just a moment...</title>")
        || reply.body.contains("challenges.cloudflare.com/turnstile")
    {
        return Err(Failure::Verification);
    }
    match reply.status {
        200 if (1..=2 * 1024 * 1024).contains(&reply.body.len()) => Ok(reply.body),
        200 => Err(Failure::InvalidResponse),
        401 => Err(Failure::Authentication),
        402 => Err(Failure::Subscription),
        300..=399 | 403 => Err(Failure::Permission),
        404 | 410 => Err(Failure::Removed),
        429 => Err(Failure::RateLimited),
        451 => Err(Failure::Region),
        _ => Err(Failure::Unavailable),
    }
}

fn direct(file: &PublicFile<'_>, href: &str, label: &str) -> Result<Track> {
    let (host, path) = href.strip_prefix("https://").and_then(|s| s.split_once('/'))
        .ok_or(Failure::Permission)?;
    let suffix = host.strip_prefix("download").and_then(|h| h.strip_suffix(".mediafire.com"))
        .ok_or(Failure::Permission)?;
    if suffix.len() > 6 || !suffix.bytes().all(|b| b.is_ascii_digit())
        || path.len() > 1024 || path.contains(['?', '#', '%', '\\'])
        || path.split('/').any(|part| part.is_empty() || matches!(part, "." | "..")
            || !part.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.')))
    {
        return Err(Failure::Permission);
    }
    let mut parts = path.rsplit('/');
    let name = parts.next().ok_or(Failure::InvalidResponse)?;
    if parts.next() != Some(file.id) || file.name.is_some_and(|expected| expected != name) {
        return Err(Failure::Stale);
    }
    if !reference::permitted_name(name) {
        return Err(Failure::Unavailable);
    }
    let quality = media::quality(name).or_else(|| media::quality(label)).or_else(|| {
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

fn selected(key: &str) -> Result<Page> {
    let file = reference::selected(key)?;
    let html = request_page(&file)?;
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
        &html, "a#downloadButton[href]:not([hidden]):not([disabled]):not([onclick]):not([aria-disabled=true])",
        &[("", "href"), ("", "")], 2,
    )?;
    let [button] = controls.as_slice() else { return Err(Failure::Unavailable) };
    let label = web::rows(&html, "div.dl-btn-label", &[("", "")], 1)?;
    let title = label.first().and_then(|v| field(v, 0))
        .or_else(|| field(button, 1)).unwrap_or_default();
    let track = direct(&file, field(button, 0).ok_or(Failure::Unavailable)?, title)?;
    let edition = Edition::video();
    let part = edition.part("selection", LABEL, vec![edition.segment("renditions", vec![track])]);
    Ok(edition.work(key, LABEL, vec![part]).into())
}

impl ExtendedSource for PublicMediaFire {
    fn capabilities(&self) -> Vec<Capability> {
        let mut list = extractor::required();
        list.extend([RESOLVE.required(), UTILITIES.required(), HTML_ROWS.required()]);
        list
    }

    fn resolve(&self, request: &Request) -> Result<Page> {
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
