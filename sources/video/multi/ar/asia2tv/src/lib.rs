// SPDX-License-Identifier: Apache-2.0
//! Asia2tvProvider, re-3arabi a8fbff3a. Public controls only. The player
//! proposals carry no request headers and confer no third-party grant.
#[path = "../../fivetv/src/arabic.rs"]
pub mod arabic;
#[path = "../../egydead/src/sites.rs"]
pub mod sites;
mod watch;

use omnira_regional_video::{
    Guest,
    web::{self, Episode, Hosted, Result, Web},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    protocol::{BookDetails, BookPage},
    templates::media::Edition,
};

struct Registration;

const SECTIONS: &[(&str, &str)] = &[
    ("asian", "category/asian-drama"),
    ("korean", "category/asian-drama/korean"),
    ("japanese", "category/asian-drama/japanese"),
    ("movies", "category/asian-movies"),
    ("complete", "completed-dramas"),
];

fn series_or_film(path: &str) -> Result<&'static str> {
    let slug = arabic::route(path)?.trim_end_matches('/');
    if SECTIONS.iter().any(|(_, p)| *p == slug)
        || slug.split('/').any(|part| {
            matches!(
                part,
                "page"
                    | "watching"
                    | "author"
                    | "tag"
                    | "login"
                    | "account"
                    | "wp-admin"
                    | "members"
            )
        })
    {
        return Err(Failure::Permission);
    }
    if slug.starts_with("category/asian-movies/") {
        Ok("movie")
    } else {
        Ok("series")
    }
}

fn cards(body: &str, more: bool) -> Result<BookPage> {
    arabic::cards(
        body,
        "div.box-item",
        &[
            ("div.postmovie-photo a[href]", "href"),
            ("div.postmovie-photo a", "title"),
            ("div.image img", "src"),
            ("div.image img", "data-src"),
            ("", ""),
        ],
        more,
    )
}

impl Web for Registration {
    const ID: &'static str = "org.omnira.ar.asia2tv";
    const KEY: &'static str = "asia2tv";
    const NAME: &'static str = "Asia2TV 2";
    const LANG: &'static str = "ar";
    const BASE: &'static str = "https://ww1.asia2tv.pw";
    const INFO: &'static str = "تصفّح الدراما الآسيوية والأفلام واختر حلقة وخادمًا عامًا بموافقة منفصلة.";
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("asian", "الدراما الآسيوية"),
        ("korean", "دراما كورية"),
        ("japanese", "دراما يابانية"),
        ("movies", "أفلام آسيوية"),
        ("complete", "دراما مكتملة"),
    ];
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;

    fn list(section: &str, n: u32) -> Result<BookPage> {
        let (_, rail) = SECTIONS
            .iter()
            .find(|(key, _)| *key == section)
            .ok_or(Failure::Unsupported)?;
        let mut page = format!("{}/{rail}/", Self::BASE);
        if n > 1 {
            page.push_str(&format!("page/{n}/"));
        }
        let html = web::fetch::<Self>(&page)?;
        cards(&html, arabic::more(&html, n + 1)?)
    }

    fn search(query: &str, page: u32) -> Result<BookPage> {
        if page != 1 || arabic::blocked(query) {
            return Ok(web::empty());
        }
        let url = web::query(&format!("{}/", Self::BASE), "s", query)?;
        cards(&web::fetch::<Self>(&url)?, false)
    }

    fn catalog_path(path: &str) -> Result<&str> {
        arabic::route(path)
    }

    fn kind(path: &str) -> Result<&'static str> {
        series_or_film(path)
    }

    fn details(path: &str, html: &str) -> Result<BookDetails> {
        let meta = web::info::<Self>(
            path,
            html,
            &[
                ("h1 span.title", ""),
                ("div.getcontent p", ""),
                ("div.single-thumb-bg > img", "src"),
                ("meta[property='og:title']", "content"),
                ("meta[property='og:image']", "content"),
            ],
            Some("div.box-tags a"),
        )?;
        if arabic::blocked(&meta.title) || meta.genres.iter().any(|s| arabic::blocked(s)) {
            return Err(Failure::Permission);
        }
        Ok(meta)
    }

    fn episodes(path: &str, body: &str) -> Result<Vec<Episode>> {
        let meta = Self::details(path, body)?;
        let rows = web::rows(
            body,
            "div.loop-episode a[href]",
            &[("", "href"), ("div.titlepisode", "")],
            512,
        )?;
        if Self::kind(path)? == "movie" {
            if !rows.is_empty() {
                return Err(Failure::Stale);
            }
            let watch = watch::current(body)?;
            let mut film = arabic::film(
                web::path::<Self>(&watch).ok_or(Failure::Stale)?,
                &meta.title,
            )?;
            film[0].target.insert_str(0, "film/");
            web::route(&film[0].target)?;
            return Ok(film);
        }
        let mut group = arabic::Episodes::default();
        for row in rows {
            let (Some(href), Some(label)) = (web::field(&row, 0), web::field(&row, 1)) else {
                continue;
            };
            let Some(url) = arabic::url(href) else {
                continue;
            };
            let Some(n) = watch::number(label) else {
                continue;
            };
            let season = arabic::compatible(arabic::season(&meta.title), arabic::season(label))?;
            group.add(&url, label, season, n)?;
        }
        let mut episodes = group.finish();
        if episodes.is_empty() {
            return Err(Failure::Unavailable);
        }
        for item in &mut episodes {
            let number = item.number.ok_or(Failure::InvalidResponse)?;
            let season = item.season.as_ref().map_or(0, |season| season.0);
            item.target = format!("e{season}-{number}/{}", item.target);
            web::route(&item.target)?;
        }
        Ok(episodes)
    }

    fn playable(key: &str) -> bool {
        // Episodes::add checks the raw compact slug before binding the
        // visible coordinates. Final selection always requires the prefix.
        arabic::expand(key).is_ok_and(|path| {
            let item = watch::bound(&path).map_or(path.as_str(), |(_, _, slug)| slug);
            watch::watching(item) || Self::kind(item).is_ok()
        })
    }

    fn selection(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        watch::open(req, edition, target)
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 4>);
