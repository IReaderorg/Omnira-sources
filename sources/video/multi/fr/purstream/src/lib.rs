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

struct Api;
struct Purstream;

fn positive(v: &str) -> Option<u32> {
    let n = v.parse::<u32>().ok()?;
    (n > 0 && n <= i32::MAX as u32 && n.to_string() == v).then_some(n)
}

fn number(v: &Value) -> Option<u32> {
    v.as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .or_else(|| v.as_str()?.parse().ok())
        .filter(|&n| n <= i32::MAX as u32)
}

fn reference(key: &str) -> Option<(&'static str, u32)> {
    let (kind, id) = key.split_once('/')?;
    let kind = match kind {
        "movie" => "movie",
        "serie" => "series",
        _ => return None,
    };
    Some((kind, positive(id)?))
}

fn coordinate(target: &str) -> Option<(u32, Option<(u32, u32)>)> {
    if let Some(id) = target.strip_prefix("movie/") {
        return Some((positive(id)?, None));
    }
    let (id, rest) = target.strip_prefix("serie/")?.split_once('/')?;
    let (season, episode) = rest.split_once('/')?;
    let season = if season == "0" { 0 } else { positive(season)? };
    let ep = positive(episode)?;
    (season <= 999_999 && ep <= 999_999).then_some((positive(id)?, Some((season, ep))))
}

fn access(row: &Value) -> bool {
    row.is_object()
        && [
            "adult",
            "isAdult",
            "is_adult",
            "nsfw",
            "premium",
            "isPremium",
            "locked",
            "requiresLogin",
            "requiresAuth",
            "subscription",
            "private",
            "paid",
            "restricted",
            "drm",
            "isDrm",
            "is_drm",
            "encrypted",
            "protected",
            "isTrailer",
            "isPreview",
            "isExternal",
        ]
        .iter()
        .all(|&k| row[k].is_null() || row[k].as_bool() == Some(false))
        && [
            "cookie",
            "headers",
            "requestHeaders",
            "authorization",
            "referrer",
            "referer",
            "license",
            "licenseUrl",
            "proxy",
            "widevine",
            "clearkey",
            "iframe",
            "embed",
            "externalUrl",
        ]
        .iter()
        .all(|&k| row[k].is_null())
        && row
            .get("published")
            .is_none_or(|v| v.as_bool() == Some(true))
}

fn field(v: &Value, max: usize) -> Option<&str> {
    v.as_str().map(str::trim).filter(|s| {
        !s.is_empty() && *s != "null" && s.len() <= max && !s.chars().any(char::is_control)
    })
}

fn data(html: &str) -> Result<Value> {
    let mut payload: Value = serde_json::from_str(html).map_err(|_| Failure::InvalidResponse)?;
    if payload["type"] != "success" {
        return Err(Failure::Unavailable);
    }
    if !access(&payload) || !access(&payload["data"]) {
        return Err(Failure::Permission);
    }
    let result = payload["data"]
        .get("items")
        .ok_or(Failure::InvalidResponse)?;
    if !result.is_object() && !result.is_array() {
        return Err(Failure::InvalidResponse);
    }
    Ok(payload["data"]["items"].take())
}

fn get(path: &str) -> Result<String> {
    web::fetch::<Api>(&format!("{}/api/v1{path}", Api::BASE))
}

fn search_path(q: &str) -> Result<String> {
    if q.is_empty()
        || q.len() > 256
        || matches!(q, "." | "..")
        || q.contains(['/', '\\', '#', '?', '%'])
    {
        return Err(Failure::InvalidResponse);
    }
    let mut path = String::from("/search-bar/search/");
    for b in q.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b'*') {
            path.push(char::from(b));
        } else {
            path.push_str(&format!("%{b:02X}"));
        }
    }
    Ok(path)
}

fn card(row: &Value) -> Option<(String, BookItem)> {
    if !access(row) {
        return None;
    }
    let kind = match row["type"].as_str()? {
        "movie" => "movie",
        "tv" | "serie" => "serie",
        _ => return None,
    };
    let id = number(&row["id"]).filter(|&id| id > 0)?;
    let path = format!("{kind}/{id}");
    let poster = field(&row["posters"]["large"], 2048)
        .or_else(|| field(&row["large_poster_path"], 2048))
        .filter(|s| {
            s.strip_prefix(Api::BASE).is_some_and(|tail| {
                tail.starts_with('/') && !tail.contains(['?', '#', '\\']) && !tail.contains("..")
            })
        });
    let book = BookItem {
        key: format!("{}/{path}", Api::BASE),
        title: field(&row["title"], 512)?.into(),
        author: None,
        cover_url: poster.map(str::to_string),
    };
    Some((path, book))
}

fn cards(array: &Value, kind: Option<&str>, n: u32, more: bool) -> Result<BookPage> {
    let rows = array
        .as_array()
        .filter(|rows| rows.len() <= 1024)
        .ok_or(Failure::InvalidResponse)?;
    let mut seen = BTreeSet::new();
    let mut items = rows
        .iter()
        .filter_map(card)
        .filter_map(|(path, book)| {
            if kind.is_some_and(|k| reference(&path).is_none_or(|(own, _)| own != k))
                || !seen.insert(path)
            {
                return None;
            }
            Some(book)
        })
        .skip((n as usize - 1) * 64);
    let books: Vec<_> = items.by_ref().take(64).collect();
    Ok(BookPage {
        has_next_page: !books.is_empty() && (more || items.next().is_some()),
        books,
    })
}

fn sheet(key: &str) -> Result<String> {
    let (_, id) = reference(key).ok_or(Failure::Permission)?;
    get(&format!("/media/{id}/sheet"))
}

fn programme(path: &str, body: &str) -> Result<Vec<Episode>> {
    let groups = data(body)?;
    let (_, id) = reference(path).ok_or(Failure::InvalidResponse)?;
    let mut episodes = vec![];
    let mut seen = BTreeSet::new();
    let mut hidden = BTreeSet::new();
    for season in groups
        .as_array()
        .filter(|s| s.len() <= 128)
        .ok_or(Failure::InvalidResponse)?
    {
        if ["media_id", "movie_id", "mediaId"]
            .iter()
            .any(|k| !season[*k].is_null() && number(&season[*k]) != Some(id))
        {
            return Err(Failure::Stale);
        }
        let allowed = access(season);
        let n = number(&season["season"]);
        let Some(rows) = season["episodes"].as_array() else {
            continue;
        };
        for ep in rows {
            if !ep.is_object() {
                continue;
            }
            let own = number(&ep["season"]);
            if matches!((n,own),(Some(left),Some(right)) if left!=right) {
                return Err(Failure::Stale);
            }
            let Some(s) = own.or(n).filter(|&s| s <= 999_999) else {
                continue;
            };
            let Some(e) = number(&ep["episode"]).filter(|v| (1..=999_999).contains(v)) else {
                continue;
            };
            if identifies(ep, id, Some((s, e))).is_none() {
                return Err(Failure::Stale);
            }
            if !allowed || !access(ep) {
                hidden.insert(format!("serie/{id}/{s}/{e}"));
                continue;
            }
            if !seen.insert((s, e)) {
                continue;
            }
            if episodes.len() >= 512 {
                return Err(Failure::InvalidResponse);
            }
            let mut title = field(&ep["name"], 450)
                .map(str::to_owned)
                .unwrap_or_else(|| format!("Épisode {e}"));
            if s == 0 {
                title = format!("Hors-série · {title}");
            }
            episodes.push(Episode {
                target: format!("serie/{id}/{s}/{e}"),
                title,
                number: Some(e),
                season: (s != 0).then(|| (s, format!("Saison {s}"))),
            });
        }
    }
    episodes.retain(|episode| !hidden.contains(&episode.target));
    episodes.sort_by_key(|ep| (ep.season.as_ref().map(|s| s.0), ep.number));
    Ok(episodes)
}

fn height(label: &str) -> Option<u32> {
    label
        .split(|c: char| !c.is_ascii_alphanumeric())
        .find_map(|word| {
            let number = word.strip_suffix(['p', 'P'])?;
            if !(3..=4).contains(&number.len()) || number.starts_with('0') {
                return None;
            }
            number.parse().ok()
        })
        .or_else(|| media::quality(label))
}

// A mixed server response cannot vouch for a row without its own coordinates.
// Keep fully identified alternatives while rejecting every conflicting row.
fn identifies(row: &Value, id: u32, episode: Option<(u32, u32)>) -> Option<bool> {
    let mut explicit = false;
    for field in ["media_id", "movie_id", "mediaId"] {
        if !row[field].is_null() {
            if number(&row[field]) != Some(id) {
                return None;
            }
            explicit = true;
        }
    }
    for (field, expected) in [
        ("season", episode.map(|v| v.0)),
        ("episode", episode.map(|v| v.1)),
    ] {
        if row[field].is_null() {
            explicit &= expected.is_none();
        } else if expected.is_none() || number(&row[field]) != expected {
            return None;
        }
    }
    Some(explicit)
}

fn renditions(
    items: &Value,
    id: u32,
    episode: Option<(u32, u32)>,
    links: &mut Links,
) -> Result<()> {
    if !access(items) {
        return Err(Failure::Permission);
    }
    if ["media_id", "movie_id", "mediaId"]
        .iter()
        .any(|&k| items.get(k).is_some_and(|v| number(v) != Some(id)))
    {
        return Err(Failure::Stale);
    }
    match episode {
        Some((s, e))
            if number(&items["season"]) != Some(s) || number(&items["episode"]) != Some(e) =>
        {
            return Err(Failure::Stale);
        }
        None if !items["season"].is_null() || !items["episode"].is_null() => {
            return Err(Failure::Stale);
        }
        _ => {}
    }
    let sources = items["sources"]
        .as_array()
        .filter(|rows| rows.len() <= 128)
        .ok_or(Failure::InvalidResponse)?;
    let denied: BTreeSet<_> = sources
        .iter()
        .filter(|row| !access(row) || identifies(row, id, episode).is_none())
        .filter_map(|row| field(&row["stream_url"], 4096))
        .collect();
    let mut subtitles = Vec::new();
    let mixed = sources
        .iter()
        .any(|row| access(row) && identifies(row, id, episode).is_none());
    let mut seen = BTreeSet::new();
    let mut count = 0;
    let mut keys = BTreeSet::new();
    for row in sources {
        if !access(row) {
            continue;
        }
        if mixed && identifies(row, id, episode) != Some(true) {
            continue;
        }
        let Some(url) = field(&row["stream_url"], 4096) else {
            continue;
        };
        if url.contains(['?', '@', '#', '|', '\\'])
            || url.matches("://").count() != 1
            || url.split('/').any(|s| {
                matches!(
                    s,
                    "." | ".." | "embed" | "proxy" | "trailer" | "preview" | "drm"
                )
            })
        {
            continue;
        }
        if denied.contains(url) {
            continue;
        }
        let label = field(&row["source_name"], 128).unwrap_or(Api::NAME);
        let server = label
            .split('|')
            .next()
            .and_then(media::label)
            .unwrap_or(Api::NAME);
        let audio = label.split('|').map(str::trim).find_map(|part| {
            match part.to_ascii_uppercase().as_str() {
                "VF" => Some("VF"),
                "VFF" => Some("VFF"),
                "VFQ" => Some("VFQ"),
                "VOSTFR" => Some("VOSTFR"),
                "VO" => Some("VO"),
                "MULTI" => Some("MULTI"),
                _ => None,
            }
        });
        let language = match audio {
            Some("VF" | "VFF") => Some("fr"),
            Some("VFQ") => Some("fr-CA"),
            _ => None,
        };
        let mime = field(&row["format"], 64);
        if row.get("format").is_some_and(|v| !v.is_null()) && mime.is_none() {
            continue;
        }
        let dimensions = number(&row["width"])
            .zip(number(&row["height"]))
            .filter(|(w, h)| (1..=65536).contains(w) && (1..=65536).contains(h));
        let Some(mut track) = media::video(
            url,
            mime,
            server,
            height(label),
            dimensions,
            language,
            audio.unwrap_or(""),
        ) else {
            continue;
        };
        if !seen.insert(url) {
            continue;
        }
        if !keys.insert(track.key.clone()) {
            // Same named quality on a separate CDN must not collapse into
            // the first mirror. Keep existing first keys and no URL in labels.
            use std::hash::{DefaultHasher, Hash, Hasher};
            let mut digest = DefaultHasher::new();
            url.hash(&mut digest);
            track.key.push_str(&format!("-{:x}", digest.finish()));
        }
        if let Some(voice) = audio {
            track.label.push_str(&format!(" · {voice}"));
            track.edition = Some(voice.into());
        }
        if links.add(track)? {
            count += 1;
            // Accept only literal same-host captions attached to a selected
            // public source. A different episode cannot donate its tracks.
            if let Some(subs) = row["subtitles"].as_array().filter(|a| a.len() <= 16) {
                for sub in subs {
                    if !access(sub)
                        || identifies(sub, id, episode).is_none()
                        || subtitles.len() >= 16
                    {
                        continue;
                    }
                    let Some(file) = field(&sub["file"], 4096) else {
                        continue;
                    };
                    if file.contains(['?', '#', '@', '|', '\\'])
                        || file.split('/').nth(2) != url.split('/').nth(2)
                    {
                        continue;
                    }
                    let Some(lang) = field(&sub["lang"], 32) else {
                        continue;
                    };
                    if let Some(mut cap) = media::caption(file, lang, field(&sub["format"], 64)) {
                        cap.server = Some(server.to_owned());
                        cap.edition = audio.map(str::to_owned);
                        cap.key
                            .push_str(&format!(":{server}:{}", audio.unwrap_or("")));
                        subtitles.push(cap);
                    }
                }
            }
        }
    }
    if count == 0 {
        return Err(if mixed {
            Failure::Stale
        } else {
            Failure::Unavailable
        });
    }
    for sub in subtitles {
        if keys.insert(sub.key.clone()) {
            links.add(sub)?;
        }
    }
    Ok(())
}

impl Web for Api {
    const ID: &'static str = "org.omnira.fr.purstream";
    const KEY: &'static str = "purstream";
    const NAME: &'static str = "Purstream";
    const LANG: &'static str = "fr";
    const BASE: &'static str = "https://api.purstream.bot";
    const INFO: &'static str =
        "Films et séries de Purstream par titre, saison, langue et qualité disponibles.";
    const LISTS: &'static [(&'static str, &'static str)] =
        &[("movie", "Derniers films"), ("tv", "Dernières séries")];

    fn list(section: &str, n: u32) -> Result<BookPage> {
        let kind = match section {
            "movie" => "movie",
            "tv" => "series",
            _ => return Err(Failure::Unsupported),
        };
        let page = data(&get(&format!(
            "/catalog/movies?page={n}&sortBy=newest&types={section}&categoriesIds=*&franchisesIds=*&displayMode=large&perPage=20"
        ))?)?;
        if number(&page["current_page"]).is_some_and(|current| current != n) {
            return Err(Failure::Stale);
        }
        if page["data"]
            .as_array()
            .is_some_and(|items| items.len() > 64)
        {
            return Err(Failure::InvalidResponse);
        }
        cards(
            &page["data"],
            Some(kind),
            1,
            number(&page["last_page"]).is_some_and(|last| last > n),
        )
    }

    fn search(q: &str, n: u32) -> Result<BookPage> {
        let results = data(&get(&search_path(q)?)?)?;
        cards(&results["movies"]["items"], None, n, false)
    }

    fn kind(path: &str) -> Result<&'static str> {
        reference(path)
            .map(|(kind, _)| kind)
            .ok_or(Failure::InvalidResponse)
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        let title = data(body)?;
        if !access(&title) {
            return Err(Failure::Permission);
        }
        let (key, book) = card(&title).ok_or(Failure::InvalidResponse)?;
        if key != path {
            return Err(Failure::Stale);
        }
        let mut genres = vec![];
        if let Some(entries) = title["categories"].as_array() {
            for name in entries
                .iter()
                .filter_map(|row| field(&row["name"], 96))
                .take(64)
            {
                if !genres.iter().any(|g| g == name) {
                    genres.push(name.into());
                }
            }
        }
        Ok(BookDetails {
            key: book.key,
            title: book.title,
            author: None,
            status: None,
            cover_url: book.cover_url,
            description: field(&title["overview"], 8192).map(str::to_string),
            genres,
        })
    }

    fn episodes(path: &str, body: &str) -> Result<Vec<Episode>> {
        if Self::kind(path)? == "movie" {
            return web::film::<Self>(path, &Self::details(path, body)?.title);
        }
        programme(path, body)
    }

    fn playable(target: &str) -> bool {
        coordinate(target).is_some()
    }

    fn load(target: &str, links: &mut Links) -> Result<()> {
        let (id, episode) = coordinate(target).ok_or(Failure::Permission)?;
        let page = match episode {
            None => format!("/stream/{id}"),
            Some((s, e)) => format!("/stream/{id}/episode?season={s}&episode={e}"),
        };
        renditions(&data(&get(&page)?)?, id, episode, links)
    }
}

// Host-visible identity contains the service ID only. Descriptive slugs,
// origin announcements and temporary watch URLs are never persisted.
impl Site for Purstream {
    const ID: &'static str = Api::ID;
    const NAME: &'static str = Api::NAME;
    const LANG: &'static str = Api::LANG;
    const BASE: &'static str = Api::BASE;
    const INFO: &'static str = Api::INFO;
    const LISTS: &'static [(&'static str, &'static str)] = Api::LISTS;
    fn list(section: &str, n: u32) -> Result<BookPage> {
        Api::list(section, n)
    }
    fn search(q: &str, n: u32) -> Result<BookPage> {
        Api::search(q, n)
    }
    fn kind(path: &str) -> Result<&'static str> {
        Api::kind(path)
    }
    fn details(key: &str) -> Result<BookDetails> {
        Api::details(key, &sheet(key)?)
    }
    fn episodes(req: &Request) -> Result<Page> {
        let key = &req.work_key;
        let (kind, id) = reference(key).ok_or(Failure::Permission)?;
        let info = sheet(key)?;
        if kind == "movie" {
            return Api::episode_page(req, &info);
        }
        Api::details(key, &info)?;
        Api::episode_page(req, &get(&format!("/media/{id}/seasons"))?)
    }
    fn links(req: &Request, handle: &str, key: &str) -> Result<Page> {
        if !(handle.starts_with("builtin.purstream.series.p.serie.")
            || handle.starts_with("builtin.purstream.movie.p.movie."))
        {
            return Err(Failure::Permission);
        }
        Hosted::<Api>::links(req, handle, key)
    }
}

omnira_source_sdk::export_extended_source!(Guest<Purstream, 5>);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locked_duplicates_cannot_recover_an_episode() {
        let raw = r#"{"type":"success","data":{"items":[{"season":1,"episodes":[{"episode":1},{"episode":2},{"episode":2,"premium":true}]}]}}"#;
        let rows = programme("serie/508", raw).expect("remaining public episodes");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].target, "serie/508/1/1");
    }

    #[test]
    fn season_zero_is_not_season_one() {
        assert_eq!(coordinate("serie/8/0/1"), Some((8, Some((0, 1)))));
        for raw in [
            "serie/8/01/1",
            "serie/8/1/0",
            "serie/8/0/1/extra",
            "movie/8?extra",
            "movie/08",
        ] {
            assert!(coordinate(raw).is_none());
        }
        assert_eq!(
            search_path("À voir").as_deref(),
            Ok("/search-bar/search/%C3%80%20voir")
        );
    }

    #[test]
    fn a_wrong_season_and_protected_source_do_not_emit() {
        let rows = serde_json::json!({"season":2,"episode":7,"sources":[
            {"stream_url":"https://media.example.org/item.mp4","drm":true}
        ]});
        assert_eq!(
            renditions(&rows, 8, Some((1, 7)), &mut Links::default()),
            Err(Failure::Stale)
        );
        assert_eq!(
            renditions(&rows, 8, Some((2, 7)), &mut Links::default()),
            Err(Failure::Unavailable)
        );
    }

    #[test]
    fn audio_and_nonstandard_heights_survive_mirrors_and_wrong_slots_stop_resolution() {
        let mut item = serde_json::json!({"season":1,"episode":9,"sources":[
            {"source_name":"River | 540p | VFQ","stream_url":"https://one.test/river.mp4"},
            {"source_name":"River | 540p | VFQ","stream_url":"https://two.test/river.mp4"},
            {"source_name":"River | 540p | VFQ","stream_url":"https://two.test/river.mp4"},
            {"source_name":"River | 1080P | VOSTFR","stream_url":"https://one.test/sub.m3u8"}
        ]});
        let mut links = Links::default();
        renditions(&item, 8, Some((1, 9)), &mut links).unwrap();
        let tracks = links
            .segment(
                omnira_source_sdk::templates::media::Edition::series(),
                "media",
            )
            .unwrap()
            .tracks;
        assert_eq!(tracks.len(), 3);
        assert_eq!(tracks[0].label, "540p · VFQ");
        assert_eq!(tracks[0].language.as_deref(), Some("fr-CA"));
        assert_ne!(tracks[0].key, tracks[1].key);
        assert_eq!(tracks[2].language, None);
        item["sources"][0]["episode"] = serde_json::json!(8);
        assert_eq!(
            renditions(&item, 8, Some((1, 9)), &mut Links::default()),
            Err(Failure::Stale)
        );
    }
}
