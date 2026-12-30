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
use omnira_regional_video::media;
use omnira_source_sdk::content::Track;
struct Registration;
fn listing(url: &str) -> Result<BookPage> {
    let html = web::fetch::<Channel<Registration>>(url)?;
    let mut page = web::catalog::<Channel<Registration>>(&html, "div.movie-box, div.episode-box", &[
        ("div.name a, a[title]", "href"), ("div.name a, a[title]", "title"),
        ("img", "data-src"), ("div.name a, span.serietitle", ""), ("img", "src"),
    ], false)?;
    let other = bigbull_public::page_of::<Registration>(&html, "a.dz-card[href]", None)?;
    for card in other.books {
        if !page.books.iter().any(|v| v.key == card.key) { page.books.push(card); }
    }
    page.books.retain(|v| bigbull_public::api::name(&v.title).is_some());
    Ok(page)
}

fn file(origin: &str, raw: &str) -> Option<String> {
    let path = raw.strip_prefix(origin).filter(|p| p.starts_with('/')).unwrap_or(raw);
    let mut parts = path.strip_prefix("/storage/")?.split('/');
    if path.len() > 1024 || film_controls::coordinate::excluded(path) || !parts.all(|p| {
        !p.is_empty() && !matches!(p, "." | "..")
            && p.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    }) { return None; }
    Some(format!("{origin}{path}"))
}

fn player(raw: &str, index: usize) -> Option<(Track, Option<Track>)> {
    let (root, query) = raw.split_once('?')?;
    let (host, path) = root.strip_prefix("https://")?.split_once('/')?;
    if path != "player/player.html" || host.is_empty() || host.len() > 253 || !host.contains('.')
        || host.split('.').any(|s| s.is_empty() || s.starts_with('-') || s.ends_with('-')
            || !s.bytes().all(|b| b == b'-' || b.is_ascii_alphanumeric()))
        || host.rsplit('.').next()?.bytes().all(|b| b.is_ascii_digit())
        || query.len() > 3072 || query.contains('#') || film_controls::services::public_player_origin(raw)
    {
        return None;
    }
    let origin = format!("https://{host}");
    let mut args = std::collections::BTreeMap::new();
    for pair in query.split('&') {
        let (key, encoded) = pair.split_once('=')?;
        if !matches!(key, "v" | "video" | "subtitle" | "subtitleLang" | "label")
            || args.insert(key, web::form_value(encoded)?).is_some()
        {
            return None;
        }
    }
    if args.get("v")?.as_str() != "2" { return None; }
    let hls = file(&origin, args.get("video")?)?;
    if !hls.ends_with(".m3u8") { return None; }
    let main = media::video(&hls, None, Registration::NAME, None, None, None, &format!("player{index}"))?;
    // Only use a supplied timed text URL, never probe neighboring files.
    let caption = args.get("subtitle").and_then(|sub| {
        let src = file(&origin, sub)?;
        let lang = match args.get("subtitleLang").or_else(|| args.get("label")).map(String::as_str)? {
            "Türkçe" | "tur" | "tr" => "tr",
            "İngilizce" | "English" | "eng" | "en" => "en",
            value => media::language(value)?,
        };
        media::caption(&src, lang, None)
    });
    Some((main, caption))
}

impl Provider for Registration {
    const ID: &'static str = "org.omnira.tr.koreanturk";
    const KEY: &'static str = "koreanturk";
    const BASE: &'static str = "https://koreanturk.tv";
    const NAME: &'static str = "KoreanTurk";
    const INFO: &'static str = "Kore dizileri, yayınlanan bölüm oynatıcıları ve altyazılar.";
    const PREFIXES: &'static [(&'static str, &'static str)] = &[
        ("dizi/", "series"),
        ("diziler/", "series"),
        ("", "series"),
    ];
    const SEARCH: (&'static str, &'static str) = ("", "s");

    shelves!(
        "archive", "Dizi Arşivi", "dizi-arsivi/";
        "romantik", "Romantik", "dizi-kategori/romantik-dizileri-izle/";
        "aksiyon", "Aksiyon", "dizi-kategori/aksiyon-dizileri-izle/";
        "komedi", "Komedi", "dizi-kategori/komedi-dizileri-izle/";
        "bl", "BL", "dizi-kategori/bl-dizileri-izle/";
        "dram", "Dram", "dizi-kategori/dram-dizileri-izle/";
        "fantastik", "Fantastik", "dizi-kategori/fantastik-dizileri-izle/";
        "gerilim", "Gerilim", "dizi-kategori/gerilim-dizileri-izle/";
        "gizem", "Gizem", "dizi-kategori/gizem-dizileri-izle/";
        "suc", "Suç", "dizi-kategori/suc-dizileri-izle/";
        "genclik", "Gençlik", "dizi-kategori/genclik-dizileri-izle/";
        "tarih", "Tarih", "dizi-kategori/tarih-dizileri-izle/";
    );

    fn list(section: &str, page: u32) -> Result<BookPage> {
        let index = Self::LISTS.iter().position(|v| v.0 == section).ok_or(Failure::Unsupported)?;
        let url = format!("{}/{}", Self::BASE, Self::PATHS[index]);
        let url = if page == 1 { url } else { format!("{url}page/{page}/") };
        let mut items = listing(&url)?;
        items.has_next_page = !items.books.is_empty();
        Ok(items)
    }

    fn search(term: &str, page: u32) -> Result<BookPage> {
        if page > 1 { return Ok(web::empty()); }
        listing(&web::query(&format!("{}/", Self::BASE), "s", term)?)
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
        let pattern = format!("div.video-content iframe:not([srcdoc]):not(.ad):not(.trailer){}", film_controls::PASSIVE);
        let mut frames = Players::default();
        let mut tracks = Vec::new();
        for frame in rows(&html, &pattern, &[
            ("", "data-src"), ("", "data-lazy-src"), ("", "src"), ("", "title"),
        ], 16)? {
            let Some(raw) = (0..3).find_map(|i| field(&frame, i)) else { continue };
            let Some(url) = web::direct_url(&page, raw) else { continue };
            let label = field(&frame, 3).unwrap_or_default();
            if film_controls::coordinate::excluded(label) { continue; }
            if let Some((video, caption)) = player(&url, tracks.len()) {
                if !tracks.iter().any(|t: &Track| t.url == video.url) {
                    tracks.push(video);
                }
                if let Some(track) = caption && !tracks.iter().any(|t| t.key == track.key) {
                    tracks.push(track);
                }
            } else {
                frames.push(&url, label, edition, None);
            }
        }
        tracks.extend(frames.into_tracks());
        if tracks.is_empty() { return Err(Failure::Unavailable); }
        routing::selected(req, edition, Self::NAME, tracks)
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<PlayerPage>, 4>);
