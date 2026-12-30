// SPDX-License-Identifier: Apache-2.0
//! HindiDrama public catalog. Keep the slug and literal episode path in
//! the handle. A server selection may follow one listed local player.
#[path = "../../../../../../extractors/sendnow_public/src/routes.rs"]
pub mod routes;
use omnira_regional_video::{
    Guest, media, routing,
    web::{self, Episode, Hosted, Result, Web, field},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request, Track},
    protocol::{BookDetails, BookPage},
    templates::media::Edition,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    hash::{DefaultHasher, Hasher},
};

struct Registration;

fn allowed(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    !lower.contains("18+")
        && !lower.contains("18-plus")
        && !lower.split(|c: char| !c.is_alphanumeric()).any(|s| {
            matches!(
                s,
                "adult"
                    | "nsfw"
                    | "xxx"
                    | "erotic"
                    | "uncensored"
                    | "trailer"
                    | "preview"
                    | "teaser"
                    | "premium"
                    | "private"
                    | "locked"
                    | "login"
            )
        })
}

fn slug<'a>(raw: &'a str, base: &str) -> Option<&'a str> {
    let part = web::route(raw).ok()?.strip_prefix(base)?;
    let part = part
        .strip_suffix('/')
        .or_else(|| part.strip_suffix(".html"))
        .unwrap_or(part);
    (!part.is_empty() && !part.contains(['/', '.']) && allowed(part)).then_some(part)
}

fn work(path: &str) -> Option<&str> {
    slug(path, "hindi-dubbed-online/")
}

fn watch(path: &str) -> Option<(&str, u32)> {
    let value = slug(path, "hindi-dubbed/watch-")?;
    let (title, n) = value.rsplit_once("-e")?;
    if title.is_empty() || n.len() > 6 || !n.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((title, n.parse::<u32>().ok().filter(|n| *n > 0)?))
}

fn catalog(url: &str, selector: &str, paging: bool) -> Result<BookPage> {
    let html = web::fetch::<Registration>(url)?;
    let mut out = web::empty();
    let mut keys = BTreeSet::new();
    for row in web::rows(
        &html,
        selector,
        &[
            ("", "href"),
            ("a", "href"),
            ("h3,.t", ""),
            ("", "title"),
            ("a", "title"),
            ("img", "data-src"),
            ("img", "src"),
            (".pill", ""),
        ],
        256,
    )? {
        let Some(path) = field(&row, 0)
            .or_else(|| field(&row, 1))
            .and_then(web::path::<Registration>)
        else {
            continue;
        };
        let Some(title) = (2..=4).find_map(|i| field(&row, i)) else {
            continue;
        };
        if !allowed(title)
            || field(&row, 7).is_some_and(|v| {
                !allowed(v)
                    || v.eq_ignore_ascii_case("Movie")
                        && !matches!(Registration::kind(path), Ok("movie"))
            })
        {
            continue;
        }
        if let Some(item) =
            web::item::<Registration>(path, title, field(&row, 5).or_else(|| field(&row, 6)))
            && keys.insert(item.key.clone())
        {
            out.books.push(item);
        }
    }
    if paging && !out.books.is_empty() {
        out.has_next_page = web::rows(&html, ".pager a[href]", &[("", "")], 64)?
            .iter()
            .filter_map(|r| field(r, 0))
            .any(|v| v.to_ascii_lowercase().contains("next") || v.contains('»'));
    }
    Ok(out)
}

impl Web for Registration {
    const ID: &'static str = "org.omnira.hi.hindidrama";
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const KEY: &'static str = "hindidrama";
    const NAME: &'static str = "HindiDrama";
    const LANG: &'static str = "hi";
    const BASE: &'static str = "https://hindidrama.net";
    const INFO: &'static str = "हिन्दी ड्रामा खोजें और चुने हुए एपिसोड के सीधे वीडियो विकल्प देखें।";
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("latest", "नवीनतम"),
        ("trending", "लोकप्रिय"),
        ("Korean", "कोरियाई"),
        ("Chinese", "चीनी"),
        ("Japanese", "जापानी"),
        ("Indian", "भारतीय"),
    ];

    fn list(section: &str, page: u32) -> Result<BookPage> {
        let route = match section {
            "latest" => "",
            "trending" | "Korean" | "Chinese" | "Japanese" | "Indian" => section,
            _ => return Err(Failure::Unsupported),
        };
        let mut url = format!("{}/{route}", Self::BASE);
        if page > 1 {
            url = web::query(&url, "page", &page.to_string())?;
        }
        let selector = if page == 1 && route.is_empty() {
            "section.t10 .t10-item,.grid .card"
        } else {
            ".grid .card"
        };
        catalog(&url, selector, true)
    }

    fn search(q: &str, page: u32) -> Result<BookPage> {
        if page != 1 || !allowed(q) {
            return Ok(web::empty());
        }
        let url = web::query(&format!("{}/search.php", Self::BASE), "q", q)?;
        catalog(&url, ".grid .card,.ac a.it", false)
    }

    fn kind(path: &str) -> Result<&'static str> {
        let slug = work(path).ok_or(Failure::Permission)?;
        Ok(
            if slug.split('-').any(|s| s.eq_ignore_ascii_case("movie")) {
                "movie"
            } else {
                "series"
            },
        )
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        let mut detail = web::info::<Self>(
            path,
            body,
            &[
                ("h1,.dcard h3", ""),
                (".about p", ""),
                (".dcard img,.poster img", "data-src"),
                ("meta[property='og:title']", "content"),
                (".dcard img,.poster img", "src"),
            ],
            Some(".meta .chip:not(.star),.genres a"),
        )?;
        if !allowed(&detail.title) || detail.genres.iter().any(|g| !allowed(g)) {
            return Err(Failure::Permission);
        }
        for suffix in ["– Episode", "- Episode", " Episode ", " Hindi Dubbed", "|"] {
            if let Some((title, _)) = detail.title.split_once(suffix) {
                detail.title = title.trim().to_owned();
            }
        }
        if detail.title.is_empty() {
            return Err(Failure::InvalidResponse);
        }
        Ok(detail)
    }

    fn episodes(path: &str, body: &str) -> Result<Vec<Episode>> {
        let slug = work(path).ok_or(Failure::Permission)?;
        let detail = Self::details(path, body)?;
        let rows = web::rows(
            body,
            ".eplist ul li a[href],a[href*='/hindi-dubbed/watch-']",
            &[("", "href"), ("", "")],
            512,
        )?;
        if Self::kind(path)? == "movie" {
            return if rows.is_empty() {
                web::film::<Self>(path, &detail.title)
            } else {
                Err(Failure::Stale)
            };
        }
        let mut sorted = BTreeMap::new();
        for row in rows {
            let Some(target) = field(&row, 0).and_then(web::path::<Self>) else {
                continue;
            };
            let Some((title, n)) = watch(target) else {
                continue;
            };
            let label = field(&row, 1).unwrap_or_default();
            if title != slug
                || !allowed(label)
                || web::ordinal(label, &["Episode", "Ep", "E"]).is_some_and(|found| found != n)
            {
                continue;
            }
            let Some(ep) = web::episode::<Self>(target, label, Some(n)) else {
                continue;
            };
            if let Some(previous) = sorted.insert(n, ep)
                && previous.target != target
            {
                return Err(Failure::Stale);
            }
        }
        Ok(sorted.into_values().collect())
    }

    fn playable(path: &str) -> bool {
        watch(path).is_some() || matches!(Self::kind(path), Ok("movie"))
    }

    fn selection(req: &Request, edition: Edition<'_>, path: &str) -> Result<Page> {
        let selected = watch(path).map(|(_, n)| n);
        let kind = if selected.is_some() {
            "series"
        } else {
            Self::kind(path)?
        };
        if kind != edition.work_kind {
            return Err(Failure::Permission);
        }
        let page = format!("{}/{path}", Self::BASE);
        let body = web::fetch::<Self>(&page)?;
        for row in web::rows(&body, "link[rel=canonical]", &[("", "href")], 2)? {
            if field(&row, 0).and_then(web::path::<Self>) != Some(path) {
                return Err(Failure::Stale);
            }
        }
        if let Some(expected) = selected
            && let Some(text) = web::rows(&body, "h1", &[("", "")], 1)?
                .first()
                .and_then(|row| field(row, 0))
            && !matches_part(text, Some(expected))
        {
            return Err(Failure::Stale);
        }
        let mut tracks = controls(&page, &body, selected, edition, false)?;
        if !tracks.iter().any(|track| track.kind == "video") {
            let mut players = BTreeSet::new();
            for row in web::rows(
                &body,
                &format!("#player iframe[src]{CLEAR}"),
                &[("", "src"), ("", "title")],
                8,
            )? {
                if matches_part(field(&row, 1).unwrap_or_default(), selected)
                    && let Some(target) = field(&row, 0).and_then(web::path::<Self>)
                    && slug(target, "embed/").is_some()
                {
                    players.insert(target.to_owned());
                }
            }
            if players.len() != 1 {
                return Err(Failure::Unavailable);
            }
            let target = players.first().ok_or(Failure::Unavailable)?;
            let player = format!("{}/{target}", Self::BASE);
            let html = web::fetch::<Self>(&player)?;
            tracks = controls(&player, &html, selected, edition, true)?;
        }
        routing::selected(req, edition, Self::NAME, tracks)
    }
}

const CLEAR: &str = concat!(
    ":not([data-drm]):not([data-license]):not([data-key]):not([data-encrypted])",
    ":not([hidden]):not([data-headers]):not([data-cookie]):not([data-referer])",
    ":not([data-premium]):not([data-locked]):not([data-paid]):not([disabled])",
    ":not([onclick]):not([srcdoc]):not([data-protected]):not(.ad)"
);

fn matches_part(label: &str, expected: Option<u32>) -> bool {
    allowed(label)
        && web::ordinal(label, &["Episode", "Ep", "E"]).is_none_or(|v| Some(v) == expected)
}

fn controls(
    page: &str,
    body: &str,
    selected: Option<u32>,
    edition: Edition<'_>,
    embed: bool,
) -> Result<Vec<Track>> {
    let scope = if embed { "" } else { "#player " };
    let selector = format!(
        ":is(.srv,{scope}[data-src],{scope}[data-url],{scope}[data-embed],{scope}[data-link],{scope}[data-video],{scope}iframe[src],{scope}source[src],{scope}video[src],{scope}track[kind=captions],{scope}track[kind=subtitles]){CLEAR}"
    );
    let fields = &[
        ("", "data-src"),
        ("", "data-url"),
        ("", "data-embed"),
        ("", "data-link"),
        ("", "data-video"),
        ("", "src"),
        ("", ""),
        ("", "title"),
        ("", "srclang"),
        ("", "type"),
        ("", "kind"),
    ];
    let mut seen = BTreeSet::new();
    let mut tracks = vec![];
    for row in web::rows(body, &selector, fields, 64)? {
        let Some(raw) = (0..6).find_map(|i| field(&row, i)) else {
            continue;
        };
        if raw.starts_with("//") || raw.contains(['?', '#', '\\']) {
            continue;
        }
        let Some(url) = web::direct_url(page, raw) else {
            continue;
        };
        let label = field(&row, 6)
            .or_else(|| field(&row, 7))
            .unwrap_or_default();
        if !allowed(&url)
            || !matches_part(label, selected)
            || field(&row, 7).is_some_and(|s| !matches_part(s, selected))
        {
            continue;
        }
        let mut hash = DefaultHasher::new();
        hash.write(url.as_bytes());
        let id = format!("{:x}", hash.finish());
        let mime = field(&row, 9).filter(|s| !s.eq_ignore_ascii_case("button"));
        let item = if matches!(field(&row, 10), Some("captions" | "subtitles")) {
            field(&row, 8)
                .and_then(|lang| media::caption(&url, lang, mime))
                .map(|mut track| {
                    track.key.push_str(&format!(":{id}"));
                    track
                })
        } else if routes::public_player_origin(&url) {
            if !routing::ROUTING.supported()
                || mime.is_some_and(|s| !s.eq_ignore_ascii_case("text/html"))
            {
                continue;
            }
            routes::public_player_for(&url, edition).map(|mut item| {
                media::describe_choice(&mut item, label, "Multi Audio");
                item
            })
        } else {
            let quality = media::quality(label).or_else(|| media::quality(&url));
            let (language, multiple) = media::audio_hint(label);
            media::video(&url, mime, Registration::NAME, quality, None, language, &id).map(
                |mut item| {
                    if multiple {
                        item.edition = Some("Multi Audio".to_owned());
                    }
                    item
                },
            )
        };
        if let Some(item) = item
            && seen.insert(item.key.clone())
        {
            tracks.push(item);
        }
    }
    Ok(tracks)
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 4>);
