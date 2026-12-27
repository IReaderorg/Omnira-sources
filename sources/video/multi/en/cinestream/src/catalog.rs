// SPDX-License-Identifier: GPL-3.0-or-later
//! CSX CineStreamProvider v487: preserve (type,id) through search and load.
//! A Kitsu web key is distinct from the percent-encoded metadata request.
use crate::routes;
use nextreader_source_sdk::{
    capabilities::Failure,
    host::http,
    protocol::{BookDetails, BookItem, HostHttpRequest},
    simple::encode_query_component,
};
use serde_json::Value;
use std::collections::BTreeSet;

pub const META: &str = "https://v3-cinemeta.strem.io";
pub const HOME: &str = "https://cinemeta-catalogs.strem.io";
pub const ANIME: &str = "https://anime-kitsu.strem.fun";
pub const KITSU: &str = "https://kitsu.app";
pub const SECTIONS: [(&str, &str); 4] = [
    ("popular", "Top Movies"),
    ("series", "Top Series"),
    ("latest", "Airing Anime"),
    ("trending", "Top Anime"),
];

fn digits(s: &str) -> bool {
    (1..=12).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit())
}

#[derive(Clone, Copy)]
pub struct Title<'a> {
    pub kind: &'static str,
    id: &'a str,
}

impl<'a> Title<'a> {
    fn from_pair(kind: &str, id: &'a str) -> Option<Self> {
        let kind =
            match kind {
                "movie" | "series" if id.strip_prefix("tt").is_some_and(digits) => {
                    if kind == "movie" { "movie" } else { "series" }
                }
                "anime" if id.strip_prefix("kitsu:").is_some_and(digits) => "anime",
                _ => return None,
            };
        Some(Self {
            kind,
            id: id.strip_prefix("kitsu:").unwrap_or(id),
        })
    }

    pub fn parse(path: &'a str) -> Result<Self, Failure> {
        if let Some(id) = path
            .strip_prefix("anime/")
            .and_then(|id| id.strip_suffix('/'))
            && digits(id)
        {
            return Ok(Self { kind: "anime", id });
        }
        let (kind, id) = path
            .strip_prefix("meta/")
            .and_then(|s| s.strip_suffix(".json"))
            .and_then(|s| s.split_once('/'))
            .ok_or(Failure::Permission)?;
        Self::from_pair(kind, id)
            .filter(|x| x.kind != "anime")
            .ok_or(Failure::Permission)
    }

    pub fn path(self) -> String {
        if self.kind == "anime" {
            format!("anime/{}/", self.id)
        } else {
            format!("meta/{}/{}.json", self.kind, self.id)
        }
    }

    fn url(self) -> String {
        let origin = if self.kind == "anime" { KITSU } else { META };
        format!("{origin}/{}", self.path())
    }

    pub fn load(self) -> Result<Value, Failure> {
        // Never turn an arbitrary catalog URL into a request.
        if !routes::has_work(&self.path()) {
            return Err(Failure::Permission);
        }
        let url = if self.kind == "anime" {
            format!("{ANIME}/meta/anime/kitsu%3A{}.json", self.id)
        } else {
            self.url()
        };
        let mut body = get(url)?;
        let meta = body["meta"].take();
        let current = identify(&meta).ok_or(Failure::InvalidResponse)?;
        if current.kind != self.kind || current.id != self.id {
            return Err(Failure::Stale);
        }
        Ok(meta)
    }
}

pub fn field(v: &Value) -> Option<&str> {
    let s = v.as_str()?.trim();
    (!s.is_empty() && s.len() <= 512 && !s.chars().any(char::is_control)).then_some(s)
}

pub fn title(row: &Value) -> Option<&str> {
    row["aliases"]
        .as_array()
        .and_then(|a| a.first())
        .and_then(field)
        .or_else(|| field(&row["name"]))
}

fn identify(row: &Value) -> Option<Title<'_>> {
    Title::from_pair(row["type"].as_str()?, row["id"].as_str()?)
}

fn get(url: String) -> Result<Value, Failure> {
    let mut request = HostHttpRequest::get(url);
    request.use_cookies = false;
    request.allow_redirects = false;
    request
        .headers
        .insert("Accept".into(), "application/json".into());
    let response = http::request(&request).map_err(|e| match e.as_str() {
        "source.verification" => Failure::Verification,
        "source.rate_limited" => Failure::RateLimited,
        "source.permission" => Failure::Permission,
        _ => Failure::Network,
    })?;
    if response.final_url != request.url {
        return Err(Failure::Permission);
    }
    match response.status {
        200 => {}
        401 | 403 | 451 => return Err(Failure::Permission),
        404 | 410 => return Err(Failure::Removed),
        429 => return Err(Failure::RateLimited),
        _ => return Err(Failure::Unavailable),
    }
    if response.body.len() > 2 * 1024 * 1024 {
        return Err(Failure::InvalidResponse);
    }
    serde_json::from_str(&response.body).map_err(|_| Failure::InvalidResponse)
}

pub fn details(url: &str) -> Result<BookDetails, Failure> {
    let raw = [META, KITSU]
        .into_iter()
        .find_map(|base| url.strip_prefix(base)?.strip_prefix('/'))
        .ok_or(Failure::Permission)?;
    let item = Title::parse(raw)?;
    if item.url() != url {
        return Err(Failure::Permission);
    }
    let meta = item.load()?;
    let genres = meta["genres"]
        .as_array()
        .or_else(|| meta["genre"].as_array())
        .into_iter()
        .flatten()
        .filter_map(field)
        .take(32)
        .map(str::to_owned)
        .collect();
    Ok(BookDetails {
        key: url.to_owned(),
        title: title(&meta).ok_or(Failure::InvalidResponse)?.to_owned(),
        description: meta["description"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty() && s.len() <= 16_384)
            .map(str::to_owned),
        genres,
        status: field(&meta["status"]).map(str::to_owned),
        author: None,
        cover_url: None,
    })
}

fn entries(body: &Value, expected: &str) -> Result<(Vec<BookItem>, u32), Failure> {
    let rows = body["metas"].as_array().ok_or(Failure::InvalidResponse)?;
    if rows.len() > 128 {
        return Err(Failure::InvalidResponse);
    }
    let mut keys = BTreeSet::new();
    let mut items = Vec::new();
    for row in rows {
        let Some(work) = identify(row) else { continue };
        if work.kind != expected || !routes::has_work(&work.path()) {
            continue;
        }
        let Some(name) = title(row) else { continue };
        let key = work.url();
        if keys.insert(key.clone()) {
            items.push(BookItem {
                key,
                title: name.into(),
                author: None,
                cover_url: None,
            });
        }
    }
    Ok((items, rows.len() as u32))
}

pub fn browse(section: &str, offset: u32) -> Result<(Vec<BookItem>, Option<u32>), Failure> {
    let (prefix, kind) = match section {
        "popular" => (format!("{HOME}/top/catalog/movie/top"), "movie"),
        "series" => (format!("{HOME}/top/catalog/series/top"), "series"),
        "latest" => (format!("{ANIME}/catalog/anime/kitsu-anime-airing"), "anime"),
        "trending" => (
            format!("{ANIME}/catalog/anime/kitsu-anime-trending"),
            "anime",
        ),
        _ => return Err(Failure::Unsupported),
    };
    if !routes::has_kind(kind) {
        return Err(Failure::Permission);
    }
    if offset > 100_000 {
        return Err(Failure::InvalidResponse);
    }
    let body = get(format!("{prefix}/skip={offset}.json"))?;
    let (books, received) = entries(&body, kind)?;
    // Skip is the received row count, including rows filtered by rights or duplicates.
    let more = body["hasMore"].as_bool().unwrap_or(true) && received > 0;
    Ok((books, more.then_some(offset + received)))
}

pub fn search(query: &str) -> Result<Vec<BookItem>, Failure> {
    if query.trim().is_empty() || query.len() > 256 || query.chars().any(char::is_control) {
        return Err(Failure::InvalidResponse);
    }
    let encoded = encode_query_component(query.trim());
    let mut pages = Vec::new();
    for (root, kind, section) in [
        (META, "movie", "top"),
        (META, "series", "top"),
        (ANIME, "anime", "kitsu-anime-airing"),
    ] {
        if routes::has_kind(kind) {
            let body = get(format!(
                "{root}/catalog/{kind}/{section}/search={encoded}.json"
            ))?;
            pages.push(entries(&body, kind)?.0.into_iter());
        }
    }
    if pages.is_empty() {
        return Err(Failure::Permission);
    }
    let mut out = Vec::new();
    loop {
        let before = out.len();
        for page in &mut pages {
            if let Some(book) = page.next() {
                out.push(book);
            }
        }
        if out.len() == before {
            break;
        }
        if out.len() > 128 {
            return Err(Failure::InvalidResponse);
        }
    }
    Ok(out)
}
