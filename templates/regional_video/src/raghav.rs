// SPDX-License-Identifier: Apache-2.0
//! RaghavAnime's exact-ID path. Each catalog handles its own identity
//! and age gates. Only explicitly selected server rows issue watch requests.
use super::{Site, get, media, provider, send, text};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request, Track},
    protocol::{BookDetails, BookItem, BookPage, HostHttpRequest},
    templates::{
        media::Edition,
        playback::{Links, load_links},
    },
};
use serde::Deserialize;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    marker::PhantomData,
};

pub type Result<T> = std::result::Result<T, Failure>;

const ORIGIN: &str = "https://www.aninami.site";
const SERVICE: &str = "aninami";

pub trait Catalog {
    const KITSU: bool = false;
    const NAME: &'static str;
    const ID: &'static str;
    const BASE: &'static str;
    const PATH: &'static str;
    const INFO: &'static str;
    fn query(section: &str, page: u32, search: Option<&str>) -> Result<BookPage>;
    fn show(id: u32) -> Result<Show>;
}

pub struct Show {
    pub title: String,
    pub cover_url: Option<String>,
    pub description: Option<String>,
    pub status: Option<String>,
    pub genres: Vec<String>,
    pub anilist: Option<u32>,
    pub count: Option<u32>,
}

pub fn positive(raw: &str) -> Option<u32> {
    (!raw.starts_with('0') && raw.bytes().all(|b| b.is_ascii_digit()))
        .then(|| raw.parse::<u32>().ok().filter(|v| *v <= i32::MAX as u32))
        .flatten()
}

pub fn json(req: HostHttpRequest) -> Result<Value> {
    serde_json::from_str(&send(req)?).map_err(|_| Failure::InvalidResponse)
}

/// Accept only a catalog's own HTTPS artwork, never an arbitrary metadata URL.
/// The host still controls whether an image origin may be contacted.
pub fn poster(images: &Value, sizes: &[&str], prefix: &str) -> Option<String> {
    sizes.iter().find_map(|size| {
        let url = images[*size].as_str()?;
        let path = url.strip_prefix(prefix)?.split('?').next()?;
        (url.len() <= 2048
            && !url.contains(['#', '\\'])
            && !url.chars().any(|c| c.is_control() || c.is_whitespace())
            && path
                .split('/')
                .all(|component| !matches!(component, "" | "." | ".."))
            && matches!(
                path.rsplit_once('.')?.1,
                "jpeg" | "jpg" | "png" | "webp" | "avif"
            ))
        .then(|| url.to_owned())
    })
}

pub fn item<C: Catalog>(id: u32, title: &str, cover_url: Option<String>) -> Option<BookItem> {
    if id == 0 || id > i32::MAX as u32 {
        return None;
    }
    Some(BookItem {
        key: format!("{}/{}/{id}", C::BASE, C::PATH),
        title: text(title, 512)?.to_owned(),
        author: None,
        cover_url,
    })
}

pub struct Raghav<C>(PhantomData<C>);
fn identify<C: Catalog>(path: &str) -> Result<u32> {
    path.strip_prefix(C::PATH)
        .and_then(|v| v.strip_prefix('/'))
        .and_then(positive)
        .ok_or(Failure::InvalidResponse)
}

impl<C: Catalog> Site for Raghav<C> {
    const SUBTITLE_IDS: crate::subtitles::Ids = if C::KITSU {
        crate::subtitles::Ids::Kitsu
    } else {
        crate::subtitles::Ids::None
    };
    const NAME: &'static str = C::NAME;
    const ID: &'static str = C::ID;
    const BASE: &'static str = C::BASE;
    const LANG: &'static str = "en";
    const INFO: &'static str = C::INFO;
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("trending", "Trending"),
        ("popular", "Popular"),
        ("top", "Top rated"),
        ("latest", "Recently aired"),
    ];
    fn origins() -> Vec<String> {
        vec![C::BASE.into(), ORIGIN.into()]
    }
    fn list(section: &str, page: u32) -> Result<BookPage> {
        C::query(section, page, None)
    }
    fn search(query: &str, page: u32) -> Result<BookPage> {
        C::query("search", page, Some(query))
    }
    fn kind(path: &str) -> Result<&'static str> {
        identify::<C>(path).map(|_| "anime")
    }
    fn details(path: &str) -> Result<BookDetails> {
        let show = C::show(identify::<C>(path)?)?;
        Ok(BookDetails {
            key: format!("{}/{path}", C::BASE),
            title: text(&show.title, 512)
                .ok_or(Failure::InvalidResponse)?
                .to_owned(),
            author: None,
            cover_url: show.cover_url,
            description: show
                .description
                .filter(|s| s.len() <= 16_384 && !s.contains(['<', '>'])),
            status: show.status.filter(|s| text(s, 64).is_some()),
            genres: show
                .genres
                .into_iter()
                .filter(|s| text(s, 80).is_some())
                .take(40)
                .collect(),
        })
    }
    fn episodes(req: &Request) -> Result<Page> {
        let catalog_id = identify::<C>(&req.work_key)?;
        let show = C::show(catalog_id)?;
        let id = show.anilist.ok_or(Failure::Unavailable)?;
        let indexed = read_episodes(id, &get(&format!("{ORIGIN}/api/episodes/{id}"))?)?;
        let count = show.count;
        let mut page = index(req, id, show, indexed)?;
        // Kitsu details verifies the attached AniList mapping; read_episodes
        // checks each explicit episode number against that same mapped work.
        if C::KITSU
            && let Some(count) = count.filter(|n| *n > 1)
        {
            crate::subtitles::kitsu(&mut page.work, catalog_id, count)?;
        }
        Ok(page)
    }
    fn links(req: &Request, handle: &str, key: &str) -> Result<Page> {
        if key != SERVICE {
            return Err(Failure::Permission);
        }
        let id = handle
            .strip_prefix("builtin.aninami.")
            .and_then(|v| v.split_once('.'))
            .and_then(|(id, _)| positive(id))
            .ok_or(Failure::Permission)?;
        load_links(req, Edition::anime(), C::NAME, |_, _, links| {
            let current = read_episodes(id, &get(&format!("{ORIGIN}/api/episodes/{id}"))?)?;
            let target = selected(id, handle, &current)?;
            collect(&get(&format!("{ORIGIN}/api/{target}"))?, links)?;
            Ok(None)
        })
    }
}

#[derive(Deserialize)]
struct IndexEnvelope {
    success: bool,
    results: IndexData,
}
#[derive(Deserialize)]
struct IndexData {
    providers: BTreeMap<String, Value>,
}
#[derive(Default)]
struct Episode {
    title: Option<String>,
    // Keep a stable order irrespective of map insertion or response order.
    choices: BTreeMap<(bool, String), String>,
}
type Episodes = BTreeMap<u32, Episode>;

fn component(part: &str) -> bool {
    !part.is_empty()
        && part
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

fn watch<'a>(path: &'a str, id: u32, audio: &str) -> Option<&'a str> {
    let mut fields = path.strip_prefix("watch/")?.split('/');
    let name = fields.next()?;
    if !component(name)
        || name.len() > 32
        || path.len() > 192
        || positive(fields.next()?)? != id
        || fields.next()? != audio
    {
        return None;
    }
    let first = fields.next()?;
    (component(first) && fields.all(component)).then_some(name)
}

fn read_episodes(id: u32, raw: &str) -> Result<Episodes> {
    let data: IndexEnvelope = serde_json::from_str(raw).map_err(|_| Failure::InvalidResponse)?;
    if !data.success {
        return Err(Failure::Unavailable);
    }
    let mut episodes = Episodes::new();
    let mut seen = BTreeMap::new();
    for server in data.results.providers.into_values() {
        // A missing dub list or a fractional special must not discard unrelated rows.
        for audio in ["sub", "dub"] {
            for row in server["episodes"][audio].as_array().into_iter().flatten() {
                let Some(number) = row["number"]
                    .as_u64()
                    .and_then(|n| u32::try_from(n).ok())
                    .or_else(|| row["number"].as_str().and_then(positive))
                    .filter(|num| (1..=999_999).contains(num))
                else {
                    continue;
                };
                let Some(path) = row["id"].as_str().map(str::to_owned) else {
                    continue;
                };
                let Some(name) = watch(&path, id, audio) else {
                    continue;
                };
                if let Some(previous) = seen.insert(path.clone(), number)
                    && previous != number
                {
                    return Err(Failure::Stale);
                }
                let episode = episodes.entry(number).or_default();
                if episode.title.is_none() {
                    episode.title = row["title"]
                        .as_str()
                        .filter(|s| text(s, 256).is_some() && !s.contains("://"))
                        .map(str::to_owned);
                }
                if let Some(previous) = episode
                    .choices
                    .insert((audio == "dub", name.into()), path.clone())
                    && previous != path
                {
                    return Err(Failure::Stale);
                }
                if seen.len() > 1024 || episode.choices.len() > 64 || episodes.len() > 512 {
                    return Err(Failure::InvalidResponse);
                }
            }
        }
    }
    if episodes.is_empty() {
        return Err(Failure::Unavailable);
    }
    Ok(episodes)
}

fn handle(id: u32, number: u32, path: &str) -> Result<String> {
    let suffix = path
        .strip_prefix("watch/")
        .ok_or(Failure::InvalidResponse)?
        .replace('/', ".");
    Ok(format!("builtin.aninami.{id}.{number}.{suffix}"))
}

fn selected<'a>(id: u32, key: &str, episodes: &'a Episodes) -> Result<&'a str> {
    let number = key
        .strip_prefix(&format!("builtin.aninami.{id}."))
        .and_then(|v| v.split_once('.'))
        .and_then(|(n, _)| positive(n))
        .ok_or(Failure::Permission)?;
    for path in episodes
        .get(&number)
        .ok_or(Failure::Stale)?
        .choices
        .values()
    {
        if handle(id, number, path)? == key {
            return Ok(path);
        }
    }
    Err(Failure::Stale)
}

fn index(req: &Request, id: u32, show: Show, episodes: Episodes) -> Result<Page> {
    let edition = Edition::anime();
    let title = text(&show.title, 512).ok_or(Failure::InvalidResponse)?;
    let mut page: Page = edition.work(&req.work_key, title, vec![]).into();
    provider(&mut page.work, SERVICE, ORIGIN);
    let mut resume = req.cursor.as_deref();
    for (number, entry) in episodes {
        if show.count.is_some_and(|total| number > total) {
            continue;
        }
        let part_key = format!("e{number}");
        if let Some(cursor) = resume {
            if cursor == part_key {
                resume = None;
            }
            continue;
        }
        if page.work.parts.len() == 128 {
            page.next_cursor = page.work.parts.last().map(|part| part.key.clone());
            break;
        }
        let mut tracks = vec![];
        for ((dub, server), path) in entry.choices {
            let mode = if dub { "Dub" } else { "Sub" };
            let row = format!("{mode}.{server}");
            let mut track = Track::playback_server(
                &row,
                "video",
                &format!("AniNami {mode} {server}"),
                &handle(id, number, &path)?,
            )?;
            track.seekable = true;
            tracks.push(track);
        }
        let title = entry.title.unwrap_or_else(|| format!("Episode {number}"));
        let mut part = edition.part(&part_key, &title, vec![edition.segment("main", tracks)]);
        part.number = Some(number.to_string());
        page.work.parts.push(part);
    }
    if resume.is_some() || req.cursor.is_some() && page.work.parts.is_empty() {
        return Err(Failure::Stale);
    }
    if page.work.parts.is_empty() {
        return Err(Failure::Unavailable);
    }
    Ok(page)
}

fn collect(raw: &str, links: &mut Links) -> Result<()> {
    let mut envelope: Value = serde_json::from_str(raw).map_err(|_| Failure::InvalidResponse)?;
    if envelope["success"] != true
        || !media::standalone(&envelope)
        || !media::standalone(&envelope["results"])
    {
        return Err(Failure::Unavailable);
    }
    let streams = envelope["results"]["streams"]
        .as_array_mut()
        .ok_or(Failure::InvalidResponse)?;
    let mut urls = BTreeSet::new();
    let mut total = 0;
    for stream in streams {
        // An empty optional referer means no header. Reject real header requirements.
        if stream["referer"] == "" {
            stream["referer"] = Value::Null;
        }
        if !media::standalone(stream) {
            continue;
        }
        let Some(url) = stream["url"].as_str() else {
            continue;
        };
        let Some(host) = url
            .strip_prefix("https://")
            .and_then(|v| v.split_once('/'))
            .map(|(host, _)| host)
        else {
            continue;
        };
        // These mirrors require an extra outbound playability check upstream.
        if ["vivibebe.site", "bibiemb.xyz"]
            .iter()
            .any(|&s| host == s || host.ends_with(&format!(".{s}")))
        {
            continue;
        }
        let declared = match stream["type"]
            .as_str()
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("hls") => Some("hls"),
            Some("mp4") => Some("mp4"),
            Some("video") => None,
            _ => continue,
        };
        let Some(expires) = media::expiration(stream) else {
            continue;
        };
        let quality = stream["quality"].as_str().and_then(|raw| {
            media::quality(raw)
                .or_else(|| positive(raw).and_then(|n| media::quality(&format!("{n}p"))))
        });
        let language = stream["audio"].as_str().and_then(media::player_language);
        let server = stream["server"]
            .as_str()
            .and_then(media::label)
            .unwrap_or("AniNami");
        let Some(mut track) = media::video(url, declared, server, quality, None, language, "")
        else {
            continue;
        };
        if !urls.insert(url.to_owned()) {
            continue;
        }
        track.expires_at = expires;
        track.seekable = stream["seekable"].as_bool() == Some(true);
        if links.add(track)? {
            total += 1;
        }
        if total == 64 {
            break;
        }
    }
    if total == 0 {
        return Err(Failure::Unavailable);
    }
    // Only sidecars for this exact watch selection may accompany its renditions.
    for row in envelope["results"]["subtitles"]
        .as_array()
        .into_iter()
        .flatten()
    {
        if total >= 64 {
            break;
        }
        if !media::standalone(row) {
            continue;
        }
        let Some(url) = row["url"].as_str() else {
            continue;
        };
        let Some(lang) = row["lang"].as_str().and_then(media::player_language) else {
            continue;
        };
        let Some(mut track) = media::caption(url, lang, row["type"].as_str()) else {
            continue;
        };
        let Some(expiry) = media::expiration(row) else {
            continue;
        };
        track.expires_at = expiry;
        if urls.insert(url.to_owned()) && links.add(track)? {
            total += 1;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
