// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::{Players, api};
use film_controls::coordinate::excluded;
use omnira_regional_video::{
    Guest, episode::number, media, routing,
    web::{self, Episode, Hosted, Result, Web, field, rows},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request, Track},
    protocol::{BookDetails, BookPage},
    templates::media::Edition,
};
use serde_json::Value;
use std::collections::BTreeMap;

fn index(value: &str) -> Option<u32> {
    let n = number(value)?;
    (n > 0 && n.to_string() == value).then_some(n)
}

fn insert(found: &mut BTreeMap<(u32, u32), Episode>, season: u32, episode: u32, url: &str,
    title: Option<&str>) -> Result<()>
{
    if let Some(first) = found.get(&(season, episode)) {
        return if first.target == url { Ok(()) } else { Err(Failure::Stale) };
    }
    if found.len() >= 512 { return Err(Failure::InvalidResponse); }
    found.insert((season, episode), Episode {
        target: url.into(), title: title.and_then(api::name).map(str::to_owned)
            .unwrap_or_else(|| format!("{episode}. Bölüm")),
        number: Some(episode), season: Some((season, format!("{season}. Sezon"))),
    });
    Ok(())
}

fn passive(row: &Value) -> bool {
    api::public(row)
        && ["isAccessibleForFree", "isFamilyFriendly"].iter().all(|k| row[*k].is_null() || row[*k] == true)
        && ["requiresAuth", "requiresSubscription", "trailerOnly"].iter().all(|k| row[*k].is_null() || row[*k] == false)
        && ["cookies", "expires", "licenseKey", "licenseUrl", "auth", "authorization"].iter()
            .all(|k| row[*k].is_null())
}

fn collect(req: &Request, edition: Edition<'_>, url: &str, html: &str) -> Result<Page> {
    let mut players = Players::default();
    let mut direct = Vec::new();
    match web::html5_tracks(url, html, Registration::NAME, "video:not([data-headers]):not([data-referer]):not([data-key])") {
        Ok(tracks) => direct.extend(tracks.into_iter().filter(|t| {
            t.url.as_deref().is_some_and(|raw| clean(raw) && !film_controls::services::public_player_origin(raw))
        })),
        Err(Failure::Unavailable) => {}
        Err(e) => return Err(e),
    }
    let frames = format!("iframe:not([srcdoc]):not(.trailer):not(.ad){}", film_controls::PASSIVE);
    for row in rows(html, &frames, &[("", "data-src"), ("", "src"), ("", "title")], 64)? {
        if let Some(src) = field(&row, 0).or_else(|| field(&row, 1)) {
            append(&mut direct, &mut players, edition, src, field(&row, 2).unwrap_or(""), None);
        }
    }

    // Only literal data on the selected page. Never treat the content of
    // arbitrary scripts, recommendations or ads as a video catalog.
    for row in rows(html, "script[type='application/ld+json'], script[type='application/json']",
        &[("", "")], 32)?
    {
        let Some(raw) = field(&row, 0).filter(|v| v.len() <= 96 * 1024) else { continue };
        let Ok(data) = api::parse(raw) else { continue };
        if !passive(&data) || data["@type"].as_str().is_some_and(|t| t != "VideoObject")
            || data.get("url").and_then(Value::as_str).is_some_and(|page| page != url)
        {
            continue;
        }
        let Some(expires) = api::expiry(&data) else { continue };
        for key in ["src", "master"] {
            if let Some(src) = data[key].as_str() {
                append(&mut direct, &mut players, edition, src,
                    data["videoQuality"].as_str().unwrap_or_default(), expires);
            }
        }
    }
    let count = 64usize.saturating_sub(direct.len());
    direct.extend(players.into_tracks().into_iter().take(count));
    routing::selected(req, edition, Registration::NAME, direct)
}

fn clean(url: &str) -> bool {
    url.starts_with("https://") && !url.contains(['@', '?', '#', '\\']) && !excluded(url)
        && !url.to_ascii_lowercase().contains("trailer")
}

fn append(direct: &mut Vec<Track>, players: &mut Players, edition: Edition<'_>, src: &str,
    label: &str, expires: Option<u64>)
{
    if !clean(src) || excluded(label) { return; }
    if film_controls::services::public_player_origin(src) {
        players.push(src, label, edition, expires);
    } else if let Some(same) = direct.iter_mut().find(|t| t.url.as_deref() == Some(src)) {
        same.expires_at = same.expires_at.into_iter().chain(expires).min();
    } else if direct.len() < 64 {
        let key = format!("v{}", direct.len());
        if let Some(mut track) = media::video(src, None, Registration::NAME, media::quality(label),
            None, media::audio_hint(label).0, &key)
        {
            track.expires_at = expires;
            direct.push(track);
        } else {
            players.push(src, label, edition, expires);
        }
    }
}

fn position(path: &str) -> Option<(&str, u32, u32)> {
    let (base, suffix) = path.trim_end_matches('/').split_once("/sezon-")?;
    let (s, e) = suffix.split_once("/bolum-")?;
    api::slug(base.strip_prefix("dizi/")?)?;
    Some((base, index(s)?, index(e)?))
}

fn listing(url: &str) -> Result<BookPage> {
    let html = web::fetch::<Registration>(url)?;
    let mut entries = web::catalog::<Registration>(&html, "a[href*='/dizi/'], a[href*='/film/']", &[
        ("", "href"), ("b, .tcn, h2, h3", ""), ("img", "data-src"), ("img", "alt"), ("img", "src"),
    ], false)?;
    entries.books.retain(|item| api::name(&item.title).is_some());
    Ok(entries)
}

struct Registration;

impl Web for Registration {
    const ID: &'static str = "org.omnira.tr.asyawatch";
    const KEY: &'static str = "asyawatch";
    const BASE: &'static str = "https://asyawatch.com";
    const LANG: &'static str = "tr";
    const NAME: &'static str = "AsyaWatch";
    const INFO: &'static str = "Asya dizileri, sezonları ve filmleri için açık oynatıcılar.";
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("new", "Yeni Diziler"), ("episodes", "Son Bölümler"), ("films", "Son Filmler"),
    ];

    fn list(section: &str, n: u32) -> Result<BookPage> {
        if n > 1 { return Ok(web::empty()); }
        let path = match section {
            "new" => "", "episodes" => "dizi-izle", "films" => "film-izle",
            _ => return Err(Failure::Unsupported),
        };
        listing(&format!("{}/{path}", Self::BASE))
    }

    fn search(term: &str, n: u32) -> Result<BookPage> {
        if n > 1 { return Ok(web::empty()); }
        listing(&web::query(&format!("{}/ara", Self::BASE), "q", term)?)
    }

    fn kind(path: &str) -> Result<&'static str> {
        let (group, slug) = path.trim_end_matches('/').split_once('/').ok_or(Failure::Permission)?;
        api::slug(slug).ok_or(Failure::Permission)?;
        match group {
            "dizi" => Ok("series"), "film" => Ok("movie"), _ => Err(Failure::Permission),
        }
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        let info = web::info::<Self>(path, body, &[
            ("h1", ""), ("meta[name=description]", "content"), ("meta[property='og:image']", "content"),
            ("meta[property='og:title']", "content"), ("img.poster", "src"),
        ], None)?;
        api::name(&info.title).ok_or(Failure::Permission)?;
        Ok(info)
    }

    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        let title = Self::details(path, html)?.title;
        let mut items = BTreeMap::new();
        let mut record = false;
        let film = Self::kind(path)? == "movie";
        for row in rows(html, "script[type='application/ld+json']", &[("", "")], 32)? {
            let Some(raw) = field(&row, 0).filter(|v| v.len() < 128 * 1024) else { continue };
            let Ok(data) = api::parse(raw) else { continue };
            let Some(role) = data["@type"].as_str().filter(|v| matches!(*v, "TVSeries" | "Movie")) else { continue };
            if record || (role == "Movie") != film || data["url"].as_str().is_some_and(|href| {
                web::path::<Self>(href).map(|v| v.trim_end_matches('/')) != Some(path.trim_end_matches('/'))
            }) {
                return Err(Failure::Stale);
            }
            if !passive(&data) { return Err(Failure::Permission); }
            record = true;
            if film { continue; }
            let season = &data["containsSeason"];
            if !passive(season) { continue; }
            let Some(episodes) = season["episode"].as_array().filter(|v| v.len() <= 512) else { continue };
            for entry in episodes.iter().filter(|row| passive(row)) {
                let Some(target) = entry["url"].as_str().and_then(web::path::<Self>) else { continue };
                let Some((root, s, e)) = position(target) else { continue };
                if root != path.trim_end_matches('/') { continue; }
                let matches = |value: &Value, expected| value.is_null()
                    || value.as_u64() == Some(u64::from(expected))
                    || value.as_str().and_then(index) == Some(expected);
                if !matches(&season["seasonNumber"], s) || !matches(&entry["episodeNumber"], e)
                {
                    return Err(Failure::Stale);
                }
                insert(&mut items, s, e, target, entry["name"].as_str())?;
            }
        }
        if film {
            return Ok(vec![Episode { target: path.to_owned(), title, number: None, season: None }]);
        }
        Ok(items.into_values().collect())
    }

    fn playable(path: &str) -> bool {
        position(path).is_some() || matches!(Self::kind(path), Ok("movie"))
    }

    fn selection(req: &Request, edition: Edition<'_>, path: &str) -> Result<Page> {
        let kind = if position(path).is_some() { "series" } else { Self::kind(path)? };
        if kind != edition.work_kind || !Self::playable(path) { return Err(Failure::Permission); }
        let url = format!("{}/{path}", Self::BASE);
        collect(req, edition, &url, &web::fetch::<Self>(&url)?)
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 4>);
