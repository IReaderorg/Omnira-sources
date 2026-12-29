// SPDX-License-Identifier: Apache-2.0
//! One public Blogger post and its expressly linked local player page.
//! Never rewrite player origins or construct resolutions from a CDN base.
#[path = "../../fivetv/src/arabic.rs"]
pub mod arabic;

use omnira_regional_video::{
    Guest, media,
    web::{self, Episode, Hosted, Result, Row, Web, field},
};
use omnira_source_sdk::{
    capabilities::Failure,
    protocol::{BookDetails, BookPage},
    templates::playback::Links,
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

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
    files: Vec<Row>,
}

fn controls(body: &str) -> Result<BTreeMap<u32, Choice>> {
    let mut items: BTreeMap<u32, Choice> = BTreeMap::new();
    let mut add = |n: u32, title: &str, url: &str| -> Result<()> {
        if !(1..=999_999).contains(&n) || title.is_empty() || title.len() > 512
            || arabic::blocked(title) || arabic::blocked(url) || url.contains(['?', '#', '%'])
            || web::ordinal(title, &["الحلقة", "حلقة", "episode", "ep"]).is_some_and(|v| v != n)
            || media::video(url, None, Registration::NAME, None, None, None, "").is_none()
        {
            return Ok(());
        }
        let choice = items.entry(n).or_insert_with(|| Choice { title: title.to_owned(), files: vec![] });
        if choice.title != title {
            return Err(Failure::Stale);
        }
        if choice.files.len() >= 32 {
            return Err(Failure::InvalidResponse);
        }
        let quality = media::quality(url).map(|h| format!("{h}p"));
        choice.files.push(vec![Some(url.to_owned()), quality, None]);
        Ok(())
    };

    // Accept only public literal data objects. Ignore script expressions,
    // authorization settings, encoded payloads and extra properties.
    for section in body.split("<script").skip(1).take(64) {
        let Some((attributes, content)) = section.split_once('>') else { continue };
        let Some((script, _)) = content.split_once("</script>") else { continue };
        if attributes.contains("src=") || !script.contains("baseURL") {
            continue;
        }
        for raw in script.split('{').skip(1).take(512) {
            let Some((object, _)) = raw.split_once('}') else { continue };
            if object.len() > 4608 || !object.contains("baseURL") {
                continue;
            }
            let Ok(Value::Object(fields)) = serde_json::from_str(&format!("{{{object}}}")) else {
                continue;
            };
            if fields.len() != 3 {
                continue;
            }
            if let (Some(n), Some(title), Some(file)) = (
                fields.get("id").and_then(Value::as_u64).and_then(|v| u32::try_from(v).ok()),
                fields.get("title").and_then(Value::as_str),
                fields.get("baseURL").and_then(Value::as_str),
            ) {
                add(n, title, file)?;
            }
        }
    }
    for row in web::rows(body, &format!("[data-embed-url][data-embed-id]{}", arabic::PUBLIC),
        &[("", "data-embed-url"), ("", "data-embed-id"), ("", "")], 512)?
    {
        let Some(id) = field(&row, 1).and_then(arabic::digits) else { continue };
        let Some(url) = field(&row, 0) else { continue };
        let fallback = format!("الحلقة {id}");
        add(id, field(&row, 2).unwrap_or(&fallback), url)?;
    }
    Ok(items)
}

fn standalone(html: &str) -> bool {
    !html.contains("data-embed-url") && !html.contains("baseURL") && !html.contains("WORKER")
}

fn selection(path: &str) -> Option<(&str, Option<u32>)> {
    if post(path) && !series(path) {
        return Some((path, None));
    }
    let (num, path) = path.split_once('/')?;
    let n = arabic::digits(num.strip_prefix('e')?)?;
    (post(path) && series(path) && format!("e{n}") == num).then_some((path, Some(n)))
}

impl Web for Registration {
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
        let (_, body) = player(path, html)?;
        let entries = controls(&body)?;
        if !series(path) {
            if entries.len() == 1 || entries.is_empty() && standalone(&body)
                && web::rows(&body, "video[src],video source[src]", &[("", "src")], 8)?
                    .iter().any(|row| field(row, 0).is_some())
            {
                return web::film::<Self>(path, &info.title);
            }
            return Err(Failure::Unavailable);
        }
        Ok(entries.into_iter().filter_map(|(n, entry)| {
            web::episode::<Self>(&format!("e{n}/{path}"), &entry.title, Some(n))
        }).collect())
    }

    fn playable(target: &str) -> bool {
        selection(target).is_some()
    }

    fn load(target: &str, links: &mut Links) -> Result<()> {
        let (path, number) = selection(target).ok_or(Failure::Permission)?;
        let body = web::fetch::<Self>(&format!("{}/{path}", Self::BASE))?;
        Self::details(path, &body)?;
        let (page, player) = player(path, &body)?;
        let mut entries = controls(&player)?;
        let selected = match number {
            Some(n) => entries.remove(&n),
            None if entries.len() == 1 => entries.pop_first().map(|(_, value)| value),
            None if entries.is_empty() && standalone(&player) => return web::html5(&page, &player, Self::NAME, "video", links),
            _ => None,
        }.ok_or(Failure::Unavailable)?;
        if !arabic::collect(&page, &selected.files, links)? {
            return Err(Failure::Unavailable);
        }
        Ok(())
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>>);
