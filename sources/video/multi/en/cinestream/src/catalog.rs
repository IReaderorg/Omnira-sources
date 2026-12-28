// SPDX-License-Identifier: GPL-3.0-or-later
//! CSX CineStreamProvider v487: preserve (type,id) through search and load.
//! Catalog access does not depend on the availability of a playback server.
use omnira_source_sdk::{
    capabilities::Failure,
    host::{http, utilities},
    protocol::{BookDetails, BookItem, HostHttpRequest, HostHttpResponse},
    simple::encode_query_component,
};
#[path = "compact.rs"]
mod compact;
use serde::Deserialize;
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

const MAX_RESULTS: usize = 128;
const MAX_OFFSET: u32 = 100_000;

fn digits(s: &str) -> bool {
    (1..=12).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit())
}

#[derive(Clone, Copy)]
pub struct Title<'a> {
    pub kind: &'static str,
    pub(super) id: &'a str,
}

impl<'a> Title<'a> {
    fn from_pair(kind: &str, id: &'a str) -> Option<Self> {
        // The anime feed can classify Kitsu entries as movies or series.
        // Only their explicit Kitsu identity can select the anime resolver.
        if let Some(id) = id
            .strip_prefix("kitsu:")
            .or_else(|| id.strip_prefix("kitsu%3A"))
            .or_else(|| id.strip_prefix("kitsu%3a"))
        {
            return (matches!(kind, "anime" | "series" | "movie") && digits(id))
                .then_some(Self { kind: "anime", id });
        }
        if kind == "anime" && digits(id) {
            return Some(Self { kind: "anime", id });
        }
        if !id.strip_prefix("tt").is_some_and(digits) {
            return None;
        }
        let kind = match kind {
            "movie" => "movie",
            "series" => "series",
            _ => return None,
        };
        Some(Self { kind, id })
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

    pub(super) fn url(self) -> String {
        // Omnira binds book keys to the first origin. An anime key is a
        // stable app identity only. Fetch Kitsu metadata separately below.
        format!("{META}/{}", self.path())
    }

    pub fn load(self) -> Result<Value, Failure> {
        let mut body = if self.kind == "anime" {
            // Keep the original Kitsu key. Some feeds classify the work as a
            // series or film instead. Only a missing resource can try another
            // category, never an access denial, network error or rate limit.
            let get =
                |kind: &str| metadata_get(format!("{ANIME}/meta/{kind}/kitsu%3A{}.json", self.id));
            match get("anime") {
                Err(Failure::Removed) => match get("series") {
                    Err(Failure::Removed) => get("movie")?,
                    result => result?,
                },
                result => result?,
            }
        } else {
            metadata_get(self.url())?
        };
        let meta = body.get_mut("meta").ok_or(Failure::InvalidResponse)?.take();
        let current = identify(&meta["type"], &meta["id"], &meta["imdb_id"], self.kind)
            .ok_or(Failure::InvalidResponse)?;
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
    preferred_title(&row["aliases"], &row["name"], &row["title"])
}

fn preferred_title<'a>(aliases: &'a Value, name: &'a Value, title: &'a Value) -> Option<&'a str> {
    aliases
        .as_array()
        .and_then(|a| a.iter().find_map(field))
        .or_else(|| field(name))
        .or_else(|| field(title))
}

fn identify<'a>(kind: &Value, id: &'a Value, imdb: &'a Value, expected: &str) -> Option<Title<'a>> {
    let kind = match kind {
        Value::Null => expected,
        value => value.as_str()?,
    };
    let id = match id {
        Value::Null if expected != "anime" => imdb.as_str()?,
        value => value.as_str()?,
    };
    let item = Title::from_pair(kind, id)?;
    if item.kind != "anime"
        && let Some(imdb) = imdb.as_str()
        && !imdb.is_empty()
        && imdb != item.id
    {
        return None;
    }
    Some(item)
}

pub(super) fn anonymous_get(url: &str) -> Result<HostHttpResponse, Failure> {
    let mut request = HostHttpRequest::get(url);
    request.use_cookies = false;
    request.allow_redirects = false;
    let response = http::request(&request).map_err(|e| match e.as_str() {
        "source.authentication" => Failure::Authentication,
        "source.verification" => Failure::Verification,
        "source.rate_limited" => Failure::RateLimited,
        "source.permission" => Failure::Permission,
        "source.invalid_response" => Failure::InvalidResponse,
        "source.stale" => Failure::Stale,
        "source.unavailable" => Failure::Unavailable,
        _ => Failure::Network,
    })?;
    if response.final_url != request.url {
        return Err(Failure::Permission);
    }
    Ok(response)
}

pub(super) fn body(response: HostHttpResponse) -> Result<String, Failure> {
    match response.status {
        200 => {}
        401 => return Err(Failure::Authentication),
        402 => return Err(Failure::Subscription),
        403 => return Err(Failure::Permission),
        404 | 410 => return Err(Failure::Removed),
        429 => return Err(Failure::RateLimited),
        451 => return Err(Failure::Region),
        _ => return Err(Failure::Unavailable),
    }
    if response.body.len() > 2 * 1024 * 1024 {
        return Err(Failure::InvalidResponse);
    }
    Ok(response.body)
}

fn decode(response: HostHttpResponse) -> Result<Value, Failure> {
    serde_json::from_str(&body(response)?).map_err(|_| Failure::InvalidResponse)
}

// Follow redirects only inside the initial public metadata namespace. Each
// target goes back through host validation. Never relay a query to another site.
fn metadata_get(url: String) -> Result<Value, Failure> {
    decode(metadata_response(url)?)
}

fn metadata_response(mut url: String) -> Result<HostHttpResponse, Failure> {
    let (origin, prefix) = [
        (META, "/meta/"),
        (META, "/catalog/"),
        (HOME, "/top/catalog/"),
        (ANIME, "/meta/"),
        (ANIME, "/catalog/"),
    ]
    .into_iter()
    .find(|(base, path)| {
        url.strip_prefix(*base)
            .is_some_and(|p| p.starts_with(*path))
    })
    .ok_or(Failure::Permission)?;
    let mut seen = BTreeSet::new();
    for _ in 0..=3 {
        if !seen.insert(url.clone()) {
            return Err(Failure::InvalidResponse);
        }
        let response = anonymous_get(&url)?;
        if !matches!(response.status, 301 | 302 | 303 | 307 | 308) {
            return Ok(response);
        }
        let mut locations = response
            .headers
            .iter()
            .filter(|(name, _)| name.eq_ignore_ascii_case("location"));
        let (_, location) = locations.next().ok_or(Failure::InvalidResponse)?;
        if locations.next().is_some()
            || location.is_empty()
            || location.len() > 4096
            || location.contains(['\\', '#', '@'])
            || location
                .chars()
                .any(|c| c.is_control() || c.is_whitespace())
        {
            return Err(Failure::Permission);
        }
        url = utilities::join(&url, location).map_err(|_| Failure::Permission)?;
        if !url
            .strip_prefix(origin)
            .is_some_and(|p| p.starts_with(prefix))
        {
            return Err(Failure::Permission);
        }
    }
    Err(Failure::InvalidResponse)
}

// Callers supply a reviewed service origin and a path built from verified
// title/episode IDs. A stream response cannot authorize a redirect or a login.
pub(super) fn endpoint_get(origin: &str, path: &str) -> Result<Value, Failure> {
    let host = origin.strip_prefix("https://").ok_or(Failure::Permission)?;
    if host.is_empty()
        || host.len() > 253
        || !host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
        || !path.starts_with('/')
        || path.len() > 2048
        || path[1..]
            .split('/')
            .any(|part| matches!(part, "" | "." | ".."))
        || !path.bytes().all(|b| {
            b.is_ascii_alphanumeric() || matches!(b, b'/' | b'.' | b'-' | b'_' | b'~' | b':')
        })
    {
        return Err(Failure::Permission);
    }
    decode(anonymous_get(&format!("{origin}{path}"))?)
}

fn poster(value: &Value) -> Option<String> {
    let url = value.as_str()?;
    // No third-party image proxy, newly granted CDN or signed query in
    // persistent metadata. An unavailable poster never hides the work.
    if url.len() > 2048
        || url.contains(['?', '#', '@', '\\'])
        || url.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return None;
    }
    [META, HOME, ANIME, KITSU]
        .iter()
        .any(|base| {
            url.strip_prefix(*base)
                .is_some_and(|tail| tail.starts_with('/'))
        })
        .then(|| url.to_owned())
}

pub fn details(url: &str) -> Result<BookDetails, Failure> {
    let raw = [META, KITSU]
        .into_iter()
        .find_map(|base| url.strip_prefix(base)?.strip_prefix('/'))
        .ok_or(Failure::Permission)?;
    let item = Title::parse(raw)?;
    // Keep the old Kitsu identity readable without turning it into a fetch.
    if item.url() != url && !(item.kind == "anime" && url == format!("{KITSU}/{}", item.path())) {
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
        cover_url: poster(&meta["poster"]),
    })
}

// Full series pages exceed the guest CPU budget when every nested credit
// and video is materialized. Skip unused fields while streaming the JSON.
// The page offset still counts every row including duplicates.
#[derive(Deserialize)]
struct Feed {
    metas: Vec<Option<Card>>,
    #[serde(default, rename = "hasMore")]
    has_more: Value,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Card {
    id: Value,
    imdb_id: Value,
    #[serde(rename = "type")]
    kind: Value,
    name: Value,
    title: Value,
    aliases: Value,
    poster: Value,
}

fn entries(url: String, expected: &str) -> Result<(Vec<BookItem>, u32, bool), Failure> {
    let text = body(metadata_response(url)?)?;
    parse_feed(&text, expected)
}

fn parse_feed(text: &str, expected: &str) -> Result<(Vec<BookItem>, u32, bool), Failure> {
    let feed: Feed =
        serde_json::from_str(&compact::catalog_json(text)).map_err(|_| Failure::InvalidResponse)?;
    let count = feed.metas.len();
    if count > MAX_RESULTS {
        return Err(Failure::InvalidResponse);
    }
    let mut keys = BTreeSet::new();
    let mut items = Vec::new();
    for card in feed.metas.into_iter().flatten() {
        let Some(work) = identify(&card.kind, &card.id, &card.imdb_id, expected) else {
            continue;
        };
        if work.kind != expected {
            continue;
        }
        let Some(name) = preferred_title(&card.aliases, &card.name, &card.title) else {
            continue;
        };
        let key = work.url();
        if keys.insert(key.clone()) {
            items.push(BookItem {
                key,
                title: name.into(),
                author: None,
                cover_url: poster(&card.poster),
            });
        }
    }
    Ok((items, count as u32, feed.has_more.as_bool().unwrap_or(true)))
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
    if offset > MAX_OFFSET {
        return Err(Failure::InvalidResponse);
    }
    let (books, received, has_more) = entries(format!("{prefix}/skip={offset}.json"), kind)?;
    // The provider's offset counts every row, including malformed duplicates.
    let next = offset + received;
    let more = has_more && received > 0 && next <= MAX_OFFSET;
    Ok((books, more.then_some(next)))
}

pub fn search(query: &str) -> Result<Vec<BookItem>, Failure> {
    if query.trim().is_empty() || query.len() > 256 || query.chars().any(char::is_control) {
        return Err(Failure::InvalidResponse);
    }
    let encoded = encode_query_component(query.trim());
    let mut pages = Vec::new();
    let mut error = None;
    for (root, kind, section) in [
        (META, "movie", "top"),
        (META, "series", "top"),
        (ANIME, "anime", "kitsu-anime-airing"),
    ] {
        let url = format!("{root}/catalog/{kind}/{section}/search={encoded}.json");
        match entries(url, kind) {
            Ok((items, _, _)) => pages.push(items.into_iter()),
            Err(reason) => {
                error.get_or_insert(reason);
            }
        }
    }
    // A failed feed must not hide the other feeds' matches. Each feed has
    // already deduplicated within its own disjoint movie/series/anime keys.
    let mut out = Vec::new();
    loop {
        let before = out.len();
        for page in &mut pages {
            if let Some(book) = page.next() {
                out.push(book);
                if out.len() == MAX_RESULTS {
                    return Ok(out);
                }
            }
        }
        if out.len() == before {
            break;
        }
    }
    if out.is_empty()
        && let Some(reason) = error
    {
        return Err(reason);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn feed_offsets_count_ignored_and_duplicate_rows_without_mixing_media() {
        let page = json!({
            "metas": [
                null,
                {"type":"series","name":"missing id"},
                {"type":"movie","id":"tt10","name":"another type"},
                {"type":"series","id":"tt11","imdb_id":"tt12","name":"conflict"},
                {"type":"series","imdb_id":"tt13","aliases":["", "Alias"],"name":"Name",
                 "poster":"https://unapproved.test/file.jpg","videos":[{"notes":"unused"}]},
                {"type":"series","id":"tt13","title":"duplicate"},
                {"type":"series","id":"tt14","title":"Next"}
            ],
            "hasMore":false
        });
        let (cards, count, more) = parse_feed(&page.to_string(), "series").expect("catalog");
        assert_eq!(count, 7);
        assert!(!more);
        assert_eq!(cards.len(), 2);
        assert_eq!(cards[0].title, "Alias");
        assert_eq!(cards[0].key, format!("{META}/meta/series/tt13.json"));
        assert!(cards[0].cover_url.is_none());
        assert_eq!(cards[1].title, "Next");
        let oversized = json!({"metas":vec![Value::Null; MAX_RESULTS + 1]});
        assert!(parse_feed(&oversized.to_string(), "series").is_err());
        assert!(parse_feed("{}", "movie").is_err());
    }
}
