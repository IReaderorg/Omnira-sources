// SPDX-License-Identifier: GPL-3.0-or-later
use bigbull_public::Players;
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
use std::collections::BTreeMap;

use bigbull_public::api::{expiry, name, parse, public, slug};

fn card(row: &Value, expected: Option<&str>) -> Option<omnira_source_sdk::protocol::BookItem> {
    if !public(row) {
        return None;
    }
    let id = expected.or_else(|| slug(row["slug"].as_str()?.trim()))?;
    let title = ["baslik", "ingilizce"]
        .into_iter()
        .find_map(|k| name(row[k].as_str()?))?;
    let picture = ["cover_image", "banner_image", "resim"]
        .into_iter()
        .find_map(|key| {
            row[key]
                .as_str()
                .filter(|s| s.starts_with('/') || s.starts_with(Registration::BASE))
        });
    web::item::<Registration>(&format!("api/anime/{id}"), title, picture)
}

fn cards(raw: &str, paged: bool) -> Result<BookPage> {
    let data = parse(raw)?;
    let entries = data
        .as_array()
        .or_else(|| data["items"].as_array())
        .filter(|a| a.len() <= 512)
        .ok_or(Failure::InvalidResponse)?;
    let mut seen = std::collections::BTreeSet::new();
    let books: Vec<_> = entries
        .iter()
        .filter_map(|s| card(s, None))
        .filter(|item| seen.insert(item.key.clone()))
        .take(256)
        .collect();
    Ok(BookPage {
        has_next_page: paged && !books.is_empty(),
        books,
    })
}

fn load(path: &str, raw: &str) -> Result<Value> {
    let id = path
        .strip_prefix("api/anime/")
        .and_then(slug)
        .ok_or(Failure::Permission)?;
    let root = parse(raw)?;
    if !root["slug"].is_null() && root["slug"].as_str().map(str::trim) != Some(id) {
        return Err(Failure::Stale);
    }
    if card(&root, Some(id)).is_none() {
        return Err(Failure::Unavailable);
    }
    Ok(root)
}

fn number(row: &Value) -> Option<u32> {
    let value = &row["index"];
    value
        .as_str()
        .and_then(|s| s.parse().ok())
        .or_else(|| u32::try_from(value.as_u64()?).ok())
        .filter(|n| (1..=999999).contains(n))
}

fn bound(target: &str) -> Option<(&str, &str)> {
    let (a, b) = target.split_once('/')?;
    Some((slug(a)?, slug(b)?))
}

fn episode_list(authority: &Value, show: &str) -> Result<Vec<Episode>> {
    let entries = authority["bolumler"]
        .as_array()
        .filter(|v| v.len() <= 512)
        .ok_or(Failure::Unavailable)?;
    let mut seen = BTreeMap::new();
    let mut out = Vec::new();
    for row in entries.iter().filter(|item| public(item)) {
        let Some(part) = row["slug"].as_str().map(str::trim).and_then(slug) else {
            continue;
        };
        let index = number(row);
        let Some(title) = row["ad"]
            .as_str()
            .and_then(name)
            .map(str::to_owned)
            .or_else(|| index.map(|n| format!("Bölüm {n}")))
        else {
            continue;
        };
        if let Some(prior) = seen.insert(part, (index, title.clone())) {
            if prior.0 != index || prior.1 != title {
                return Err(Failure::Stale);
            }
            continue;
        }
        out.push(Episode {
            target: format!("{show}/{part}"),
            title,
            number: index,
            season: None,
        });
    }
    // Keep ties and unnumbered extras in publication order.
    out.sort_by_key(|episode| episode.number.unwrap_or(u32::MAX));
    Ok(out)
}

fn streams(
    raw: &Value,
    part: &str,
    index: Option<u32>,
) -> Result<Vec<omnira_source_sdk::content::Track>> {
    if !public(raw) {
        return Err(Failure::Unavailable);
    }
    if !raw["slug"].is_null() && raw["slug"].as_str().map(str::trim) != Some(part)
        || index.is_some() && !raw["index"].is_null() && number(raw) != index
    {
        return Err(Failure::Stale);
    }
    let limit = expiry(raw).ok_or(Failure::InvalidResponse)?;
    let mut files: Vec<omnira_source_sdk::content::Track> = Vec::new();
    let mut players = Players::default();
    let cdn = &raw["cdn_video"];
    let links = raw["links"].as_array().into_iter().flatten().take(12);
    for (row, field) in std::iter::once((cdn, "video_url")).chain(links.map(|s| (s, "url"))) {
        if !public(row) {
            continue;
        }
        let Some(until) = expiry(row) else { continue };
        let end = limit.into_iter().chain(until).min();
        let Some(url) = row[field].as_str().map(str::trim).filter(|u| {
            u.starts_with("https://") && !u.contains(['?', '#', '@', '%', '\\']) && !excluded(u)
        }) else {
            continue;
        };
        let provider = row["player"]
            .as_str()
            .and_then(media::label)
            .unwrap_or(Registration::NAME);
        if !public_player_origin(url)
            && let Some(mut track) = media::video(
                url,
                None,
                provider,
                media::quality(provider),
                None,
                None,
                field,
            )
        {
            if !files
                .iter()
                .any(|item| item.key == track.key || item.url == track.url)
            {
                track.expires_at = end;
                files.push(track);
            }
        } else if field == "url" {
            players.push(url, provider, Edition::anime(), end);
        }
    }
    files.extend(players.into_tracks());
    Ok(files)
}

struct Registration;

impl Web for Registration {
    const ID: &'static str = "org.omnira.tr.aniarsiv";
    const KEY: &'static str = "aniarsiv";
    const BASE: &'static str = "https://aniarsiv.com";
    const LANG: &'static str = "tr";
    const NAME: &'static str = "AniArsiv";
    const INFO: &'static str =
        "Anime kataloğu, bölüm listeleri ve yayımlanan oynatıcı seçenekleri.";
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const LISTS: &'static [(&'static str, &'static str)] =
        &[("trending", "Trend"), ("all", "Tüm Animeler")];

    fn kind(path: &str) -> Result<&'static str> {
        path.strip_prefix("api/anime/")
            .and_then(slug)
            .map(|_| "anime")
            .ok_or(Failure::Permission)
    }

    fn list(section: &str, n: u32) -> Result<BookPage> {
        let url = match section {
            "trending" if n == 1 => format!("{}/api/trending", Self::BASE),
            "trending" => return Ok(web::empty()),
            "all" => format!("{}/api/animes?page={n}", Self::BASE),
            _ => return Err(Failure::Unsupported),
        };
        cards(&web::fetch::<Self>(&url)?, section == "all")
    }

    fn search(query: &str, n: u32) -> Result<BookPage> {
        if n > 1 {
            return Ok(web::empty());
        }
        let url = web::query(&format!("{}/api/animes", Self::BASE), "q", query)?;
        cards(&web::fetch::<Self>(&url)?, false)
    }

    fn details(path: &str, raw: &str) -> Result<BookDetails> {
        let row = load(path, raw)?;
        let item = card(&row, path.strip_prefix("api/anime/")).ok_or(Failure::Unavailable)?;
        Ok(BookDetails {
            key: item.key,
            title: item.title,
            cover_url: item.cover_url,
            author: None,
            description: row["ozet"]
                .as_str()
                .filter(|s| s.len() <= 8192)
                .map(str::to_owned),
            genres: row["turler"]
                .as_str()
                .unwrap_or("")
                .split(',')
                .filter_map(name)
                .filter(|s| s.len() <= 96)
                .take(32)
                .map(str::to_owned)
                .collect(),
            status: None,
        })
    }

    fn episodes(path: &str, raw: &str) -> Result<Vec<Episode>> {
        let row = load(path, raw)?;
        episode_list(
            &row,
            path.strip_prefix("api/anime/").ok_or(Failure::Permission)?,
        )
    }

    fn playable(target: &str) -> bool {
        bound(target).is_some()
    }

    fn selection(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        if edition.work_kind != "anime" {
            return Err(Failure::Permission);
        }
        let (work, part) = bound(target).ok_or(Failure::Permission)?;
        let path = format!("api/anime/{work}");
        let info = web::fetch::<Self>(&format!("{}/{path}", Self::BASE))?;
        let current = Self::episodes(&path, &info)?
            .into_iter()
            .find(|e| e.target == target)
            .ok_or(Failure::Stale)?;
        let raw = web::fetch::<Self>(&format!("{}/api/bolum/{part}", Self::BASE))?;
        let episode = parse(&raw)?;
        if !episode["anime_slug"].is_null()
            && episode["anime_slug"].as_str().map(str::trim) != Some(work)
        {
            return Err(Failure::Stale);
        }
        routing::selected(
            req,
            edition,
            Self::NAME,
            streams(&episode, part, current.number)?,
        )
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 5>);

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn no_hidden_episodes_or_ordinal_guess() {
        let body = json!({"bolumler":[{"slug":"pilot","index":"1"},
            {"slug":"second","is_short":true,"index":2},{"slug":"pilot","index":3}]});
        assert!(matches!(episode_list(&body, "river"), Err(Failure::Stale)));
        assert!(bound("river/next/other").is_none());
        assert!(bound("river/other?auth").is_none());
        let episodes=episode_list(&json!({"bolumler":[{"slug":"last","ad":"Ek"},{"slug":"two","index":2},{"slug":" one ","index":1}]}),"river").expect("ordered public episodes");
        assert_eq!(episodes[0].target, "river/one");
        assert_eq!(episodes[2].title, "Ek");
    }

    #[test]
    fn player_is_scoped_by_kind_and_id_and_inherits_deadline() {
        let data = json!({"slug":"pilot","expires_at":301, "cdn_video":{
            "video_url":"https://video.invalid/direct.mp4","is_short":true},
            "links":[{"url":"https://csst.online/embed/River88","expiresAt":305},
                {"url":"https://sendvid.com/embed/River88"}]});
        assert!(matches!(streams(&data, "other", None), Err(Failure::Stale)));
        let tracks = streams(&data, "pilot", None).expect("matching anime player for the pilot");
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].expires_at, Some(301));
        assert!(tracks[0].url.is_none());
    }
}
