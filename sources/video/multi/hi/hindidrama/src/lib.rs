// SPDX-License-Identifier: Apache-2.0
//! HindiDrama public catalog. Keep the slug and literal episode path in
//! the handle. A server selection may follow one listed local player.
use omnira_regional_video::{
    Guest, media,
    web::{self, Episode, Hosted, Result, Web, field},
};
use omnira_source_sdk::{
    capabilities::Failure,
    protocol::{BookDetails, BookPage},
    templates::playback::Links,
};
use std::{collections::{BTreeMap, BTreeSet}, hash::{DefaultHasher, Hasher}};

struct Registration;

fn allowed(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    !lower.contains("18+") && !lower.contains("18-plus")
        && !lower.split(|c: char| !c.is_alphanumeric()).any(|s| matches!(
            s, "adult" | "nsfw" | "xxx" | "erotic" | "uncensored" | "trailer" |
            "preview" | "teaser" | "premium" | "private" | "locked" | "login"
        ))
}

fn slug<'a>(raw: &'a str, base: &str) -> Option<&'a str> {
    let part = web::route(raw).ok()?.strip_prefix(base)?;
    let part = part.strip_suffix('/').or_else(|| part.strip_suffix(".html")).unwrap_or(part);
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
    for row in web::rows(&html, selector, &[
        ("", "href"), ("a", "href"), ("h3,.t", ""), ("", "title"),
        ("a", "title"), ("img", "data-src"), ("img", "src"), (".pill", ""),
    ], 256)? {
        let Some(path) = field(&row, 0).or_else(|| field(&row, 1))
            .and_then(web::path::<Registration>) else { continue };
        let Some(title) = (2..=4).find_map(|i| field(&row, i)) else { continue };
        if !allowed(title) || field(&row, 7).is_some_and(|v|
            !allowed(v) || v.eq_ignore_ascii_case("Movie") && !matches!(Registration::kind(path), Ok("movie")))
        {
            continue;
        }
        if let Some(item) = web::item::<Registration>(
            path, title, field(&row, 5).or_else(|| field(&row, 6)),
        ) && keys.insert(item.key.clone()) {
            out.books.push(item);
        }
    }
    if paging && !out.books.is_empty() {
        out.has_next_page = web::rows(&html, ".pager a[href]", &[("", "")], 64)?
            .iter().filter_map(|r| field(r, 0)).any(|v| {
                v.to_ascii_lowercase().contains("next") || v.contains('»')
            });
    }
    Ok(out)
}

impl Web for Registration {
    const ID: &'static str = "org.omnira.hi.hindidrama";
    const KEY: &'static str = "hindidrama";
    const NAME: &'static str = "HindiDrama";
    const LANG: &'static str = "hi";
    const BASE: &'static str = "https://hindidrama.net";
    const INFO: &'static str = "हिन्दी ड्रामा खोजें और चुने हुए एपिसोड के सीधे वीडियो विकल्प देखें।";
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("latest", "नवीनतम"), ("trending", "लोकप्रिय"), ("Korean", "कोरियाई"),
        ("Chinese", "चीनी"), ("Japanese", "जापानी"), ("Indian", "भारतीय"),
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
        Ok(if slug.split('-').any(|s| s.eq_ignore_ascii_case("movie")) {
            "movie"
        } else {
            "series"
        })
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        let mut detail = web::info::<Self>(path, body, &[
            ("h1,.dcard h3", ""), (".about p", ""), (".dcard img,.poster img", "data-src"),
            ("meta[property='og:title']", "content"), (".dcard img,.poster img", "src"),
        ], Some(".meta .chip:not(.star),.genres a"))?;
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
        let rows = web::rows(body, ".eplist ul li a[href],a[href*='/hindi-dubbed/watch-']",
            &[("", "href"), ("", "")], 512)?;
        if Self::kind(path)? == "movie" {
            return if rows.is_empty() {
                web::film::<Self>(path, &detail.title)
            } else {
                Err(Failure::Stale)
            };
        }
        let mut sorted = BTreeMap::new();
        for row in rows {
            let Some(target) = field(&row, 0).and_then(web::path::<Self>) else { continue };
            let Some((title, n)) = watch(target) else { continue };
            let label = field(&row, 1).unwrap_or_default();
            if title != slug || !allowed(label)
                || web::ordinal(label, &["Episode", "Ep", "E"]).is_some_and(|found| found != n)
            {
                continue;
            }
            let Some(ep) = web::episode::<Self>(target, label, Some(n)) else { continue };
            if let Some(previous) = sorted.insert(n, ep) && previous.target != target {
                return Err(Failure::Stale);
            }
        }
        Ok(sorted.into_values().collect())
    }

    fn playable(path: &str) -> bool {
        watch(path).is_some() || matches!(Self::kind(path), Ok("movie"))
    }

    fn resolve(page: &str, body: &str, links: &mut Links) -> Result<()> {
        let path = web::path::<Self>(page).ok_or(Failure::Permission)?;
        if let Some((_, expected)) = watch(path)
            && let Some(text) = web::rows(body, "h1", &[("", "")], 1)?.first()
                .and_then(|row| field(row, 0))
            && (!allowed(text)
                || web::ordinal(text, &["Episode", "Ep", "E"]).is_some_and(|n| n != expected))
        {
            return Err(Failure::Stale);
        }
        if controls(page, body, links)? {
            return Ok(());
        }
        let mut players = BTreeSet::new();
        for row in web::rows(body, "#player iframe[src]:not([hidden]):not([data-headers]):not([data-encrypted]):not([data-cookie]):not([data-referer])",
            &[("", "src"), ("", "data-drm"), ("", "data-license")], 8)?
        {
            if row[1].is_none() && row[2].is_none()
                && let Some(target) = field(&row, 0).and_then(web::path::<Self>)
                && slug(target, "embed/").is_some()
            {
                players.insert(target.to_owned());
            }
        }
        if players.len() == 1 && let Some(target) = players.first() {
            let player = format!("{}/{target}", Self::BASE);
            if controls(&player, &web::fetch::<Self>(&player)?, links)? {
                return Ok(());
            }
        }
        Err(Failure::Unavailable)
    }
}

fn controls(page: &str, body: &str, links: &mut Links) -> Result<bool> {
    const CLEAN: &str = concat!(
        ":not([data-drm]):not([data-license]):not([data-key]):not([data-encrypted])",
        ":not([hidden]):not([data-headers]):not([data-cookie]):not([data-referer])",
    );
    let selector = format!(".srv{CLEAN},#player iframe[src]{CLEAN},#player [data-video]{CLEAN}");
    let fields = &[
        ("", "data-src"), ("", "data-url"), ("", "data-embed"), ("", "data-link"),
        ("", "data-video"), ("", "src"), ("", ""),
    ];
    let mut seen = BTreeSet::new();
    for row in web::rows(body, &selector, fields, 64)? {
        let Some(url) = (0..6).find_map(|i| field(&row, i))
            .and_then(|v| web::direct_url(page, v)) else { continue };
        let label = field(&row, 6).unwrap_or_default();
        if !allowed(&url) || !allowed(label) || url.contains(['?', '#']) || !seen.insert(url.clone()) {
            continue;
        }
        let mut id = DefaultHasher::new();
        id.write(url.as_bytes());
        let quality = media::quality(label).or_else(|| media::quality(&url));
        if let Some(track) = media::video(
            &url, None, Registration::NAME, quality, None, None, &format!("{:x}", id.finish()),
        ) {
            links.add(track)?;
        } else {
            seen.remove(&url);
        }
    }
    Ok(!seen.is_empty())
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 2>);
