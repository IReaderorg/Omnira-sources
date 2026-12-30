// SPDX-License-Identifier: Apache-2.0
//! Independent public-page implementation for mehdigm-stream/AnimeBlkom.
//! Upstream attribution and scope are recorded in MIGRATIONS.md#regional-video-drafts.
use omnira_regional_video::{
    Guest,
    web::{self, Episode, Hosted, Result, Web},
};
use omnira_source_sdk::{
    capabilities::Failure,
    protocol::{BookDetails, BookPage},
};
use std::collections::BTreeMap;

#[path = "../../animephoenix/src/mirrors.rs"]
pub mod mirrors;
use omnira_source_sdk::{content::{Page, Request}, templates::media::Edition};

struct Registration;
impl Web for Registration {
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const ID: &'static str = "org.omnira.ar.animeblkom";
    const KEY: &'static str = "animeblkom";
    const NAME: &'static str = "AnimeBlkom";
    const LANG: &'static str = "ar";
    const BASE: &'static str = "https://blkom.com";
    const INFO: &'static str =
        "قوائم الأنمي والأفلام والحلقات الخاصة من أنمي بالكوم. اختر حلقة متاحة في مشغّل الموقع.";

    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("all", "كل الأنمي"),
        ("action", "أنمي أكشن"),
        ("series", "المسلسلات"),
        ("latest", "أحدث الإضافات"),
        ("movie", "الأفلام"),
        ("ova", "الأوفا"),
        ("ona", "الأونا"),
        ("special", "الحلقات الخاصة"),
    ];
    fn list(section: &str, n: u32) -> Result<BookPage> {
        let path = match section {
            "all" => "animes-list",
            "action" => "animes-list?genres=action",
            "series" => "anime-list",
            "latest" => "anime-list?sort_by=released_at&sort_dir=desc",
            "movie" => "movie-list",
            "ova" => "ova-list",
            "ona" => "ona-list",
            "special" => "special-list",
            _ => return Err(Failure::Unsupported),
        };
        let url = web::query(&format!("{}/{path}", Self::BASE), "page", &n.to_string())?;
        cards(&url, n)
    }
    fn search(q: &str, n: u32) -> Result<BookPage> {
        let url = web::query(&format!("{}/search", Self::BASE), "query", q)?;
        cards(&format!("{url}&page={n}"), n)
    }
    fn kind(path: &str) -> Result<&'static str> {
        let (kind, slug) = path
            .trim_end_matches('/')
            .split_once('/')
            .ok_or(Failure::InvalidResponse)?;
        if slug.is_empty() || slug.contains('/') {
            return Err(Failure::InvalidResponse);
        }
        match kind {
            "anime" | "ova" | "ona" | "special" => Ok("anime"),
            "movie" => Ok("movie"),
            _ => Err(Failure::InvalidResponse),
        }
    }
    fn playable(path: &str) -> bool {
        watch(path).is_some()
    }
    fn details(path: &str, html: &str) -> Result<BookDetails> {
        web::info::<Self>(
            path,
            html,
            &[
                ("h1", ""),
                (
                    ".synopsis, .anime-description, .anime-story, #description, .description, [itemprop=description]",
                    "",
                ),
                ("meta[property='og:image']", "content"),
                ("meta[property='og:title']", "content"),
            ],
            Some("a[href*='genres=']"),
        )
    }
    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        let (kind, slug) = path
            .trim_end_matches('/')
            .split_once('/')
            .ok_or(Failure::InvalidResponse)?;
        let rows = web::rows(html, "a[href*='watch/']", &[("", "href"), ("", "")], 2048)?;
        let mut episodes = group(slug, &rows)?;
        if kind == "movie" {
            if episodes.len() != 1 {
                return Err(Failure::Unavailable);
            }
            episodes[0].title = Self::details(path, html)?.title;
            episodes[0].number = None;
        }
        Ok(episodes)
    }

    fn selection(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        if !matches!(edition.work_kind, "anime" | "movie") {
            return Err(Failure::Permission);
        }
        mirrors::selected::<Self>(req, edition, target, &[
            "iframe[src]",
            "iframe[data-src]",
            "iframe[data-lazy-src]",
            "iframe[data-url]",
            "iframe[data-embed]",
            ".server [data-embed-url]",
            ".player [data-server-url]",
        ])
    }
}
fn cards(url: &str, n: u32) -> Result<BookPage> {
    let html = web::fetch::<Registration>(url)?;
    let next = !web::rows(
        &html,
        &format!(".pagination a[href$='page={}'], a[rel=next]", n + 1),
        &[("", "href")],
        16,
    )?
    .is_empty();
    web::catalog::<Registration>(
        &html,
        "a[href*='anime/'], a[href*='movie/'], a[href*='ova/'], a[href*='ona/'], a[href*='special/']",
        &[
            ("", "href"),
            ("h2, h3, h4, .anime-title, .movie-title, .title, .name", ""),
            ("img", "data-src"),
            ("img", "alt"),
            ("img", "src"),
            ("", ""),
        ],
        next,
    )
}
fn watch(path: &str) -> Option<(&str, u32)> {
    let (slug, number) = path
        .strip_prefix("watch/")?
        .trim_end_matches('/')
        .split_once('/')?;
    if slug.is_empty()
        || !(1..=5).contains(&number.len())
        || !number.bytes().all(|v| v.is_ascii_digit())
    {
        return None;
    }
    Some((slug, number.parse().ok()?))
}
fn group(slug: &str, rows: &[web::Row]) -> Result<Vec<Episode>> {
    let mut grouped = BTreeMap::new();
    for row in rows {
        let Some(path) = web::field(row, 0).and_then(web::path::<Registration>) else {
            continue;
        };
        let Some((parent, n)) = watch(path) else {
            continue;
        };
        if parent != slug {
            continue;
        }
        let title = web::field(row, 1)
            .map(str::to_string)
            .unwrap_or_else(|| format!("الحلقة {n}"));
        let Some(ep) = web::episode::<Registration>(path, &title, Some(n)) else {
            continue;
        };
        if let Some(previous) = grouped.insert(n, ep)
            && previous.target.trim_end_matches('/') != path.trim_end_matches('/')
        {
            return Err(Failure::Stale);
        }
    }
    Ok(grouped.into_values().collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn watch_routes_are_bound_to_the_exact_series_slug() {
        let row = |path: &str| vec![Some(path.to_owned())];
        let entries = group(
            "example",
            &[
                row("watch/example/4"),
                row("/watch/example/1"),
                row("/watch/example-2/3"),
                row("//foreign.example.test/watch/example/21"),
            ],
        )
        .expect("episodes");
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].number, Some(1));
        assert_eq!(entries[1].target, "watch/example/4");
        assert!(
            group(
                "example",
                &[row("watch/example/1"), row("watch/example/01")]
            )
            .is_err()
        );
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 3>);
