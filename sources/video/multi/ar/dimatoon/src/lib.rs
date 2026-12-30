// SPDX-License-Identifier: Apache-2.0
//! Independent public-page implementation for re-3arabi/dima-toon.
//! Upstream attribution and scope are recorded in MIGRATIONS.md#regional-video-drafts.
#[path = "../../fivetv/src/arabic.rs"]
pub mod arabic;
#[path = "../../../id/indomax/src/player_reference.rs"]
pub mod reference;
#[path = "../../../id/indomax/src/controls.rs"]
pub mod controls;

fn excluded(value: &str) -> bool {
    arabic::blocked(value) || value.to_ascii_lowercase()
        .split(|ch: char| !ch.is_alphanumeric()).any(|s| matches!(s, "vip" | "premium" | "locked" | "private"))
}

use omnira_source_sdk::{content::{Page, Request}, templates::media::Edition};
use omnira_regional_video::{
    Guest,
    web::{self, Episode, Hosted, Result, Web},
};
use omnira_source_sdk::{
    capabilities::Failure,
    protocol::{BookDetails, BookPage},
};

struct Registration;
impl Web for Registration {
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const ID: &'static str = "org.omnira.ar.dimatoon";
    const KEY: &'static str = "dimatoon";
    const NAME: &'static str = "Dima Toon";
    const LANG: &'static str = "ar";
    const BASE: &'static str = "https://www.dima-toon.com";
    const INFO: &'static str = "ابحث عن المسلسلات الكرتونية وتصفّح أحدث الحلقات من موقع ديما تون.";

    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("series", "المسلسلات المضافة حديثًا"),
        ("latest", "الحلقات المضافة حديثًا"),
    ];
    const PLAYER: &'static str = "video.easy-video-player";
    fn list(section: &str, n: u32) -> Result<BookPage> {
        if n != 1 {
            return Ok(web::empty());
        }
        let selector = match section {
            "series" => "#cartoon-list div.cartoon-item a[href]",
            "latest" => "#cartoon-episodes-container div.episode-card a[href]",
            _ => return Err(Failure::Unsupported),
        };
        let html = web::fetch::<Self>(&format!("{}/", Self::BASE))?;
        web::catalog::<Self>(
            &html,
            selector,
            &[("", "href"), ("p, .episode-title", ""), ("img", "src")],
            false,
        )
    }
    fn search(q: &str, n: u32) -> Result<BookPage> {
        if n != 1 {
            return Ok(web::empty());
        }
        let html = web::fetch::<Self>(&web::query(&format!("{}/", Self::BASE), "s", q)?)?;
        web::catalog::<Self>(
            &html,
            "article.eael-grid-post",
            &[
                ("a.eael-grid-post-link", "href"),
                ("a.eael-grid-post-link", ""),
                ("img", "data-lazy-src"),
                ("img", "alt"),
                ("img", "src"),
            ],
            false,
        )
    }
    fn kind(path: &str) -> Result<&'static str> {
        if Self::playable(path) {
            Ok("movie")
        } else if path.contains('/') && !path.starts_with("page/") {
            Ok("series")
        } else {
            Err(Failure::InvalidResponse)
        }
    }
    fn playable(path: &str) -> bool {
        path.strip_prefix("cartoon-episode/")
            .is_some_and(|slug| !slug.trim_end_matches('/').is_empty())
    }
    fn details(path: &str, html: &str) -> Result<BookDetails> {
        if Self::playable(path) {
            web::info::<Self>(
                path,
                html,
                &[
                    ("h1.xpro-post-title", ""),
                    ("div.elementor-element-024e1d8", ""),
                    ("div.elementor-element-e7ee95b img", "src"),
                    ("title", ""),
                ],
                None,
            )
        } else {
            web::info::<Self>(
                path,
                html,
                &[
                    ("h1.anime-title", ""),
                    ("div.brief-story p", ""),
                    ("div.cartoon-image img", "src"),
                ],
                None,
            )
        }
    }
    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        if Self::playable(path) {
            if web::rows(
                html,
                "video.easy-video-player > source[src]",
                &[("", "src")],
                64,
            )?
            .is_empty()
            {
                return Err(Failure::Unavailable);
            }
            return web::film::<Self>(path, &Self::details(path, html)?.title);
        }
        let mut episodes = vec![];
        for row in web::rows(
            html,
            "div.episodes-grid div.episode-box a[href]",
            &[("", "href"), ("", "")],
            512,
        )? {
            let (Some(url), Some(title)) = (web::field(&row, 0), web::field(&row, 1)) else {
                continue;
            };
            let n = title.split_whitespace().last().and_then(|v| v.parse().ok());
            if let Some(ep) = web::episode::<Self>(url, title, n) {
                episodes.push(ep);
            }
        }
        episodes.reverse();
        Ok(episodes)
    }

    fn selection(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        if req.extraction()?.1.is_some() || !matches!(edition.work_kind, "movie" | "series")
            || !Self::playable(target) || excluded(target)
        {
            return Err(Failure::Permission);
        }
        let page = format!("{}/{target}", Self::BASE);
        let body = web::fetch::<Self>(&page)?;
        let slug = target.replace(['-', '_', '/'], " ");
        for row in web::rows(&body, "h1.xpro-post-title, title", &[("", "")], 4)? {
            if let Some(title) = web::field(&row, 0) {
                if excluded(title) { return Err(Failure::Permission); }
                arabic::compatible(arabic::episode(&slug), arabic::episode(title))?;
                arabic::compatible(arabic::season(&slug), arabic::season(title))?;
            }
        }
        let tracks = controls::page_offers(&body, &page, Self::NAME, edition, Self::PLAYER, true, &[])?;
        omnira_regional_video::routing::selected(req, edition, Self::NAME, tracks)
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 3>);
