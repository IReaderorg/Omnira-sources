// SPDX-License-Identifier: Apache-2.0
use omnira_regional_video::{
    Guest, Site, media,
    web::{self, Episode, Hosted, Result, Web},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    protocol::{BookDetails, BookItem, BookPage},
    templates::playback::Links,
};
use serde_json::Value;
use std::collections::BTreeSet;

mod programme;
mod servers;

struct Api;
struct Frembed;

fn positive(raw: &str) -> Option<u32> {
    let n = raw.parse::<u32>().ok()?;
    (n > 0 && n <= i32::MAX as u32 && n.to_string() == raw).then_some(n)
}

fn number(field: &Value) -> Option<u32> {
    field
        .as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .or_else(|| field.as_str()?.parse().ok())
        .filter(|&n| n <= i32::MAX as u32)
}

fn text(value: &Value, max: usize) -> Option<&str> {
    value.as_str().map(str::trim).filter(|v| {
        !v.is_empty() && v.len() <= max && *v != "null" && !v.chars().any(char::is_control)
    })
}

fn public(v: &Value) -> bool {
    v.is_object()
        && [
            "vip",
            "isVip",
            "premium",
            "requiresLogin",
            "restricted",
            "private",
            "adult",
            "nsfw",
            "encrypted",
            "protected",
            "drm",
            "blocked",
            "subscription",
            "expired",
            "locked",
            "isTrailer",
            "preview",
            "isAdult",
            "isPremium",
            "isDrm",
            "proxy",
        ]
        .iter()
        .all(|&k| v[k].is_null() || v[k] == false)
        && [
            "headers",
            "referer",
            "referrer",
            "authorization",
            "cookie",
            "widevine",
            "license",
            "licenseUrl",
            "clearkey",
            "token",
            "password",
            "keySystem",
        ]
        .iter()
        .all(|&k| v[k].is_null())
        && v.get("available").is_none_or(|flag| flag == true)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Movie,
    Show,
}

impl Kind {
    fn parse(raw: &str) -> Option<Self> {
        match raw {
            "movie" => Some(Self::Movie),
            "tv" => Some(Self::Show),
            _ => None,
        }
    }
    fn section(self) -> &'static str {
        match self {
            Self::Movie => "movies",
            Self::Show => "tv",
        }
    }
    fn route(self, id: u32) -> String {
        let name = match self {
            Self::Movie => "movie",
            Self::Show => "tv",
        };
        format!("cloudstream/{name}/{id}")
    }
}

fn identity(path: &str) -> Option<(Kind, u32)> {
    let (kind, id) = path.strip_prefix("cloudstream/")?.split_once('/')?;
    Some((Kind::parse(kind)?, positive(id)?))
}

fn get(path: &str) -> Result<String> {
    web::fetch::<Api>(&format!("{}{path}", Api::BASE))
}

fn parse(body: &str) -> Result<Value> {
    let root: Value = serde_json::from_str(body).map_err(|_| Failure::InvalidResponse)?;
    if !root.is_object() {
        return Err(Failure::InvalidResponse);
    }
    if let Some(status) = root.get("status") {
        match number(status) {
            Some(200..=299) => (),
            Some(401) => return Err(Failure::Authentication),
            Some(402) => return Err(Failure::Subscription),
            Some(403) => return Err(Failure::Permission),
            Some(404 | 410) => return Err(Failure::Removed),
            Some(429) => return Err(Failure::RateLimited),
            Some(451) => return Err(Failure::Region),
            Some(_) => return Err(Failure::Unavailable),
            None => return Err(Failure::InvalidResponse),
        }
    }
    if !public(&root) {
        return Err(Failure::Permission);
    }
    Ok(root)
}

fn card(kind: Kind, row: &Value) -> Option<BookItem> {
    if !public(row) {
        return None;
    }
    let id = number(&row["tmdb"]).filter(|&v| v > 0)?;
    web::item::<Api>(
        &kind.route(id),
        text(&row["title"], 512)?,
        text(&row["poster"], 2048),
    )
}

fn catalog(kind: Kind, n: u32) -> Result<BookPage> {
    let root = parse(&get(&format!(
        "/api/public/v1/{}?limit=20&page={n}",
        kind.section()
    ))?)?;
    let data = &root["result"];
    for field in ["page", "currentPage"] {
        if data.get(field).is_some_and(|v| number(v) != Some(n)) {
            return Err(Failure::Stale);
        }
    }
    let items = data["items"].as_array().ok_or(Failure::InvalidResponse)?;
    if !public(data) || items.len() > 64 {
        return Err(Failure::InvalidResponse);
    }
    let mut seen = BTreeSet::new();
    let mut page = web::empty();
    for row in items {
        if let Some(item) = card(kind, row)
            && seen.insert(item.key.clone())
        {
            page.books.push(item);
        }
    }
    page.has_next_page = number(&data["totalPages"]).is_some_and(|end| end > n);
    Ok(page)
}

fn sheet(key: &str) -> Result<String> {
    let (kind, id) = identity(key).ok_or(Failure::Permission)?;
    get(&format!("/api/public/v1/{}/{id}", kind.section()))
}

impl Web for Api {
    const ID: &'static str = "org.omnira.fr.frembed";
    const KEY: &'static str = "frembed";
    const NAME: &'static str = "Frembed";
    const LANG: &'static str = "fr";
    const BASE: &'static str = "https://frembed.blog";
    const INFO: &'static str = "Films et séries du catalogue public, avec recherche sur chaque page et lecteurs directs autorisés.";
    const LISTS: &'static [(&'static str, &'static str)] = &[("movie", "Films"), ("tv", "Séries")];

    fn list(section: &str, n: u32) -> Result<BookPage> {
        catalog(Kind::parse(section).ok_or(Failure::Unsupported)?, n)
    }

    fn search(q: &str, n: u32) -> Result<BookPage> {
        // Search just this public movie/series page pair. No third-party API key.
        // The two public lists can end on different pages.
        let page_for = |kind| match catalog(kind, n) {
            Err(Failure::Removed) if n > 1 => Ok(web::empty()),
            result => result,
        };
        let mut page = page_for(Kind::Movie)?;
        let series = page_for(Kind::Show)?;
        page.books.extend(series.books);
        let q = q.to_lowercase();
        page.books.retain(|book| {
            let title = book.title.to_lowercase();
            q.split_whitespace().all(|word| title.contains(word))
        });
        page.has_next_page |= series.has_next_page;
        Ok(page)
    }

    fn kind(key: &str) -> Result<&'static str> {
        match identity(key) {
            Some((Kind::Movie, _)) => Ok("movie"),
            Some((Kind::Show, _)) => Ok("series"),
            None => Err(Failure::Permission),
        }
    }

    fn details(key: &str, body: &str) -> Result<BookDetails> {
        let (kind, id) = identity(key).ok_or(Failure::Permission)?;
        let root = parse(body)?;
        let result = &root["result"];
        if !public(result) {
            return Err(Failure::Unavailable);
        }
        let items = result["items"].as_array().ok_or(Failure::InvalidResponse)?;
        if items.len() > 512 {
            return Err(Failure::InvalidResponse);
        }
        let mut matches = items.iter().filter(|row| number(&row["tmdb"]) == Some(id));
        let item = matches.next().ok_or(if items.is_empty() {
            Failure::Removed
        } else {
            Failure::Stale
        })?;
        if !public(item) {
            return Err(Failure::Permission);
        }
        for other in matches {
            if !public(other) {
                return Err(Failure::Permission);
            }
            if other["title"] != item["title"] {
                return Err(Failure::Stale);
            }
        }
        let book = card(kind, item).ok_or(Failure::InvalidResponse)?;
        Ok(BookDetails {
            key: book.key,
            title: book.title,
            author: None,
            cover_url: book.cover_url,
            status: None,
            genres: vec![],
            description: None,
        })
    }

    fn episodes(path: &str, body: &str) -> Result<Vec<Episode>> {
        let (kind, _) = identity(path).ok_or(Failure::Permission)?;
        match kind {
            Kind::Movie => web::film::<Api>(path, &Self::details(path, body)?.title),
            Kind::Show => programme::episodes(path, body),
        }
    }

    fn playable(target: &str) -> bool {
        servers::choice(target).is_some()
    }
    fn load(target: &str, links: &mut Links) -> Result<()> {
        servers::load(target, links)
    }
}

impl Site for Frembed {
    const ID: &'static str = Api::ID;
    const NAME: &'static str = Api::NAME;
    const LANG: &'static str = Api::LANG;
    const BASE: &'static str = Api::BASE;
    const INFO: &'static str = Api::INFO;
    const LISTS: &'static [(&'static str, &'static str)] = Api::LISTS;
    fn list(section: &str, n: u32) -> Result<BookPage> {
        Api::list(section, n)
    }
    fn search(term: &str, n: u32) -> Result<BookPage> {
        Api::search(term, n)
    }
    fn kind(key: &str) -> Result<&'static str> {
        Api::kind(key)
    }
    fn details(key: &str) -> Result<BookDetails> {
        Api::details(key, &sheet(key)?)
    }

    fn episodes(req: &Request) -> Result<Page> {
        let key = &req.work_key;
        let (kind, id) = identity(key).ok_or(Failure::Permission)?;
        let body = sheet(key)?;
        if kind == Kind::Movie {
            return Api::episode_page(req, &body);
        }
        Api::details(key, &body)?;
        Api::episode_page(req, &get(&format!("/tv-show/cloudstream/{id}"))?)
    }

    fn links(req: &Request, handle: &str, key: &str) -> Result<Page> {
        if !handle.starts_with("builtin.frembed.movie.p.cloudstream.movie.")
            && !handle.starts_with("builtin.frembed.series.p.cloudstream.tv.")
        {
            return Err(Failure::Permission);
        }
        Hosted::<Api>::links(req, handle, key)
    }
}

omnira_source_sdk::export_extended_source!(Guest<Frembed, 5>);
