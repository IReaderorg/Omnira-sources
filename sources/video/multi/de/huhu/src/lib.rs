// SPDX-License-Identifier: GPL-3.0-or-later
//! German HuhuTo VOD. Catalog and playback origins are intentionally separate.
use europe_video::{Fail, Result, decode, get, https, identifier, language, text};
use omnira_cloud_video::renditions;
use omnira_regional_video::{Guest, Site, media, routing};
use omnira_source_sdk::{
    content::{MetadataValue, Page, Request, Track},
    protocol::{BookDetails, BookItem, BookPage},
    simple::encode_query_component,
    templates::media::{Edition, season},
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

const API: &str = "https://mhub.mx";
const PLAYER: &str = "https://huhu.to";

struct Huhu;
type HuhuGuest = Guest<Huhu, 5>;
omnira_source_sdk::export_extended_source!(HuhuGuest);

fn decimal(v: &str) -> bool {
    (1..=14).contains(&v.len()) && !v.starts_with('0') && v.bytes().all(|b| b.is_ascii_digit())
}

fn path(raw: &str) -> Result<(&str, &str)> {
    raw.split_once('/')
        .filter(|(kind, id)| matches!(*kind, "series" | "movie") && decimal(id))
        .ok_or(Fail::Permission)
}

fn visible(row: &Value) -> bool {
    renditions::direct(row)
        && [
            "adult",
            "premium",
            "locked",
            "isAdult",
            "protected",
            "requiresLogin",
            "requiresAuth",
            "paid",
            "geoBlocked",
            "expired",
            "isDrm",
            "cookie",
            "requestHeaders",
            "isEncrypted",
            "proxyHeaders",
            "authorization",
            "referrer",
            "requiresSubscription",
        ]
        .iter()
        .all(|f| row[*f].is_null() || row[*f] == false)
}

fn poster(v: &Value) -> Option<String> {
    let url = https(v["images"]["poster"].as_str()?)?;
    url.strip_prefix("https://image.tmdb.org/t/p/")?;
    (!url.contains('?')).then(|| url.into())
}

fn title(v: &Value) -> Option<&str> {
    text(v["name"].as_str()?, 256).filter(|s| !s.contains("://"))
}

fn id(v: &Value) -> Option<&str> {
    let raw = v["id"].as_str()?;
    Some(raw.strip_prefix("tmdb:").unwrap_or(raw)).filter(|s| decimal(s))
}

fn right_kind(v: &Value, kind: &str) -> bool {
    matches!(
        (kind, v["type"].as_str()),
        ("series", Some("series")) | ("movie", Some("movie" | "video"))
    )
}

fn catalog(kind: &str, mode: &str) -> Result<Vec<BookItem>> {
    let suffix = match kind {
        "movie" => "video/movie",
        "series" => "series/series",
        _ => return Err(Fail::Unsupported),
    };
    let json: Value = decode(&get(&format!(
        "{API}/tmdb/catalog/{suffix}.json?{mode}&language=de"
    ))?)?;
    if !visible(&json) {
        return Err(Fail::Unavailable);
    }
    let items = json["items"]
        .as_array()
        .filter(|items| items.len() <= 256)
        .ok_or(Fail::InvalidResponse)?;
    let mut seen = BTreeSet::new();
    Ok(items
        .iter()
        .filter_map(|row| {
            let id = id(row)?;
            let name = title(row)?;
            if !right_kind(row, kind) || !visible(row) || !seen.insert(id) {
                return None;
            }
            Some(BookItem {
                key: format!("{API}/{kind}/{id}"),
                title: name.into(),
                cover_url: poster(row),
                author: None,
            })
        })
        .collect())
}

fn details(value: &str) -> Result<Value> {
    let (kind, key) = path(value)?;
    let kind_path = if kind == "movie" { "video" } else { "series" };
    let row: Value = decode(&get(&format!(
        "{API}/tmdb/item/{kind_path}/tmdb:{key}.json?ids=imdb:{key}&language=de"
    ))?)?;
    if !right_kind(&row, kind) || id(&row) != Some(key) {
        return Err(Fail::Stale);
    }
    if !visible(&row) || title(&row).is_none() {
        return Err(Fail::Unavailable);
    }
    Ok(row)
}

fn season_id(raw: &str) -> bool {
    raw.starts_with("season_")
        && raw.len() <= 88
        && !raw.contains('.')
        && raw.split(':').all(identifier)
}

// The episode ID, not its ordinal, is the operator's complete VOD address.
// Its components must round-trip independently of any query or URL.
fn episode_ref(raw: &str) -> Option<String> {
    (raw.len() <= 100 && !raw.contains('.') && raw.split(':').all(identifier))
        .then(|| raw.replace(':', "."))
}

fn selected(handle: &str) -> Result<(Edition<'static>, String)> {
    let (kind, id) = handle
        .strip_prefix("builtin.huhu.")
        .and_then(|s| s.split_once('.'))
        .ok_or(Fail::Permission)?;
    match kind {
        "m" if decimal(id) => Ok((Edition::movie(), format!("tmdb:{id}"))),
        "s" => {
            let raw = id.replace('.', ":");
            if episode_ref(&raw).as_deref() != Some(id) {
                return Err(Fail::Permission);
            }
            Ok((Edition::series(), raw))
        }
        _ => Err(Fail::Permission),
    }
}

fn choice(
    edition: Edition<'_>,
    key: &str,
    label: &str,
    reference: &str,
) -> Result<omnira_source_sdk::content::Part> {
    let handle = format!("builtin.huhu.{reference}");
    let track = Track::playback_server("server-huhu", "video", Huhu::NAME, &handle)?;
    Ok(edition.part(key, label, vec![edition.segment("video", vec![track])]))
}

fn num(value: &Value) -> Option<u32> {
    u32::try_from(value.as_u64()?).ok().filter(|n| *n <= 99_999)
}

fn episodes(info: &Value, req: &Request) -> Result<Page> {
    let (kind, id) = path(&req.work_key)?;
    let film = kind == "movie";
    let edition = if film {
        Edition::movie()
    } else {
        Edition::series()
    };
    let mut work = edition.work(&req.work_key, Huhu::NAME, vec![]);
    work.metadata.insert(
        "omnira.playback.provider.huhu".into(),
        MetadataValue {
            version: 1,
            values: BTreeMap::from([("origin".into(), PLAYER.into())]),
        },
    );
    if film {
        if req.cursor.is_some() {
            return Err(Fail::Stale);
        }
        work.parts.push(choice(
            edition,
            "film",
            title(info).ok_or(Fail::Unavailable)?,
            &format!("m.{id}"),
        )?);
        return Ok(work.into());
    }

    // Page by the returned season, without making a request per season at once.
    let mut seasons = vec![];
    let mut seen = BTreeSet::new();
    for item in info["catalogs"].as_array().ok_or(Fail::Unavailable)?.iter() {
        let Some(raw) = item["id"].as_str().filter(|s| season_id(s)) else {
            continue;
        };
        if !visible(item) || item["count"] == 0 {
            continue;
        }
        if !seen.insert(raw) || seasons.len() == 128 {
            return Err(Fail::InvalidResponse);
        }
        seasons.push((raw, num(&item["season"])));
    }
    let pos = match req.cursor.as_deref() {
        None => 0,
        Some(key) => seasons
            .iter()
            .position(|s| s.0.replace(':', ".") == key)
            .ok_or(Fail::Stale)?,
    };
    let &(catalog, expected) = seasons.get(pos).ok_or(Fail::Unavailable)?;
    let body: Value = decode(&get(&format!("{API}/tmdb/catalog/video/{catalog}.json"))?)?;
    if !visible(&body) {
        return Err(Fail::Unavailable);
    }
    let rows = body["items"]
        .as_array()
        .filter(|v| v.len() <= 256)
        .ok_or(Fail::InvalidResponse)?;
    let mut ids = BTreeSet::new();
    let mut numbers = BTreeSet::new();
    let mut current = expected;
    for row in rows.iter().filter(|r| visible(r)) {
        let Some(raw_id) = row["id"].as_str() else {
            continue;
        };
        let Some(ref_id) = episode_ref(raw_id) else {
            continue;
        };
        let (Some(s), Some(n)) = (num(&row["season"]), num(&row["episode"])) else {
            continue;
        };
        // Retain opaque provider IDs as supplied. Where a TMDB coordinate
        // is explicit, never attach another work or part to this season.
        if raw_id.starts_with("tmdb:") && raw_id != format!("tmdb:{id}:{s}:{n}") {
            return Err(Fail::Stale);
        }
        if current.is_some_and(|v| v != s) || !ids.insert(ref_id.clone()) || !numbers.insert(n) {
            return Err(Fail::Stale);
        }
        current = Some(s);
        let label = title(row).map_or_else(|| format!("Folge {n}"), str::to_owned);
        let mut part = choice(
            edition,
            &format!("episode-{ref_id}"),
            &label,
            &format!("s.{ref_id}"),
        )?;
        part.collection_key = Some(format!("season-{s}"));
        part.number = Some(n.to_string());
        work.parts.push(part);
    }
    if work.parts.is_empty() {
        return Err(Fail::Unavailable);
    }
    let s = current.ok_or(Fail::Unavailable)?;
    work.collections
        .push(season(&format!("season-{s}"), &s.to_string(), Some(s)));
    let next_cursor = seasons.get(pos + 1).map(|(k, _)| k.replace(':', "."));
    Ok(Page { work, next_cursor })
}

// Never treat a multi-language label as a promise that each audio track
// exists. Let the media player obtain individual tracks from the playlist.
fn matches_episode(row: &Value, expected: &str) -> bool {
    let fields = expected.split(':').collect::<Vec<_>>();
    let [_, _, season, episode] = fields.as_slice() else {
        return true;
    };
    [
        ("season", season),
        ("episode", episode),
        ("season_number", season),
        ("episode_number", episode),
    ]
    .into_iter()
    .all(|(k, n)| {
        row.get(k).is_none_or(|v| {
            v.as_str() == Some(*n) || v.as_u64().is_some_and(|x| x.to_string() == *n)
        })
    })
}

fn language_tag(name: &str) -> Option<&str> {
    match name.trim().to_ascii_lowercase().as_str() {
        "deutsch" | "german" => Some("de"),
        "englisch" | "english" => Some("en"),
        _ => language(name),
    }
}

fn offers(json: &Value, expected: &str) -> Result<Vec<Value>> {
    if !matches_episode(json, expected)
        || !json["id"].is_null() && json["id"].as_str() != Some(expected)
    {
        return Err(Fail::Stale);
    }
    if !visible(json) {
        return Err(Fail::Unavailable);
    }
    let sources = json["sources"]
        .as_array()
        .filter(|a| a.len() <= 128)
        .ok_or(Fail::InvalidResponse)?;
    let mut result = vec![];
    for row in sources
        .iter()
        .filter(|s| visible(s) && matches_episode(s, expected))
    {
        let Some(url) = row["url"].as_str().and_then(https) else {
            continue;
        };
        if renditions::candidate(url).is_none() {
            continue;
        }
        let mut src = row.clone();
        // A decorative server label is optional. Keep a valid file or
        // installed extractor without publishing arbitrary operator text.
        src["server"] = row["name"].as_str().and_then(media::label).into();
        if !row["languages"].is_null() {
            for key in ["lang", "language", "lang_code"] {
                src[key] = Value::Null;
            }
        }
        if let Some([v]) = row["languages"].as_array().map(Vec::as_slice)
            && let Some(tag) = v.as_str().and_then(language_tag)
            && matches!(tag.split(['-', '_']).next().map(str::len), Some(2 | 3))
        {
            src["lang"] = tag.into();
        }
        result.push(src);
    }
    Ok(result)
}

impl Site for Huhu {
    const ID: &'static str = "org.omnira.de.huhu";
    const NAME: &'static str = "Huhu";
    const LANG: &'static str = "de";
    const BASE: &'static str = API;
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const INFO: &'static str =
        "Filme und Serien auf Deutsch mit separat zu bestätigender Wiedergabe.";
    const LISTS: &'static [(&'static str, &'static str)] =
        &[("movie", "Filme"), ("series", "Serien")];

    fn list(section: &str, page: u32) -> Result<BookPage> {
        let books = if page == 1 {
            catalog(section, "sort=trending")?
        } else {
            vec![]
        };
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }

    fn search(query: &str, page: u32) -> Result<BookPage> {
        let mut books = vec![];
        if page == 1 {
            let mode = format!("search={}", encode_query_component(query));
            let mut series = catalog("series", &mode)?.into_iter();
            let mut films = catalog("movie", &mode)?.into_iter();
            for _ in 0..series.len().max(films.len()) {
                books.extend(series.next());
                books.extend(films.next());
            }
            books.truncate(256);
        }
        Ok(BookPage {
            books,
            has_next_page: false,
        })
    }

    fn kind(key: &str) -> Result<&'static str> {
        Ok(if path(key)?.0 == "movie" {
            "movie"
        } else {
            "series"
        })
    }

    fn details(key: &str) -> Result<BookDetails> {
        let info = details(key)?;
        Ok(BookDetails {
            key: format!("{API}/{key}"),
            title: title(&info).ok_or(Fail::Unavailable)?.into(),
            author: None,
            cover_url: poster(&info),
            status: None,
            genres: info["genres"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|v| text(v.as_str()?, 96))
                .map(str::to_owned)
                .take(32)
                .collect(),
            description: info["description"]
                .as_str()
                .and_then(|s| text(s, 16_384))
                .map(str::to_owned),
        })
    }

    fn episodes(req: &Request) -> Result<Page> {
        episodes(&details(&req.work_key)?, req)
    }

    fn links(req: &Request, handle: &str, provider: &str) -> Result<Page> {
        if provider != "huhu" || req.playback_links()? != Some(handle) || req.cursor.is_some() {
            return Err(Fail::Permission);
        }
        let (edition, id) = selected(handle)?;
        let result: Value = decode(&get(&format!("{PLAYER}/vod/source/video/{id}.json"))?)?;
        let mut sources = offers(&result, &id)?;
        let until = german_players::expiry(&result).ok_or(Fail::InvalidResponse)?;
        let allow = routing::ROUTING.supported();
        sources.retain(|source| {
            source["url"]
                .as_str()
                .is_some_and(|s| german_players::supported(s, edition, allow))
        });
        german_players::selected(req, edition, Self::NAME, sources, until)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn references_round_trip_without_admitting_urls() {
        for id in ["tmdb:12:2:3", "video_3", "part-25"] {
            let uri = format!(
                "builtin.huhu.s.{}",
                episode_ref(id).expect("encode a supported episode reference")
            );
            assert_eq!(
                selected(&uri)
                    .expect("recover the original episode identifier")
                    .1,
                id
            );
        }
        for id in ["a.b", "a::b", "https://other.example", "a?x", "b%2Fc", ""] {
            assert!(episode_ref(id).is_none());
        }
        assert!(selected("builtin.huhu.m.1.2").is_err());
        assert!(selected("builtin.other.m.2").is_err());
    }

    #[test]
    fn player_rows_stay_bound_to_the_exact_selected_episode() {
        let raw = json!({"id":"tmdb:12:2:3","sources":[
            {"name":"Eins", "languages":["de"],"url":"https://vidoza.net/embed-Alpha001.html"},
            {"name":"Zwei", "languages":["de","en"], "lang":"de", "url":"https://vidoza.net/embed-Alpha002.html"},
            {"name":"Drei", "requiresLogin":true,"url":"https://vidoza.net/embed-Alpha003.html"}
        ]});
        assert!(matches!(offers(&raw, "tmdb:12:2:4"), Err(Fail::Stale)));
        let available =
            offers(&raw, "tmdb:12:2:3").expect("collect offers for season two episode three");
        assert_eq!(available.len(), 2);
        assert_eq!(available[0]["lang"], "de");
        assert!(available[1]["lang"].is_null());
    }

    #[test]
    fn locked_streams_are_omitted_and_audio_is_never_guessed() {
        let raw = json!({"sources":[
            {"name":"Eins","languages":["de"],"url":"https://media.example.org/movie.mp4"},
            {"name":"Zwei","languages":["de","en"],"url":"https://media.example.org/movie.m3u8"},
            {"name":"Drei","premium":true,"url":"https://media.example.org/locked.mp4"}
        ]});
        let rows =
            offers(&raw, "tmdb:123").expect("filter restricted offers for the selected film");
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["lang"], "de");
        assert!(rows[1]["lang"].is_null());
    }
}
