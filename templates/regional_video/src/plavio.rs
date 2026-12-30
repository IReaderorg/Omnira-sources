// SPDX-License-Identifier: Apache-2.0
//! Independently implemented from the public Plavio add-on request/response
//! contract described by Kotlinsyd's PlavioHD plugin. See MIGRATIONS.md#regional-video-drafts.
use crate::{
    BookDetails, BookItem, BookPage, Failure, Page, Request, Site, get, media, provider, text,
};
use omnira_source_sdk::{
    content::Track,
    host::utilities,
    templates::{
        media::{Edition, season},
        playback::{Links, load_links},
    },
};
use serde::Deserialize;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    marker::PhantomData,
};

#[cfg(test)]
mod tests;

const META: &str = "https://meta.plavio.site";
const STREAM: &str = "https://hd.plavio.site";
const KEY: &str = "plavio";

pub trait Channel {
    const NAME: &'static str;
    const ID: &'static str;
}

pub struct Plavio<C>(PhantomData<C>);

const SECTIONS: &[(&str, &str, &str)] = &[
    ("trending-movies", "movie", "Trending movies"),
    ("trending-series", "series", "Trending series"),
    ("popular-movies", "movie", "Popular movies"),
    ("popular-series", "series", "Popular series"),
    ("airing-today-series", "series", "Airing today"),
    (
        "critically-acclaimed-movies",
        "movie",
        "Critically acclaimed movies",
    ),
];

impl<C: Channel> Site for Plavio<C> {
    const SUBTITLE_IDS: crate::subtitles::Ids = crate::subtitles::Ids::Imdb;
    const ID: &'static str = C::ID;
    const NAME: &'static str = C::NAME;
    const LANG: &'static str = "en";
    const BASE: &'static str = META;
    const INFO: &'static str = "Search PlavioMeta for movies and series. Choose a server for direct, public playback options.";
    const LISTS: &'static [(&'static str, &'static str)] = &[
        (SECTIONS[0].0, SECTIONS[0].2),
        (SECTIONS[1].0, SECTIONS[1].2),
        (SECTIONS[2].0, SECTIONS[2].2),
        (SECTIONS[3].0, SECTIONS[3].2),
        (SECTIONS[4].0, SECTIONS[4].2),
        (SECTIONS[5].0, SECTIONS[5].2),
    ];

    fn list(id: &str, page: u32) -> Result<BookPage, Failure> {
        let (_, kind, _) = SECTIONS
            .iter()
            .copied()
            .find(|s| s.0 == id)
            .ok_or(Failure::Unsupported)?;
        let skip = page
            .checked_sub(1)
            .and_then(|n| n.checked_mul(20))
            .ok_or(Failure::InvalidResponse)?;
        let pagination = if skip == 0 {
            String::new()
        } else {
            format!("/skip={skip}")
        };
        let url = format!("{META}/catalog/{kind}/{id}{pagination}.json");
        results(&get(&url)?, Some(kind))
    }

    fn search(query: &str, page: u32) -> Result<BookPage, Failure> {
        if page != 1 {
            return Err(Failure::Unsupported);
        }
        let url = utilities::query(&format!("{META}/search.json"), "q", query)
            .map_err(|_| Failure::InvalidResponse)?;
        results(&get(&url)?, None)
    }

    fn kind(path: &str) -> Result<&'static str, Failure> {
        Ok(WorkId::parse(path)?.kind)
    }

    fn details(path: &str) -> Result<BookDetails, Failure> {
        let work = WorkId::parse(path)?;
        let content = get(&work.url())?;
        let meta = metadata(work, &content)?;
        Ok(BookDetails {
            key: work.url(),
            title: meta.name.trim().to_owned(),
            author: None,
            description: meta
                .description
                .and_then(|s| text(&s, 16 * 1024).map(str::to_owned)),
            status: meta.status.and_then(|s| text(&s, 64).map(str::to_owned)),
            cover_url: meta.poster.as_deref().and_then(cover),
            genres: meta
                .genres
                .unwrap_or_default()
                .into_iter()
                .filter(|s| text(s, 80).is_some())
                .take(40)
                .collect(),
        })
    }

    fn episodes(req: &Request) -> Result<Page, Failure> {
        let work = WorkId::parse(&req.work_key)?;
        let mut page = episodes(work, &get(&work.url())?, C::NAME, req.cursor.as_deref())?;
        crate::subtitles::imdb(&mut page.work, work.id)?;
        Ok(page)
    }

    fn links(req: &Request, handle: &str, provider: &str) -> Result<Page, Failure> {
        if provider != KEY {
            return Err(Failure::Permission);
        }
        let selection = Selection::parse(handle)?;
        let edition = selection.work.edition();
        load_links(req, edition, C::NAME, |_, _, links| {
            let url = selection.url(C::NAME)?;
            collect(C::NAME, &get(&url)?, links)?;
            Ok(None)
        })
    }
}

fn cover(url: &str) -> Option<String> {
    url.strip_prefix(META)?.strip_prefix('/')?;
    (url.len() <= 2048 && !url.contains(['#', '?', '\\']) && !url.chars().any(char::is_whitespace))
        .then(|| url.into())
}

fn imdb(id: &str) -> bool {
    id.strip_prefix("tt").is_some_and(|digits| {
        (1..=12).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit())
    })
}

#[derive(Copy, Clone)]
struct WorkId<'a> {
    kind: &'static str,
    id: &'a str,
}

impl<'a> WorkId<'a> {
    fn new(kind: &str, id: &'a str) -> Result<Self, Failure> {
        if !imdb(id) {
            return Err(Failure::InvalidResponse);
        }
        let kind = match kind {
            "movie" => "movie",
            "series" => "series",
            _ => return Err(Failure::Unsupported),
        };
        Ok(Self { kind, id })
    }

    fn parse(path: &'a str) -> Result<Self, Failure> {
        let (kind, id) = path
            .strip_prefix("meta/")
            .and_then(|s| s.strip_suffix(".json"))
            .and_then(|s| s.split_once('/'))
            .ok_or(Failure::InvalidResponse)?;
        Self::new(kind, id)
    }

    fn edition(self) -> Edition<'static> {
        if self.kind == "series" {
            Edition::series()
        } else {
            Edition::movie()
        }
    }
    fn path(self) -> String {
        format!("meta/{}/{}.json", self.kind, self.id)
    }
    fn url(self) -> String {
        format!("{META}/{}", self.path())
    }
}

#[derive(Deserialize)]
struct Hit {
    id: Option<String>,
    #[serde(rename = "imdbId")]
    imdb_id: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
    name: Option<String>,
    poster: Option<String>,
}

#[derive(Deserialize)]
struct Catalog {
    metas: Option<Vec<Hit>>,
    results: Option<Vec<Hit>>,
}

fn results(body: &str, section: Option<&str>) -> Result<BookPage, Failure> {
    let rows: Catalog = serde_json::from_str(body).map_err(|_| Failure::InvalidResponse)?;
    let rows = if section.is_some() {
        rows.metas
    } else {
        rows.results
    }
    .ok_or(Failure::InvalidResponse)?;
    if rows.len() > 256 {
        return Err(Failure::InvalidResponse);
    }
    let has_next_page = section.is_some() && rows.len() >= 20;
    let mut seen = BTreeSet::new();
    let mut books = Vec::new();
    for row in rows {
        let Some(kind) = row.kind.as_deref().or(section) else {
            continue;
        };
        if section.is_some_and(|s| s != kind) {
            continue;
        }
        let Some(id) = row
            .id
            .as_deref()
            .filter(|s| imdb(s))
            .or(row.imdb_id.as_deref())
        else {
            continue;
        };
        if row.imdb_id.as_deref().is_some_and(|other| other != id) {
            continue;
        }
        let Ok(work) = WorkId::new(kind, id) else {
            continue;
        };
        let Some(title) = row.name.as_deref().and_then(|v| text(v, 512)) else {
            continue;
        };
        let key = work.url();
        if seen.insert(key.clone()) {
            books.push(BookItem {
                key,
                title: title.into(),
                author: None,
                cover_url: row.poster.as_deref().and_then(cover),
            });
        }
    }
    Ok(BookPage {
        books,
        has_next_page,
    })
}

#[derive(Deserialize)]
struct Episode {
    id: Option<String>,
    season: Option<u32>,
    episode: Option<u32>,
    title: Option<String>,
    name: Option<String>,
}

#[derive(Deserialize)]
struct Meta {
    id: Option<String>,
    #[serde(rename = "imdbId")]
    imdb_id: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
    name: String,
    description: Option<String>,
    genres: Option<Vec<String>>,
    status: Option<String>,
    poster: Option<String>,
    videos: Option<Vec<Episode>>,
}

fn metadata(work: WorkId<'_>, body: &str) -> Result<Meta, Failure> {
    #[derive(Deserialize)]
    struct Envelope {
        meta: Meta,
    }
    let Envelope { meta } = serde_json::from_str(body).map_err(|_| Failure::InvalidResponse)?;
    if meta.kind.as_deref().is_some_and(|kind| kind != work.kind)
        || meta.id.as_deref().is_some_and(|id| id != work.id)
        || meta.imdb_id.as_deref().is_some_and(|id| id != work.id)
    {
        return Err(Failure::Stale);
    }
    text(&meta.name, 512).ok_or(Failure::InvalidResponse)?;
    Ok(meta)
}

fn episodes(
    work: WorkId<'_>,
    body: &str,
    channel: &str,
    cursor: Option<&str>,
) -> Result<Page, Failure> {
    let meta = metadata(work, body)?;
    let edition = work.edition();
    let mut page: Page = edition.work(&work.path(), meta.name.trim(), vec![]).into();
    provider(&mut page.work, KEY, STREAM);
    let server = |target: &str| -> Result<Track, Failure> {
        let mut track =
            Track::playback_server(KEY, "video", channel, &format!("builtin.{KEY}.{target}"))?;
        track.seekable = true;
        Ok(track)
    };
    if work.kind == "movie" {
        if cursor.is_some() {
            return Err(Failure::Stale);
        }
        let tracks = vec![server(&format!("movie.{}", work.id))?];
        page.work.parts.push(edition.part(
            "film",
            meta.name.trim(),
            vec![edition.segment("main", tracks)],
        ));
        return Ok(page);
    }
    let videos = meta.videos.ok_or(Failure::Unavailable)?;
    if videos.len() > 4096 {
        return Err(Failure::InvalidResponse);
    }
    let mut ordered = BTreeMap::new();
    for episode in videos {
        let (Some(s), Some(n)) = (episode.season, episode.episode) else {
            continue;
        };
        if s > 999999 || !(1..=999999).contains(&n) {
            continue;
        }
        if episode
            .id
            .as_deref()
            .is_some_and(|id| id != format!("{}:{s}:{n}", work.id))
        {
            return Err(Failure::Stale);
        }
        let name = episode
            .title
            .as_deref()
            .or(episode.name.as_deref())
            .and_then(|v| text(v, 512))
            .map(str::to_owned)
            .unwrap_or_else(|| format!("Episode {n}"));
        if let Some(prior) = ordered.insert((s, n), name.clone())
            && prior != name
        {
            return Err(Failure::InvalidResponse);
        }
    }
    if ordered.is_empty() {
        return Err(Failure::Unavailable);
    }
    if ordered.len() > 512 {
        return Err(Failure::InvalidResponse);
    }
    let mut resume = cursor;
    let mut groups = BTreeMap::new();
    for ((s, n), title) in ordered {
        let key = format!("s{s}-e{n}");
        if let Some(marker) = resume {
            if marker == key {
                resume = None;
            }
            continue;
        }
        if page.work.parts.len() == 128 {
            page.next_cursor = page.work.parts.last().map(|p| p.key.clone());
            break;
        }
        let group = groups
            .entry(s)
            .or_insert_with(|| season(&format!("s{s}"), &format!("Season {s}"), Some(s)));
        let tracks = vec![server(&format!("series.{}.{s}.{n}", work.id))?];
        page.work.parts.push(edition.part_in(
            group,
            &key,
            &title,
            Some(&n.to_string()),
            vec![edition.segment("main", tracks)],
        ));
    }
    if resume.is_some() || page.work.parts.is_empty() {
        return Err(Failure::Stale);
    }
    page.work.collections = groups.into_values().collect();
    Ok(page)
}

struct Selection<'a> {
    work: WorkId<'a>,
    episode: Option<(u32, u32)>,
}

impl<'a> Selection<'a> {
    fn parse(handle: &'a str) -> Result<Self, Failure> {
        let target = handle
            .strip_prefix("builtin.plavio.")
            .ok_or(Failure::Permission)?;
        let mut parts = target.split('.');
        let work = WorkId::new(
            parts.next().ok_or(Failure::InvalidResponse)?,
            parts.next().ok_or(Failure::InvalidResponse)?,
        )?;
        let number = |field: Option<&str>| {
            let raw = field.ok_or(Failure::InvalidResponse)?;
            let n = raw.parse::<u32>().map_err(|_| Failure::InvalidResponse)?;
            if raw != n.to_string() || n > 999999 {
                return Err(Failure::InvalidResponse);
            }
            Ok(n)
        };
        let episode = if work.kind == "series" {
            let s = number(parts.next())?;
            let n = number(parts.next())?;
            if n == 0 {
                return Err(Failure::InvalidResponse);
            }
            Some((s, n))
        } else {
            None
        };
        if parts.next().is_some() {
            return Err(Failure::InvalidResponse);
        }
        Ok(Self { work, episode })
    }

    fn url(&self, channel: &str) -> Result<String, Failure> {
        let base = if channel == "PlavioHD" {
            STREAM.to_owned()
        } else {
            let filter = provider_filter(channel)?;
            format!("{STREAM}/c/{filter}")
        };
        let id = self.work.id;
        let id = if let Some((s, n)) = self.episode {
            format!("{id}:{s}:{n}")
        } else {
            id.to_owned()
        };
        Ok(format!("{base}/stream/{}/{id}.json", self.work.kind))
    }
}

// PlavioSettings' public single-provider configuration is URL-safe base64
// without padding of only {"providers":["Name"]}. No custom URLs, settings,
// session values or third-party headers enter this filter.
fn provider_filter(name: &str) -> Result<String, Failure> {
    if !(1..=48).contains(&name.len()) || !name.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err(Failure::InvalidResponse);
    }
    let config = format!(r#"{{"providers":["{name}"]}}"#);
    const DIGITS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut filter = String::new();
    for chunk in config.as_bytes().chunks(3) {
        let bits = u32::from_be_bytes([
            0,
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ]);
        for index in 0..=chunk.len() {
            filter.push(DIGITS[((bits >> (18 - 6 * index)) & 63) as usize] as char);
        }
    }
    Ok(filter)
}

use crate::media::{expiration, standalone as direct};

// Plavio may separate the numeric height from its suffix and uses UHD
// and 144p in addition to the regional template's standard labels.
fn height(raw: &str) -> Option<u32> {
    if raw.len() > 2048 {
        return None;
    }
    let words = raw
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty());
    let mut previous = "";
    let mut fallback = None;
    for word in words {
        if word.eq_ignore_ascii_case("uhd") || word.eq_ignore_ascii_case("4k") {
            fallback = Some(2160);
        } else if word.eq_ignore_ascii_case("144p") {
            return Some(144);
        } else if word.eq_ignore_ascii_case("p") {
            if previous == "144" {
                return Some(144);
            }
            if (3..=4).contains(&previous.len())
                && previous.bytes().all(|b| b.is_ascii_digit())
                && let Some(n) = media::quality(&format!("{previous}p"))
            {
                return Some(n);
            }
        } else if let Some(n) = media::quality(word) {
            return Some(n);
        }
        previous = word;
    }
    fallback
}

// Read a provider only from explicit fields or a complete year/source/quality
// suffix. Never guess a provider by looking for a title substring.
fn source_name(row: &Value) -> Option<&str> {
    if let Some(source) = row["provider"].as_str().or_else(|| row["server"].as_str()) {
        return Some(source);
    }
    let name = row["name"].as_str()?.trim();
    if name.len() > 2048 {
        return None;
    }
    let (prefix, suffix) = name.rsplit_once(char::is_whitespace)?;
    let prefix = if suffix.eq_ignore_ascii_case("p") {
        let (prefix, n) = prefix.trim_end().rsplit_once(char::is_whitespace)?;
        if n.len() > 4 || !n.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        height(&format!("{n}p"))?;
        prefix
    } else {
        if height(suffix).is_none() && !matches!(suffix, "HD" | "SD") {
            return None;
        }
        prefix
    };
    let mut rest = prefix.trim_end();
    loop {
        let (before, word) = rest.rsplit_once(char::is_whitespace).unwrap_or(("", rest));
        if word.len() == 4 && word.bytes().all(|b| b.is_ascii_digit()) {
            let source = prefix[rest.len()..].trim();
            return (!source.is_empty()).then_some(source);
        }
        if before.is_empty() {
            return None;
        }
        rest = before.trim_end();
    }
}

// Keep the old ID for every unambiguous choice. An anonymous same-quality
// collision has no safe primary server. Give *all* such mirrors stable IDs
// by validated public host, never by response position, URL path or query.
// Two rows on one host need separate explicit IDs to be distinguishable.
#[derive(Default)]
struct Mirrors {
    sites: BTreeMap<String, BTreeSet<String>>,
}

impl Mirrors {
    fn admit(&mut self, track: &Track, url: &str) -> bool {
        let Some((site, _)) = url.strip_prefix("https://").and_then(|s| s.split_once('/')) else {
            return false;
        };
        self.sites
            .entry(track.key.clone())
            .or_default()
            .insert(site.to_owned())
    }

    fn separate(&self, track: &mut Track) {
        if self
            .sites
            .get(&track.key)
            .is_some_and(|sites| sites.len() > 1)
            && let Some((site, _)) = track
                .url
                .as_deref()
                .and_then(|u| u.strip_prefix("https://"))
                .and_then(|s| s.split_once('/'))
        {
            use std::hash::{DefaultHasher, Hasher};
            let mut id = DefaultHasher::new();
            id.write(site.as_bytes());
            track.key.push_str(&format!(":mirror-{:x}", id.finish()));
        }
    }
}

fn collect(channel: &str, body: &str, links: &mut Links) -> Result<(), Failure> {
    let data: Value = serde_json::from_str(body).map_err(|_| Failure::InvalidResponse)?;
    let streams = data["streams"].as_array().ok_or(Failure::InvalidResponse)?;
    if streams.len() > 256 {
        return Err(Failure::InvalidResponse);
    }
    if !direct(&data) {
        return Err(Failure::Permission);
    }
    let mut urls = BTreeSet::new();
    let mut mirrors = Mirrors::default();
    let mut videos = Vec::new();
    let mut explicit_ids = BTreeSet::new();
    let mut denied = false;
    for row in streams {
        if !direct(row) {
            denied = true;
            continue;
        }
        let Some(url) = row["url"].as_str() else {
            continue;
        };
        let provider = source_name(row).unwrap_or(channel);
        let provider = if provider == "CNCVerse" {
            "MultiMovies"
        } else {
            provider
        };
        if channel != "PlavioHD" && !channel.eq_ignore_ascii_case(provider) {
            continue;
        }
        let Some(expires) = expiration(row) else {
            continue;
        };
        let quality = [
            &row["name"],
            &row["title"],
            &row["behaviorHints"]["filename"],
        ]
        .into_iter()
        .filter_map(Value::as_str)
        .find_map(height);
        let dimensions = row["width"]
            .as_u64()
            .zip(row["height"].as_u64())
            .filter(|(w, h)| (1..=65536).contains(w) && (1..=65536).contains(h))
            .map(|(w, h)| (w as u32, h as u32));
        let Some(mut track) = media::video(
            url,
            row["format"].as_str(),
            provider,
            quality,
            dimensions,
            row["lang"].as_str(),
            row["id"].as_str().unwrap_or_default(),
        ) else {
            continue;
        };
        if !urls.insert(url) {
            continue;
        }
        if row["id"].as_str().and_then(media::label).is_some() {
            if !explicit_ids.insert(track.key.clone()) {
                continue;
            }
        } else if !mirrors.admit(&track, url) {
            continue;
        }
        track.expires_at = expires;
        track.seekable = row["seekable"].as_bool() == Some(true);
        videos.push((track, row["subtitles"].as_array()));
        if videos.len() == 32 {
            break;
        }
    }
    if videos.is_empty() {
        return Err(if denied {
            Failure::Permission
        } else {
            Failure::Unavailable
        });
    }
    let mut captions = Vec::new();
    for (mut video, subs) in videos {
        mirrors.separate(&mut video);
        if links.add(video)?
            && let Some(subs) = subs
        {
            captions.push(subs);
        }
    }
    if let Some(subs) = data["subtitles"].as_array() {
        captions.push(subs);
    }
    let mut caption_sites = Mirrors::default();
    let mut subtitles = Vec::new();
    for row in captions.into_iter().flatten().take(256) {
        if !direct(row) {
            continue;
        }
        let (Some(url), Some(lang), Some(expires)) =
            (row["url"].as_str(), row["lang"].as_str(), expiration(row))
        else {
            continue;
        };
        let Some(mut track) = media::caption(url, lang, row["format"].as_str()) else {
            continue;
        };
        if caption_sites.admit(&track, url) {
            track.expires_at = expires;
            subtitles.push(track);
        }
        if subtitles.len() == 32 {
            break;
        }
    }
    for mut track in subtitles {
        caption_sites.separate(&mut track);
        links.add(track)?;
    }
    Ok(())
}
