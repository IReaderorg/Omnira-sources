// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::{Players, api};
use omnira_regional_video::{
    Guest, episode, players, routing,
    web::{self, Episode, Hosted, Result, Web, field, rows},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request, Track},
    protocol::{BookDetails, BookPage},
    templates::media::Edition,
};
use std::collections::BTreeMap;

fn slug(path: &str) -> Option<&str> {
    let leaf = path.strip_prefix("diziler/")?.trim_end_matches('/');
    api::slug(leaf.strip_suffix(".html").unwrap_or(leaf))
}

fn position(path: &str) -> Option<(&str, u32, u32)> {
    let clean = path.strip_prefix("izle/")?.trim_end_matches('/');
    let leaf = clean.strip_suffix(".html").unwrap_or(clean);
    let stem = leaf.strip_suffix("-bolum-izle").or_else(|| leaf.strip_suffix("-bolum"))?;
    let (name, ep) = stem.rsplit_once('-')?;
    let (root, season) = if let Some(s) = name.strip_suffix("-sezon") {
        let (title, raw) = s.rsplit_once('-')?;
        (title, episode::number(raw)?)
    } else {
        (name, 1)
    };
    Some((api::slug(root)?, season, episode::number(ep)?))
}

fn archive(old: bool) -> Result<BookPage> {
    let path = if old { "eski.diziler" } else { "" };
    let html = web::fetch::<Registration>(&format!("{}/{path}", Registration::BASE))?;
    let selector = if old { "div.dizi-boxpost a[href*='/diziler/']" } else { "ul.list_ a[href*='/diziler/']" };
    let mut batch = web::catalog::<Registration>(&html, selector, &[
        ("", "href"), ("", ""), ("img", "data-src"), ("", "title"), ("img", "src"),
    ], false)?;
    batch.books.retain(|v| api::name(&v.title).is_some());
    Ok(batch)
}

fn fold(text: &str) -> String {
    text.replace(['I', 'İ', 'ı'], "i").replace('-', " ").to_lowercase()
}

fn cards(root: &str, html: &str, records: &mut BTreeMap<(u32, u32), Episode>) -> Result<()> {
    for row in rows(html, "div.dizi-boxpost-cat a[href*='/izle/']", &[("", "href"), ("", ""), ("", "title")], 512)? {
        let Some(url) = field(&row, 0).and_then(web::path::<Registration>) else { continue };
        let Some((series, season, episode)) = position(url) else { continue };
        if root != series { continue; }
        let at = (season, episode);
        if let Some(existing) = records.get(&at) {
            if existing.target != url { return Err(Failure::Stale); }
            continue;
        }
        if records.len() == 512 { return Err(Failure::InvalidResponse); }
        let title = field(&row, 1).or_else(|| field(&row, 2)).and_then(api::name)
            .map_or_else(|| format!("{episode}. Bölüm"), str::to_owned);
        if !episode::agrees((Some(season), Some(episode)), &[&title]) { return Err(Failure::Stale); }
        records.insert(at, Episode {
            target: url.into(), title, number: Some(episode),
            season: Some((season, format!("{season}. Sezon"))),
        });
    }
    Ok(())
}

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

struct Registration;

impl Web for Registration {
    const ID: &'static str = "org.omnira.tr.ddizi";
    const KEY: &'static str = "ddizi";
    const BASE: &'static str = "https://www.ddizi.tel";
    const LANG: &'static str = "tr";
    const NAME: &'static str = "Ddizi";
    const INFO: &'static str = "Yerli diziler, eski diziler ve açık bölüm oynatıcıları.";
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const LISTS: &'static [(&'static str, &'static str)] = &[("current", "Yerli Diziler"), ("old", "Eski Diziler")];

    fn list(section: &str, page: u32) -> Result<BookPage> {
        if page > 1 { return Ok(web::empty()); }
        match section {
            "current" => archive(false), "old" => archive(true),
            _ => Err(Failure::Unsupported),
        }
    }

    fn search(term: &str, page: u32) -> Result<BookPage> {
        if page > 1 { return Ok(web::empty()); }
        // Neither archive requires the POST-only search form.
        let mut results = archive(false)?;
        for item in archive(true)?.books {
            if !results.books.iter().any(|v| v.key == item.key) { results.books.push(item); }
        }
        let key = fold(term);
        results.books.retain(|v| fold(&v.title).contains(&key));
        Ok(results)
    }

    fn kind(path: &str) -> Result<&'static str> {
        slug(path).map(|_| "series").ok_or(Failure::Permission)
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        let result = web::info::<Self>(path, body, &[
            ("ul.breadcrumbX li:last-child", ""), ("meta[name=description]", "content"),
            ("div.dizi-boxpost-cat img", "data-src"), ("title", ""), ("div.dizi-boxpost-cat img", "src"),
        ], None)?;
        api::name(&result.title).ok_or(Failure::Permission)?;
        Ok(result)
    }

    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        let root = slug(path).ok_or(Failure::Permission)?;
        let mut items = BTreeMap::new();
        cards(root, html, &mut items)?;
        // Fetch only linked continuations of this same archive, never infer
        // an episode from the number of cards or from the last-page label.
        let mut seen = std::collections::BTreeSet::new();
        for row in rows(html, "ul.pagination a[href]", &[("", "href")], 64)? {
            let Some(next) = field(&row, 0).and_then(web::path::<Self>) else { continue };
            let Some(n) = next.strip_prefix(path.trim_end_matches('/'))
                .and_then(|rest| rest.strip_prefix("/sayfa-")).and_then(episode::number) else { continue };
            if n <= 1 || !seen.insert(n) { continue; }
            if seen.len() > 3 { break; }
            let body = web::fetch::<Self>(&format!("{}/{next}", Self::BASE))?;
            cards(root, &body, &mut items)?;
        }
        Ok(items.into_values().collect())
    }

    fn playable(path: &str) -> bool { position(path).is_some() }

    fn selection(req: &Request, edition: Edition<'_>, path: &str) -> Result<Page> {
        if !Self::playable(path) || edition.work_kind != "series" { return Err(Failure::Permission); }
        let page = format!("{}/{path}", Self::BASE);
        let html = web::fetch::<Self>(&page)?;
        let selected = scope(path, &html)?;
        let selector = format!("div.video-g iframe[src]:not([srcdoc]):not(.ad):not(.trailer){}", film_controls::PASSIVE);
        let mut frames = Players::default();
        let mut player = None;
        for row in rows(&html, &selector, &[("", "src"), ("", "title")], 48)? {
            let Some(src) = field(&row, 0) else { continue };
            let title = field(&row, 1).unwrap_or_default();
            if !episode::agrees(selected, &[title]) || !players::public_hint(title) { continue; }
            let Some(full) = web::direct_url(&page, src) else { continue };
            if let Some(local) = film_controls::frames::local_page::<Self>(&full, path) {
                if local.strip_prefix("player/oynat/").and_then(api::slug).is_some() {
                    player.get_or_insert(full);
                }
            } else {
                frames.push(&full, title, edition, None);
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

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 2>);
