// SPDX-License-Identifier: Apache-2.0
//! Independent Kitsu catalog for RaghavAnime. An AniList number is valid
//! only when explicitly included in this work's JSON:API relationships.
#[path = "../../raghavanime/src/aggregate.rs"]
mod aggregate;
use omnira_regional_video::raghav::{self, Catalog, Result, Show};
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
    const INFO: &'static str =
        "Browse Kitsu anime and choose episode servers for an exact AniList match.";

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
    let id = row["id"].as_str()?;
    let images = &row["attributes"]["posterImage"];
    ["large", "original", "medium", "small", "tiny"]
        .into_iter()
        .find_map(|size| {
            omnira_regional_video::artwork::kitsu_poster(
                images[size].as_str()?,
                id,
                &["https://media.kitsu.io", "https://media.kitsu.app"],
            )
            .map(str::to_owned)
        })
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

omnira_source_sdk::export_extended_source!(
    omnira_regional_video::Guest<aggregate::Aggregate<Registration>, 5>
);

#[cfg(test)]
mod artwork_tests {
    use super::*;

    #[test]
    fn selected_kitsu_artwork_is_bound_to_the_catalog_id() {
        let row = serde_json::json!({"id":"417","attributes":{"posterImage":{
            "large":"https://media.kitsu.io/anime/poster_images/418/large.jpg",
            "medium":"https://media.kitsu.io/anime/poster_images/417/large.jpg"
        }}});
        assert_eq!(
            poster(&row).as_deref(),
            Some("https://media.kitsu.io/anime/poster_images/417/large.jpg")
        );
        let wrong = serde_json::json!({"id":"417","attributes":{"posterImage":{
            "large":"https://media.kitsu.io/anime/poster_images/418/large.jpg"
        }}});
        assert_eq!(poster(&wrong), None);
    }

    #[test]
    fn detail_and_search_fixtures_retain_the_selected_poster_before_host_policy() {
        let data: Value = serde_json::from_str(include_str!("../cases.json")).expect("fixture");
        for name in ["detail-poster", "poster-fallback-and-title"] {
            let case = data["cases"]
                .as_array()
                .expect("cases")
                .iter()
                .find(|c| c["name"] == name)
                .expect("poster case");
            let body: Value =
                serde_json::from_str(case["responses"][0]["body"].as_str().expect("body"))
                    .expect("response");
            let result = if name == "detail-poster" {
                details(417, &body).expect("detail").cover_url
            } else {
                poster(&body["data"][0])
            };
            assert_eq!(
                result.as_deref(),
                Some("https://media.kitsu.io/anime/poster_images/417/large.jpg")
            );
        }
    }
}
