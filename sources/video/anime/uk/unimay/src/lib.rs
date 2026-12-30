// SPDX-License-Identifier: GPL-3.0-only
//! UnimayProvider v13 (CakesTwix). Only the selected public release is
//! refreshed. Playlist addresses are proposals for separate player review.
use europe_video::{Fail, Result, decode, format_from_url, get, https, text, video};
use omnira_regional_video::{Guest, Site};
use omnira_source_sdk::{
    content::{MetadataValue, Page, Request, Track},
    protocol::{BookDetails, BookItem, BookPage},
    simple::encode_query_component,
    templates::{
        media::Edition,
        playback::{Links, load_links},
    },
};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

const SITE: &str = "https://www.unimay.media";
const API: &str = "https://api.unimay.media";
const ART: &str = "https://img.unimay.media";
struct Unimay;
type UnimayGuest = Guest<Unimay, 4>;
omnira_source_sdk::export_extended_source!(UnimayGuest);

#[derive(Deserialize)]
struct Search {
    number: u32,
    last: Option<bool>,
    #[serde(rename = "totalPages")]
    total_pages: Option<u32>,
    content: Vec<Release>,
}

#[derive(Deserialize)]
struct Names {
    ukr: Option<String>,
    eng: Option<String>,
    romaji: Option<String>,
}

#[derive(Deserialize)]
struct Images {
    poster: Option<String>,
}

#[derive(Deserialize)]
struct Release {
    id: u64,
    code: String,
    adult: Option<bool>,
    restricted: Option<bool>,
    names: Option<Names>,
    images: Option<Images>,
    description: Option<String>,
    genres: Option<Vec<String>>,
    playlist: Option<Vec<Episode>>,
}

#[derive(Deserialize)]
struct Episode {
    id: u64,
    number: u32,
    title: Option<String>,
    premium: Option<bool>,
    drm: Option<bool>,
    expired: Option<bool>,
    restricted: Option<bool>,
    hls: Option<Hls>,
}

#[derive(Deserialize)]
struct Hls {
    master: Option<String>,
    qualities: Option<Qualities>,
    expired: Option<bool>,
    drm: Option<bool>,
}

#[derive(Deserialize)]
struct Qualities {
    hd: Option<String>,
    fhd: Option<String>,
    qhd: Option<String>,
}

fn slug(value: &str) -> bool {
    (1..=112).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

fn code(path: &str) -> Result<&str> {
    path.strip_prefix("projects/")
        .filter(|s| slug(s))
        .ok_or(Fail::Permission)
}

impl Release {
    fn public(&self) -> bool {
        self.id != 0
            && slug(&self.code)
            && self.adult == Some(false)
            && self.restricted == Some(false)
    }

    fn item(&self) -> Option<BookItem> {
        if !self.public() {
            return None;
        }
        let names = self.names.as_ref()?;
        let name = [&names.ukr, &names.eng, &names.romaji]
            .into_iter()
            .find_map(|n| text(n.as_deref()?, 256))?;
        let cover = self
            .images
            .as_ref()
            .and_then(|v| v.poster.as_deref())
            .filter(|id| slug(id))
            .map(|id| format!("{ART}/{id}?width=640&format=webp"));
        Some(BookItem {
            key: format!("{SITE}/projects/{}", self.code),
            title: name.into(),
            cover_url: cover,
            author: None,
        })
    }

    fn episodes(&self) -> Result<Vec<&Episode>> {
        let playlist = self.playlist.as_deref().ok_or(Fail::Unavailable)?;
        if playlist.len() > 4096 {
            return Err(Fail::InvalidResponse);
        }
        let mut ids = BTreeSet::new();
        let mut numbers = BTreeSet::new();
        let mut rows = Vec::new();
        for row in playlist {
            if row.id == 0 || !(1..=999_999).contains(&row.number) {
                continue;
            }
            if !ids.insert(row.id) || !numbers.insert(row.number) {
                return Err(Fail::Stale);
            }
            rows.push(row);
        }
        rows.sort_unstable_by_key(|row| row.number);
        Ok(rows)
    }
}

fn listing(raw: &str, page: u32) -> Result<BookPage> {
    let result: Search = decode(raw)?;
    if result.number != page - 1 || result.content.len() > 256 {
        return Err(Fail::InvalidResponse);
    }
    let more = match (result.last, result.total_pages) {
        (Some(true), _) => false,
        (_, Some(total)) => page < total,
        (Some(false), None) => true,
        _ => return Err(Fail::InvalidResponse),
    };
    let denied: BTreeSet<_> = result
        .content
        .iter()
        .filter(|entry| !entry.public())
        .map(|v| v.code.clone())
        .collect();
    let mut ids = BTreeMap::new();
    let mut books = Vec::new();
    for row in result.content {
        if denied.contains(&row.code) {
            continue;
        }
        let Some(item) = row.item() else { continue };
        match ids.insert(row.code, row.id) {
            None => books.push(item),
            Some(id) if id != row.id => return Err(Fail::Stale),
            Some(_) => {}
        }
    }
    Ok(BookPage {
        books,
        has_next_page: more && page < 1000,
    })
}

fn release(slug: &str) -> Result<Release> {
    let item: Release = decode(&get(&format!("{API}/v1/release?code={slug}"))?)?;
    if item.code != slug {
        return Err(Fail::Stale);
    }
    if !item.public() {
        return Err(Fail::Permission);
    }
    Ok(item)
}

impl Episode {
    fn tracks(&self) -> Result<Vec<Track>> {
        match self.premium {
            Some(true) => return Err(Fail::Subscription),
            None => return Err(Fail::Permission),
            Some(false) => {}
        }
        let hls = self.hls.as_ref().ok_or(Fail::Unavailable)?;
        if self.restricted == Some(true) {
            return Err(Fail::Permission);
        }
        if self.expired == Some(true) || hls.expired == Some(true) {
            return Err(Fail::Unavailable);
        }
        if self.drm == Some(true) || hls.drm == Some(true) {
            return Err(Fail::Unsupported);
        }
        let q = hls.qualities.as_ref();
        let mut seen = BTreeSet::new();
        let mut tracks = Vec::new();
        for (key, label, url) in [
            ("master", "HLS", hls.master.as_deref()),
            ("qhd", "QHD", q.and_then(|q| q.qhd.as_deref())),
            ("fhd", "Full HD", q.and_then(|q| q.fhd.as_deref())),
            ("hd", "HD", q.and_then(|q| q.hd.as_deref())),
        ] {
            let Some(url) = url.and_then(https) else {
                continue;
            };
            if format_from_url(url) != Some("hls") || !seen.insert(url) {
                continue;
            }
            let mut track = video(key, label, url, "hls")?;
            track.language = Some("uk".into());
            track.server = Some(Unimay::NAME.into());
            tracks.push(track);
        }
        if tracks.is_empty() {
            return Err(Fail::Unavailable);
        }
        Ok(tracks)
    }
}

fn index(req: &Request, item: &Release) -> Result<Page> {
    let edition = Edition::anime();
    let rows: Vec<_> = item
        .episodes()?
        .into_iter()
        .filter(|ep| ep.tracks().is_ok())
        .collect();
    if rows.is_empty() {
        return Err(Fail::Unavailable);
    }
    let cursor = |row: &Episode| format!("{}.{}.{}", item.id, row.id, row.number);
    let start = if let Some(last) = &req.cursor {
        let n = rows
            .iter()
            .position(|row| cursor(row) == *last)
            .ok_or(Fail::Stale)?
            + 1;
        if n >= rows.len() {
            return Err(Fail::Stale);
        }
        n
    } else {
        0
    };
    let end = (start + 128).min(rows.len());
    let mut parts = Vec::new();
    for row in &rows[start..end] {
        let mut track = Track::playback_server(
            "unimay",
            "video",
            Unimay::NAME,
            &format!("builtin.unimay.{}.{}", item.code, cursor(row)),
        )?;
        track.seekable = true;
        let title = row
            .title
            .as_deref()
            .and_then(|n| text(n, 256))
            .map_or_else(|| format!("Епізод {}", row.number), str::to_owned);
        let mut part = edition.part(
            &format!("ep-{}-{}", item.id, row.id),
            &title,
            vec![edition.segment("video", vec![track])],
        );
        part.number = Some(row.number.to_string());
        parts.push(part);
    }
    let mut work = edition.work(&req.work_key, Unimay::NAME, parts);
    work.metadata.insert(
        "omnira.playback.provider.unimay".into(),
        MetadataValue {
            version: 1,
            values: BTreeMap::from([("origin".into(), API.into())]),
        },
    );
    Ok(Page {
        work,
        next_cursor: (end < rows.len()).then(|| cursor(rows[end - 1])),
    })
}

fn selected(handle: &str, links: &mut Links) -> Result<()> {
    let mut fields = handle
        .strip_prefix("builtin.unimay.")
        .ok_or(Fail::Permission)?
        .split('.');
    let slug = fields.next().filter(|v| slug(v)).ok_or(Fail::Permission)?;
    let mut positive = || {
        fields
            .next()
            .and_then(|s| {
                s.parse::<u64>()
                    .ok()
                    .filter(|n| *n > 0 && n.to_string() == s)
            })
            .ok_or(Fail::Permission)
    };
    let (show, id, number) = (positive()?, positive()?, positive()?);
    if fields.next().is_some() || number > 999_999 {
        return Err(Fail::Permission);
    }
    let item = release(slug)?;
    if item.id != show {
        return Err(Fail::Stale);
    }
    let row = item
        .episodes()?
        .into_iter()
        .find(|row| row.id == id && u64::from(row.number) == number)
        .ok_or(Fail::Stale)?;
    for track in row.tracks()? {
        links.add(track)?;
    }
    Ok(())
}

impl Site for Unimay {
    const ID: &'static str = "org.omnira.uk.unimay";
    const NAME: &'static str = "Unimay";
    const LANG: &'static str = "uk";
    const BASE: &'static str = SITE;
    const INFO: &'static str =
        "Українське озвучення аніме від Unimay. Лише відкриті епізоди без обмежень.";
    const LISTS: &'static [(&'static str, &'static str)] = &[("projects", "Наші проєкти")];

    fn origins() -> Vec<String> {
        vec![SITE.into(), API.into()]
    }

    fn list(_: &str, page: u32) -> Result<BookPage> {
        listing(
            &get(&format!(
                "{API}/v1/release/search?page_size=10&page={}",
                page - 1
            ))?,
            page,
        )
    }

    fn search(query: &str, page: u32) -> Result<BookPage> {
        let encoded = encode_query_component(query);
        listing(
            &get(&format!(
                "{API}/v1/release/search?title={encoded}&page={}",
                page - 1
            ))?,
            page,
        )
    }

    fn kind(path: &str) -> Result<&'static str> {
        code(path).map(|_| "anime")
    }

    fn details(path: &str) -> Result<BookDetails> {
        let item = release(code(path)?)?;
        let card = item.item().ok_or(Fail::InvalidResponse)?;
        Ok(BookDetails {
            key: card.key,
            title: card.title,
            cover_url: card.cover_url,
            author: None,
            description: item.description.filter(|d| text(d, 16_384).is_some()),
            status: None,
            genres: item
                .genres
                .unwrap_or_default()
                .into_iter()
                .filter(|g| text(g, 96).is_some())
                .take(32)
                .collect(),
        })
    }

    fn episodes(req: &Request) -> Result<Page> {
        index(req, &release(code(&req.work_key)?)?)
    }

    fn links(req: &Request, handle: &str, provider: &str) -> Result<Page> {
        if provider != "unimay" {
            return Err(Fail::Permission);
        }
        load_links(req, Edition::anime(), Self::NAME, |_, _, links| {
            selected(handle, links)?;
            Ok(None)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_explicitly_public_releases_are_listed() {
        let body = json!({"number":0,"last":false,"content":[
            {"id":1,"code":"a","adult":false,"restricted":false,"names":{"ukr":"Проба"}},
            {"id":2,"code":"b","restricted":false,"names":{"ukr":"Б"}},
            {"id":3,"code":"bad?x=2","adult":false,"restricted":false,"names":{"ukr":"В"}}
        ]});
        let page = listing(&body.to_string(), 1).expect("read the first page of releases");
        assert_eq!(page.books.len(), 1);
        assert!(page.has_next_page);
        assert!(listing(&body.to_string(), 2).is_err());
        assert!(code("projects/t?x=y").is_err());
    }

    #[test]
    fn a_bad_master_never_promotes_an_embed_or_grants_downloads() {
        let mut ep: Episode = decode(
            &json!({
                "id":3,"number":5,"premium":false,
                "hls":{"master":"https://embed.example.org/watch?movie=.m3u8","qualities":{
                    "hd":"https://media.example.org/track.m3u8",
                    "fhd":"https://media.example.org/track.m3u8",
                    "qhd":"http://other.example.org/track.m3u8"
                }}
            })
            .to_string(),
        )
        .expect("decode the episode with an invalid master and public variants");
        let tracks = ep
            .tracks()
            .expect("retain the clear HLS variant without the invalid master");
        assert_eq!(tracks.len(), 1);
        assert!(tracks[0].adaptive && !tracks[0].download && !tracks[0].cast);
        ep.premium = Some(true);
        assert!(matches!(ep.tracks(), Err(Fail::Subscription)));
        ep.premium = None;
        assert!(matches!(ep.tracks(), Err(Fail::Permission)));
    }

    #[test]
    fn duplicated_release_coordinates_cannot_select_a_different_episode() {
        for playlist in [
            json!([{"id":1,"number":2},{"id":1,"number":1}]),
            json!([{"id":1,"number":2},{"id":2,"number":2}]),
        ] {
            let item: Release = decode(&json!({"code":"x","id":1,"playlist":playlist}).to_string())
                .expect("decode a release with duplicate playlist coordinates");
            assert!(matches!(item.episodes(), Err(Fail::Stale)));
        }
    }
}
