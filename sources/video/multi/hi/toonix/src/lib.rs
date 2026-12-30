// SPDX-License-Identifier: Apache-2.0
//! Toonix. The public work path identifies a single show or movie. The
//! resolver sees only the numbered route or movie watch route selected.
mod flight;

use omnira_regional_video::{
    Guest, media,
    web::{self, Episode, Hosted, Result, Web, field},
};
use omnira_source_sdk::{
    capabilities::Failure,
    protocol::{BookDetails, BookPage},
    templates::playback::Links,
};
use serde_json::Value;
use std::{collections::BTreeSet, hash::{DefaultHasher, Hasher}};

struct Registration;

fn general(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    !["18+", "+18", "18%2b", "nsfw", "hentai", "adult", "xxx"]
        .iter()
        .any(|tag| lower.contains(tag))
}

fn cards(body: &str, kind: Option<&str>) -> Result<BookPage> {
    let mut page = web::empty();
    let mut keys = BTreeSet::new();
    let mut add = |url: &str, title: &str, image: Option<&str>| {
        if page.books.len() < 512 && general(title)
            && let Some(path) = web::path::<Registration>(url)
            && let Ok(found) = Registration::kind(path)
            && kind.is_none_or(|k| k == found)
            && let Some(item) = web::item::<Registration>(path, title, image)
            && keys.insert(item.key.clone())
        {
            page.books.push(item);
        }
    };
    if kind.is_some() {
        flight::records(body, &["cards"], |row| {
            for card in row["cards"].as_array().into_iter().flatten().take(512) {
                if !flight::permitted(card) || ["category", "meta"].iter()
                    .filter_map(|k| card[*k].as_str()).any(|v| !general(v))
                    || card["genres"].as_array().into_iter().flatten()
                        .filter_map(Value::as_str).any(|v| !general(v))
                {
                    continue;
                }
                if let (Some(url), Some(title)) = (card["href"].as_str(), card["title"].as_str()) {
                    add(url, title, card["poster"].as_str());
                }
            }
            Ok(())
        })?;
    } else {
        let fields = &[("", "href"), ("h3", ""), ("img", "alt"), ("img", "src"), ("", "")];
        for row in web::rows(body, "a[href^='/show/'],a[href^='/title/'],h3", fields, 512)? {
            let Some(url) = field(&row, 0) else {
                if field(&row, 4).is_some_and(|t| t.eq_ignore_ascii_case("More like this")) {
                    break;
                }
                continue;
            };
            if let Some(title) = field(&row, 1).or_else(|| field(&row, 2))
                && field(&row, 4).is_none_or(general)
            {
                add(url, title, field(&row, 3));
            }
        }
    }
    Ok(page)
}

fn number(v: &str) -> Option<u32> {
    let n = v.parse::<u32>().ok()?;
    ((1..=999_999).contains(&n) && v == n.to_string()).then_some(n)
}

fn pair(s: &str) -> Option<(u32, u32)> {
    let (season, episode) = s.split_once('/')?;
    Some((number(season)?, number(episode)?))
}

fn refs(path: &str, body: &str) -> Result<BTreeSet<(u32, u32)>> {
    let mut episodes = BTreeSet::new();
    flight::records(body, &["episodeRefs"], |value| {
        if let Some(slug) = value["slug"].as_str()
            && path.strip_prefix("show/") != Some(slug)
        {
            return Ok(());
        }
        for item in value["episodeRefs"].as_array().into_iter().flatten() {
            let entry = item.as_str().and_then(pair).ok_or(Failure::InvalidResponse)?;
            episodes.insert(entry);
            if episodes.len() > 512 {
                return Err(Failure::InvalidResponse);
            }
        }
        Ok(())
    })?;
    if !episodes.is_empty() {
        return Ok(episodes);
    }

    // Older show pages expose seasons separately. Follow only explicit
    // links under this show's slug and retain the exact season on each.
    let prefix = format!("{path}/");
    let mut seasons = BTreeSet::new();
    for row in web::rows(body, "a[href^='/show/']", &[("", "href")], 512)? {
        if let Some(part) = field(&row, 0).and_then(web::path::<Registration>)
            .and_then(|url| url.strip_prefix(&prefix))
        {
            if let Some(season) = number(part) {
                seasons.insert(season);
            } else if let Some(entry) = pair(part) {
                episodes.insert(entry);
            }
        }
    }
    if seasons.len() > 3 {
        return Err(Failure::Unavailable);
    }
    for season in seasons {
        let url = format!("{}/{path}/{season}", Registration::BASE);
        let page = web::fetch::<Registration>(&url)?;
        let mut found = false;
        for row in web::rows(&page, "a[href^='/show/']", &[("", "href")], 512)? {
            if let Some(entry) = field(&row, 0).and_then(web::path::<Registration>)
                .and_then(|url| url.strip_prefix(&prefix)).and_then(pair)
                && entry.0 == season
            {
                episodes.insert(entry);
                found = true;
            }
        }
        if !found {
            return Err(Failure::Unavailable);
        }
    }
    Ok(episodes)
}

impl Web for Registration {
    const ID: &'static str = "org.omnira.hi.toonix";
    const KEY: &'static str = "toonix";
    const NAME: &'static str = "Toonix";
    const LANG: &'static str = "hi";
    const BASE: &'static str = "https://toonix.bond";
    const INFO: &'static str = "फ़िल्में और सीरीज़। चुने गए एपिसोड पर उपलब्ध सीधे वीडियो विकल्प।";
    const LISTS: &'static [(&'static str, &'static str)] =
        &[("popular", "सीरीज़"), ("movies", "फ़िल्में")];

    fn list(section: &str, page: u32) -> Result<BookPage> {
        if page != 1 {
            return Ok(web::empty());
        }
        let (path, kind) = match section {
            "popular" => ("tv-shows", "series"),
            "movies" => ("movies", "movie"),
            _ => return Err(Failure::Unsupported),
        };
        let body = web::fetch::<Self>(&format!("{}/{path}", Self::BASE))?;
        cards(&body, Some(kind))
    }

    fn search(q: &str, page: u32) -> Result<BookPage> {
        if page != 1 {
            return Ok(web::empty());
        }
        let url = web::query(&format!("{}/search", Self::BASE), "q", q)?;
        cards(&web::fetch::<Self>(&url)?, None)
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        let mut info = web::info::<Self>(path, body, &[
            ("h1", ""), ("meta[name=description]", "content"),
            ("meta[property='og:image']", "content"), ("title", ""),
        ], None)?;
        info.title = info.title.trim_start_matches("Watch ")
            .trim_end_matches(" · Toonix").trim().to_string();
        if info.title.is_empty() || !general(&info.title) || info.title.starts_with("Not found") {
            return Err(Failure::Unavailable);
        }
        Ok(info)
    }

    fn kind(path: &str) -> Result<&'static str> {
        let (kind, slug) = web::route(path)?.split_once('/').ok_or(Failure::Permission)?;
        if slug.contains(['/', '.']) || !general(slug) {
            return Err(Failure::Permission);
        }
        match kind {
            "title" => Ok("movie"),
            "show" => Ok("series"),
            _ => Err(Failure::Permission),
        }
    }

    fn episodes(path: &str, body: &str) -> Result<Vec<Episode>> {
        let details = Self::details(path, body)?;
        if let Some(slug) = path.strip_prefix("title/") {
            return web::film::<Self>(&format!("watch/{slug}"), &details.title);
        }
        refs(path, body)?.into_iter().map(|(season, n)| {
            let target = format!("{path}/{season}/{n}");
            let mut ep = web::episode::<Self>(&target, &format!("एपिसोड {n}"), Some(n))
                .ok_or(Failure::InvalidResponse)?;
            ep.season = Some((season, format!("सीज़न {season}")));
            Ok(ep)
        }).collect()
    }

    fn playable(path: &str) -> bool {
        if web::route(path).is_err() || !general(path) || path.contains('.') {
            return false;
        }
        if let Some(slug) = path.strip_prefix("watch/") {
            return !slug.contains('/');
        }
        path.strip_prefix("show/").and_then(|p| p.split_once('/'))
            .and_then(|(_, suffix)| pair(suffix)).is_some()
    }

    fn resolve(page: &str, body: &str, links: &mut Links) -> Result<()> {
        if web::rows(body, "title", &[("", "")], 1)?.first().and_then(|r| field(r, 0))
            .is_some_and(|title| !general(title) || title.starts_with("Not found"))
        {
            return Err(Failure::Unavailable);
        }
        let mut player = None;
        flight::records(body, &["servers", "legacySrc"], |row| {
            if !row["servers"].is_array() && !row["legacySrc"].is_string() {
                return Ok(());
            }
            if player.is_some() {
                return Err(Failure::InvalidResponse);
            }
            player = Some(row.clone());
            Ok(())
        })?;
        let data = player.ok_or(Failure::Unavailable)?;
        let mut seen = BTreeSet::new();
        let mut add = |src: &str, provider: &str, label: Option<&str>, hls: bool| -> Result<()> {
            let Some(url) = web::direct_url(page, src) else { return Ok(()) };
            if url.contains('?') || url.contains("/api/hydrax/") || seen.len() >= 32
                || seen.contains(&url)
            {
                return Ok(());
            }
            let mut hash = DefaultHasher::new();
            hash.write(url.as_bytes());
            let Some(track) = media::video(
                &url, hls.then_some("hls"), provider, label.and_then(media::quality),
                None, None, &format!("{:x}", hash.finish()),
            ) else { return Ok(()) };
            seen.insert(url);
            links.add(track)?;
            Ok(())
        };
        for server in data["servers"].as_array().into_iter().flatten().take(24) {
            // These flags select the Hydrax and embedded player APIs.
            if !server.is_object() || !flight::permitted(server) {
                continue;
            }
            let name = match server["key"].as_str() {
                Some("ra") => "Toonix Ani",
                Some("ad-hx") => "Toonix Sora",
                _ => Self::NAME,
            };
            if let Some(versions) = server["versions"].as_array().filter(|v| !v.is_empty()) {
                for version in versions.iter().take(16) {
                    if flight::permitted(version) && let Some(src) = version["src"].as_str() {
                        add(src, name, version["label"].as_str(), true)?;
                    }
                }
            } else if let Some(src) = server["src"].as_str() {
                add(src, name, None, true)?;
            }
        }
        if let Some(src) = data["legacySrc"].as_str() {
            add(src, "Toonix Legacy", None, false)?;
        }
        if seen.is_empty() {
            return Err(Failure::Unavailable);
        }
        Ok(())
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 2>);
