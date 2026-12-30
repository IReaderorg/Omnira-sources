// SPDX-License-Identifier: GPL-3.0-or-later
//! Public metadata and user-selected direct links only. See NOTICE.
#[path = "../../../../anime/en/bingecloud/src/catalog.rs"]
mod catalog;
#[path = "../../../../series/en/watchdrama/src/direct.rs"]
mod direct;
mod player;
use omnira_cloud_video::renditions;
omnira_source_sdk::export_extended_source!(catalog::Video<4>);

const ID: &str = "org.omnira.en.bilibili";
const PROVIDER: &str = "bilibili";
const NAME: &str = "Bilibili TV (official seasons)";
const LANG: &str = "en";
const NSFW: bool = false;
const ORIGINS: &[&str] = &["https://www.bilibili.tv", "https://api.bilibili.tv"];
const DESCRIPTION: &str = "Search official seasons and scheduled updates. The reader supports only public video elements with combined audio and video. Premium and split tracks are unavailable.";

use catalog::{field, get};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    protocol::*,
    simple::encode_query_component,
};
use serde_json::Value;
use std::collections::BTreeSet;

const LINKS: Option<catalog::Links> = Some(player::resolve);
const SECTIONS: &[(&str, &str)] = &[
    ("anime", "Anime"),
    ("timeline", "Latest updates"),
    ("action", "Action"),
    ("comedy", "Comedy"),
    ("romance", "Romance"),
    ("thriller", "Thriller"),
    ("horror", "Horror"),
    ("fantasy", "Fantasy"),
    ("adventure", "Adventure"),
    ("isekai", "Isekai"),
    ("hindi", "Hindi dubbed"),
    ("tagalog", "Tagalog dubbed"),
];
fn kind(_: &str) -> &'static str {
    "anime"
}
fn numeric(s: &str) -> bool {
    (1..=19).contains(&s.len()) && !s.starts_with('0') && s.bytes().all(|b| b.is_ascii_digit())
}
fn id(v: &Value) -> Option<String> {
    match v {
        Value::Number(n) => n.as_u64().map(|n| n.to_string()),
        Value::String(s) => Some(s.clone()),
        _ => None,
    }
    .filter(|s| numeric(s))
}
fn identify(key: &str) -> Result<&str, Failure> {
    key.strip_prefix("en/play/")
        .filter(|s| numeric(s))
        .ok_or(Failure::InvalidResponse)
}

fn free(row: &Value) -> bool {
    direct::public(row)
        && [
            "is_premium",
            "is_vip",
            "is_locked",
            "need_vip",
            "need_login",
            "is_preview",
            "is_trailer",
            "is_pay",
            "is_paid",
            "area_limit",
            "is_drm",
        ]
        .iter()
        .all(|key| matches!(row[*key], Value::Null | Value::Bool(false)) || row[*key] == 0)
        && row["is_free"] != false
        && row["is_free"] != 0
        && !field(&row["badge"]).is_some_and(|b| {
            matches!(
                b.to_ascii_lowercase().as_str(),
                "premium" | "vip" | "preview" | "trailer"
            )
        })
}

fn decode(body: &str) -> Result<Value, Failure> {
    let mut response: Value = serde_json::from_str(body).map_err(|_| Failure::InvalidResponse)?;
    match response["code"].as_i64() {
        Some(0) if response["data"].is_object() => Ok(response["data"].take()),
        Some(10015001) => Err(Failure::Region),
        Some(10004004) => Err(Failure::Subscription),
        Some(_) => Err(Failure::Unavailable),
        None => Err(Failure::InvalidResponse),
    }
}
fn api(path: &str) -> Result<Value, Failure> {
    decode(&get(&format!("{}/intl/gateway/web/v2/{path}", ORIGINS[1]))?)
}
fn cover(item: &Value, names: &[&str]) -> Option<String> {
    names.iter().find_map(|name| {
        let url = field(&item[*name])?;
        if url.starts_with("//") {
            direct::home_href(&format!("https:{url}"))
        } else {
            direct::home_href(url)
        }
    })
}

fn cards(data: &Value, timeline: bool) -> Result<BookPage, Failure> {
    let (groups, list) = if timeline {
        ("items", "cards")
    } else {
        ("modules", "items")
    };
    let groups = data[groups]
        .as_array()
        .filter(|a| a.len() <= 100)
        .ok_or(Failure::InvalidResponse)?;
    let mut seen = BTreeSet::new();
    let mut books = vec![];
    for block in groups {
        if !timeline && block["type"] != "ogv" {
            continue;
        }
        for row in block[list].as_array().into_iter().flatten().take(256) {
            let (Some(id), Some(title)) = (id(&row["season_id"]), field(&row["title"])) else {
                continue;
            };
            if !free(row) || !seen.insert(id.clone()) {
                continue;
            }
            let clean = title.replace("<em>", "").replace("</em>", "");
            if clean.contains(['<', '>']) {
                continue;
            }
            books.push(BookItem {
                key: format!("{}/en/play/{id}", ORIGINS[0]),
                title: clean,
                author: None,
                cover_url: cover(row, &["cover", "vertical_cover"]),
            });
            if books.len() > 256 {
                return Err(Failure::InvalidResponse);
            }
        }
    }
    Ok(BookPage {
        books,
        has_next_page: !timeline && data["has_next"] == true,
    })
}

fn list(section: &str, search: Option<&str>, page: u32) -> Result<BookPage, Failure> {
    if search.is_none() && section == "timeline" {
        if page != 1 {
            return Err(Failure::Unsupported);
        }
        return cards(&api("ogv/timeline?platform=web&s_locale=en_US")?, true);
    }
    let term = encode_query_component(search.unwrap_or(section));
    cards(
        &api(&format!(
            "search_v2?keyword={term}&platform=web&pn={page}&ps=30"
        ))?,
        false,
    )
}

fn details(key: &str, season: &str) -> Result<BookDetails, Failure> {
    let data = api(&format!(
        "ogv/play/season_info?season_id={season}&platform=web"
    ))?;
    let item = &data["season"];
    if id(&item["season_id"]).as_deref() != Some(season) {
        return Err(Failure::Stale);
    }
    if !free(item) {
        return Err(Failure::Permission);
    }
    let title = field(&item["title"]).ok_or(Failure::InvalidResponse)?;
    Ok(BookDetails {
        key: key.into(),
        title: title.into(),
        author: None,
        cover_url: cover(item, &["vertical_cover", "cover"]),
        description: item["description"]
            .as_str()
            .map(|s| s.chars().take(4096).collect()),
        genres: item["styles"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| field(&v["title"]).map(str::to_owned))
            .take(16)
            .collect(),
        status: None,
    })
}

fn entries(data: &Value, season: &str) -> Result<Vec<direct::Item>, Failure> {
    if data.get("season_id").is_some() && id(&data["season_id"]).as_deref() != Some(season) {
        return Err(Failure::Stale);
    }
    let sections = data["sections"]
        .as_array()
        .ok_or(Failure::InvalidResponse)?;
    let mut seen = BTreeSet::new();
    let mut out = vec![];
    for section in sections {
        if !free(section)
            || (section.get("season_id").is_some()
                && id(&section["season_id"]).as_deref() != Some(season))
        {
            continue;
        }
        for row in section["episodes"].as_array().into_iter().flatten() {
            let Some(ep) = id(&row["episode_id"]) else {
                continue;
            };
            let short = field(&row["short_title_display"]).unwrap_or_default();
            let Some(label) = ["long_title_display", "title_display", "short_title_display"]
                .iter()
                .find_map(|k| field(&row[k]))
                .filter(|s| s.len() <= 200)
            else {
                continue;
            };
            if !free(row)
                || (row.get("season_id").is_some()
                    && id(&row["season_id"]).as_deref() != Some(season))
                || [short, label].iter().any(|s| {
                    let s = s.trim().to_ascii_lowercase();
                    s.starts_with("pv") || s.contains("trailer") || s.contains("preview")
                })
                || !seen.insert(ep.clone())
            {
                continue;
            }
            // Unnumbered specials keep their own ID. Never fabricate an
            // episode from the position after filtering out a teaser.
            let number = short
                .trim_start_matches(['E', 'e'])
                .parse()
                .unwrap_or_default();
            out.push(direct::Item {
                key: format!("episode-{ep}"),
                label: label.to_owned(),
                season: 1,
                number,
                handle: format!("{season}.{ep}"),
            });
            if out.len() > 512 {
                return Err(Failure::Unsupported);
            }
        }
    }
    Ok(out)
}

fn index(req: &Request, season: &str) -> Result<Page, Failure> {
    let mut items = entries(
        &api(&format!(
            "ogv/play/episodes?season_id={season}&platform=web"
        ))?,
        season,
    )?;
    let start = match req.cursor.as_deref() {
        None => 0,
        Some(c) => items
            .iter()
            .position(|e| e.key == c)
            .map(|i| i + 1)
            .filter(|&i| i % 128 == 0 && i < items.len())
            .ok_or(Failure::Stale)?,
    };
    let end = (start + 128).min(items.len());
    let next = (items.len() > end).then(|| items[end - 1].key.clone());
    direct::page(
        &req.work_key,
        items.drain(start..end).collect(),
        next,
        ORIGINS[0],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn artwork_retains_only_the_existing_home_origin() {
        let row = json!({"cover":"//www.bilibili.tv.example.test/a.jpg","vertical_cover":"//www.bilibili.tv/title.jpg"});
        assert_eq!(
            cover(&row, &["cover", "vertical_cover"]).as_deref(),
            Some("https://www.bilibili.tv/title.jpg")
        );
        assert!(cover(&row, &["cover"]).is_none());
    }

    #[test]
    fn membership_and_access_denials_are_preserved() {
        let mut doc = json!({"season_id":23,"sections":[{"episodes":[
            {"episode_id":11,"short_title_display":"PV"},
            {"episode_id":12,"short_title_display":"E1","is_premium":true},
            {"episode_id":"13","short_title_display":"E2"}
        ]}]});
        let eps = entries(&doc, "23").unwrap();
        assert_eq!(eps.len(), 1);
        assert_eq!((eps[0].handle.as_str(), eps[0].number), ("23.13", 2));
        doc["season_id"] = 99.into();
        assert!(entries(&doc, "23").is_err());
        assert_eq!(decode(r#"{"code":10015001}"#).err(), Some(Failure::Region));
        assert_eq!(
            decode(r#"{"code":10004004}"#).err(),
            Some(Failure::Subscription)
        );
    }
    #[test]
    fn user_uploads_not_mixed_with_official_seasons() {
        let d = json!({"modules":[{"type":"ugc","items":[{"title":"Upload","season_id":2}]},
           {"type":"ogv","items":[{"title":"Title","season_id":3}]}]});
        assert_eq!(cards(&d, false).unwrap().books.len(), 1);
        assert!(identify("en/play/22?uid=1").is_err());
    }
}
