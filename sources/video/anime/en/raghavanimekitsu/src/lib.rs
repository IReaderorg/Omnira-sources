// SPDX-License-Identifier: Apache-2.0
//! Independent Kitsu catalog for RaghavAnime. An AniList number is valid
//! only when explicitly included in this work's JSON:API relationships.
use omnira_regional_video::raghav::{self, Catalog, Raghav, Result, Show};
use omnira_source_sdk::{
    capabilities::Failure,
    host::utilities,
    protocol::{BookPage, HostHttpRequest},
};
use serde_json::Value;
use std::collections::BTreeSet;

struct Registration;
impl Catalog for Registration {
    const KITSU: bool = true;
    const NAME: &'static str = "RaghavAnime(Kitsu)";
    const ID: &'static str = "org.omnira.en.raghavanimekitsu";
    const BASE: &'static str = "https://kitsu.io";
    const PATH: &'static str = "anime";
    const INFO: &'static str = "Browse Kitsu anime and choose sub or dub tracks when Kitsu supplies an exact AniList match.";

    fn query(section: &str, page: u32, search: Option<&str>) -> Result<BookPage> {
        let path = if section == "trending" {
            "trending/anime"
        } else {
            "anime"
        };
        let url = format!("{}/api/edge/{path}", Self::BASE);
        let url = match (section, search) {
            ("trending", None) => url,
            ("popular", None) => field(&url, "sort", "popularityRank")?,
            ("top", None) => field(&url, "sort", "ratingRank")?,
            ("latest", None) => field(
                &field(&url, "filter[status]", "current")?,
                "sort",
                "-startDate",
            )?,
            ("search", Some(query)) => field(&url, "filter[text]", query)?,
            _ => return Err(Failure::Unsupported),
        };
        let offset = page
            .checked_sub(1)
            .and_then(|n| n.checked_mul(20))
            .ok_or(Failure::InvalidResponse)?;
        let url = field(
            &field(&url, "page[limit]", "20")?,
            "page[offset]",
            &offset.to_string(),
        )?;
        let body = fetch(url)?;
        let rows = body["data"].as_array().ok_or(Failure::InvalidResponse)?;
        let mut seen = BTreeSet::new();
        let mut books = Vec::new();
        for row in rows {
            if let Some((id, title)) = identity(row)
                && let Some(entry) = raghav::item::<Self>(id, title, poster(row))
                && seen.insert(id)
            {
                books.push(entry);
            }
        }
        let next = body["meta"]["count"]
            .as_u64()
            .map(|n| n > u64::from(offset) + rows.len() as u64)
            .unwrap_or_else(|| body["links"]["next"].is_string());
        Ok(BookPage {
            has_next_page: next && !books.is_empty(),
            books,
        })
    }

    fn show(id: u32) -> Result<Show> {
        let body = fetch(format!(
            "{}/api/edge/anime/{id}?include=mappings",
            Self::BASE
        ))?;
        details(id, &body)
    }
}

fn field(url: &str, key: &str, value: &str) -> Result<String> {
    utilities::query(url, key, value).map_err(|_| Failure::InvalidResponse)
}
fn fetch(url: String) -> Result<Value> {
    let mut req = HostHttpRequest::get(url);
    req.headers
        .insert("Accept".into(), "application/vnd.api+json".into());
    raghav::json(req)
}

fn poster(row: &Value) -> Option<String> {
    raghav::poster(
        &row["attributes"]["posterImage"],
        &["large", "original", "medium", "small"],
        "https://media.kitsu.io/anime/poster_images/",
    )
}

fn identity(row: &Value) -> Option<(u32, &str)> {
    let attrs = &row["attributes"];
    if row["type"] != "anime"
        || attrs["nsfw"] != false
        || !matches!(attrs["ageRating"].as_str(), Some("G" | "PG" | "R"))
    {
        return None;
    }
    Some((
        raghav::positive(row["id"].as_str()?)?,
        [
            &attrs["canonicalTitle"],
            &attrs["titles"]["en"],
            &attrs["titles"]["en_jp"],
            &attrs["titles"]["ja_jp"],
        ]
        .into_iter()
        .filter_map(Value::as_str)
        .map(str::trim)
        .find(|name| !name.is_empty())?,
    ))
}

fn details(id: u32, body: &Value) -> Result<Show> {
    let row = &body["data"];
    let (found, title) = identity(row).ok_or(Failure::Unavailable)?;
    if found != id {
        return Err(Failure::Stale);
    }
    let attached = row["relationships"]["mappings"]["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|link| link["type"] == "mappings")
        .filter_map(|link| link["id"].as_str())
        .collect::<BTreeSet<_>>();
    let mut anilist = None;
    let mut included = BTreeSet::new();
    for mapping in body["included"].as_array().into_iter().flatten() {
        if mapping["type"] != "mappings" {
            continue;
        }
        let Some(key) = mapping["id"].as_str().filter(|id| attached.contains(id)) else {
            continue;
        };
        // JSON:API compound documents must identify one resource per
        // (type, id). Never select one of two conflicting mapping objects.
        if key.trim().is_empty() || !included.insert(key) {
            return Err(Failure::Stale);
        }
        let attrs = &mapping["attributes"];
        if attrs["externalSite"] != "anilist/anime" {
            continue;
        }
        if let Some(owner) = mapping["relationships"]["item"].get("data")
            && (owner["type"] != "anime" || owner["id"] != row["id"])
        {
            return Err(Failure::Stale);
        }
        let target = attrs["externalId"]
            .as_str()
            .and_then(raghav::positive)
            .ok_or(Failure::Stale)?;
        if anilist.replace(target).is_some_and(|old| old != target) {
            return Err(Failure::Stale);
        }
    }
    let attrs = &row["attributes"];
    Ok(Show {
        cover_url: poster(row),
        title: title.to_string(),
        anilist,
        count: attrs["episodeCount"]
            .as_u64()
            .and_then(|n| u32::try_from(n).ok()),
        description: attrs["synopsis"].as_str().map(str::to_owned),
        status: attrs["status"].as_str().map(str::to_owned),
        genres: vec![],
    })
}

omnira_source_sdk::export_extended_source!(omnira_regional_video::Guest<Raghav<Registration>, 5>);
