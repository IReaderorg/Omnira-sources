// SPDX-License-Identifier: Apache-2.0
//! Independent public-page implementation for cs-ar/Akwam (also re-3arabi).
//! Upstream attribution and scope are recorded in MIGRATIONS.md#regional-video-drafts.
#[path = "../../fivetv/src/arabic.rs"]
pub mod arabic;
#[path = "../../tunflixblog/src/window.rs"]
mod window;
mod seasons;

use omnira_regional_video::{
    Guest,
    web::{self, Episode, Result, Web},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    protocol::{BookDetails, BookPage},
    templates::{media::Edition, playback::load_links},
};

struct Registration;
impl Web for Registration {
    const ID: &'static str = "org.omnira.ar.akwam";
    const KEY: &'static str = "akwam";
    const NAME: &'static str = "Akwam";
    const LANG: &'static str = "ar";
    const BASE: &'static str = "https://ak.sv";
    const INFO: &'static str =
        "تصفّح أفلام أكوام ومسلسلاته، واختر الحلقة من صفحة الموسم لعرض مصادر الفيديو المباشرة.";

    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("movies", "أحدث الأفلام"),
        ("series", "أحدث المسلسلات"),
        ("movies-29", "أفلام عربية"),
        ("series-29", "مسلسلات عربية"),
        ("movies-30", "أفلام أجنبية"),
        ("series-30", "مسلسلات أجنبية"),
        ("movies-31", "أفلام هندية"),
        ("series-31", "مسلسلات هندية"),
        ("movies-32", "أفلام تركية"),
        ("series-32", "مسلسلات تركية"),
        ("movies-33", "أفلام آسيوية"),
        ("series-33", "مسلسلات آسيوية"),
    ];
    fn list(section: &str, n: u32) -> Result<BookPage> {
        let path = if let Some((kind, number)) = section.split_once('-') {
            format!(
                "{kind}?section={number}&category=0&rating=0&year=0&language=0&formats=0&quality=0"
            )
        } else {
            section.to_string()
        };
        let mut url = format!("{}/{path}", Self::BASE);
        if n > 1 {
            url = web::query(&url, "page", &n.to_string())?;
        }
        cards(&url, Some(n + 1))
    }
    fn search(q: &str, n: u32) -> Result<BookPage> {
        if n != 1 {
            return Ok(web::empty());
        }
        cards(
            &web::query(&format!("{}/search", Self::BASE), "q", q)?,
            None,
        )
    }
    fn kind(path: &str) -> Result<&'static str> {
        match path.split_once('/') {
            Some(("movie", value)) if !value.is_empty() => Ok("movie"),
            Some(("series", value)) if !value.is_empty() => Ok("series"),
            _ => Err(Failure::InvalidResponse),
        }
    }
    fn playable(target: &str) -> bool {
        target.starts_with("movie/") || target.starts_with("episode/")
    }
    fn details(path: &str, html: &str) -> Result<BookDetails> {
        web::info::<Self>(
            path,
            html,
            &[
                ("h1.entry-title", ""),
                ("meta[name=description]", "content"),
                ("meta[property='og:image']", "content"),
            ],
            Some("div.font-size-16 a[href*='/genre/'], div.font-size-16 a[href*='/category/']"),
        )
    }
    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        if Self::kind(path)? == "movie" {
            watch(html)?;
            return web::film::<Self>(path, &Self::details(path, html)?.title);
        }
        let season = seasons::current(path, html)?;
        let mut choices = vec![];
        let mut seen = std::collections::BTreeMap::new();
        for row in web::rows(
            html,
            "#series-episodes a[href*='/episode/']",
            &[("", "href"), ("h2", ""), ("", "")],
            1024,
        )? {
            let (Some(url), Some(title)) = (
                web::field(&row, 0),
                web::field(&row, 1).or_else(|| web::field(&row, 2)),
            ) else {
                continue;
            };
            if arabic::blocked(title) || arabic::blocked(url) { continue; }
            arabic::compatible(season, arabic::season(title))?;
            let number = arabic::episode(title).or_else(|| {
                title.rsplit(|c: char| !c.is_numeric()).find(|s| !s.is_empty()).and_then(arabic::digits)
            });
            if let Some(mut ep) = web::episode::<Self>(url, title, number) {
                if !ep.target.starts_with("episode/") { return Err(Failure::Stale); }
                if let Some(old) = seen.insert(ep.target.clone(), ep.number) {
                    if old != ep.number { return Err(Failure::Stale); }
                    continue;
                }
                ep.season = season.map(|s| (s, format!("الموسم {s}")));
                choices.push(ep);
            }
        }
        choices.sort_by_key(|e| e.number.unwrap_or(u32::MAX));
        Ok(choices)
    }

    fn selection(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        if !(edition.work_kind == "movie" && target.starts_with("movie/")
            || edition.work_kind == "series" && target.starts_with("episode/"))
        {
            return Err(Failure::Permission);
        }
        load_links(req, edition, Self::NAME, |_, _, links| {
            let html = web::fetch::<Self>(&format!("{}/{target}", Self::BASE))?;
            let url = format!("{}/{}", Self::BASE, watch(&html)?);
            let player = web::fetch::<Self>(&url)?;
            web::html5(&url, &player, Self::NAME, Self::PLAYER, links)?;
            Ok(None)
        })
    }
}

fn watch(html: &str) -> Result<String> {
    // Only literal public watch controls on this site. A download page,
    // foreign redirect or locked control cannot stand in for the player.
    let selector = format!(
        "a.link-show[href]{0}, a[href*='/watch/']{0}", arabic::PUBLIC,
    );
    for row in web::rows(html, &selector, &[
        ("", "href"), ("", ""), ("", "data-premium"), ("", "data-locked"),
        ("", "aria-disabled"), ("", "data-protected"), ("", "data-expires"),
    ], 32)? {
        if row.iter().skip(2).any(Option::is_some)
            || web::field(&row, 1).is_some_and(arabic::blocked)
        {
            continue;
        }
        if let Some(route) = web::field(&row, 0).and_then(web::path::<Registration>)
            && !arabic::blocked(route) && !route.starts_with("download/")
            && !route.starts_with("series/") && !route.starts_with("episode/")
            && !route.starts_with("movie/")
        {
            return Ok(route.into());
        }
    }
    Err(Failure::Unavailable)
}
fn cards(url: &str, next: Option<u32>) -> Result<BookPage> {
    let html = web::fetch::<Registration>(url)?;
    let more = if let Some(n) = next {
        !web::rows(
            &html,
            &format!("a[rel=next], .pagination a[href$='page={n}']"),
            &[("", "href")],
            32,
        )?
        .is_empty()
    } else {
        false
    };
    web::catalog::<Registration>(
        &html,
        "div.col-lg-auto.col-md-4.col-6",
        &[
            ("a", "href"),
            ("h3.entry-title a", ""),
            ("img", "data-src"),
            ("h3.entry-title", ""),
            ("img", "src"),
        ],
        more,
    )
}

omnira_source_sdk::export_extended_source!(Guest<window::Catalogue, 4>);
