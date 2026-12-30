// SPDX-License-Identifier: Apache-2.0
//! Independent public-page implementation for Cs-Karma/OnShort.
//! Upstream attribution and scope are recorded in MIGRATIONS.md#regional-video-drafts.
use omnira_regional_video::media;
use omnira_regional_video::{
    Guest,
    web::{self, Episode, Hosted, Result, Web},
};
use omnira_source_sdk::templates::playback::Links;
use omnira_source_sdk::{
    capabilities::Failure,
    protocol::{BookDetails, BookPage},
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

struct Registration;
impl Web for Registration {
    const ID: &'static str = "org.omnira.en.onshort";
    const KEY: &'static str = "onshort";
    const NAME: &'static str = "OnShort";
    const LANG: &'static str = "en";
    const BASE: &'static str = "https://onshort.net";
    const INFO: &'static str =
        "Browse short dramas and select a published episode from the site player.";

    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("shortmax", "ShortMax"),
        ("dramawave", "DramaWave"),
        ("netshort", "NetShort"),
    ];
    fn list(section: &str, n: u32) -> Result<BookPage> {
        let suffix = if n == 1 {
            String::new()
        } else {
            format!("page/{n}/")
        };
        let html = web::fetch::<Self>(&format!("{}/platform/{section}/{suffix}", Self::BASE))?;
        let next = !web::rows(
            &html,
            "a.next, a[rel=next], link[rel=next]",
            &[("", "href")],
            16,
        )?
        .is_empty();
        web::catalog::<Self>(
            &html,
            "article.series-card",
            &[("a", "href"), ("h3", ""), ("img", "src")],
            next,
        )
    }
    fn search(q: &str, n: u32) -> Result<BookPage> {
        if n != 1 {
            return Ok(web::empty());
        }
        let url = web::query(
            &format!("{}/wp-json/onshort-theme/v1/search", Self::BASE),
            "q",
            q,
        )?;
        let body = web::fetch::<Self>(&format!("{url}&limit=48&lang=en"))?;
        let json: Value = serde_json::from_str(&body).map_err(|_| Failure::InvalidResponse)?;
        let mut seen = BTreeSet::new();
        let mut page = web::empty();
        for row in json["results"]
            .as_array()
            .filter(|r| r.len() <= 48)
            .ok_or(Failure::InvalidResponse)?
        {
            let (Some(url), Some(title)) = (row["url"].as_str(), row["title"].as_str()) else {
                continue;
            };
            if let Some(book) = web::item::<Self>(url, title, row["cover"].as_str())
                && seen.insert(book.key.clone())
            {
                page.books.push(book);
            }
        }
        Ok(page)
    }
    fn kind(path: &str) -> Result<&'static str> {
        if matches!(
            path.split('/').next(),
            Some("platform" | "wp-json" | "page" | "search")
        ) || path.ends_with(".json")
        {
            return Err(Failure::InvalidResponse);
        }
        Ok("series")
    }
    fn details(path: &str, html: &str) -> Result<BookDetails> {
        web::info::<Self>(
            path,
            html,
            &[
                ("h1", ""),
                ("meta[property='og:description']", "content"),
                ("meta[property='og:image']", "content"),
            ],
            Some("div.tag-cloud span"),
        )
    }
    fn episodes(_: &str, html: &str) -> Result<Vec<Episode>> {
        let player = web::rows(
            html,
            "#onshort-player[data-runtime]",
            &[("", "data-runtime")],
            1,
        )?;
        let runtime = player
            .first()
            .and_then(|row| web::field(row, 0))
            .and_then(web::path::<Self>)
            .ok_or(Failure::Unavailable)?;
        let buttons = web::rows(
            html,
            "button.episode-button[data-episode]:not([disabled]):not([aria-disabled=true]):not(.locked):not(.premium)",
            &[("", "data-episode"), ("", ""), ("", "data-locked")],
            512,
        )?;
        Ok(choices(runtime, &buttons))
    }
    fn playable(target: &str) -> bool {
        selected(target).is_some()
    }
    fn load(target: &str, links: &mut Links) -> Result<()> {
        let (number, path) = selected(target).ok_or(Failure::Permission)?;
        let base = format!("{}/{path}", Self::BASE);
        let json: Value = serde_json::from_str(&web::fetch::<Self>(&base)?)
            .map_err(|_| Failure::InvalidResponse)?;
        if restricted(&json) {
            return Err(Failure::Permission);
        }
        let mut selected = None;
        if let Some(entries) = json["episodes"].as_array() {
            if entries.len() > 512 {
                return Err(Failure::InvalidResponse);
            }
            for entry in entries
                .iter()
                .filter(|v| v["episode"].as_u64() == Some(u64::from(number)))
            {
                if selected.replace(entry).is_some() {
                    return Err(Failure::InvalidResponse);
                }
            }
        }
        if let Some(entry) = selected {
            return emit(&base, entry, number, links);
        }
        let pattern = json["episode_resolver"]
            .as_str()
            .ok_or(Failure::Unavailable)?;
        let page = resolver(pattern, number).ok_or(Failure::Permission)?;
        let entry: Value = serde_json::from_str(&web::fetch::<Self>(&page)?)
            .map_err(|_| Failure::InvalidResponse)?;
        emit(&page, &entry, number, links)
    }
}
fn ordinal(raw: &str) -> Option<u32> {
    let n = raw.parse::<u32>().ok()?;
    ((1..=999_999).contains(&n) && n.to_string() == raw).then_some(n)
}
fn selected(target: &str) -> Option<(u32, &str)> {
    let (number, path) = target.split_once('/')?;
    Some((ordinal(number)?, web::route(path).ok()?))
}
fn choices(runtime: &str, buttons: &[web::Row]) -> Vec<Episode> {
    let mut episodes = BTreeMap::new();
    for row in buttons {
        if web::field(row, 2).is_some_and(|v| !matches!(v, "0" | "false")) {
            continue;
        }
        let Some(n) = web::field(row, 0).and_then(ordinal) else {
            continue;
        };
        let label = web::field(row, 1)
            .filter(|v| v.parse::<u32>().is_err())
            .map(str::to_owned)
            .unwrap_or_else(|| format!("Episode {n}"));
        if let Some(entry) =
            web::episode::<Registration>(&format!("{n}/{runtime}"), &label, Some(n))
        {
            episodes.entry(n).or_insert(entry);
        }
    }
    episodes.into_values().collect()
}
fn restricted(item: &Value) -> bool {
    [
        "locked",
        "premium",
        "drm",
        "requires_auth",
        "requires_subscription",
        "headers",
    ]
    .iter()
    .any(|k| {
        item.get(*k)
            .is_some_and(|v| !v.is_null() && v != false && v != 0)
    })
}
fn resolver(pattern: &str, n: u32) -> Option<String> {
    if pattern.matches("{episode}").count() != 1 {
        return None;
    }
    let url = pattern.replace("{episode}", &n.to_string());
    let (url, suffix) = match url.split_once('?') {
        Some((base, value)) if value == format!("episode={n}") => (base, format!("?{value}")),
        Some(_) => return None,
        None => (url.as_str(), String::new()),
    };
    Some(format!(
        "{}/{}{suffix}",
        Registration::BASE,
        web::path::<Registration>(url)?
    ))
}
fn emit(page: &str, item: &Value, n: u32, links: &mut Links) -> Result<()> {
    if restricted(item) {
        return Err(Failure::Permission);
    }
    if item["episode"].as_u64() != Some(u64::from(n)) {
        return Err(Failure::Stale);
    }
    let url = item["url"]
        .as_str()
        .and_then(|raw| web::direct_url(page, raw))
        .ok_or(Failure::Unavailable)?;
    let track = media::video(&url, None, Registration::NAME, None, None, None, "")
        .ok_or(Failure::Unavailable)?;
    links.add(track)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn declared_episodes_only_with_exact_number_and_origin() {
        let row = |id: &str, locked: &str| vec![Some(id.into()), None, Some(locked.into())];
        let list = choices(
            "runtime/47/",
            &[
                row("9", "false"),
                row("7", "true"),
                row("1", "0"),
                row("1", "0"),
            ],
        );
        assert_eq!(list.len(), 2);
        assert_eq!(selected(&list[0].target), Some((1, "runtime/47/")));
        assert_eq!(list[1].number, Some(9));
        assert!(resolver("https://unreviewed.example.test/{episode}/", 1).is_none());
        assert!(resolver("/runtime/47/{episode}/?extra=1", 1).is_none());
        assert_eq!(
            resolver("/runtime/47/{episode}/", 9),
            Some(format!("{}/runtime/47/9/", Registration::BASE))
        );
        let video = serde_json::json!({"episode":1,"url":"https://media.example.test/short.mp4"});
        let mut links = Links::default();
        assert!(matches!(
            emit("", &video, 9, &mut links),
            Err(Failure::Stale)
        ));
        let locked = serde_json::json!({"episode":1,"locked":true,"url":"https://media.example.test/short.mp4"});
        assert!(matches!(
            emit("", &locked, 1, &mut links),
            Err(Failure::Permission)
        ));
        emit("", &video, 1, &mut links).expect("public file");
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 2>);
