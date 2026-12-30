// SPDX-License-Identifier: Apache-2.0
//! One selected, independently approved public page. No session, hidden
//! input, redirect, client assertion or playlist request enters this code.
use crate::{
    SITE,
    page::request_page,
    routes::{Service, km_file, km_route},
};
use omnira_regional_video::{
    episode, media, players,
    routing::{CHOICES, ROUTING, selected},
    web::{self, Result as WebResult, Row, field},
};
use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{Capability, Failure, Feature, HTML_ROWS, RESOLVE, UTILITIES},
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
const MIRRORS: &str = concat!(
    public_control!("a[href]"),
    ",",
    public_control!("iframe[src]")
);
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
            version: 4,
            nsfw: false,
            base_urls: vec![SITE.origin().into()],
            supports_latest: false,
            description: format!(
                "Resolve a selected public {} file and its available tracks.",
                SITE.label()
            ),
        }
    }
}

fn unsuitable(raw: &str) -> bool {
    raw.len() > 2048
        || raw.contains("18+")
        || raw
            .to_ascii_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .any(|word| {
                matches!(
                    word,
                    "adult"
                        | "xxx"
                        | "nsfw"
                        | "unrated"
                        | "uncensored"
                        | "drm"
                        | "teaser"
                        | "locked"
                        | "subscription"
                        | "premium"
                        | "trailer"
                        | "sample"
                        | "preview"
                )
            })
}

fn public_url(base: &str, raw: &str) -> Option<String> {
    if unsuitable(raw)
        || raw.starts_with("//")
        || raw.contains(['?', '#', '%', '\\'])
        || raw.split('/').any(|s| matches!(s, "." | ".."))
    {
        return None;
    }
    web::direct_url(base, raw)
}

fn height(label: &str) -> Option<u32> {
    media::quality(label).or_else(|| {
        label.trim().parse::<u32>().ok().filter(|v| {
            matches!(
                *v,
                144 | 240 | 360 | 480 | 540 | 576 | 720 | 1080 | 1440 | 2160
            )
        })
    })
}

fn identity(url: &str) -> String {
    let mut hasher = DefaultHasher::new();
    hasher.write(url.as_bytes());
    format!("{:x}", hasher.finish())
}

fn media_rows(html: &str) -> WebResult<Vec<Row>> {
    let fields = &[
        ("", "src"),
        ("", "type"),
        ("", "res"),
        ("", "label"),
        ("", "size"),
        ("", "data-quality"),
        ("", "srclang"),
        ("", "kind"),
        ("", "lang"),
        ("", "data-language"),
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
            html,
            &format!("video[src],video source[src]{PUBLIC}"),
            fields,
            64,
        )?;
        files.extend(web::rows(
            html,
            &format!("video track[srclang][src]{PUBLIC}"),
            fields,
            64,
        )?);
        return Ok(files);
    }
    if matches!(
        SITE,
        Service::FourShared | Service::Vidoza | Service::Videzz
    ) {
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
        let control = if SITE == Service::FourShared {
            "source[type^='video/']"
        } else {
            "source"
        };
        let mut files = web::rows(html, &format!("{control}[src]{PUBLIC}"), fields, 64)?;
        files.retain(|file| !excluded.iter().any(|skip| field(skip, 0) == field(file, 0)));
        return Ok(files);
    }
    Ok(vec![])
}

fn visible_title(html: &str) -> WebResult<String> {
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
    if SITE == Service::KmCloud
        && !web::rows(
            html,
            "form[action*='login'],.paywall,[data-premium=true],[data-private=true]",
            &[("", "id")],
            1,
        )?
        .is_empty()
    {
        return Err(Failure::Permission);
    }
    if SITE == Service::KoramaUp
        && !web::rows(
            html,
            "form[method=post],form[method=POST],form input[type=hidden],.paywall",
            &[("", "method")],
            1,
        )?
        .is_empty()
    {
        // No form submission, ticket exchange or hidden-field lookup.
        return Err(Failure::Permission);
    }
    if !web::rows(
        html,
        "input[type=password],form[data-premium],video[data-protected]",
        &[("", "id")],
        1,
    )?
    .is_empty()
    {
        return Err(Failure::Permission);
    }
    Ok(title.to_owned())
}

#[derive(Default)]
struct Listing {
    binding: episode::Coordinates,
    tracks: Vec<Track>,
    captions: Vec<(String, episode::Coordinates)>,
    mirrors: Vec<Track>,
}

impl Listing {
    fn has_video(&self) -> bool {
        self.tracks.iter().any(|v| v.kind == "video")
    }

    fn append(&mut self, child: Listing) -> WebResult<()> {
        self.binding = episode::merge(self.binding, child.binding).ok_or(Failure::Stale)?;
        for track in child.tracks {
            if !self.tracks.iter().any(|v| {
                v.key == track.key
                    || v.kind == track.kind && v.url == track.url && v.language == track.language
            }) {
                self.tracks.push(track);
            }
        }
        self.captions.extend(child.captions);
        for mirror in child.mirrors {
            if !self
                .mirrors
                .iter()
                .any(|v| v.deferred_key == mirror.deferred_key)
            {
                self.mirrors.push(mirror);
            }
        }
        Ok(())
    }

    fn finish(mut self, request: &Request) -> WebResult<Page> {
        let direct = self.has_video();
        self.tracks.retain(|track| {
            track.kind != "subtitle"
                || direct
                    && self.captions.iter().all(|(key, bound)| {
                        key != &track.key || episode::merge(self.binding, *bound).is_some()
                    })
        });
        self.tracks.extend(self.mirrors);
        selected(request, Edition::video(), SITE.label(), self.tracks)
    }
}

fn load_files(
    url: &str,
    html: &str,
    title: &str,
    scope: episode::Coordinates,
) -> WebResult<Listing> {
    let mut items = media_rows(html)?;
    let anchor = match SITE {
        Service::SendNow => Some("a[href]"),
        Service::VikingFile => Some("a#download-link[href]"),
        Service::KoramaUp => Some("#direct_link a[href$='.mp4']"),
        _ => None,
    };
    if let Some(anchor) = anchor {
        let anchors = web::rows(
            html,
            &format!("{anchor}{PUBLIC}"),
            &[
                ("", "href"),
                ("", "type"),
                ("", ""),
                ("", "title"),
                ("", "size"),
                ("", "data-quality"),
                ("", "hreflang"),
            ],
            64,
        )?;
        items.extend(anchors);
    }
    let mut listing = Listing {
        binding: scope,
        ..Listing::default()
    };
    for item in items {
        let Some(file) = field(&item, 0).and_then(|value| public_url(url, value)) else {
            continue;
        };
        if file == url
            || players::pixeldrain::registered(&file).is_some()
            || [2, 3]
                .into_iter()
                .filter_map(|n| field(&item, n))
                .any(unsuitable)
        {
            continue;
        }
        let Some(evidence) = [
            field(&item, 2).unwrap_or_default(),
            field(&item, 3).unwrap_or_default(),
            episode::filename(&file),
        ]
        .into_iter()
        .try_fold(scope, episode::include) else {
            continue;
        };
        let declared = field(&item, 1);
        let id = identity(&file);
        if let Some(lang) = field(&item, 6) {
            if !matches!(field(&item, 7), None | Some("captions" | "subtitles")) {
                continue;
            }
            if let Some(mut cc) = media::caption(&file, lang, declared) {
                cc.key.push_str(&format!(":{id}"));
                if !listing.tracks.iter().any(|v| v.key == cc.key) {
                    listing.captions.push((cc.key.clone(), evidence));
                    listing.tracks.push(cc);
                }
            }
            if item.len() == 10 {
                continue;
            }
        }
        if SITE == Service::KoramaUp && !file.to_ascii_lowercase().ends_with(".mp4") {
            continue;
        }
        let q = (2..=5)
            .filter_map(|n| field(&item, n))
            .find_map(height)
            .or_else(|| height(&file))
            .or_else(|| height(title));
        let explicit = field(&item, 8).or_else(|| field(&item, 9));
        let (hint, multi) = media::audio_hint(&format!(
            "{} {}",
            field(&item, 2).unwrap_or_default(),
            field(&item, 3).unwrap_or_default()
        ));
        let audio = explicit.and_then(media::language).or(hint);
        if let Some(mut track) = media::video(&file, declared, SITE.label(), q, None, audio, &id) {
            track.seekable = true;
            if multi && audio.is_none() {
                track.edition = Some("Multi Audio".into());
            }
            listing.binding = episode::merge(listing.binding, evidence).ok_or(Failure::Stale)?;
            if !listing.tracks.iter().any(|v| v.key == track.key) {
                listing.tracks.push(track);
            }
        }
    }
    if listing.tracks.len() > 64 {
        return Err(Failure::InvalidResponse);
    }
    Ok(listing)
}

fn target(url: &str, mime: Option<&str>) -> Option<Track> {
    if players::pixeldrain::registered(url).is_some() {
        return players::pixeldrain::multi2(url, mime);
    }
    match km_route(url) {
        Some(site @ (Service::SendNow | Service::VikingFile)) => site.proposed(url).ok(),
        _ => km_file(url),
    }
}

type Watch = (String, episode::Coordinates);

fn gather(page: &str, html: &str, id: &str, listing: &mut Listing) -> WebResult<Option<Watch>> {
    let rows = web::rows(
        html,
        MIRRORS,
        &[
            ("", "href"),
            ("", "src"),
            ("", ""),
            ("", "title"),
            ("", "aria-disabled"),
            ("", "aria-hidden"),
            ("", "type"),
            ("", "data-premium"),
            ("", "data-protected"),
            ("", "data-token"),
            ("", "data-private"),
            ("", "data-locked"),
        ],
        128,
    )?;
    let direct = format!("{}/d/{id}/watch_online", SITE.origin());
    let scope = listing.binding;
    let mut selected = scope;
    let mut mirrors = Vec::<Track>::new();
    let mut child_scope = scope;
    let mut child = None;
    let mut ambiguous = false;
    for row in rows {
        if row.iter().skip(7).any(Option::is_some)
            || [4, 5]
                .iter()
                .any(|&i| field(&row, i).is_some_and(|s| s.eq_ignore_ascii_case("true")))
        {
            continue;
        }
        let title = field(&row, 3).unwrap_or_default();
        let label = field(&row, 2).unwrap_or(title);
        if unsuitable(label) || unsuitable(title) {
            continue;
        }
        let Some(evidence) =
            episode::include(scope, label).and_then(|pos| episode::include(pos, title))
        else {
            continue;
        };
        let raw = match (field(&row, 0), field(&row, 1)) {
            (Some(value), None) | (None, Some(value)) => value,
            _ => continue,
        };
        let Some(url) = public_url(page, raw) else {
            continue;
        };
        if url == direct && url != page {
            // Both the public watch control and its exact file ID are required.
            let Some(stated) = episode::merge(child_scope, evidence) else {
                ambiguous = true;
                continue;
            };
            child_scope = stated;
            child = Some(url);
        } else if let Some(mut track) = target(&url, field(&row, 6)) {
            selected = episode::merge(selected, evidence).ok_or(Failure::Stale)?;
            if !mirrors.iter().any(|v| v.deferred_key == track.deferred_key) {
                media::describe_choice(&mut track, label, "Multi Audio");
                mirrors.push(track);
            }
        }
    }
    listing.binding = selected;
    listing.mirrors = mirrors;
    Ok(child
        .filter(|_| !ambiguous)
        .and_then(|url| episode::merge(selected, child_scope).map(|pos| (url, pos))))
}

fn km_page(
    page: &str,
    html: &str,
    id: &str,
    title: &str,
    scope: episode::Coordinates,
) -> WebResult<(Listing, Option<Watch>)> {
    let (mut listing, mut conflicting_media) = match load_files(page, html, title, scope) {
        Ok(listing) => (listing, false),
        Err(Failure::Stale) => (
            Listing {
                binding: scope,
                ..Listing::default()
            },
            true,
        ),
        Err(other) => return Err(other),
    };
    if !conflicting_media {
        match players::kmcloud_tracks(SITE.origin(), listing.binding, title, html) {
            Ok((tracks, binding)) => {
                // Two independent players must not be combined merely
                // because the page displays them side by side.
                if !tracks.is_empty()
                    && (!listing.has_video()
                        || tracks.iter().any(|item| {
                            item.kind == "video"
                                && listing.tracks.iter().any(|visible| {
                                    visible.kind == "video" && visible.url == item.url
                                })
                        }))
                {
                    listing.append(Listing {
                        tracks,
                        binding,
                        ..Listing::default()
                    })?;
                }
            }
            Err(Failure::Unavailable) => {}
            Err(Failure::Stale) => conflicting_media = !listing.has_video(),
            Err(other) => return Err(other),
        }
    }
    if listing.has_video() && !(ROUTING.supported() && CHOICES.supported()) {
        return Ok((listing, None));
    }
    // Do not let a second ambiguous listing replace already resolved video,
    // or expose a partial list under the identity of an unrelated episode.
    let next = match gather(page, html, id, &mut listing) {
        Ok(next) => next,
        Err(Failure::Stale) if listing.has_video() => None,
        Err(other) => return Err(other),
    };
    if conflicting_media {
        if listing.mirrors.is_empty() {
            return Err(Failure::Stale);
        }
        return Ok((listing, None));
    }
    Ok((listing, next))
}

fn selected_page(request: &Request, page: &str, html: &str) -> WebResult<Page> {
    let title = visible_title(html)?;
    let scope = episode::explicit(&title).ok_or(Failure::Stale)?;
    if SITE == Service::KmCloud {
        let id = SITE.code(page).ok_or(Failure::Permission)?;
        let (mut listing, listed) = km_page(page, html, id, &title, scope)?;
        if !listing.has_video()
            && let Some((child, bound)) = listed
        {
            // At most one extra local GET. Never follow a nested watch link.
            match request_page(SITE.origin(), &child) {
                Ok(body) => {
                    let child_title = visible_title(&body)?;
                    let hint = if child_title.is_empty() {
                        &title
                    } else {
                        &child_title
                    };
                    let next = episode::include(bound, &child_title)
                        .ok_or(Failure::Stale)
                        .and_then(|pos| km_page(&child, &body, id, hint, pos));
                    match next {
                        Ok((other, _)) => listing.append(other)?,
                        Err(Failure::Stale) if !listing.mirrors.is_empty() => {}
                        Err(other) => return Err(other),
                    }
                }
                Err(Failure::Removed | Failure::Unavailable) if !listing.mirrors.is_empty() => {}
                Err(other) => return Err(other),
            }
        }
        return listing.finish(request);
    }
    let mut listing = load_files(page, html, &title, scope)?;
    if matches!(SITE, Service::Vidoza | Service::Videzz) && html.contains("sourcesCode") {
        // Upstream Vidoza uses the literal sourcesCode branch. The named
        // EgyDead extractor also supports source elements. Combine only
        // when the same player is demonstrably represented by both.
        let page_scope =
            episode::merge(players::page_scope(html)?, listing.binding).ok_or(Failure::Stale)?;
        let video = listing.has_video();
        let files = &mut listing.tracks;
        let listed = match players::tracks(
            SITE.origin(),
            SITE.label(),
            players::Layout::Vidoza,
            page_scope,
            html,
        ) {
            Err(Failure::Unavailable | Failure::InvalidResponse) if video => Vec::new(),
            other => other?,
        };
        if !video
            || listed.iter().any(|v| {
                v.kind == "video" && files.iter().any(|f| f.kind == "video" && f.url == v.url)
            })
        {
            for track in listed {
                if !files
                    .iter()
                    .any(|f| f.key == track.key || f.url == track.url && f.kind == track.kind)
                {
                    if files.len() == 64 {
                        return Err(Failure::InvalidResponse);
                    }
                    files.push(track);
                }
            }
        }
    }
    listing.finish(request)
}

impl ExtendedSource for PublicService {
    fn capabilities(&self) -> Vec<Capability> {
        let mut features = extractor::required();
        features.extend([
            RESOLVE.required(),
            UTILITIES.required(),
            HTML_ROWS.required(),
        ]);
        if SITE == Service::KmCloud {
            // KMCloudExtractor.handleKMCloudHop refers the visible watch
            // page back to its actual item. Only the host owns navigation
            // context. Both GETs remain cookie-free and refuse redirects.
            features.extend([
                ROUTING.optional(),
                CHOICES.optional(),
                Feature::new("host.extractor_context", 1).optional(),
            ]);
        }
        features
    }

    fn resolve(&self, request: &Request) -> WebResult<Page> {
        let (key, cursor) = request.extraction()?;
        if cursor.is_some() {
            return Err(Failure::Unsupported);
        }
        let url = SITE.page(key)?;
        let html = request_page(SITE.origin(), &url)?;
        selected_page(request, &url, &html)
    }
}
