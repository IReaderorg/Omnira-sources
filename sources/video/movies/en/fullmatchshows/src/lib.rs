// SPDX-License-Identifier: Apache-2.0
//! Public, completed match posts only. An optional league is requested
//! only when selected. A post with no approved players is unavailable.
#[path = "../../../../multi/ar/egibest/src/choices.rs"]
pub mod choices;
mod player;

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

struct FullMatchShows;
const LINK: &str = "h4.entry-title a,h2.post-title a,.entry-title a";
const IMAGE: &str = ".post-thumb img,.entry-media img,a.post-thumb img";

fn excluded(label: &str) -> bool {
    label
        .to_ascii_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .any(|w| {
            matches!(
                w,
                "premium"
                    | "subscription"
                    | "adults"
                    | "adult"
                    | "trailer"
                    | "preview"
                    | "live"
                    | "livetv"
                    | "nsfw"
                    | "xxx"
                    | "drm"
            )
        })
}

fn page(url: &str, more: bool) -> Result<BookPage> {
    let body = web::fetch::<FullMatchShows>(url)?;
    let mut list = web::catalog::<FullMatchShows>(
        &body,
        "article.bloglo-article,ul#posts-container li.post-item",
        &[
            (LINK, "href"),
            (LINK, ""),
            (IMAGE, "data-src"),
            (LINK, "title"),
            (IMAGE, "src"),
        ],
        more,
    )?;
    list.books.retain(|item| player::full(&item.title));
    list.has_next_page &= !list.books.is_empty();
    Ok(list)
}

impl Web for FullMatchShows {
    const ID: &'static str = "org.omnira.en.fullmatchshows";
    const KEY: &'static str = "fullmatchshows";
    const NAME: &'static str = "FullMatchShows";
    const LANG: &'static str = "en";
    const BASE: &'static str = "https://fullmatchshows.com";
    const INFO: &'static str =
        "Browse recorded match posts and choose a permitted public replay. No live channels.";
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("latest", "Latest matches"),
        ("premier-league", "England – Premier League"),
        ("championship", "England – Championship"),
        ("fa-cup", "England – FA Cup"),
        ("carabao-cup", "England – Carabao Cup"),
        ("la-liga", "Spain – La Liga"),
        ("copa-del-rey", "Spain – Copa del Rey"),
        ("serie-a", "Italy – Serie A"),
        ("coppa-italia", "Italy – Coppa Italia"),
        ("dfb-pokal", "Germany – DFB Pokal"),
        ("bundesliga", "Germany – Bundesliga"),
        ("eredivisie", "Netherlands – Eredivisie"),
        ("champions-league", "Europe – Champions League"),
        ("europa-league", "Europe – Europa League"),
        ("nations-league", "Europe – Nations League"),
        ("super-cup", "Europe – Super Cup"),
        ("friendly-match", "International – Friendly matches"),
        ("club-friendlies", "International – Club friendlies"),
        (
            "world-cup-qualifiers",
            "International – World Cup qualifiers",
        ),
        ("africa-cup", "Africa Cup"),
        ("liga-portugal", "Liga Portugal"),
        ("saudi-pro-league", "Saudi Pro League"),
        ("turkish-super-lig", "Turkish Super Lig"),
    ];

    fn list(section: &str, n: u32) -> Result<BookPage> {
        if section == "latest" {
            return if n == 1 {
                page(&format!("{}/", Self::BASE), true)
            } else {
                page(&format!("{}/page/{n}/", Self::BASE), true)
            };
        }
        if !Self::LISTS.iter().any(|(id, _)| *id == section) {
            return Err(Failure::Permission);
        }
        if n != 1 {
            return Ok(web::empty());
        }
        page(&format!("{}/leagues/{section}/", Self::BASE), false)
    }

    fn search(q: &str, n: u32) -> Result<BookPage> {
        if excluded(q) {
            return Ok(web::empty());
        }
        let suffix = if n > 1 {
            format!("page/{n}/")
        } else {
            String::new()
        };
        let first = web::query(&format!("{}/{suffix}", Self::BASE), "s", q)?;
        let found = page(&first, true)?;
        if !found.books.is_empty() || q.contains(['.', '/', '%', '#', '?', '\\']) {
            return Ok(found);
        }
        let term = first
            .split_once("?s=")
            .map(|(_, v)| v)
            .filter(|v| !v.is_empty() && !v.contains(['/', '&', '#', '?', '\\']))
            .ok_or(Failure::InvalidResponse)?;
        page(&format!("{}/search/{term}/{suffix}", Self::BASE), true)
    }

    fn kind(path: &str) -> Result<&'static str> {
        let path = web::route(path)?;
        if excluded(path)
            || path.split('/').any(|s| {
                matches!(
                    s,
                    "search"
                        | "leagues"
                        | "page"
                        | "tag"
                        | "author"
                        | "wp-json"
                        | "player"
                        | "embed"
                        | "redirect"
                        | "goto"
                        | "category"
                        | "ads"
                )
            })
        {
            return Err(Failure::Permission);
        }
        Ok("movie")
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        let item = web::info::<Self>(
            path,
            body,
            &[
                ("h1.entry-title", ""),
                ("div.entry-content p", ""),
                ("meta[property='og:image']", "content"),
                ("h1.post-title.entry-title", ""),
                (
                    "article .entry-media img,figure.single-featured-image img,.post-thumb img",
                    "src",
                ),
            ],
            Some("a[rel=tag],.entry-tags a,div.post-bottom-meta.post-bottom-tags a"),
        )?;
        if !player::full(&item.title) || item.genres.iter().any(|v| excluded(v)) {
            return Err(Failure::Permission);
        }
        Ok(item)
    }

    fn episodes(path: &str, body: &str) -> Result<Vec<Episode>> {
        web::film::<Self>(path, &Self::details(path, body)?.title)
    }

    fn playable(target: &str) -> bool {
        Self::kind(target).is_ok()
    }

    fn selection(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        player::selected(req, edition, target)
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<FullMatchShows>, 3>);
