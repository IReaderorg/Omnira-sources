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
struct Registration;
fn cards(url: &str, page: u32) -> Result<BookPage> {
    let html = web::fetch::<Channel<Registration>>(url)?;
    let next = format!(".paginate-links a.next, a[href*='/page/{}/']", page.saturating_add(1));
    let more = !rows(&html, &next, &[("", "href")], 32)?.is_empty();
    let mut items = web::catalog::<Channel<Registration>>(&html, "div.single-item, #list-series", &[
        ("#categorytitle a, .cat-img a", "href"), ("#categorytitle a", ""),
        ("img", "data-src"), (".cat-img a", "title"), ("img", "src"),
    ], more)?;
    items.books.retain(|v| bigbull_public::api::name(&v.title).is_some());
    Ok(items)
}

fn archive(page: u32) -> String {
    let root = format!("{}/dizi-arsivi/", Registration::BASE);
    if page == 1 { root } else { format!("{root}page/{page}/") }
}

impl Provider for Registration {
    const ID: &'static str = "org.omnira.tr.diziyou";
    const KEY: &'static str = "diziyou";
    const BASE: &'static str = "https://www.diziyou.love";
    const NAME: &'static str = "DiziYou";
    const INFO: &'static str = "Dizi arşivi ve ilgili bölüm oynatıcısının ses ve altyazı seçenekleri.";
    const PREFIXES: &'static [(&'static str, &'static str)] = &[
        ("dizi/", "series"),
        ("", "series"),
    ];
    const SEARCH: (&'static str, &'static str) = ("", "s");

    shelves!(
        "latest", "Son Eklenenler", "filtrele=tarih&sirala=DESC";
        "archive", "Dizi Arşivi", "filtrele=alfabetik&sirala=ASC";
        "aksiyon", "Aksiyon", "tur=Aksiyon";
        "dram", "Dram", "tur=Dram";
        "komedi", "Komedi", "tur=Komedi";
        "korku", "Korku", "tur=Korku";
        "gerilim", "Gerilim", "tur=Gerilim";
        "gizem", "Gizem", "tur=Gizem";
        "bilim", "Bilim Kurgu", "tur=Bilim%20Kurgu";
        "romantik", "Romantik", "tur=Romantik";
    );

    fn list(section: &str, page: u32) -> Result<BookPage> {
        let n = Self::LISTS.iter().position(|v| v.0 == section).ok_or(Failure::Unsupported)?;
        cards(&format!("{}?{}", archive(page), Self::PATHS[n]), page)
    }

    fn search(term: &str, page: u32) -> Result<BookPage> {
        if page > 1 { return Ok(web::empty()); }
        let mut batch = cards(&web::query(&format!("{}/", Self::BASE), "s", term)?, 1)?;
        batch.has_next_page = false;
        Ok(batch)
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
        let selector = format!("iframe#diziyouPlayer[src]:not([srcdoc]){}", film_controls::PASSIVE);
        let frames = rows(&html, &selector, &[("", "src"), ("", "title")], 8)?;
        let [row] = frames.as_slice() else {
            return if frames.is_empty() { Err(Failure::Unavailable) } else { Err(Failure::Stale) };
        };
        let raw = field(row, 0).ok_or(Failure::Unavailable)?;
        let url = web::direct_url(&page, raw).ok_or(Failure::InvalidResponse)?;
        let mut tracks = Vec::new();
        let mut choices = Players::default();
        if let Some(child) = film_controls::frames::local_page::<Self>(&url, path) {
            if !child.starts_with("player/") && !child.starts_with("embed/") {
                return Err(Failure::Permission);
            }
            let response = web::fetch::<Self>(&url)?;
            match web::html5_tracks(&url, &response, Self::NAME, "video:not([data-key]):not([data-headers])") {
                Ok(found) => tracks.extend(found.into_iter().filter(|v| {
                    v.url.as_deref().is_some_and(|u| {
                        !u.contains(['?', '#', '@', '\\']) && !film_controls::coordinate::excluded(u)
                            && !film_controls::services::public_player_origin(u)
                    })
                })),
                Err(Failure::Unavailable) => {}
                Err(e) => return Err(e),
            }
            let embedded = format!("iframe[src]:not(.ad):not(.trailer):not([srcdoc]){}", film_controls::PASSIVE);
            for sub in rows(&response, &embedded, &[("", "src"), ("", "title")], 16)? {
                if let Some(src) = field(&sub, 0) {
                    choices.push(src, field(&sub, 1).unwrap_or_default(), edition, None);
                }
            }
        } else {
            choices.push(&url, field(row, 1).unwrap_or_default(), edition, None);
        }
        tracks.extend(choices.into_tracks());
        if tracks.is_empty() { return Err(Failure::Unavailable); }
        routing::selected(req, edition, Self::NAME, tracks)
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<PlayerPage>, 3>);
