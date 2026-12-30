// SPDX-License-Identifier: Apache-2.0
//! Independent AniList catalog for the RaghavAnime registration.
mod aggregate;
#[path = "../../anikage/src/cover.rs"]
mod cover;
use omnira_regional_video::raghav::{self, Catalog, Result, Show};
use omnira_source_sdk::{
    capabilities::Failure,
    protocol::{BookPage, HostHttpRequest},
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

struct Registration;
impl Catalog for Registration {
    const NAME: &'static str = "RaghavAnime";
    const ID: &'static str = "org.omnira.en.raghavanime";
    const BASE: &'static str = "https://graphql.anilist.co";
    const PATH: &'static str = "info";
    const INFO: &'static str =
        "Browse AniList anime and choose sub or dub episodes from AniNami, AniKage or Kyren.";

    fn query(section: &str, page: u32, search: Option<&str>) -> Result<BookPage> {
        let (sort, status, format) = match (section, search) {
            ("trending", None) => (vec!["TRENDING_DESC", "POPULARITY_DESC"], None, None),
            ("popular", None) => (vec!["POPULARITY_DESC"], None, None),
            ("top", None) => (vec!["SCORE_DESC"], None, Some("TV")),
            ("latest", None) => (vec!["START_DATE_DESC"], Some("RELEASING"), None),
            ("search", Some(_)) => (vec!["SEARCH_MATCH"], None, None),
            _ => return Err(Failure::Unsupported),
        };
        let request = json!({"page":page,"q":search,"order":sort,"format":format,"state":status});
        let body = graph(BROWSE, request)?;
        let rows = body["data"]["Page"]["media"]
            .as_array()
            .ok_or(Failure::InvalidResponse)?;
        let mut books = Vec::new();
        let mut seen = BTreeSet::new();
        for row in rows {
            if let Some((id, title)) = identity(row)
                && let Some(entry) = raghav::item::<Self>(id, title, poster(row))
                && seen.insert(id)
            {
                books.push(entry);
            }
        }
        let has_next_page = body["data"]["Page"]["pageInfo"]["hasNextPage"].as_bool() == Some(true)
            && !books.is_empty();
        Ok(BookPage {
            books,
            has_next_page,
        })
    }

    fn show(id: u32) -> Result<Show> {
        let body = graph(DETAIL, json!({"id":id}))?;
        let row = &body["data"]["Media"];
        if row.is_null() {
            return Err(Failure::Unavailable);
        }
        let (found, title) = identity(row).ok_or(Failure::Unavailable)?;
        if found != id {
            return Err(Failure::Stale);
        }
        Ok(Show {
            cover_url: poster(row),
            title: title.into(),
            anilist: Some(id),
            count: row["episodes"].as_u64().and_then(|n| u32::try_from(n).ok()),
            description: row["description"].as_str().map(str::to_owned),
            status: row["status"].as_str().map(str::to_owned),
            genres: row["genres"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect(),
        })
    }
}

const BROWSE: &str = r#"query($page:Int!,$q:String,$order:[MediaSort],$format:MediaFormat,$state:MediaStatus) {
    Page(page:$page,perPage:20){
        pageInfo {hasNextPage}
        media(type:ANIME,isAdult:false,search:$q,sort:$order,format:$format,status:$state){
            id isAdult title {english romaji native} coverImage {extraLarge large medium}
        }
    }
}"#;
const DETAIL: &str = r#"query($id:Int!) {
    Media(id:$id,type:ANIME,isAdult:false){
        id isAdult title {english romaji native} coverImage {extraLarge large medium} description(asHtml:false) episodes status genres
    }
}"#;

fn graph(query: &'static str, variables: Value) -> Result<Value> {
    // This endpoint supports read-only queries. Search text is always a variable.
    let mut req = HostHttpRequest::post(
        format!("{}/", Registration::BASE),
        json!({"query":query,"variables":variables}).to_string(),
    );
    req.headers
        .insert("Content-Type".into(), "application/json".into());
    let body = raghav::json(req)?;
    if !body["errors"].is_null() && !body["errors"].as_array().is_some_and(Vec::is_empty) {
        return Err(Failure::Unavailable);
    }
    Ok(body)
}

fn poster(row: &Value) -> Option<String> {
    cover::for_work(&row["coverImage"], row["id"].as_u64())
}

fn identity(row: &Value) -> Option<(u32, &str)> {
    if row["isAdult"] != false {
        return None;
    }
    let id = u32::try_from(row["id"].as_u64()?)
        .ok()
        .filter(|id| (1..=i32::MAX as u32).contains(id))?;
    let name = ["english", "romaji", "native"].iter().find_map(|key| {
        row["title"][*key]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
    })?;
    Some((id, name))
}

omnira_source_sdk::export_extended_source!(
    omnira_regional_video::Guest<aggregate::Aggregate<Registration>, 5>
);

#[cfg(test)]
mod artwork_tests {
    use super::*;

    #[test]
    fn anilist_ignores_signed_and_unrelated_artwork() {
        let row = json!({"coverImage":{
            "extraLarge":"https://s4.anilist.co/file/anilistcdn/media/anime/cover/large/bx831-private.jpg?token=private",
            "large":"https://s4.anilist.co.invalid/bx831-fake.jpg",
            "medium":"https://s4.anilist.co/file/anilistcdn/media/anime/cover/large/bx831-test.jpg"
        }});
        assert_eq!(
            poster(&row).as_deref(),
            Some("https://s4.anilist.co/file/anilistcdn/media/anime/cover/large/bx831-test.jpg")
        );
    }

    #[test]
    fn detail_and_search_fixtures_retain_the_anilist_poster_before_host_policy() {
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
            let row = if name == "detail-poster" {
                &body["data"]["Media"]
            } else {
                &body["data"]["Page"]["media"][0]
            };
            assert_eq!(
                poster(row).as_deref(),
                Some(
                    "https://s4.anilist.co/file/anilistcdn/media/anime/cover/large/bx831-test.jpg"
                )
            );
        }
    }
}

#[test]
fn artwork_fallback_skips_a_different_anilist_work() {
    let row = serde_json::json!({
        "id":831, "anilistId":831,"slug":"sky","title":{"romaji":"Sky"},
        "coverImage":{
            "extraLarge":"https://s4.anilist.co/file/anilistcdn/media/anime/cover/large/bx8310-other.jpg",
            "large":"https://s4.anilist.co/file/anilistcdn/media/anime/cover/large/bx831-own.jpg?1700000000",
        }
    });
    assert_eq!(
        poster(&row).as_deref(),
        Some("https://s4.anilist.co/file/anilistcdn/media/anime/cover/large/bx831-own.jpg")
    );
}
