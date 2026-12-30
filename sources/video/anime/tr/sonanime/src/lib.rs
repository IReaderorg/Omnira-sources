// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::{
    Players,
    api::{expiry, name, parse, public, slug},
};
use film_controls::{coordinate::excluded, services::public_player_origin};
use omnira_regional_video::{
    Guest, media, routing,
    web::{self, Episode, Hosted, Result, Web},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    protocol::{BookDetails, BookPage},
    templates::media::Edition,
};

use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

const PAGE: &str = "https://sonanime.com";
const PATH: &str = "api/anime/link/";

fn link(raw: &str) -> Option<&str> {
    let s = raw.trim().trim_end_matches('/');
    slug(
        s.strip_prefix("https://sonanime.com/anime/")
            .or_else(|| s.strip_prefix("/anime/"))
            .unwrap_or_else(|| s.strip_prefix('/').unwrap_or(s)),
    )
}

fn listing(url: &str) -> Result<BookPage> {
    let data = parse(&web::fetch::<Registration>(url)?)?;
    let rows = data
        .as_array()
        .filter(|rows| rows.len() <= 512)
        .ok_or(Failure::InvalidResponse)?;
    let mut page = web::empty();
    let mut seen = BTreeSet::new();
    for row in rows.iter().filter(|s| public(s)) {
        let Some(key) = row["anime_link"].as_str().and_then(link) else {
            continue;
        };
        let Some(title) = row["anime_name"].as_str().and_then(name) else {
            continue;
        };
        if seen.insert(key)
            && let Some(item) = web::item::<Registration>(
                &format!("{PATH}{key}"),
                title,
                row["anime_photo"].as_str(),
            )
        {
            page.books.push(item);
        }
    }
    // The random feed has no continuation token or page argument.
    Ok(page)
}

fn matching<'a>(path: &'a str, data: &Value) -> Result<&'a str> {
    let show = path
        .strip_prefix(PATH)
        .and_then(slug)
        .ok_or(Failure::Permission)?;
    if !public(data) {
        return Err(Failure::Unavailable);
    }
    if !data["anime_link"].is_null() && data["anime_link"].as_str().and_then(link) != Some(show) {
        return Err(Failure::Stale);
    }
    Ok(show)
}

fn index(raw: &Value) -> Option<u32> {
    raw.as_str()
        .and_then(|s| s.trim().parse().ok())
        .or_else(|| u32::try_from(raw.as_u64()?).ok())
        .filter(|n| (1..=999_999).contains(n))
}

fn parts<'a>(data: &'a Value, show: &str) -> Result<BTreeMap<(u32, u32), &'a Value>> {
    let items = data["episodes"]
        .as_array()
        .filter(|s| s.len() <= 512)
        .ok_or(Failure::Unavailable)?;
    let mut out = BTreeMap::new();
    for row in items.iter().filter(|v| public(v)) {
        if !row["anime_link"].is_null() && row["anime_link"].as_str().and_then(link) != Some(show) {
            return Err(Failure::Stale);
        }
        let Some(n) = index(&row["episode_number"]) else {
            continue;
        };
        let season = match row.get("anime_season") {
            None | Some(Value::Null) => 1,
            Some(field) => index(field).ok_or(Failure::InvalidResponse)?,
        };
        if out.insert((season, n), row).is_some() {
            return Err(Failure::Stale);
        }
    }
    Ok(out)
}

fn position(raw: &str) -> Option<(&str, u32, u32)> {
    let (work, part) = raw.split_once('/')?;
    let (season, episode) = part.split_once('/')?;
    let n = |v: &str| {
        v.parse::<u32>()
            .ok()
            .filter(|n| (1..=999_999).contains(n) && v == n.to_string())
    };
    Some((slug(work)?, n(season)?, n(episode)?))
}

fn stream_url(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if raw.is_empty()
        || raw.starts_with("//")
        || raw.contains(['?', '#', '%', '@', '\\'])
        || raw.chars().any(|c| c.is_control() || c.is_whitespace())
        || excluded(raw)
        || raw.split('/').any(|v| matches!(v, ".." | "."))
    {
        return None;
    }
    if raw.starts_with("https://") {
        return Some(raw.to_owned());
    }
    if raw.contains(':') {
        return None;
    }
    Some(format!("{PAGE}/{}", raw.trim_start_matches('/')))
}

fn offers(data: &Value, row: &Value) -> Result<Vec<omnira_source_sdk::content::Track>> {
    let end = expiry(data)
        .ok_or(Failure::InvalidResponse)?
        .into_iter()
        .chain(expiry(row).ok_or(Failure::InvalidResponse)?)
        .min();
    let mut seen = BTreeSet::new();
    let mut files = Vec::new();
    let mut players = Players::default();
    for height in [1080, 720, 480, 360] {
        let key = format!("episode_link_{height}");
        let Some(url) = row.get(&key).and_then(Value::as_str).and_then(stream_url) else {
            continue;
        };
        if !seen.insert(url.clone()) {
            continue;
        }
        if !public_player_origin(&url)
            && let Some(mut track) = media::video(
                &url,
                None,
                Registration::NAME,
                Some(height),
                None,
                None,
                &key,
            )
        {
            track.expires_at = end;
            files.push(track);
        } else {
            players.push(&url, &format!("{height}p"), Edition::anime(), end);
        }
    }
    files.extend(players.into_tracks());
    Ok(files)
}

struct Registration;

impl Web for Registration {
    const ID: &'static str = "org.omnira.tr.sonanime";
    const KEY: &'static str = "sonanime";
    const BASE: &'static str = "https://api.sonanime.com";
    const LANG: &'static str = "tr";
    const NAME: &'static str = "SonAnime";
    const INFO: &'static str =
        "Anime dizileri ve filmler için sezonlar, bölümler ve görüntü kalitesi.";
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const LISTS: &'static [(&'static str, &'static str)] =
        &[("series", "Anime Dizileri"), ("movie", "Anime Filmleri")];

    fn kind(path: &str) -> Result<&'static str> {
        path.strip_prefix(PATH)
            .and_then(slug)
            .map(|_| "anime")
            .ok_or(Failure::Permission)
    }

    fn list(section: &str, n: u32) -> Result<BookPage> {
        if !matches!(section, "movie" | "series") {
            return Err(Failure::Unsupported);
        }
        if n != 1 {
            return Ok(web::empty());
        }
        listing(&format!(
            "{}/api/anime/home/random?type={section}&limit=12",
            Self::BASE
        ))
    }

    fn search(query: &str, n: u32) -> Result<BookPage> {
        if n != 1 {
            return Ok(web::empty());
        }
        listing(&web::query(
            &format!("{}/api/anime/search", Self::BASE),
            "q",
            query,
        )?)
    }

    fn details(path: &str, raw: &str) -> Result<BookDetails> {
        let data = parse(raw)?;
        let work = matching(path, &data)?;
        let title = data["anime_name"].as_str().and_then(name).unwrap_or(work);
        let item = web::item::<Self>(path, title, data["anime_photo"].as_str())
            .ok_or(Failure::Unavailable)?;
        Ok(BookDetails {
            key: item.key,
            title: item.title,
            cover_url: item.cover_url,
            author: None,
            description: None,
            genres: vec![],
            status: None,
        })
    }

    fn episodes(path: &str, raw: &str) -> Result<Vec<Episode>> {
        let data = parse(raw)?;
        let work = matching(path, &data)?;
        Ok(parts(&data, work)?
            .into_keys()
            .map(|(s, n)| Episode {
                target: format!("{work}/{s}/{n}"),
                title: format!("Bölüm {n}"),
                season: Some((s, format!("{s}. Sezon"))),
                number: Some(n),
            })
            .collect())
    }

    fn playable(target: &str) -> bool {
        position(target).is_some()
    }

    fn selection(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        if edition.work_kind != "anime" {
            return Err(Failure::Permission);
        }
        let (work, season, n) = position(target).ok_or(Failure::Permission)?;
        let path = format!("{PATH}{work}");
        let data = parse(&web::fetch::<Self>(&format!("{}/{path}", Self::BASE))?)?;
        matching(&path, &data)?;
        let rows = parts(&data, work)?;
        let row = rows.get(&(season, n)).ok_or(Failure::Stale)?;
        routing::selected(req, edition, Self::NAME, offers(&data, row)?)
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 5>);

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn published_numbers_only() {
        let data = json!({"episodes":[{"episode_number":2},{"anime_season":"2","episode_number":"2"},
            {"anime_season":3},{"anime_season":2,"episode_number":1,"locked":true}]});
        let episodes = parts(&data, "river").expect("published episodes from both seasons");
        assert_eq!(episodes.into_keys().collect::<Vec<_>>(), [(1, 2), (2, 2)]);
        assert_eq!(position("river/2/2"), Some(("river", 2, 2)));
        assert!(position("river/02/2").is_none());
        assert!(position("river/3/2/3").is_none());
    }

    #[test]
    fn relative_movie_urls_use_the_web_operator_only() {
        assert_eq!(
            stream_url("/video/full.mp4").as_deref(),
            Some("https://sonanime.com/video/full.mp4")
        );
        for path in [
            "//untrusted.invalid/file.mp4",
            "http://untrusted.invalid/film.mp4",
            "file.mp4?code=x",
            "../a.mp4",
        ] {
            assert!(stream_url(path).is_none());
        }
    }
}

#[cfg(test)]
mod link_tests {
    use super::*;
    #[test]
    fn series_routes_and_quality_paths_are_not_interchangeable() {
        assert_eq!(link("/anime/nehir/"), Some("nehir"));
        assert_eq!(link("/anime/nehir/bolum-2"), None);
        assert_eq!(
            stream_url("  /film.mp4  ").as_deref(),
            Some("https://sonanime.com/film.mp4")
        );
        assert!(stream_url(" //outside.example.test/other.mp4 ").is_none());
    }
}
