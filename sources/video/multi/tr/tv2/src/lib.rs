// SPDX-License-Identifier: GPL-3.0-or-later
//! Public metadata and user-selected direct links only. See NOTICE.
#[path = "../../../../anime/en/bingecloud/src/catalog.rs"]
pub mod catalog;
#[path = "../../../../series/en/watchdrama/src/direct.rs"]
mod direct;
#[path = "../../../../series/tr/showtv/src/html.rs"]
mod html;
#[path = "../../../../series/tr/minikacocuk/src/turkish.rs"]
mod turkish;
use omnira_cloud_video::renditions;
omnira_source_sdk::export_extended_source!(catalog::Video<4>);

const ID: &str = "org.omnira.tr.tv2";
const PROVIDER: &str = "tv2";
const NAME: &str = "teve2";
const LANG: &str = "tr";
const NSFW: bool = false;
const ORIGINS: &[&str] = &["https://www.tv2.com.tr"];
const DESCRIPTION: &str = "teve2 dizileri, bölümleri ve televizyon filmleri.";

use html::{card, details, number, path, rows, value};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    protocol::*,
    simple::encode_query_component,
};
use serde_json::Value;
use std::collections::BTreeMap;

const LINKS: Option<catalog::Links> = Some(resolve);
const SECTIONS: &[(&str, &str)] = &[("series", "Diziler"), ("movies", "Filmler")];

fn kind(path: &str) -> &'static str {
    if path.starts_with("filmler/") {
        "movie"
    } else {
        "series"
    }
}

fn identify(key: &str) -> Result<&str, Failure> {
    let parts: Vec<_> = key.split('/').collect();
    match parts.as_slice() {
        ["filmler" | "diziler", "guncel" | "arsiv", slug] | ["filmler", slug]
            if direct::slug(slug, 96) =>
        {
            Ok(slug)
        }
        _ => Err(Failure::InvalidResponse),
    }
}

fn cards(doc: &str) -> Result<Vec<BookItem>, Failure> {
    let found = html::card_rows(
        doc,
        "a.thumbnail[href],div.program-card",
        &[
            ("", "href"),
            ("a[href]", "href"),
            (".detail-title", ""),
            ("img", "alt"),
            (".title", ""),
        ],
    )?;
    Ok(found
        .iter()
        .filter_map(|(row, image)| {
            let href = value(row, &[0, 1])?;
            card(path(&href)?, value(row, &[2, 3, 4])?, image.clone())
        })
        .collect())
}

fn list(section: &str, search: Option<&str>, page: u32) -> Result<BookPage, Failure> {
    if let Some(q) = search {
        if page != 1 {
            return Err(Failure::Unsupported);
        }
        let needle = turkish::fold(q);
        let mut result = html::listing(vec!["/diziler".into(), "/filmler".into()], Some(q), false)?;
        result
            .books
            .retain(|item| turkish::fold(&item.title).contains(&needle));
        // Site hits can match a name other than the display title. Keep
        // only canonical film and series cards and merge by their keys.
        let site = html::listing(
            vec![format!("/arama?q={}", encode_query_component(q.trim()))],
            Some(q),
            false,
        )?;
        for card in site.books {
            if !result.books.iter().any(|item| item.key == card.key) {
                result.books.push(card);
                if result.books.len() > 256 {
                    return Err(Failure::InvalidResponse);
                }
            }
        }
        return Ok(result);
    }
    let route = match (section, page) {
        ("series", 1) => "/diziler",
        ("movies", 1) => "/filmler",
        ("movies", 2) => "/filmler?page=2",
        _ => return Err(Failure::Unsupported),
    };
    let mut result = html::listing(vec![route.into()], None, false)?;
    result.has_next_page = section == "movies" && page == 1;
    Ok(result)
}

fn player_id(doc: &str) -> Result<String, Failure> {
    let values = rows(
        doc,
        "#video-element",
        &[("", "data-id"), ("", "data-drm"), ("", "data-premium")],
    )?;
    let [row] = values.as_slice() else {
        return Err(Failure::Unavailable);
    };
    if row[1..]
        .iter()
        .flatten()
        .any(|s| !matches!(s.as_str(), "false" | "0" | ""))
    {
        return Err(Failure::Permission);
    }
    value(row, &[0])
        .filter(|id| direct::slug(id, 96))
        .ok_or(Failure::Unavailable)
}

fn episode_route(key: &str) -> Option<&str> {
    let (work, video) = key.split_once("/bolumler/")?;
    if !work.starts_with("diziler/") || !direct::slug(video, 112) || html::preview(video) {
        return None;
    }
    identify(work).ok()
}

fn entry(id: &str, route: &str, title: String) -> Option<direct::Item> {
    if episode_route(route)? != id || html::preview(&title) {
        return None;
    }
    let video = route.rsplit('/').next()?;
    let n = video
        .split_once("-bolum")
        .and_then(|(p, _)| number(p.rsplit('-').next()?))
        .or_else(|| {
            let lower = title.to_lowercase();
            let before = lower.split_once("bölüm")?.0.trim_end_matches([' ', '.']);
            number(before.rsplit(|ch: char| !ch.is_ascii_digit()).next()?)
        })?;
    Some(direct::Item {
        key: format!("episode-{n}"),
        season: 1,
        number: n,
        label: title,
        handle: format!("episode.{}", route.replace('/', ".")),
    })
}

fn episodes(doc: &str, id: &str, req: &Request) -> Result<Page, Failure> {
    let mut links = rows(doc, "a[href*='/bolumler']", &[("", "href")])?
        .into_iter()
        .filter_map(|r| {
            let href = value(&r, &[0])?;
            let p = path(&href)?;
            let parent = p.strip_suffix("/bolumler")?;
            (parent.starts_with("diziler/") && identify(parent).ok() == Some(id))
                .then(|| p.to_owned())
        });
    let listing = links.next().ok_or(Failure::Unavailable)?;
    if links.any(|p| p != listing) {
        return Err(Failure::InvalidResponse);
    }
    let (start, expected) = match req.cursor.as_deref() {
        None => (1, None),
        Some(c) => {
            let (n, max) = c.split_once('-').ok_or(Failure::Stale)?;
            let n = n
                .parse::<u32>()
                .ok()
                .filter(|v| matches!(v, 4 | 7 | 10))
                .ok_or(Failure::Stale)?;
            (n, Some(max.parse::<u32>().map_err(|_| Failure::Stale)?))
        }
    };
    let mut last = expected.unwrap_or(1);
    let mut items = BTreeMap::<u32, direct::Item>::new();
    let mut next = None;
    for n in start..start + 3 {
        let suffix = if n == 1 {
            String::new()
        } else {
            format!("?page={n}")
        };
        let part = catalog::get(&format!("{}/{listing}{suffix}", ORIGINS[0]))?;
        if n == 1 {
            last = rows(&part, "ul.pagination-numbers a[href]", &[("", "href")])?
                .iter()
                .filter_map(|row| {
                    let query = row.first()?.as_deref()?.split_once('?')?.1;
                    query
                        .split('&')
                        .find_map(|param| param.strip_prefix("page=")?.parse::<u32>().ok())
                })
                .max()
                .unwrap_or(1);
        }
        if last > 12 {
            return Err(Failure::Unsupported);
        }
        if n > last {
            return Err(Failure::Stale);
        }
        for row in rows(&part, "a.thumbnail[href]", &[("", "href"), ("img", "alt")])? {
            let [Some(href), Some(title)] = row.as_slice() else {
                continue;
            };
            let Some(route) = path(href) else { continue };
            let Some(item) = entry(id, route, title.clone()) else {
                continue;
            };
            if let Some(old) = items.get(&item.number)
                && old.handle != item.handle
            {
                return Err(Failure::InvalidResponse);
            }
            items.insert(item.number, item);
        }
        if n == last {
            break;
        }
        if n == start + 2 {
            next = Some(format!("{}-{last}", n + 1));
        }
    }
    direct::page(
        &req.work_key,
        items.into_values().collect(),
        next,
        ORIGINS[0],
    )
}

fn index(req: &Request, id: &str) -> Result<Page, Failure> {
    let key = &req.work_key;
    let doc = catalog::get(&format!("{}/{key}", ORIGINS[0]))?;
    if kind(key) == "series" {
        return episodes(&doc, id, req);
    }
    if req.cursor.is_some() {
        return Err(Failure::Stale);
    }
    player_id(&doc)?;
    direct::page(
        key,
        vec![direct::Item {
            key: "film".into(),
            season: 1,
            number: 1,
            label: "Film".into(),
            handle: format!("movie.{}", key.replace('/', ".")),
        }],
        None,
        ORIGINS[0],
    )
}

fn media(info: &Value) -> Result<Value, Failure> {
    let media = &info["Media"];
    let link = &media["Link"];
    if !direct::public(info) || !direct::public(media) || !direct::public(link) {
        return Err(Failure::Permission);
    }
    let path = link["SecurePath"]
        .as_str()
        .and_then(|s| {
            s.split_ascii_whitespace()
                .find(|v| v.split('?').next().is_some_and(|p| p.ends_with(".m3u8")))
        })
        .ok_or(Failure::Unavailable)?;
    let uri = if path.starts_with("https://") {
        path.into()
    } else {
        let service = link["ServiceUrl"]
            .as_str()
            .map(str::trim)
            .filter(|s| s.starts_with("https://") && !s.contains(['?', '#']))
            .ok_or(Failure::Permission)?;
        if path.contains(':') || path.starts_with("//") {
            return Err(Failure::Permission);
        }
        format!(
            "{}/{}",
            service.trim_end_matches('/'),
            path.trim_start_matches('/')
        )
    };
    direct::stream(&uri).ok_or(Failure::Permission)
}

fn resolve(req: &Request, handle: &str) -> Result<Page, Failure> {
    let family = match handle
        .strip_prefix("builtin.tv2.")
        .and_then(|s| s.split_once('.'))
    {
        Some(("episode", _)) => "series",
        Some(("movie", _)) => "movie",
        _ => return Err(Failure::InvalidResponse),
    };
    direct::selected(req, handle, family, |suffix, links| {
        let route = suffix
            .split_once('.')
            .ok_or(Failure::InvalidResponse)?
            .1
            .replace('.', "/");
        if family == "series" {
            episode_route(&route).ok_or(Failure::InvalidResponse)?;
        } else if kind(&route) != "movie" || identify(&route).is_err() {
            return Err(Failure::InvalidResponse);
        }
        let doc = catalog::get(&format!("{}/{route}", ORIGINS[0]))?;
        let id = player_id(&doc)?;
        let response = catalog::get(&format!("{}/action/media/{id}", ORIGINS[0]))?;
        let parsed = serde_json::from_str(&response).map_err(|_| Failure::InvalidResponse)?;
        direct::emit(&[media(&parsed)?], &[], links)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn episode_owner_and_title_fallback() {
        let route = "diziler/guncel/example/bolumler/example-son-bolum";
        assert_eq!(
            entry("example", route, "3. Bölüm".into()).unwrap().number,
            3
        );
        assert_eq!(
            entry("example", route, "Örnek-53.Bölüm".into())
                .unwrap()
                .number,
            53
        );
        assert!(entry("other", route, "3. Bölüm".into()).is_none());
        assert!(entry("example", route, "4. Bölüm Fragmanı".into()).is_none());
        assert!(identify("diziler/arsiv/example?wrong").is_err());
    }
    #[test]
    fn direct_service_address_only() {
        let mut item = serde_json::json!({"Media":{"Link":{"ServiceUrl":"https://video.example.test/vod/","SecurePath":"ignore /episode/index.m3u8"}}});
        assert_eq!(
            media(&item).unwrap()["url"],
            "https://video.example.test/vod/episode/index.m3u8"
        );
        for bad in [
            "http://example.test/file.m3u8",
            "//example.test/video.m3u8",
            "../escape.m3u8",
            "file.mpd",
        ] {
            item["Media"]["Link"]["SecurePath"] = bad.into();
            assert!(media(&item).is_err());
        }
    }
}
