// SPDX-License-Identifier: Apache-2.0
//! One selected, independently approved public page. No session, hidden
//! input, redirect, client assertion or playlist request enters this code.
use crate::{
    SITE, page::request_page,
    routes::{Service, km_file, km_route},
};
use omnira_regional_video::{
    episode, media, players,
    routing::{CHOICES, ROUTING, selected},
    web::{self, Result, Row, field},
};
use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{Capability, Failure, HTML_ROWS, RESOLVE, UTILITIES},
    content::{Page, Request, Track},
    protocol::SourceManifest,
    templates::{extractor, media::Edition},
};
use std::hash::{DefaultHasher, Hasher};

macro_rules! public_control {
    ($element:literal) => {
        concat!(
            $element,
            ":not([hidden]):not([disabled]):not([onclick])",
            ":not([data-drm]):not([data-license]):not([data-key]):not([data-encrypted])",
            ":not([data-cookie]):not([data-headers]):not([data-referer])",
            ":not(.ad):not(.preview):not(.trailer):not(.premium)"
        )
    };
}

const PUBLIC: &str = concat!(public_control!(""), ":not([aria-disabled=true])");
// A single projection preserves the order of interleaved KMCloud mirrors.
// Project the ARIA flags as columns to stay within the host selector budget.
const MIRRORS: &str = concat!(public_control!("a[href]"), ",", public_control!("iframe[src]"));
const _: () = assert!(MIRRORS.len() <= 512);

#[derive(Default)]
pub struct PublicService;

impl Source for PublicService {
    omnira_source_sdk::extractor_catalog!();

    fn manifest(&self) -> SourceManifest {
        SourceManifest {
            id: SITE.source().into(),
            name: SITE.label().into(),
            lang: "en".into(),
            version: 1,
            nsfw: false,
            base_urls: vec![SITE.origin().into()],
            supports_latest: false,
            description: format!("Resolve a selected public {} file and its available tracks.", SITE.label()),
        }
    }
}

fn unsuitable(raw: &str) -> bool {
    raw.len() > 2048 || raw.contains("18+")
        || raw.to_ascii_lowercase().split(|c: char| !c.is_alphanumeric()).any(|word| {
            matches!(word, "adult" | "xxx" | "nsfw" | "unrated" | "uncensored" | "drm" | "teaser"
                | "locked" | "subscription" | "premium" | "trailer" | "sample" | "preview")
        })
}

fn public_url(base: &str, raw: &str) -> Option<String> {
    if unsuitable(raw) || raw.starts_with("//") || raw.contains(['?', '#', '%', '\\'])
        || raw.split('/').any(|s| matches!(s, "." | ".."))
    {
        return None;
    }
    web::direct_url(base, raw)
}

fn height(label: &str) -> Option<u32> {
    media::quality(label).or_else(|| {
        label.trim().parse::<u32>().ok().filter(|v| matches!(*v, 144 | 240 | 360 | 480 | 540 | 576
            | 720 | 1080 | 1440 | 2160))
    })
}

fn identity(url: &str) -> String {
    let mut hasher = DefaultHasher::new();
    hasher.write(url.as_bytes());
    format!("{:x}", hasher.finish())
}

fn media_rows(html: &str) -> Result<Vec<Row>> {
    let fields = &[
        ("", "src"), ("", "type"), ("", "res"), ("", "label"),
        ("", "size"), ("", "data-quality"), ("", "srclang"), ("", "kind"),
        ("", "lang"), ("", "data-language"),
    ];
    let videos = web::rows(html, "video", &[("", "id")], 2)?;
    if !videos.is_empty() {
        let visible = web::rows(html, &format!("video{PUBLIC}"), &[("", "id")], 2)?;
        if videos.len() != 1 || visible.len() != 1 {
            // An ambiguous pair of ordinary players cannot select a file.
            // Keep separately listed controls for this KMCloud item. Hidden
            // or protected players must never enable this fallback.
            if SITE == Service::KmCloud && videos.len() == 2 && visible.len() == 2
                && web::rows(html, concat!(
                    "video[data-drm],video[data-encrypted],video[data-headers],video[data-license],",
                    "video[data-key],video[data-cookie],video[data-referer],video[hidden]"
                ), &[("", "id")], 1)?.is_empty()
            {
                return Ok(Vec::new());
            }
            return Err(Failure::Unavailable);
        }
        let mut files = web::rows(
            html, &format!("video[src],video source[src]{PUBLIC}"), fields, 64,
        )?;
        files.extend(web::rows(html, &format!("video track[srclang][src]{PUBLIC}"), fields, 64)?);
        return Ok(files);
    }
    if matches!(SITE, Service::FourShared | Service::Vidoza | Service::Videzz) {
        // These pages may expose source controls without a wrapping
        // video element. Exclude unrelated or hidden media containers.
        let unrelated = concat!(
            "audio source, picture source, template source, noscript source,",
            "[hidden] source, [data-drm] source, [data-license] source,",
            "[data-key] source, [data-encrypted] source, .premium source, .ad source"
        );
        let excluded = web::rows(html, unrelated, &[("", "src")], 65)?;
        if excluded.len() > 64 {
            return Err(Failure::InvalidResponse);
        }
        let control = if SITE == Service::FourShared { "source[type^='video/']" } else { "source" };
        let mut files = web::rows(html, &format!("{control}[src]{PUBLIC}"), fields, 64)?;
        files.retain(|file| !excluded.iter().any(|skip| field(skip, 0) == field(file, 0)));
        return Ok(files);
    }
    Ok(vec![])
}

fn visible_title(html: &str) -> Result<String> {
    let title = match SITE {
        Service::KmCloud => "h1.download-title",
        Service::VikingFile => "h2#filename",
        _ => "title",
    };
    let labels = web::rows(html, title, &[("", "")], 1)?;
    let title = labels.first().and_then(|r| field(r, 0)).unwrap_or_default();
    if unsuitable(title) {
        return Err(Failure::Permission);
    }
    if SITE == Service::KmCloud && !web::rows(
        html, "form[action*='login'],.paywall,[data-premium=true],[data-private=true]",
        &[("", "id")], 1,
    )?.is_empty() {
        return Err(Failure::Permission);
    }
    if SITE == Service::KoramaUp && !web::rows(
        html, "form[method=post],form[method=POST],form input[type=hidden],.paywall",
        &[("", "method")], 1,
    )?.is_empty() {
        // No form submission, ticket exchange or hidden-field lookup.
        return Err(Failure::Permission);
    }
    if !web::rows(
        html, "input[type=password],form[data-premium],video[data-protected]",
        &[("", "id")], 1,
    )?.is_empty() {
        return Err(Failure::Permission);
    }
    Ok(title.to_owned())
}

fn load_files(
    url: &str, html: &str, title: &str, scope: episode::Coordinates, links: &mut Vec<Track>,
) -> Result<bool> {
    let mut items = media_rows(html)?;
    let anchor = match SITE {
        Service::SendNow => Some("a[href]"),
        Service::VikingFile => Some("a#download-link[href]"),
        Service::KoramaUp => Some("#direct_link a[href$='.mp4']"),
        _ => None,
    };
    if let Some(anchor) = anchor {
        let anchors = web::rows(html, &format!("{anchor}{PUBLIC}"), &[
            ("", "href"), ("", "type"), ("", ""), ("", "title"), ("", "size"),
            ("", "data-quality"), ("", "hreflang"),
        ], 64)?;
        items.extend(anchors);
    }
    let mut accepted = false;
    for item in items {
        let Some(file) = field(&item, 0).and_then(|value| public_url(url, value)) else {
            continue;
        };
        if file == url || [2, 3].into_iter().filter_map(|n| field(&item, n)).any(unsuitable) {
            continue;
        }
        if !episode::agrees(scope, &[
            field(&item, 2).unwrap_or_default(), field(&item, 3).unwrap_or_default(),
            episode::filename(&file),
        ]) {
            continue;
        }
        let declared = field(&item, 1);
        let id = identity(&file);
        if let Some(lang) = field(&item, 6) {
            if !matches!(field(&item, 7), None | Some("captions" | "subtitles")) {
                continue;
            }
            if let Some(mut cc) = media::caption(&file, lang, declared) {
                cc.key.push_str(&format!(":{id}"));
                if !links.iter().any(|v| v.key == cc.key) {
                    links.push(cc);
                }
            }
            if item.len() == 10 {
                continue;
            }
        }
        if SITE == Service::KoramaUp && !file.to_ascii_lowercase().ends_with(".mp4") {
            continue;
        }
        let q = (2..=5).filter_map(|n| field(&item, n)).find_map(height)
            .or_else(|| height(&file)).or_else(|| height(title));
        let explicit = field(&item, 8).or_else(|| field(&item, 9));
        let (hint, multi) = media::audio_hint(&format!("{} {}",
            field(&item, 2).unwrap_or_default(), field(&item, 3).unwrap_or_default()));
        let audio = explicit.and_then(media::language).or(hint);
        if let Some(mut track) = media::video(
            &file, declared, SITE.label(), q, None, audio, &id,
        ) {
            track.seekable = true;
            if multi && audio.is_none() {
                track.edition = Some("Multi Audio".into());
            }
            if !links.iter().any(|v| v.key == track.key) {
                links.push(track);
                accepted = true;
            }
        }
    }
    if links.len() > 64 {
        return Err(Failure::InvalidResponse);
    }
    Ok(accepted)
}

fn target(url: &str) -> Option<Track> {
    match km_route(url) {
        Some(site @ (Service::SendNow | Service::VikingFile)) => site.proposed(url).ok(),
        _ => km_file(url),
    }
}

fn gather(
    page: &str, html: &str, id: &str, scope: episode::Coordinates, candidates: &mut Vec<Track>,
) -> Result<Option<(String, episode::Coordinates)>> {
    let rows = web::rows(
        html,
        MIRRORS,
        &[
            ("", "href"), ("", "src"), ("", ""), ("", "title"),
            ("", "aria-disabled"), ("", "aria-hidden"),
        ],
        128,
    )?;
    let direct = format!("{}/d/{id}/watch_online", SITE.origin());
    let mut child_scope = scope;
    let mut child = None;
    let mut ambiguous = false;
    for row in rows {
        if [4, 5].iter().any(|&i| field(&row, i).is_some_and(|s| s.eq_ignore_ascii_case("true"))) {
            continue;
        }
        let title = field(&row, 3).unwrap_or_default();
        let label = field(&row, 2).unwrap_or(title);
        if unsuitable(label) || unsuitable(title) || !episode::agrees(scope, &[label, title]) {
            continue;
        }
        let Some(raw) = field(&row, 0).or_else(|| field(&row, 1)) else { continue };
        let Some(url) = public_url(page, raw) else { continue };
        if url == direct && url != page {
            // The ID and local watch control must both be present in the
            // selected article. Never synthesize fallback links.
            let Some(stated) = episode::include(child_scope, label)
                .and_then(|v| episode::include(v, title))
            else {
                ambiguous = true;
                continue;
            };
            child_scope = stated;
            child = Some(url);
        } else if let Some(mut track) = target(&url)
            && !candidates.iter().any(|v| v.deferred_key == track.deferred_key)
        {
            media::describe_choice(&mut track, label, "Multi Audio");
            candidates.push(track);
        }
    }
    Ok(child.filter(|_| !ambiguous).map(|url| (url, child_scope)))
}

fn selected_page(request: &Request, page: &str, html: &str) -> Result<Page> {
    let mut files = Vec::new();
    let title = visible_title(html)?;
    let scope = episode::explicit(&title).ok_or(Failure::Stale)?;
    let mut video = load_files(page, html, &title, scope, &mut files)?;
    if matches!(SITE, Service::Vidoza | Service::Videzz) && html.contains("sourcesCode") {
        // Upstream Vidoza uses the literal sourcesCode branch. The named
        // EgyDead extractor also supports source elements. Combine only
        // when the same player is demonstrably represented by both.
        let mut page_scope = players::page_scope(html)?;
        page_scope = episode::include(page_scope, &title).ok_or(Failure::Stale)?;
        let listed = match players::tracks(
            SITE.origin(), SITE.label(), players::Layout::Vidoza, page_scope, html,
        ) {
            Err(Failure::Unavailable | Failure::InvalidResponse) if video => Vec::new(),
            other => other?,
        };
        if !video || listed.iter().any(|v| v.kind == "video"
            && files.iter().any(|f| f.kind == "video" && f.url == v.url))
        {
            for track in listed {
                if !files.iter().any(|f| f.key == track.key || f.url == track.url && f.kind == track.kind) {
                    if files.len() == 64 {
                        return Err(Failure::InvalidResponse);
                    }
                    video |= track.kind == "video";
                    files.push(track);
                }
            }
        }
    }
    if SITE != Service::KmCloud || video && !(ROUTING.supported() && CHOICES.supported()) {
        return selected(request, Edition::video(), SITE.label(), files);
    }

    let id = SITE.code(page).ok_or(Failure::Permission)?;
    let mut candidates = Vec::new();
    let listed = gather(page, html, id, scope, &mut candidates)?;
    if !video && let Some((child, child_scope)) = listed {
        // At most one additional local GET for the displayed item. A
        // working video never triggers a sibling lookup.
        match request_page(SITE.origin(), &child) {
            Ok(body) => {
                let child_title = visible_title(&body)?;
                if let Some(current) = episode::include(child_scope, &child_title) {
                    let hint = if child_title.is_empty() { &title } else { &child_title };
                    load_files(&child, &body, hint, current, &mut files)?;
                    let _ = gather(&child, &body, id, current, &mut candidates)?;
                } else if candidates.is_empty() {
                    return Err(Failure::Stale);
                }
            }
            Err(Failure::Removed | Failure::Unavailable) if !candidates.is_empty() => {}
            Err(other) => return Err(other),
        }
    }
    files.extend(candidates);
    selected(request, Edition::video(), SITE.label(), files)
}

impl ExtendedSource for PublicService {
    fn capabilities(&self) -> Vec<Capability> {
        let mut features = extractor::required();
        features.extend([RESOLVE.required(), UTILITIES.required(), HTML_ROWS.required()]);
        if SITE == Service::KmCloud {
            features.extend([ROUTING.optional(), CHOICES.optional()]);
        }
        features
    }

    fn resolve(&self, request: &Request) -> Result<Page> {
        let (key, cursor) = request.extraction()?;
        if cursor.is_some() {
            return Err(Failure::Unsupported);
        }
        let url = SITE.page(key)?;
        let html = request_page(SITE.origin(), &url)?;
        selected_page(request, &url, &html)
    }
}
