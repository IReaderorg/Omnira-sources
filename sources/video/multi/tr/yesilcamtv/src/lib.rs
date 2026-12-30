// SPDX-License-Identifier: GPL-3.0-or-later
use film_controls::frames::local_page;
use film_controls::{coordinate::excluded, frames::Frames};
use omnira_regional_video::{
    Guest,
    web::{self, Episode, Hosted, Result, Web, field, rows},
};
use omnira_regional_video::{media, routing};
use omnira_source_sdk::content::Track;
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    protocol::{BookDetails, BookPage},
    templates::media::Edition,
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

fn safe_path(path: &str) -> bool {
    web::route(path).is_ok()
        && !excluded(path)
        && !path.trim_end_matches('/').split('/').any(|part| {
            let word = part.to_ascii_lowercase();
            word.starts_with("wp-")
                || matches!(
                    word.as_str(),
                    "category"
                        | "tag"
                        | "oyuncu"
                        | "yil"
                        | "giris"
                        | "uye-ol"
                        | "page"
                        | "uye"
                        | "hesabim"
                        | "fragman"
                        | "settings"
                        | "register"
                        | "user"
                        | "feed"
                        | "premium"
                        | "embed"
                )
        })
}

fn series(path: &str) -> bool {
    path.split('/')
        .any(|s| matches!(s, "dizi" | "seri" | "series" | "anime"))
}

fn slot(raw: &str) -> Option<(Option<u32>, u32)> {
    let mut season = None;
    let mut ep = None;
    let mut words = raw.trim_end_matches('/').split(['-', '/', '_']).peekable();
    while let Some(word) = words.next() {
        let (place, suffix) = if let Some(rest) = word
            .strip_prefix("sezon")
            .or_else(|| word.strip_prefix("season"))
        {
            (&mut season, rest)
        } else if let Some(rest) = word
            .strip_prefix("bolum")
            .or_else(|| word.strip_prefix("episode"))
        {
            (&mut ep, rest)
        } else {
            continue;
        };
        let n = if suffix.is_empty() {
            words.next()?
        } else {
            suffix
        };
        if n.len() > 6 || !n.bytes().all(|b| b.is_ascii_digit()) || place.is_some() {
            return None;
        }
        *place = Some(n.parse::<u32>().ok().filter(|v| *v > 0)?);
    }
    Some((season, ep?))
}

fn cards(url: &str) -> Result<BookPage> {
    let html = web::fetch::<Registration>(url)?;
    let mut page = web::empty();
    let mut keys = BTreeSet::new();
    for row in rows(
        &html,
        "div.poster a[href]",
        &[
            ("", "href"),
            ("", "title"),
            ("img", "alt"),
            ("", ""),
            ("img", "data-src"),
            ("img", "src"),
        ],
        512,
    )? {
        let Some(href) = field(&row, 0) else { continue };
        let Some(title) = field(&row, 1)
            .or_else(|| field(&row, 2))
            .or_else(|| field(&row, 3))
            .filter(|title| !excluded(title))
        else {
            continue;
        };
        if let Some(item) =
            web::item::<Registration>(href, title, field(&row, 4).or_else(|| field(&row, 5)))
            && keys.insert(item.key.clone())
        {
            page.books.push(item);
        }
    }
    Ok(page)
}

fn choice(target: &str) -> Option<(&str, &'static str)> {
    let (key, path) = target.split_once('/')?;
    if !safe_path(path) || web::route(target).is_err() {
        return None;
    }
    match key {
        "film" if !series(path) && slot(path).is_none() => Some((path, "movie")),
        "ep" if series(path) && slot(path).is_some() => Some((path, "series")),
        _ => None,
    }
}

fn public_video(v: &Value) -> bool {
    v["@type"].as_str() == Some("VideoObject")
        && ![
            "licenseUrl",
            "drm",
            "headers",
            "cookies",
            "referer",
            "token",
            "isFamilyFriendly",
            "trailer",
            "requiresSubscription",
            "isAccessibleForFree",
            "expires",
            "expiresAt",
        ]
        .iter()
        .any(|key| {
            let field = &v[*key];
            if field.is_null() {
                return false;
            }
            match *key {
                "isAccessibleForFree" | "isFamilyFriendly" => field.as_bool() != Some(true),
                "requiresSubscription" | "drm" => field.as_bool() != Some(false),
                _ => true,
            }
        })
        && !v["name"]
            .as_str()
            .is_some_and(|label| excluded(label) || label.to_lowercase().contains("fragman"))
}

fn json_player(html: &str) -> Result<Option<Value>> {
    let mut object = None;
    for row in rows(html, "script[type='application/ld+json']", &[("", "")], 16)? {
        let Some(raw) = field(&row, 0).filter(|s| s.len() <= 32_768) else {
            continue;
        };
        let Ok(item) = serde_json::from_str::<Value>(raw) else {
            continue;
        };
        if !public_video(&item) {
            continue;
        }
        if object.replace(item).is_some() {
            return Err(Failure::Stale);
        }
    }
    Ok(object)
}

fn controls(url: &str, html: &str, kind: &str, frames: &mut Frames) -> Result<Vec<Track>> {
    frames.read(html, "iframe[src]", kind)?;
    match web::html5_tracks(
        url,
        html,
        Registration::NAME,
        "video:not([data-headers]):not([data-cookie])",
    ) {
        Ok(t) => Ok(t),
        Err(Failure::Unavailable) => Ok(vec![]),
        Err(e) => Err(e),
    }
}

fn merge(tracks: &mut Vec<Track>, incoming: Track) {
    if tracks.len() >= 64 || incoming.cast || incoming.download {
        return;
    }
    if tracks.iter().any(|t| {
        t.key == incoming.key
            || (t.kind == incoming.kind && t.language == incoming.language && t.url == incoming.url)
    }) {
        return;
    }
    tracks.push(incoming);
}

struct Registration;

impl Web for Registration {
    const ID: &'static str = "org.omnira.tr.yesilcamtv";
    const KEY: &'static str = "yesilcamtv";
    const BASE: &'static str = "https://yesilcamtv.com.tr";
    const LANG: &'static str = "tr";
    const NAME: &'static str = "YesilCamTv";
    const INFO: &'static str =
        "Filmler ve diziler, bölüm seçimi ve ayrı onay gerektiren oynatıcılar.";
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("aile", "Aile"),
        ("aksiyon", "Aksiyon"),
        ("belgesel", "Belgesel"),
        ("bilim-kurgu", "Bilim Kurgu"),
        ("dram", "Dram"),
        ("fantastik", "Fantastik"),
        ("gerilim", "Gerilim"),
        ("gizem", "Gizem"),
        ("komedi", "Komedi"),
        ("korku", "Korku"),
        ("macera", "Macera"),
        ("muzik", "Müzik"),
        ("romantik", "Romantik"),
    ];

    fn list(section: &str, n: u32) -> Result<BookPage> {
        if n != 1 {
            return Ok(web::empty());
        }
        if !Self::LISTS.iter().any(|(id, _)| *id == section) {
            return Err(Failure::Unsupported);
        }
        cards(&format!("{}/category/{section}/", Self::BASE))
    }

    fn search(query: &str, n: u32) -> Result<BookPage> {
        if n != 1 {
            return Ok(web::empty());
        }
        let lookup = |q: &str| cards(&web::query(&format!("{}/", Self::BASE), "s", q)?);
        let mut page = lookup(query)?;
        if page.books.is_empty()
            && let Some((head, _)) = query.split_once(' ')
            && !head.is_empty()
        {
            page = lookup(head)?;
            let folded = query.to_lowercase();
            page.books
                .retain(|entry| entry.title.to_lowercase().contains(&folded));
        }
        Ok(page)
    }

    fn kind(path: &str) -> Result<&'static str> {
        if !safe_path(path) || slot(path).is_some() {
            return Err(Failure::Permission);
        }
        Ok(if series(path) { "series" } else { "movie" })
    }

    fn details(path: &str, html: &str) -> Result<BookDetails> {
        let mut detail = web::info::<Self>(
            path,
            html,
            &[
                ("meta[property='og:title']", "content"),
                ("#film-aciklama", ""),
                ("meta[property='og:image']", "content"),
                ("h1", ""),
            ],
            None,
        )?;
        if excluded(&detail.title) || detail.title.to_lowercase().contains("fragman") {
            return Err(Failure::Permission);
        }
        if detail.description.is_none() {
            let meta = rows(html, "meta[name=description]", &[("", "content")], 2)?;
            detail.description = meta
                .first()
                .and_then(|r| field(r, 0))
                .filter(|s| s.len() <= 8192)
                .map(str::to_owned);
        }
        Ok(detail)
    }

    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        let detail = Self::details(path, html)?;
        let root = path.trim_end_matches('/');
        let mut entries = BTreeMap::new();
        for row in rows(
            html,
            "a[href*='bolum'], a[href*='episode']",
            &[("", "href"), ("", "")],
            512,
        )? {
            let Some(href) = field(&row, 0).and_then(web::path::<Self>) else {
                continue;
            };
            let Some(rest) = href
                .strip_prefix(root)
                .filter(|s| s.starts_with(['/', '-', '_']))
            else {
                continue;
            };
            let Some((season, ep)) = slot(rest) else {
                continue;
            };
            if !series(path) {
                return Err(Failure::Stale);
            }
            let target = format!("ep/{href}");
            if !Self::playable(&target) {
                continue;
            }
            let title = field(&row, 1)
                .filter(|v| v.len() <= 512 && !excluded(v))
                .map_or_else(|| format!("{ep}. Bölüm"), str::to_owned);
            let item = Episode {
                target: target.clone(),
                title,
                number: Some(ep),
                season: season.map(|n| (n, format!("{n}. Sezon"))),
            };
            if entries
                .insert((season, ep), item)
                .is_some_and(|v| v.target != target)
            {
                return Err(Failure::Stale);
            }
        }
        if series(path) {
            return Ok(entries.into_values().collect());
        }
        Ok(vec![Episode {
            target: format!("film/{path}"),
            title: detail.title,
            number: None,
            season: None,
        }])
    }

    fn playable(target: &str) -> bool {
        choice(target).is_some()
    }

    fn selection(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        let (path, kind) = choice(target).ok_or(Failure::Permission)?;
        if kind != edition.work_kind {
            return Err(Failure::Permission);
        }
        let page = format!("{}/{path}", Self::BASE);
        let html = web::fetch::<Self>(&page)?;
        let mut frames = Frames::default();
        let mut tracks = controls(&page, &html, kind, &mut frames)?;
        if let Some(video) = json_player(&html)? {
            let mut wrapper = None;
            for key in ["contentUrl", "embedUrl", "embed_url", "player_url"] {
                let Some(url) = video[key].as_str().and_then(|s| web::direct_url(&page, s)) else {
                    continue;
                };
                if url == page || url.contains(['?', '#']) || excluded(&url) {
                    continue;
                }
                if let Some(t) = media::video(
                    &url,
                    None,
                    Self::NAME,
                    video["videoQuality"].as_str().and_then(media::quality),
                    None,
                    video["inLanguage"].as_str(),
                    "object",
                ) {
                    merge(&mut tracks, t);
                } else if let Some(next) = local_page::<Self>(&url, path) {
                    if next.split('/').any(|s| s == "embed") && wrapper.is_none() {
                        wrapper = Some(url);
                    }
                } else {
                    frames.push(&url, "", kind);
                }
            }
            if let Some(url) = wrapper {
                match web::fetch::<Self>(&url) {
                    Ok(inner) => {
                        for t in controls(&url, &inner, kind, &mut frames)? {
                            merge(&mut tracks, t);
                        }
                    }
                    Err(Failure::Removed | Failure::Unavailable) => {}
                    Err(why) => return Err(why),
                }
            }
        }
        tracks.extend(frames.into_tracks());
        routing::selected(req, edition, Self::NAME, tracks)
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 4>);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_episode_routes_never_become_films() {
        assert_eq!(slot("dizi/sira/sezon-2-bolum-03/"), Some((Some(2), 3)));
        assert_eq!(slot("seri/show/episode/7"), Some((None, 7)));
        for link in [
            "film/dizi/blue/bolum-1",
            "ep/dizi/blue/episode-1-episode-2",
            "film/tag/sky/",
        ] {
            assert!(!Registration::playable(link));
        }
    }

    #[test]
    fn refuse_an_unrelated_or_restricted_object() {
        for data in [
            serde_json::json!({"@type":"Movie","contentUrl":"https://media.invalid/x.mp4"}),
            serde_json::json!({"@type":"VideoObject","requiresSubscription":true}),
            serde_json::json!({"@type":"VideoObject","isAccessibleForFree":false}),
            serde_json::json!({"@type":"VideoObject","name":"Film Fragman"}),
        ] {
            assert!(!public_video(&data));
        }
    }
}
