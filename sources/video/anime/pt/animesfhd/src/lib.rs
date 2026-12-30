// SPDX-License-Identifier: GPL-3.0-or-later
//! One work per catalog ID. Additional audio must be explicitly linked
//! by the publisher to this season and part.
mod episodes;
mod player;

use europe_video::{Fail, Result, decode, get, https, text};
use omnira_cloud_video::renditions;
use omnira_regional_video::{Guest, Site};
use omnira_source_sdk::{
    content::{Page, Request},
    protocol::{BookDetails, BookItem, BookPage},
    simple::encode_query_component,
};
use serde_json::Value;
use std::collections::BTreeSet;

const BASE: &str = "https://animesfhd.net";
struct Fhd;
type AnimesFhd = Guest<Fhd, 5>;
omnira_source_sdk::export_extended_source!(AnimesFhd);

fn number(raw: &str) -> Option<u64> {
    raw.parse::<u64>()
        .ok()
        .filter(|v| *v > 0 && v.to_string() == raw)
}

fn id(path: &str) -> Result<u64> {
    path.strip_prefix("serie/")
        .and_then(number)
        .ok_or(Fail::Permission)
}

fn clear(row: &Value) -> bool {
    renditions::direct(row)
        && [
            "adult",
            "is_adult",
            "premium",
            "protected",
            "requires_login",
            "requires_auth",
            "paid",
            "is_drm",
            "blocked",
            "locked",
            "referrer",
            "is_encrypted",
            "token",
        ]
        .iter()
        .all(|k| row[*k].is_null() || row[*k] == false)
        && !row["genre"].as_str().is_some_and(|genres| {
            genres
                .split(',')
                .any(|g| g.trim().eq_ignore_ascii_case("hentai"))
        })
}

fn image(series: &Value) -> Option<String> {
    let value = series["cover_image"].as_str()?;
    let path = value
        .strip_prefix(BASE)
        .and_then(|v| v.strip_prefix('/'))
        .or_else(|| value.strip_prefix('/'))
        .unwrap_or(value);
    if path.starts_with('/') || path.contains(['?', ':', '%']) || path.contains("..") {
        return None;
    }
    let url = format!("{BASE}/{path}");
    https(&url).map(str::to_owned)
}

fn card(row: &Value) -> Option<BookItem> {
    let id = row["id"].as_u64().filter(|n| *n != 0)?;
    let name = text(row["title"].as_str()?, 256)?;
    if !clear(row) || name.contains("://") {
        return None;
    }
    let title = if row["category"] == "dublado" && !name.to_lowercase().contains("dublad") {
        format!("{name} (Dublado)")
    } else {
        name.to_owned()
    };
    Some(BookItem {
        key: format!("{BASE}/serie/{id}"),
        title,
        author: None,
        cover_url: image(row),
    })
}

fn listing(n: u32, limit: usize, suffix: &str) -> Result<BookPage> {
    let body: Value = decode(&get(&format!(
        "{BASE}/api/series?pagination=1&page={n}&per_page={limit}&{suffix}"
    ))?)?;
    let rows = body["series"]
        .as_array()
        .filter(|v| v.len() <= limit)
        .ok_or(Fail::InvalidResponse)?;
    let mut seen = BTreeSet::new();
    let books = rows
        .iter()
        .filter_map(card)
        .filter(|v| seen.insert(v.key.clone()))
        .collect();
    Ok(BookPage {
        books,
        has_next_page: !rows.is_empty() && body["has_more"] == true,
    })
}

fn fetch(series: u64, page: u32) -> Result<Value> {
    let body: Value = decode(&get(&format!(
        "{BASE}/api/series/{series}?page={page}&per_page=200"
    ))?)?;
    if body["series"]["id"].as_u64() != Some(series) {
        return Err(Fail::Stale);
    }
    if !clear(&body) || !clear(&body["series"]) {
        return Err(Fail::Unavailable);
    }
    Ok(body)
}

impl Site for Fhd {
    const ID: &'static str = "org.omnira.pt.animesfhd";
    const NAME: &'static str = "AnimesFHD";
    const LANG: &'static str = "pt";
    const BASE: &'static str = BASE;
    const INFO: &'static str =
        "Animes e filmes. Episódios com opções dubladas e legendadas em português do Brasil.";
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("latest", "Lançamentos"),
        ("popular", "Populares"),
        ("dubbed", "Dublados"),
        ("film", "Filmes"),
    ];

    fn list(section: &str, page: u32) -> Result<BookPage> {
        let filter = match section {
            "latest" => "sort=new_episodes&format=series",
            "popular" => "sort=popular&format=series",
            "dubbed" => "sort=popular&cat=dublado&format=series",
            "film" => "sort=popular&cat=filme",
            _ => return Err(Fail::Unsupported),
        };
        listing(page, 50, filter)
    }

    fn search(query: &str, n: u32) -> Result<BookPage> {
        let value = encode_query_component(query).replace("%20", "+");
        listing(n, 40, &format!("q={value}"))
    }

    fn kind(key: &str) -> Result<&'static str> {
        id(key)?;
        Ok("anime")
    }

    fn details(key: &str) -> Result<BookDetails> {
        let json = fetch(id(key)?, 1)?;
        let series = &json["series"];
        let mut item = card(series).ok_or(Fail::Unavailable)?;
        if let Some(heading) = json["seo"]["heading"]
            .as_str()
            .and_then(|s| text(s, 256))
            .filter(|s| !s.contains("://"))
        {
            item.title = heading.to_owned();
        }
        Ok(BookDetails {
            key: item.key,
            title: item.title,
            author: None,
            cover_url: item.cover_url,
            description: series["description"]
                .as_str()
                .and_then(|s| text(s, 16_384))
                .map(str::to_owned),
            genres: series["genre"]
                .as_str()
                .unwrap_or_default()
                .split(',')
                .filter_map(|g| text(g, 96))
                .map(str::to_owned)
                .take(32)
                .collect(),
            status: None,
        })
    }

    fn episodes(req: &Request) -> Result<Page> {
        episodes::index(req)
    }

    fn links(req: &Request, handle: &str, provider: &str) -> Result<Page> {
        if provider != "animesfhd" {
            return Err(Fail::Permission);
        }
        player::links(req, handle)
    }
}
