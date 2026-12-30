// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::{Provider, shelves};

use bigbull_public::Channel;
use omnira_regional_video::web::{self, Result, rows};
use omnira_source_sdk::{capabilities::Failure, protocol::BookPage};
use bigbull_public::Players;
use omnira_regional_video::{Guest, routing, web::{Episode, Hosted, Web, field}};
use omnira_source_sdk::{
    content::{Page, Request}, protocol::BookDetails, templates::media::Edition,
};
use bigbull_public::api;
use omnira_regional_video::media;
use omnira_source_sdk::content::Track;
use serde_json::Value;
struct Registration;
fn literal(link: &str) -> bool {
    link.starts_with("https://") && !link.contains(['?', '#', '@', '\\', '%'])
        && !film_controls::coordinate::excluded(link)
        && !film_controls::services::public_player_origin(link)
}

fn offer(tracks: &mut Vec<Track>, mut item: Track) {
    if tracks.len() >= 48 || !item.url.as_deref().is_some_and(literal)
        || item.cast || item.download
    {
        return;
    }
    if let Some(other) = tracks.iter_mut().find(|v| v.language == item.language && v.url == item.url) {
        other.expires_at = other.expires_at.into_iter().chain(item.expires_at.take()).min();
    } else if !tracks.iter().any(|v| v.key == item.key) {
        tracks.push(item);
    }
}

fn config(page: &str, name: &str) -> Option<Value> {
    let (left, rest) = page.split_once(name)?;
    if !left.ends_with("window.") || rest.contains(name) { return None; }
    let data = rest.trim_start().strip_prefix('=')?.trim_start();
    let mut decoded = serde_json::Deserializer::from_str(data).into_iter::<Value>();
    let value = decoded.next()?.ok()?;
    let len = decoded.byte_offset();
    if len > 96 * 1024 || !data[len..].trim_start().starts_with(';') || !public(&value) {
        return None;
    }
    Some(value)
}

fn public(row: &Value) -> bool {
    api::public(row) && ["cookies", "signed", "signature", "key", "authorization",
        "requiresAuth", "requiresSubscription", "expires"].iter().all(|k| row[*k].is_null())
}

fn records(page: &str, tracks: &mut Vec<Track>) {
    for (name, key) in [("NP_CONFIG", "sources"), ("PSOURCE_CONFIG", "parts")] {
        let Some(cfg) = config(page, name) else { continue };
        let Some(limit) = api::expiry(&cfg) else { continue };
        let Some(items) = cfg[key].as_array().filter(|v| v.len() <= 32) else { continue };
        // Do not turn a sequence of incomplete parts into quality options.
        if key == "parts" && items.len() != 1 { continue; }
        let mut found = false;
        for item in items.iter().filter(|row| public(row)) {
            let Some(file) = ["master", "file", "url"].iter().find_map(|k|
                item[*k].as_str().filter(|s| literal(s))) else { continue };
            let Some(end) = api::expiry(item) else { continue };
            let title = item["title"].as_str().or_else(|| item["label"].as_str()).unwrap_or("");
            if film_controls::coordinate::excluded(title) { continue; }
            let (language, multi) = media::audio_hint(title);
            if let Some(mut track) = media::video(file, None, Registration::NAME, media::quality(title),
                None, language, &format!("source{}", tracks.len()))
            {
                if multi { track.edition = Some("Multi Audio".into()); }
                track.expires_at = limit.into_iter().chain(end).min();
                offer(tracks, track);
                found = true;
            }
        }
        if !found { continue; }
        let Some(subs) = cfg["subtitles"].as_array().filter(|v| v.len() <= 16) else { continue };
        for sub in subs.iter().filter(|row| public(row)) {
            let Some(end) = api::expiry(sub) else { continue };
            let Some(src) = sub["url"].as_str().filter(|v| literal(v)) else { continue };
            let tag = sub["lang"].as_str().or_else(|| sub["label"].as_str());
            let lang = match tag {
                Some("Türkçe") => "tr", Some("İngilizce") => "en", Some(tag) => tag, None => continue,
            };
            if let Some(mut track) = media::caption(src, lang, None) {
                track.expires_at = limit.into_iter().chain(end).min();
                offer(tracks, track);
            }
        }
    }
}

fn wrapper(url: &str) -> bool {
    let Some(local) = url.strip_prefix(Registration::BASE).and_then(|rest| rest.strip_prefix('/'))
        else { return false };
    local.strip_prefix("psource/").or_else(|| local.strip_prefix("dzembed.php?id="))
        .and_then(api::slug).is_some()
}

fn grid(url: &str, n: u32, search: bool) -> Result<BookPage> {
    let html = web::fetch::<Channel<Registration>>(url)?;
    let mut items = if search {
        web::catalog::<Channel<Registration>>(&html, "div.single-item", &[
            ("div.cat-img a", "href"), ("div.categorytitle a", ""), ("img", "data-src"),
            ("img", "alt"), ("img", "src"),
        ], false)?
    } else {
        let selector = format!("a[href*='sayfa={}']", n.saturating_add(1));
        let next = !rows(&html, &selector, &[("", "href")], 16)?.is_empty();
        web::catalog::<Channel<Registration>>(&html, "a.r-card[href]", &[
            ("", "href"), ("img", "alt"), ("img", "data-src"), ("", "title"), ("img", "src"),
        ], next)?
    };
    items.books.retain(|item| api::name(&item.title).is_some());
    Ok(items)
}

impl Provider for Registration {
    const ID: &'static str = "org.omnira.tr.dizimanya";
    const KEY: &'static str = "dizimanya";
    const BASE: &'static str = "https://dizimanya.com";
    const NAME: &'static str = "Dizimanya";
    const INFO: &'static str = "Diziler, bölüm bağlantıları ve herkese açık oynatıcı seçenekleri.";
    const PREFIXES: &'static [(&'static str, &'static str)] = &[
        ("dizi/", "series"),
    ];
    const SEARCH: (&'static str, &'static str) = ("", "s");

    shelves!(
        "new", "Son Eklenen Diziler", "diziler/?filtrele=tarih&sirala=DESC&sayfa={page}";
        "popular", "Popüler Diziler", "diziler/?filtrele=imdb&sirala=DESC&sayfa={page}";
    );

    fn list(key: &str, page: u32) -> Result<BookPage> {
        let n = Self::LISTS.iter().position(|v| v.0 == key).ok_or(Failure::Unsupported)?;
        let path = Self::PATHS[n];
        if page > 1 && !path.contains("{page}") { return Ok(web::empty()); }
        let path = path.replace("{page}", &page.to_string());
        grid(&format!("{}/{path}", Self::BASE), page, false)
    }

    fn search(q: &str, page: u32) -> Result<BookPage> {
        if page > 1 { return Ok(web::empty()); }
        let url = web::query(&format!("{}/{}", Self::BASE, Self::SEARCH.0), Self::SEARCH.1, q)?;
        grid(&url, page, true)
    }
}

struct PlayerPage;

impl Web for PlayerPage {
    const ID: &'static str = Registration::ID;
    const NAME: &'static str = Registration::NAME;
    const BASE: &'static str = Registration::BASE;
    const LANG: &'static str = "tr";
    const KEY: &'static str = Registration::KEY;
    const INFO: &'static str = Registration::INFO;
    const LISTS: &'static [(&'static str, &'static str)] = Registration::LISTS;
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;

    fn kind(path: &str) -> Result<&'static str> { Channel::<Registration>::kind(path) }
    fn list(section: &str, page: u32) -> Result<BookPage> { Registration::list(section, page) }
    fn search(query: &str, page: u32) -> Result<BookPage> { Registration::search(query, page) }

    fn details(path: &str, html: &str) -> Result<BookDetails> {
        Channel::<Registration>::details(path, html)
    }

    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        Channel::<Registration>::episodes(path, html)
    }

    fn playable(path: &str) -> bool {
        path.starts_with("ep/") && Channel::<Registration>::playable(path)
    }

    fn selection(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        if edition.work_kind != "series" || !Self::playable(target) {
            return Err(Failure::Permission);
        }
        let path = target.strip_prefix("ep/").ok_or(Failure::Permission)?;
        let page = format!("{}/{path}", Self::BASE);
        let html = web::fetch::<Self>(&page)?;
        let selector = format!("iframe:not(.ad):not([srcdoc]):not(.trailer){}", film_controls::PASSIVE);
        let mut frames = Players::default();
        let mut player = None;
        for row in rows(&html, &selector, &[("", "data-src"), ("", "data-lazy-src"), ("", "src"), ("", "title")], 64)? {
            let Some(src) = (0..3).find_map(|i| field(&row, i)) else { continue };
            let Some(url) = web::direct_url(&page, src) else { continue };
            if wrapper(&url) {
                player.get_or_insert(url);
            } else {
                frames.push(&url, field(&row, 3).unwrap_or(""), edition, None);
            }
        }
        let mut tracks = Vec::new();
        if let Some(url) = player {
            match web::fetch::<Self>(&url) {
                Ok(page) => records(&page, &mut tracks),
                Err(Failure::Removed | Failure::Network | Failure::Unavailable) => {}
                Err(e) => return Err(e),
            }
        }
        tracks.extend(frames.into_tracks());
        if tracks.is_empty() { return Err(Failure::Unavailable); }
        routing::selected(req, edition, Self::NAME, tracks)
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<PlayerPage>, 4>);
