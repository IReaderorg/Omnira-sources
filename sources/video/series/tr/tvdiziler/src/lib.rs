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
use omnira_regional_video::{episode, players};
use omnira_source_sdk::content::Track;
struct Registration;

fn scope(path: &str, html: &str) -> Result<episode::Coordinates> {
    let mut selected = players::page_scope(html)?;
    let leaf = path.trim_end_matches('/').rsplit('/').next().ok_or(Failure::Stale)?;
    let slug = leaf.strip_suffix(".html").unwrap_or(leaf);
    let (start, _) = slug.rsplit_once("-bolum").ok_or(Failure::Stale)?;
    let (name, n) = start.rsplit_once('-').ok_or(Failure::Stale)?;
    let episode = episode::number(n).ok_or(Failure::Stale)?;
    let season = if let Some(left) = name.strip_suffix("-sezon") {
        let (_, n) = left.rsplit_once('-').ok_or(Failure::Stale)?;
        Some(episode::number(n).ok_or(Failure::Stale)?)
    } else {
        None
    };
    selected = episode::merge(selected, (season, Some(episode))).ok_or(Failure::Stale)?;
    Ok(selected)
}

fn read_player(url: &str, body: &str, selected: episode::Coordinates,
    edition: Edition<'_>, frames: &mut Players) -> Result<Vec<Track>>
{
    let position = episode::merge(selected, players::page_scope(body)?).ok_or(Failure::Stale)?;
    let mut tracks = players::tracks(Registration::BASE, Registration::NAME, players::Layout::Jw, position, body)?;
    if tracks.is_empty() {
        match web::html5_tracks(url, body, Registration::NAME, "video:not([data-key]):not([data-headers])") {
            Ok(items) => tracks = items,
            Err(Failure::Unavailable) => {}
            Err(e) => return Err(e),
        }
    }
    tracks.retain(|track| track.url.as_deref().is_some_and(|raw| {
        !raw.contains(['?', '#', '@', '\\']) && !film_controls::services::public_player_origin(raw)
            && episode::agrees(position, &[&track.label, episode::filename(raw)])
    }));
    let frame_selector = format!("iframe[src]:not([srcdoc]):not(.trailer):not(.ad){}", film_controls::PASSIVE);
    for row in rows(body, &frame_selector, &[("", "src"), ("", "title")], 32)? {
        let label = field(&row, 1).unwrap_or_default();
        if let Some(src) = field(&row, 0)
            && players::public_hint(label) && episode::agrees(position, &[label])
        {
            frames.push(src, label, edition, None);
        }
    }
    Ok(tracks)
}


impl Provider for Registration {
    const ID: &'static str = "org.omnira.tr.tvdiziler";
    const KEY: &'static str = "tvdiziler";
    const BASE: &'static str = "https://tvdiziler.tv";
    const NAME: &'static str = "TvDiziler";
    const INFO: &'static str = "Dizi listesinden arama, bölüm ve sunucu seçimi.";
    const PREFIXES: &'static [(&'static str, &'static str)] = &[
        ("dizi/", "series"),
    ];
    const SEARCH: (&'static str, &'static str) = ("", "s");

    shelves!(
        "notable", "Dikkate Değer Diziler", "";
        "all", "Tüm Diziler", "dizi-izle";
    );

    fn cards(section: &str) -> &'static str {
        if section == "notable" { "div.remarkable-series div.poster-md a" }
        else { "div.series-list div.poster-md a" }
    }

    fn search(term: &str, n: u32) -> Result<BookPage> {
        if n != 1 { return Ok(web::empty()); }
        // The separate search form is POST-only. Filter the actual public list.
        let html = web::fetch::<Channel<Self>>(&format!("{}/dizi-izle", Self::BASE))?;
        bigbull_public::page_of::<Self>(&html, Self::cards("all"), Some(term))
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
        let selected = scope(path, &html)?;
        let mut frames = Players::default();
        let mut player = None;
        let selector = format!("[data-hhs]{}", film_controls::PASSIVE);
        for row in rows(&html, &selector, &[("", "data-hhs"), ("", "title"), ("", "")], 64)? {
            let Some(choices) = field(&row, 0).filter(|value| value.len() <= 8192) else { continue };
            let label = field(&row, 1).or_else(|| field(&row, 2)).unwrap_or_default();
            if !players::public_hint(label) || !episode::agrees(selected, &[label]) { continue; }
            for value in choices.split(',').map(str::trim).take(32) {
                if value.is_empty() || value.contains("/vid/kapat/") { continue; }
                let Some(next) = web::direct_url(&page, value) else { continue };
                if let Some(local) = film_controls::frames::local_page::<Self>(&next, path) {
                    if local.strip_prefix("vid/ply/").and_then(bigbull_public::api::slug).is_some() {
                        player.get_or_insert(next);
                    }
                } else {
                    frames.push(&next, label, edition, None);
                }
            }
        }
        let mut tracks = if let Some(url) = player {
            match web::fetch::<Self>(&url) {
                Ok(body) => read_player(&url, &body, selected, edition, &mut frames)?,
                Err(Failure::Network | Failure::Removed | Failure::Unavailable) => Vec::new(),
                Err(e) => return Err(e),
            }
        } else {
            Vec::new()
        };
        let free = 64usize.saturating_sub(tracks.len());
        tracks.extend(frames.into_tracks().into_iter().take(free));
        if tracks.is_empty() { return Err(Failure::Unavailable); }
        routing::selected(req, edition, Self::NAME, tracks)
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<PlayerPage>, 4>);
