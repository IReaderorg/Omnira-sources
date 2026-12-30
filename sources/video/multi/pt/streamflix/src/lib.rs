// SPDX-License-Identifier: GPL-3.0-or-later
//! Anonymous Portuguese catalog. Only the selected, freshly rechecked
//! film or episode can cause a stream_url request.
mod index;
use europe_video::{
    Fail, Programme, Result, Service, Video, decode, format_from_url, get, https, text, video,
};
use omnira_cloud_video::renditions;
use omnira_source_sdk::{
    protocol::{BookDetails, BookPage},
    templates::{media::Edition, playback::Links},
};
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = "https://streamflix.live";
const API: &str = "https://streamflix.live/api_proxy.php?action=";
struct StreamFlix;
type Guest = Video<StreamFlix>;
omnira_source_sdk::export_extended_source!(Guest);

fn positive(s: &str) -> Option<u32> {
    s.parse::<u32>()
        .ok()
        .filter(|n| *n > 0 && n.to_string() == s)
}

fn number(v: &Value) -> Option<u32> {
    v.as_str()
        .and_then(positive)
        .or_else(|| u32::try_from(v.as_u64()?).ok().filter(|n| *n > 0))
}

// Season and episode ordinals can be padded in display data.
// Persistent service identifiers remain strictly canonical.
fn ordinal(value: &Value) -> Option<u32> {
    if let Some(s) = value.as_str() {
        if !(1..=6).contains(&s.len()) || !s.bytes().all(|v| v.is_ascii_digit()) {
            return None;
        }
        return s.parse().ok().filter(|&n| n > 0);
    }
    number(value)
}

fn restricted(value: &str) -> bool {
    let name = value.to_lowercase();
    [
        "xxx", "adult", "porn", "sexo", "erótico", "erótica", "erotico", "erotica", "hardcore",
        "18+", "+18", "18 anos", "🔞", "hentai",
    ]
    .iter()
    .any(|word| name.contains(word))
}

fn safe(row: &Value) -> bool {
    renditions::direct(row)
        && [
            "adult",
            "is_adult",
            "locked",
            "premium",
            "is_premium",
            "protected",
            "requires_login",
            "requires_auth",
            "expired",
            "blocked",
            "token",
            "username",
            "password",
            "encrypted",
            "drm",
            "referrer",
        ]
        .iter()
        .all(|field| match &row[*field] {
            Value::Null | Value::Bool(false) => true,
            v => v == 0 || v == "0",
        })
        && ["name", "title", "genre", "category_name"]
            .iter()
            .all(|s| !row[*s].as_str().is_some_and(restricted))
}

fn cover(v: &Value) -> Option<String> {
    let raw = v.as_str()?;
    let url = if raw.starts_with('/') && !raw.starts_with("//") {
        format!("{ROOT}{raw}")
    } else {
        raw.into()
    };
    if url.contains('?')
        || !(url.starts_with("https://image.tmdb.org/t/p/")
            || url.starts_with("https://streamflix.live/"))
    {
        return None;
    }
    https(&url).map(str::to_owned)
}

fn parse(path: &str) -> Result<(bool, u32)> {
    let (k, id) = path.split_once('/').ok_or(Fail::Permission)?;
    if !matches!(k, "series" | "movie") {
        return Err(Fail::Permission);
    }
    Ok((k == "series", positive(id).ok_or(Fail::Permission)?))
}

fn info(series: bool, id: u32) -> Result<Value> {
    let action = if series {
        "get_series_info&series_id"
    } else {
        "get_vod_info&vod_id"
    };
    let data: Value = decode(&get(&format!("{API}{action}={id}"))?)?;
    let info = &data["info"];
    if !safe(&data)
        || !safe(info)
        || !safe(&data["movie_data"])
        || info["name"].as_str().and_then(|s| text(s, 300)).is_none()
    {
        return Err(Fail::Unavailable);
    }
    let bound = if series {
        &info["series_id"]
    } else {
        &data["movie_data"]["stream_id"]
    };
    if !bound.is_null() && number(bound) != Some(id) {
        return Err(Fail::Stale);
    }
    Ok(data)
}

fn episodes(data: &Value, series: u32) -> Result<Vec<Programme>> {
    let groups = data["episodes"]
        .as_object()
        .filter(|g| g.len() <= 128)
        .ok_or(Fail::Unavailable)?;
    let mut all = vec![];
    let mut seen = BTreeSet::new();
    let mut coordinates = BTreeSet::new();
    for (s, entries) in groups {
        let Some(season) = positive(s) else { continue };
        for ep in entries
            .as_array()
            .filter(|r| r.len() <= 1024)
            .ok_or(Fail::InvalidResponse)?
        {
            if !safe(ep) || !safe(&ep["info"]) {
                continue;
            }
            let (Some(id), Some(n)) = (number(&ep["id"]), ordinal(&ep["episode_num"])) else {
                continue;
            };
            if !seen.insert(id)
                || !coordinates.insert((season, n))
                || (!ep["season"].is_null() && ordinal(&ep["season"]) != Some(season))
                || (!ep["series_id"].is_null() && number(&ep["series_id"]) != Some(series))
            {
                return Err(Fail::Stale);
            }
            if all.len() == 1024 {
                return Err(Fail::InvalidResponse);
            }
            let title = ep["title"]
                .as_str()
                .and_then(|v| text(v, 256))
                .filter(|s| !s.contains("://"))
                .map_or_else(|| format!("Episódio {n}"), str::to_owned);
            all.push(Programme {
                id: format!("{series}-{season}-{n}-{id}"),
                title,
                season: Some(season),
                number: Some(n),
            });
        }
    }
    all.sort_by_key(|ep| (ep.season, ep.number));
    Ok(all)
}

// Never relay credential-bearing IPTV addresses, userinfo, embedded access
// paths or opaque query strings. Accept only a plain HTTPS media file.
fn public_file(value: &Value) -> Result<(&str, &'static str)> {
    if !safe(value) {
        return Err(Fail::Unavailable);
    }
    let url = value["stream_url"]
        .as_str()
        .and_then(https)
        .ok_or(Fail::Unavailable)?;
    let (_, path) = url[8..].split_once('/').ok_or(Fail::Permission)?;
    if path.split('/').count() > 2
        || !path.split('/').all(europe_video::identifier)
        || path.contains(['?', '%'])
        || restricted(path)
    {
        return Err(Fail::Permission);
    }
    let kind = format_from_url(url)
        .filter(|v| matches!(*v, "mp4" | "webm" | "hls"))
        .ok_or(Fail::Unavailable)?;
    Ok((url, kind))
}

impl Service for StreamFlix {
    const VERSION: u32 = 5;
    const ID: &'static str = "org.omnira.pt.streamflix";
    const NAME: &'static str = "StreamFlix";
    const LANGUAGE: &'static str = "pt";
    const DESCRIPTION: &'static str =
        "Filmes e séries por categoria. Apenas reprodução direta sem credenciais.";
    const ORIGINS: &'static [&'static str] = &[ROOT];
    const PROVIDER: &'static str = "streamflix";
    const RESOLVER: &'static str = ROOT;
    const SECTIONS: &'static [(&'static str, &'static str)] =
        &[("movie", "Filmes"), ("series", "Séries")];
    const HOME_FIELDS: &'static [&'static str] = &[
        "name",
        "category_id",
        "category_ids",
        "stream_id",
        "series_id",
        "stream_icon",
        "cover",
        "is_adult",
        "adult",
        "locked",
        "premium",
        "is_premium",
        "protected",
        "blocked",
        "drm",
        "genre",
    ];

    fn browse(section: &str, page: u32) -> Result<BookPage> {
        index::page(&[section], None, page)
    }

    fn search(encoded: &str, page: u32) -> Result<BookPage> {
        let query = omnira_regional_video::web::form_value(encoded).ok_or(Fail::InvalidResponse)?;
        index::page(&["movie", "series"], Some(&query.to_lowercase()), page)
    }

    fn edition(path: &str) -> Result<Edition<'static>> {
        Ok(if parse(path)?.0 {
            Edition::series()
        } else {
            Edition::movie()
        })
    }

    fn details(path: &str) -> Result<BookDetails> {
        let (series, id) = parse(path)?;
        let raw = info(series, id)?;
        let item = &raw["info"];
        Ok(BookDetails {
            key: format!("{ROOT}/{path}"),
            title: item["name"]
                .as_str()
                .and_then(|s| text(s, 300))
                .filter(|s| !s.contains("://"))
                .ok_or(Fail::Unavailable)?
                .to_owned(),
            author: None,
            description: item["plot"]
                .as_str()
                .and_then(|s| text(s, 16_384))
                .map(str::to_owned),
            cover_url: cover(&item[if series { "cover" } else { "cover_big" }]),
            genres: item["genre"]
                .as_str()
                .unwrap_or_default()
                .split(',')
                .filter_map(|v| text(v, 96))
                .take(32)
                .map(str::to_owned)
                .collect(),
            status: None,
        })
    }

    fn programmes(path: &str) -> Result<Vec<Programme>> {
        let (series, id) = parse(path)?;
        let data = info(series, id)?;
        if series {
            episodes(&data, id)
        } else {
            let title = data["info"]["name"]
                .as_str()
                .and_then(|s| text(s, 256))
                .filter(|s| !s.contains("://"))
                .ok_or(Fail::Unavailable)?;
            Ok(vec![Programme::single(&id.to_string(), title)])
        }
    }

    fn selected(raw: &str, series: bool, links: &mut Links) -> Result<()> {
        let (kind, target, selected) = if series {
            let (show, _) = raw.split_once('-').ok_or(Fail::Permission)?;
            let show = positive(show).ok_or(Fail::Permission)?;
            let rows = episodes(&info(true, show)?, show)?;
            let item = rows.iter().find(|p| p.id == raw).ok_or(Fail::Stale)?;
            let (_, id) = raw.rsplit_once('-').ok_or(Fail::Permission)?;
            (
                "series",
                positive(id).ok_or(Fail::Permission)?,
                Some((show, item.season, item.number)),
            )
        } else {
            let id = positive(raw).ok_or(Fail::Permission)?;
            info(false, id)?;
            ("movie", id, None)
        };
        let data: Value = decode(&get(&format!(
            "{API}get_stream_url&type={kind}&id={target}"
        ))?)?;
        if (!data["id"].is_null() && number(&data["id"]) != Some(target))
            || (!data["type"].is_null() && data["type"] != kind)
        {
            return Err(Fail::Stale);
        }
        if let Some((show, season, episode)) = selected
            && ((!data["series_id"].is_null() && number(&data["series_id"]) != Some(show))
                || (!data["season"].is_null() && ordinal(&data["season"]) != season)
                || (!data["episode_num"].is_null() && ordinal(&data["episode_num"]) != episode))
        {
            return Err(Fail::Stale);
        }
        let (url, format) = public_file(&data)?;
        links.add(video("selected", Self::NAME, url, format)?)?;
        Ok(())
    }
}
