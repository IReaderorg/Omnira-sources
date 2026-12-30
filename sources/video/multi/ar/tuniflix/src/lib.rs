// SPDX-License-Identifier: Apache-2.0
//! Public Tuniflix listings and explicitly selected server controls.
//! Code references and rights limitations in NOTICE.
#[path = "../../fivetv/src/arabic.rs"]
pub mod arabic;
mod coordinates;
mod player;
mod seasons;
#[path = "../../egydead/src/sites.rs"]
pub mod sites;

use omnira_regional_video::{
    Guest, Site,
    web::{self, Episode, Hosted, Result, Web},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    protocol::{BookDetails, BookPage},
    templates::media::Edition,
};

struct Registration;
struct Catalog;

fn cards(html: &str, next: Option<u32>) -> Result<BookPage> {
    let mut page = web::empty();
    let mut seen = std::collections::BTreeSet::new();
    for row in web::rows(
        html,
        "article.TPost.B",
        &[
            ("a[href]", "href"),
            (".Title", ""),
            (".Image img", "data-src"),
            (".Image img", "src"),
            (".TpTv", ""),
            ("", ""),
        ],
        256,
    )? {
        let (Some(url), Some(name)) = (
            web::field(&row, 0).and_then(arabic::url),
            web::field(&row, 1),
        ) else {
            continue;
        };
        // An ambiguous title card must not become a film selection.
        if arabic::blocked(name)
            || web::field(&row, 5).is_some_and(arabic::blocked)
            || web::field(&row, 4).is_some_and(|s| s.to_ascii_lowercase().contains("serie"))
                && !url.contains("/serie/")
        {
            continue;
        }
        let cover = web::field(&row, 2).or_else(|| web::field(&row, 3));
        if let Some(item) = web::item::<Registration>(&url, name, cover)
            && seen.insert(item.key.clone())
        {
            page.books.push(item);
        }
    }
    if let Some(n) = next {
        let selector = format!("a[rel='next'], a[href$='/page/{n}'], a[href$='/page/{n}/']");
        page.has_next_page =
            !page.books.is_empty() && !web::rows(html, &selector, &[("", "href")], 16)?.is_empty();
    }
    Ok(page)
}

impl Web for Registration {
    const ID: &'static str = "org.omnira.ar.tuniflix";
    const KEY: &'static str = "tuniflix";
    const NAME: &'static str = "Tuni flix";
    const LANG: &'static str = "ar";
    const BASE: &'static str = "https://tuniflix.site";
    const INFO: &'static str = "تصفّح الأفلام والمسلسلات واختر الموسم والحلقة وخادمًا عامًا متاحًا.";
    const STEPS: Option<web::steps::Handler> = Some(player::stepped);

    fn needs_steps(target: &str) -> bool {
        player::landing(target).is_some()
    }

    fn step_path(target: &str, path: &str) -> bool {
        player::landing(target).as_deref() == Some(path) || player::wrapper(path)
    }

    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("movies", "أفلام"),
        ("series", "مسلسلات"),
        ("tunisian-movies", "أفلام تونسية"),
        ("arabic-movies", "أفلام عربية"),
        ("turkish-series", "مسلسلات تركية"),
    ];

    fn list(key: &str, page: u32) -> Result<BookPage> {
        let route = match key {
            "movies" | "series" => key.to_owned(),
            "tunisian-movies" | "arabic-movies" | "turkish-series" => format!("tg/{key}"),
            _ => return Err(Failure::Unsupported),
        };
        let html = web::fetch::<Self>(&format!("{}/{route}/page/{page}", Self::BASE))?;
        cards(&html, page.checked_add(1))
    }

    fn search(query: &str, page: u32) -> Result<BookPage> {
        if page != 1 || arabic::blocked(query) {
            return Ok(web::empty());
        }
        let url = web::query(&format!("{}/", Self::BASE), "s", query)?;
        cards(&web::fetch::<Self>(&url)?, None)
    }

    fn catalog_path(path: &str) -> Result<&str> {
        arabic::route(path)
    }

    fn kind(raw: &str) -> Result<&'static str> {
        let path = arabic::route(raw)?.trim_end_matches('/');
        if path.split('/').any(|s| {
            matches!(
                s,
                "page"
                    | "tag"
                    | "tg"
                    | "feed"
                    | "category"
                    | "wp-content"
                    | "wp-json"
                    | "author"
                    | "admin"
                    | "members"
            )
        }) {
            return Err(Failure::Permission);
        }
        if let Some(slug) = path.strip_prefix("serie/") {
            if slug.is_empty() || slug.contains('/') {
                return Err(Failure::InvalidResponse);
            }
            return Ok("series");
        }
        if matches!(path, "movies" | "series" | "serie") || path.matches('/').count() > 1 {
            return Err(Failure::InvalidResponse);
        }
        Ok("movie")
    }

    fn details(path: &str, html: &str) -> Result<BookDetails> {
        let info = web::info::<Self>(
            path,
            html,
            &[
                ("h1.Title", ""),
                (".Description p", ""),
                (".Image img.TPostBg", "src"),
                ("meta[property='og:title']", "content"),
                (".Image img", "src"),
            ],
            Some(".Tags a"),
        )?;
        if arabic::blocked(&info.title) || info.genres.iter().any(|s| arabic::blocked(s)) {
            return Err(Failure::Permission);
        }
        Ok(info)
    }

    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        let info = Self::details(path, html)?;
        if Self::kind(path)? == "series" {
            return seasons::entries(&info.title, html);
        }
        if !web::rows(html, ".SeasonBx", &[("", "id")], 32)?.is_empty() {
            return Err(Failure::Stale);
        }
        let mut items = arabic::film(path, &info.title)?;
        for item in &mut items {
            item.target = format!("film/{}", item.target);
        }
        Ok(items)
    }

    fn playable(target: &str) -> bool {
        // arabic::film and Episodes::add compact public paths before they
        // acquire their typed coordinate. The final key is checked on open.
        arabic::expand(target).is_ok()
    }

    fn selection(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        player::open(req, edition, target)
    }
}

impl Site for Catalog {
    const ID: &'static str = Registration::ID;
    const NAME: &'static str = Registration::NAME;
    const LANG: &'static str = Registration::LANG;
    const BASE: &'static str = Registration::BASE;
    const INFO: &'static str = Registration::INFO;
    const LISTS: &'static [(&'static str, &'static str)] = Registration::LISTS;
    const HTML: bool = true;
    const PLAYBACK_STEPS: bool = true;
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;

    fn list(key: &str, n: u32) -> Result<BookPage> {
        Registration::list(key, n)
    }
    fn search(q: &str, n: u32) -> Result<BookPage> {
        Registration::search(q, n)
    }
    fn kind(path: &str) -> Result<&'static str> {
        Registration::kind(path)
    }
    fn details(path: &str) -> Result<BookDetails> {
        Hosted::<Registration>::details(path)
    }
    fn episodes(req: &Request) -> Result<Page> {
        seasons::page(req)
    }
    fn links(req: &Request, handle: &str, key: &str) -> Result<Page> {
        Hosted::<Registration>::links(req, handle, key)
    }
}

omnira_source_sdk::export_extended_source!(Guest<Catalog, 3>);
