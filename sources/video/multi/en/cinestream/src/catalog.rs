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

// Select only the fields consumed by each route. A Kitsu detail can include
// thousands of episodes, including summaries and artwork for each one.
const CARD_FIELDS: &[&str] = &[
    "hasMore",
    "metas.id",
    "metas.imdb_id",
    "metas.type",
    "metas.name",
    "metas.title",
    "metas.aliases",
    "metas.poster",
];
const DETAIL_FIELDS: &[&str] = &[
    "meta.id",
    "meta.imdb_id",
    "meta.type",
    "meta.name",
    "meta.title",
    "meta.aliases",
    "meta.poster",
    "meta.genres",
    "meta.genre",
    "meta.description",
    "meta.status",
];
// Keep complete stream records, including any restrictions. Anime may
// resolve to a film, so retain its exact child ID and trailer discriminator.
pub(super) const INDEX_FIELDS: &[&str] = &[
    "meta.id",
    "meta.tmdb_id",
    "meta.imdb_id",
    "meta.type",
    "meta.name",
    "meta.title",
    "meta.aliases",
    "meta.year",
    "meta.country",
    "meta.releaseInfo",
    "meta.released",
    "meta.firstAired",
    "meta.streams",
    "meta.videos.id",
    "meta.videos.type",
    "meta.videos.title",
    "meta.videos.name",
    "meta.videos.season",
    "meta.videos.episode",
    "meta.videos.number",
    "meta.videos.imdb_id",
    "meta.videos.imdbSeason",
    "meta.videos.imdbEpisode",
    "meta.videos.firstAired",
    "meta.videos.released",
    "meta.videos.streams",
];
pub(super) const DIRECT_FIELDS: &[&str] = &[
    "meta.id",
    "meta.imdb_id",
    "meta.type",
    "meta.streams",
    "meta.subtitles",
    "meta.videos.id",
    "meta.videos.type",
    "meta.videos.title",
    "meta.videos.name",
    "meta.videos.season",
    "meta.videos.episode",
    "meta.videos.number",
    "meta.videos.streams",
    "meta.videos.subtitles",
];

pub(super) fn imdb_title(id: &str) -> bool {
    id.strip_prefix("tt").is_some_and(|digits| {
        (1..=12).contains(&digits.len())
            && digits.bytes().all(|b| b.is_ascii_digit())
            && digits.bytes().any(|b| b != b'0')
    })
}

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

    pub(super) fn load(self, fields: &[&str]) -> Result<Value, Failure> {
        let text = self.fetch(fields)?;
        self.validated(serde_json::from_str(&text).map_err(|_| Failure::InvalidResponse)?)
    }

    pub(super) fn fetch(self, fields: &[&str]) -> Result<String, Failure> {
        let fetch = |url| body(metadata_response(url, None, fields)?);
        if self.kind == "anime" {
            // Keep the original Kitsu key. Some feeds classify the work as a
            // series or film instead. Only a missing resource can try another
            // category, never an access denial, network error or rate limit.
            let get = |kind: &str| fetch(format!("{ANIME}/meta/{kind}/kitsu%3A{}.json", self.id));
            match get("anime") {
                Err(Failure::Removed) => match get("series") {
                    Err(Failure::Removed) => get("movie"),
                    result => result,
                },
                result => result,
            }
        } else {
            fetch(self.url())
        }
    }

    pub(super) fn validated(self, mut body: Value) -> Result<Value, Failure> {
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

fn host_error(code: &str) -> Failure {
    match code {
        "source.authentication" => Failure::Authentication,
        "source.verification" => Failure::Verification,
        "source.rate_limited" => Failure::RateLimited,
        "source.permission" => Failure::Permission,
        "source.invalid_response" | "source.limit" => Failure::InvalidResponse,
        "source.unsupported" => Failure::Unsupported,
        "source.stale" => Failure::Stale,
        "source.unavailable" => Failure::Unavailable,
        _ => Failure::Network,
    }
}

pub(super) fn anonymous_get(url: &str) -> Result<HostHttpResponse, Failure> {
    let mut request = HostHttpRequest::get(url);
    request.use_cookies = false;
    request.allow_redirects = false;
    let response = http::request(&request).map_err(|e| host_error(&e))?;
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
fn metadata_response(
    mut url: String,
    movie_search: Option<&str>,
    fields: &[&str],
) -> Result<HostHttpResponse, Failure> {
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
    // SDK 0.1.1 supports this operation through the generic utility import.
    // A v1 or older host keeps the same anonymous request without a mask.
    let project = crate::JSON_PROJECTION.supported();
    let mut seen = BTreeSet::new();
    for _ in 0..=3 {
        if !seen.insert(url.clone()) {
            return Err(Failure::InvalidResponse);
        }
        // The selection applies to exactly one GET. Reapply it on approved
        // redirect hops. Never retry a rejected selection without it.
        if project
            && !utilities::run::<bool>("json_projection", &serde_json::json!({"paths": fields}))
                .map_err(|e| host_error(&e))?
        {
            return Err(Failure::Unsupported);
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
        // Cinemeta can redirect a series ID looked up as a movie to the
        // live service. Never follow this off-origin URL. Only an exact
        // category miss during ID search can try the approved series path.
        if let Some(id) = movie_search
            && response.status == 307
            && location == &format!("https://cinemeta-live.strem.io/meta/movie/{id}.json")
        {
            return Err(Failure::Removed);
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

// Hosts with cover-only support omit unapproved suggestions before returning
// the page. Older hosts must receive no external URL at all. No guest GET.
fn poster(work: Title<'_>, supplied: &Value, supported: bool) -> Option<String> {
    if !supported {
        return None;
    }
    if matches!(work.kind, "movie" | "series") {
        // CSX CineStreamProvider.search uses this public IMDb poster route.
        let id = work.id.strip_prefix("tt")?;
        if id.len() < 7 || !digits(id) || id.bytes().all(|b| b == b'0') {
            return None;
        }
        // Cinemeta lists small posters, while search and metadata use medium.
        // Preserve the supplied size, but require the exact public work path.
        if supplied.is_null() {
            return Some(format!(
                "https://images.metahub.space/poster/medium/{}/img",
                work.id
            ));
        }
        let url = supplied.as_str()?;
        let (size, path) = url
            .strip_prefix("https://images.metahub.space/poster/")?
            .split_once('/')?;
        return (matches!(size, "small" | "medium") && path.strip_suffix("/img") == Some(work.id))
            .then(|| url.to_owned());
    }
    if work.kind != "anime" || !digits(work.id) {
        return None;
    }
    // Kitsu supplies its own public file. Strip only a bare cache timestamp.
    // Never retain a signed query, derive a file from a foreign URL, or
    // substitute an IMDb mapping for the selected Kitsu identity.
    let raw = supplied.as_str().filter(|url| url.len() <= 256)?;
    // CSX getPosterUrl may wrap a Kitsu URL. Only return the validated
    // inner file to the host, never the proxy or any proxy parameters.
    let raw = raw.strip_prefix("https://wsrv.nl/?url=").unwrap_or(raw);
    let url = match raw.split_once('?') {
        None => raw,
        Some((path, stamp)) if stamp.len() == 10 && stamp.bytes().all(|b| b.is_ascii_digit()) => {
            path
        }
        _ => return None,
    };
    let path = url.strip_prefix("https://media.kitsu.app/anime/")?;
    let size = |s: &str| matches!(s, "tiny" | "small" | "medium" | "large" | "original");
    let (stem, extension) = path.rsplit_once('.')?;
    if !matches!(extension, "jpg" | "jpeg" | "png" | "webp") {
        return None;
    }
    if let Some(legacy) = stem.strip_prefix("poster_images/") {
        let (id, file) = legacy.split_once('/')?;
        return (id == work.id && size(file)).then(|| url.to_owned());
    }
    // Current Kitsu originals have a 32-digit hex filename. Renditions
    // prepend the size. In both layouts the numeric path owns the image.
    let (id, file) = stem.split_once("/poster_image/")?;
    let fingerprint = match file.split_once('-') {
        Some((prefix, hash)) if size(prefix) => hash,
        Some(_) => return None,
        None => file,
    };
    (id == work.id && fingerprint.len() == 32 && fingerprint.bytes().all(|b| b.is_ascii_hexdigit()))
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
    let meta = item.load(DETAIL_FIELDS)?;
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
        cover_url: poster(item, &meta["poster"], crate::COVER_ORIGINS.supported()),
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

fn entries(
    url: String,
    expected: &str,
    covers: bool,
) -> Result<(Vec<BookItem>, u32, bool), Failure> {
    let text = body(metadata_response(url, None, CARD_FIELDS)?)?;
    parse_feed(&text, expected, covers)
}

fn parse_feed(
    text: &str,
    expected: &str,
    covers: bool,
) -> Result<(Vec<BookItem>, u32, bool), Failure> {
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
                cover_url: poster(work, &card.poster, covers),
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
    let (books, received, has_more) = entries(
        format!("{prefix}/skip={offset}.json"),
        kind,
        crate::COVER_ORIGINS.supported(),
    )?;
    // The provider's offset counts every row, including malformed duplicates.
    let next = offset + received;
    let more = has_more && received > 0 && next <= MAX_OFFSET;
    Ok((books, more.then_some(next)))
}

pub fn search(query: &str) -> Result<Vec<BookItem>, Failure> {
    if query.trim().is_empty() || query.len() > 256 || query.chars().any(char::is_control) {
        return Err(Failure::InvalidResponse);
    }
    let id = query.trim();
    let covers = crate::COVER_ORIGINS.supported();
    // An exact IMDb selection can be absent from the ranked title search.
    // Keep the query on Cinemeta and require an exact identity match.
    if let Some(value) = id.strip_prefix("tt")
        && value.len() >= 7
        && digits(value)
        && !value.bytes().all(|c| c == b'0')
    {
        for kind in ["movie", "series"] {
            let work = Title { kind, id };
            let lookup =
                metadata_response(work.url(), (kind == "movie").then_some(id), DETAIL_FIELDS);
            let meta = match lookup.and_then(decode) {
                Ok(body) => work.validated(body)?,
                Err(Failure::Removed) => continue,
                Err(error) => return Err(error),
            };
            return Ok(vec![BookItem {
                key: work.url(),
                title: title(&meta).ok_or(Failure::InvalidResponse)?.to_owned(),
                author: None,
                cover_url: poster(work, &meta["poster"], covers),
            }]);
        }
        return Ok(Vec::new());
    }
    let encoded = encode_query_component(id);
    let mut pages = Vec::new();
    let mut error = None;
    for (root, kind, section) in [
        (META, "movie", "top"),
        (META, "series", "top"),
        (ANIME, "anime", "kitsu-anime-airing"),
    ] {
        let url = format!("{root}/catalog/{kind}/{section}/search={encoded}.json");
        match entries(url, kind, covers) {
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

    // Keep one record's selected top-level keys. The host owns array
    // traversal and JSON parsing, which have their own integration tests.
    fn selected(mut record: Value, prefix: &str, paths: &[&str]) -> Value {
        record.as_object_mut().unwrap().retain(|key, _| {
            paths
                .iter()
                .any(|path| path.strip_prefix(prefix) == Some(key.as_str()))
        });
        record
    }

    #[test]
    fn cards_and_exact_id_details_preserve_identity_and_skip_nested_catalogs() {
        for fields in [CARD_FIELDS, DETAIL_FIELDS, INDEX_FIELDS, DIRECT_FIELDS] {
            assert!((1..=32).contains(&fields.len()));
            assert_eq!(fields.iter().collect::<BTreeSet<_>>().len(), fields.len());
        }
        let record = json!({
            "type":"series", "id":"tt9123456", "imdb_id":"tt9123456",
            "aliases":["", "Exact alias"], "name":"Original title", "poster":"cover",
            "genres":["Drama"], "description":"Summary", "status":"Active",
            "videos":[{"episode":7,"overview":"unused"}], "links":[{}]
        });
        let card = selected(record.clone(), "metas.", CARD_FIELDS);
        assert!(card.get("videos").is_none());
        assert!(CARD_FIELDS.contains(&"hasMore"));
        let response = json!({"metas":[card], "hasMore":false}).to_string();
        let (cards, count, more) = parse_feed(&response, "series", false).unwrap();
        assert_eq!(count, 1);
        assert!(!more);
        let item = Title::parse("meta/series/tt9123456.json").unwrap();
        let detail = selected(record, "meta.", DETAIL_FIELDS);
        let mut meta = item.validated(json!({"meta":detail})).unwrap();
        assert!(meta.get("videos").is_none() && meta.get("links").is_none());
        assert_eq!(cards[0].key, item.url());
        assert_eq!(cards[0].title, "Exact alias");
        assert_eq!(title(&meta), Some("Exact alias"));
        assert_eq!(meta["description"], "Summary");
        assert_eq!(meta["genres"][0], "Drama");
        assert_eq!(meta["status"], "Active");
        meta["imdb_id"] = json!("tt9123457");
        assert!(item.validated(json!({"meta":meta})).is_err());
    }

    #[test]
    fn selection_keeps_air_dates_trailer_guards_and_full_inline_stream_constraints() {
        let work = json!({
            "name":"Show", "title":"Local", "aliases":["Alias"],
            "year":2001, "releaseInfo":"2001–2005", "type":"series",
            "streams":[{"behaviorHints":{"notWebReady":true}}], "subtitles":[{"lang":"es"}]
        });
        let episode = json!({
            "type":"trailer", "id":"tt200:2:4", "episode":4, "season":2,
            "firstAired":"2001-01-02", "released":"2001-01-02T00:00:00Z",
            "streams":work["streams"], "subtitles":work["subtitles"]
        });
        for fields in [INDEX_FIELDS, DIRECT_FIELDS] {
            let head = selected(work.clone(), "meta.", fields);
            let row = selected(episode.clone(), "meta.videos.", fields);
            assert_eq!(head["streams"], work["streams"]);
            assert_eq!(row["streams"], episode["streams"]);
            assert_eq!(row["type"], "trailer");
            if fields == INDEX_FIELDS {
                for key in ["name", "title", "aliases", "year", "releaseInfo"] {
                    assert_eq!(head[key], work[key]);
                }
                for key in ["released", "firstAired"] {
                    assert_eq!(row[key], episode[key]);
                }
            } else {
                assert_eq!(head["subtitles"], work["subtitles"]);
                assert_eq!(row["subtitles"], episode["subtitles"]);
            }
        }
    }

    #[test]
    fn kitsu_fingerprinted_posters_keep_the_selected_anime() {
        let work = Title {
            kind: "anime",
            id: "900003",
        };
        let base = "https://media.kitsu.app/anime/900003/poster_image/";
        let hash = "0123456789abcdef0123456789abcdef";
        for file in [
            format!("{hash}.jpg"),
            format!("medium-{hash}.jpeg"),
            format!("large-{hash}.png"),
        ] {
            let url = format!("{base}{file}");
            let card =
                json!({"type":"series", "id":"kitsu:900003", "name":"Example", "poster":url});
            let body = json!({"metas":[card]}).to_string();
            let (rows, _, _) = parse_feed(&body, "anime", true).unwrap();
            assert_eq!(rows[0].cover_url.as_deref(), Some(url.as_str()));
            assert!(poster(work, &json!(url), false).is_none());
            assert_eq!(
                poster(
                    work,
                    &json!(format!("https://wsrv.nl/?url={url}?1700000000")),
                    true
                )
                .as_deref(),
                Some(url.as_str())
            );
        }
        let url = format!("{base}small-{hash}.webp");
        for invalid in [
            url.replace("900003", "900004"),
            url.replace("/anime/", "/manga/"),
            url.replace("poster_image", "cover_image"),
            url.replace(hash, "private"),
            url.replace(hash, &"z".repeat(32)),
            url.replace("small-", "small-../"),
            url.replace("small-", "private-"),
            url.replace(".webp", ".svg"),
            format!("{url}?token=fixture"),
            format!("https://wsrv.nl/?url={url}&key=fixture"),
            format!(
                "https://wsrv.nl/?url={}",
                url.replace("media.kitsu.app", "localhost")
            ),
        ] {
            assert!(poster(work, &json!(invalid), true).is_none());
        }
    }

    #[test]
    fn posters_belong_to_one_work_and_are_optional_for_older_hosts() {
        let imdb = "https://images.metahub.space/poster/medium/tt9000001/img";
        for kind in ["movie", "series"] {
            let work = Title {
                kind,
                id: "tt9000001",
            };
            assert_eq!(poster(work, &Value::Null, true).as_deref(), Some(imdb));
            assert_eq!(poster(work, &json!(imdb), true).as_deref(), Some(imdb));
            let small = imdb.replace("/medium/", "/small/");
            assert_eq!(
                poster(work, &json!(small), true).as_deref(),
                Some(small.as_str())
            );
            assert!(poster(work, &json!(small), false).is_none());
            assert!(poster(work, &json!(imdb), false).is_none());
            for other in [
                imdb.replace("tt9000001", "tt9000002"),
                imdb.replace("poster", "background"),
                small.replace("tt9000001", "tt9000002"),
                format!("{small}?token=fixture"),
                small.replace("small", "../other"),
                imdb.replace(".space/", ".space.other.test/"),
                format!("{imdb}?signature=fixture"),
                format!("{imdb}#fragment"),
            ] {
                assert!(poster(work, &json!(other), true).is_none());
            }
        }
        let url = "https://media.kitsu.app/anime/poster_images/900003/medium.jpg";
        let body = json!({"metas":[{
            "id":"kitsu:900003", "name":"Example", "poster":format!("{url}?1700000000")
        }]})
        .to_string();
        let (with, _, _) = parse_feed(&body, "anime", true).unwrap();
        let (without, _, _) = parse_feed(&body, "anime", false).unwrap();
        assert_eq!(with[0].key, without[0].key);
        assert_eq!(with[0].cover_url.as_deref(), Some(url));
        assert!(without[0].cover_url.is_none());
        let work = Title {
            kind: "anime",
            id: "900003",
        };
        for other in [
            url.replace("900003", "900004"),
            url.replace("medium", "..%2fmedium"),
            url.replace("media.kitsu.app", "media.kitsu.app@other.test"),
            url.replace("poster_images", "private"),
            url.replace(".jpg", ".svg"),
            format!("{url}?token=fixture"),
            format!("{url}?1700000000&secret=fixture"),
            imdb.to_owned(),
        ] {
            assert!(poster(work, &json!(other), true).is_none());
        }
    }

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
        let (cards, count, more) = parse_feed(&page.to_string(), "series", true).expect("catalog");
        assert_eq!(count, 7);
        assert!(!more);
        assert_eq!(cards.len(), 2);
        assert_eq!(cards[0].title, "Alias");
        assert_eq!(cards[0].key, format!("{META}/meta/series/tt13.json"));
        assert!(cards[0].cover_url.is_none());
        assert_eq!(cards[1].title, "Next");
        let oversized = json!({"metas":vec![Value::Null; MAX_RESULTS + 1]});
        assert!(parse_feed(&oversized.to_string(), "series", true).is_err());
        assert!(parse_feed("{}", "movie", false).is_err());
    }
}
