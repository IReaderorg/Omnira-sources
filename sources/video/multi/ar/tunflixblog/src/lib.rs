// SPDX-License-Identifier: Apache-2.0
//! One public Blogger post and its expressly linked local player page.
//! Never rewrite player origins or construct resolutions from a CDN base.
#[path = "../../fivetv/src/arabic.rs"]
pub mod arabic;

#[path = "../../../id/indomax/src/player_reference.rs"]
pub mod reference;
mod literal;
mod seasons;
mod window;

use omnira_regional_video::{
    Guest, media, routing,
    web::{self, Episode, Result, Web, field},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request, Track},
    host::html::Node,
    protocol::{BookDetails, BookPage},
    templates::media::Edition,
};
use serde_json::Value;
use std::{collections::{BTreeMap, BTreeSet}, hash::{DefaultHasher, Hasher}};

struct Registration;

fn series(name: &str) -> bool {
    name.to_ascii_lowercase().split(|c: char| !c.is_alphanumeric())
        .any(|s| matches!(s, "مسلسل" | "الموسم" | "season" | "saison" | "series")
            || s.strip_prefix('s').and_then(arabic::digits).is_some())
}

fn feed(url: &str, count: usize) -> Result<BookPage> {
    let text = web::fetch::<Registration>(url)?;
    let body: Value = serde_json::from_str(&text).map_err(|_| Failure::InvalidResponse)?;
    if !body["feed"].is_object() {
        return Err(Failure::InvalidResponse);
    }
    let mut page = web::empty();
    let mut seen = BTreeSet::new();
    for entry in body["feed"]["entry"].as_array().into_iter().flatten().take(count) {
        let Some(title) = entry["title"]["$t"].as_str() else { continue };
        let Some(url) = entry["link"].as_array().into_iter().flatten()
            .find(|link| link["rel"].as_str() == Some("alternate"))
            .and_then(|link| link["href"].as_str())
        else { continue };
        let Some(path) = web::path::<Registration>(url) else { continue };
        if arabic::blocked(title) || series(title) != series(path) {
            continue;
        }
        if let Some(item) = web::item::<Registration>(
            path, title, entry["media$thumbnail"]["url"].as_str(),
        ) && seen.insert(item.key.clone()) {
            page.books.push(item);
        }
    }
    Ok(page)
}

fn post(path: &str) -> bool {
    if web::route(path).is_err() || arabic::blocked(path)
        || path.contains("about-us") || path.contains("dmca")
    {
        return false;
    }
    let Some(base) = path.strip_suffix(".html") else { return false };
    let mut parts = base.split('/');
    match (parts.next(), parts.next(), parts.next(), parts.next()) {
        (Some("p"), Some(_), None, None) => true,
        (Some(year), Some(month), Some(_), None) =>
            year.len() == 4 && year.bytes().all(|b| b.is_ascii_digit())
                && month.len() == 2 && matches!(arabic::digits(month), Some(1..=12)),
        _ => false,
    }
}

fn player(path: &str, html: &str) -> Result<(String, String)> {
    if path.starts_with("p/") {
        return Ok((format!("{}/{path}", Registration::BASE), html.to_owned()));
    }
    let mut paths = BTreeSet::new();
    for row in web::rows(html, &format!(".post-body a[href*='/p/']{}", arabic::PUBLIC),
        &[("", "href")], 16)?
    {
        if let Some(target) = field(&row, 0).and_then(web::path::<Registration>)
            && target.starts_with("p/") && post(target)
        {
            paths.insert(target.to_owned());
        }
    }
    if paths.len() != 1 {
        return Err(Failure::Unavailable);
    }
    let target = paths.pop_first().ok_or(Failure::Unavailable)?;
    let url = format!("{}/{target}", Registration::BASE);
    let html = web::fetch::<Registration>(&url)?;
    Ok((url, html))
}

struct Choice {
    title: String,
    tracks: Vec<Track>,
}

// A frame is proposed only when the episode itself names a registered
// service. It is never fetched by this guest or reinterpreted as a file.
fn track(url: &str, title: &str, edition: Edition<'_>) -> Option<Track> {
    if url.contains(['?', '#', '%', '@', '\\']) || arabic::blocked(url)
        || !url.starts_with("https://") || url.split('/').any(|s| matches!(s, "." | ".."))
    {
        return None;
    }
    if reference::named(url) {
        if !routing::ROUTING.supported() { return None; }
        let mut mirror = reference::frame_for(url, edition)?;
        media::describe_choice(&mut mirror, title, "Multi Audio");
        return Some(mirror);
    }
    let mut hash = DefaultHasher::new();
    hash.write(url.as_bytes());
    let id = format!("{:x}", hash.finish());
    let (language, multi) = media::audio_hint(title);
    let height = media::quality(url).or_else(|| media::quality(title));
    let mut file = media::video(url, None, Registration::NAME, height, None, language, &id)?;
    if multi { file.edition = Some("Multi Audio".into()); }
    Some(file)
}

fn controls(body: &str, edition: Edition<'_>) -> Result<BTreeMap<u32, Choice>> {
    let mut items = BTreeMap::<u32, Choice>::new();
    let mut add = |n: u32, title: &str, url: &str, expiry: Option<u64>| -> Result<()> {
        if !(1..=999_999).contains(&n) || title.is_empty() || title.len() > 512
            || arabic::blocked(title)
            || arabic::episode(title).is_some_and(|v| v != n)
        {
            return Ok(());
        }
        let Some(mut offer) = track(url, title, edition) else { return Ok(()) };
        offer.expires_at = expiry;
        let choice = items.entry(n).or_insert_with(|| Choice { title: title.to_owned(), tracks: vec![] });
        if choice.title != title { return Err(Failure::Stale); }
        if let Some(old) = choice.tracks.iter_mut().find(|t| t.key == offer.key) {
            old.expires_at = old.expires_at.into_iter().chain(expiry).min();
            return Ok(());
        }
        if choice.tracks.len() >= 32 { return Err(Failure::InvalidResponse); }
        choice.tracks.push(offer);
        Ok(())
    };

    // No host probing or JavaScript execution. Read only complete literal
    // lists, with no protected wrapper or extra object fields.
    for section in body.split("<script").skip(1).take(64) {
        let Some((attrs, content)) = section.split_once('>') else { continue };
        let Some((script, _)) = content.split_once("</script>") else { continue };
        if attrs.contains("src=") || !script.contains("baseURL") { continue; }
        for line in script.split(';').filter(|s| s.contains("baseURL")) {
            let Some(entries) = literal::episodes(line) else { continue };
            for (n, title, file) in entries { add(n, &title, &file, None)?; }
        }
    }
    if body.contains("data-embed-url") {
        let root = Node::parse(body).map_err(|_| Failure::InvalidResponse)?;
        let selector = format!(
            "[data-embed-url][data-embed-id]{}:not([data-auth]):not([data-crypt]):not([data-token])\
             :not([data-premium]):not([data-protected]):not([data-locked]):not([aria-hidden=true])\
             :not([disabled]):not([aria-disabled=true])",
            arabic::PUBLIC,
        );
        let rows = root.select(&selector).map_err(|_| Failure::InvalidResponse)?;
        if rows.len() > 512 { return Err(Failure::InvalidResponse); }
        for node in &rows {
            let Some(id) = node.attr("data-embed-id").as_deref().and_then(arabic::digits) else { continue };
            let Some(url) = node.attr("data-embed-url") else { continue };
            let Some(end) = reference::expiry(node, None) else { continue };
            let label = node.text();
            if label.trim().is_empty() {
                add(id, &format!("الحلقة {id}"), &url, end)?;
            } else {
                add(id, label.trim(), &url, end)?;
            }
        }
    }
    Ok(items)
}

fn standalone(html: &str) -> bool {
    !html.contains("data-embed-url") && !html.contains("baseURL") && !html.contains("WORKER")
}

fn target_parts(path: &str) -> Option<(&str, Option<u32>)> {
    if post(path) && !series(path) {
        return Some((path, None));
    }
    let (num, path) = path.split_once('/')?;
    let n = arabic::digits(num.strip_prefix('e')?)?;
    (post(path) && series(path) && format!("e{n}") == num).then_some((path, Some(n)))
}

impl Web for Registration {
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const ID: &'static str = "org.omnira.ar.tunflixblog";
    const KEY: &'static str = "tunflixblog";
    const NAME: &'static str = "TUNFLIX BLOG";
    const LANG: &'static str = "ar";
    const BASE: &'static str = "https://ttunflix.blogspot.com";
    const INFO: &'static str = "أفلام ومسلسلات من المدوّنة بملفات مباشرة وحلقات مرقّمة.";
    const LISTS: &'static [(&'static str, &'static str)] = &[("latest", "آخر الإضافات")];

    fn list(_: &str, n: u32) -> Result<BookPage> {
        if n != 1 {
            return Ok(web::empty());
        }
        feed(&format!("{}/feeds/posts/default?alt=json&max-results=30", Self::BASE), 30)
    }

    fn search(q: &str, n: u32) -> Result<BookPage> {
        if n != 1 || arabic::blocked(q) {
            return Ok(web::empty());
        }
        let url = web::query(&format!("{}/feeds/posts/default?alt=json", Self::BASE), "q", q)?;
        feed(&format!("{url}&max-results=20"), 20)
    }

    fn kind(path: &str) -> Result<&'static str> {
        if !post(path) {
            return Err(Failure::Permission);
        }
        Ok(if series(path) { "series" } else { "movie" })
    }

    fn details(path: &str, html: &str) -> Result<BookDetails> {
        let info = web::info::<Self>(path, html, &[
            ("h1.entry-title", ""), (".story-content", ""),
            ("meta[property='og:image']", "content"), ("title", ""),
        ], None)?;
        if arabic::blocked(&info.title) || series(&info.title) != series(path) {
            return Err(Failure::Stale);
        }
        Ok(info)
    }

    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        let info = Self::details(path, html)?;
        let season = arabic::compatible(arabic::season(path), arabic::season(&info.title))?;
        let (_, body) = player(path, html)?;
        if !series(path) {
            let entries = controls(&body, Edition::movie())?;
            if entries.len() == 1 || entries.is_empty() && standalone(&body)
                && web::rows(&body, "video[src],video source[src]", &[("", "src")], 8)?
                    .iter().any(|row| field(row, 0).is_some())
            {
                return web::film::<Self>(path, &info.title);
            }
            return Err(Failure::Unavailable);
        }
        controls(&body, Edition::series())?.into_iter().map(|(n, entry)| {
            arabic::compatible(season, arabic::season(&entry.title))?;
            let mut ep = web::episode::<Self>(&format!("e{n}/{path}"), &entry.title, Some(n))
                .ok_or(Failure::InvalidResponse)?;
            ep.season = season.map(|s| (s, format!("الموسم {s}")));
            Ok(ep)
        }).collect()
    }

    fn playable(target: &str) -> bool {
        target_parts(target).is_some()
    }

    fn selection(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        let (path, number) = target_parts(target).ok_or(Failure::Permission)?;
        if Self::kind(path)? != edition.work_kind { return Err(Failure::Permission); }
        let body = web::fetch::<Self>(&format!("{}/{path}", Self::BASE))?;
        let info = Self::details(path, &body)?;
        let season = arabic::compatible(arabic::season(path), arabic::season(&info.title))?;
        let (page, player) = player(path, &body)?;
        let mut entries = controls(&player, edition)?;
        let selected = match number {
            Some(n) => entries.remove(&n),
            None if entries.len() == 1 => entries.pop_first().map(|(_, value)| value),
            None if entries.is_empty() && standalone(&player) => {
                let tracks = web::html5_tracks(&page, &player, Self::NAME, "video")?;
                return routing::selected(req, edition, Self::NAME, tracks);
            }
            _ => None,
        }.ok_or(Failure::Unavailable)?;
        arabic::compatible(season, arabic::season(&selected.title))?;
        routing::selected(req, edition, Self::NAME, selected.tracks)
    }
}

omnira_source_sdk::export_extended_source!(Guest<window::Catalogue, 4>);
