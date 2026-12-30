// SPDX-License-Identifier: Apache-2.0
//! One independently installable EgyDead guest for the fixed public site.
//! The edition comes from a reviewed record, never a fuzzy title match.
#[path = "../../fivetv/src/arabic.rs"]
pub mod arabic;
mod seasons;
mod selected;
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
use std::collections::BTreeSet;

struct Registration;
struct Catalog;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    Film,
    Series,
    Season,
    Episode,
    Collection,
}

fn shape(raw: &str) -> Option<Shape> {
    arabic::route(raw).ok()?;
    let (section, slug) = raw.trim_end_matches('/').split_once('/')?;
    if slug.is_empty() || slug.contains('/') {
        return None;
    }
    match section.to_ascii_lowercase().as_str() {
        "film" | "films" | "movie" | "movies" => Some(Shape::Film),
        "series" | "serie" => Some(Shape::Series),
        "season" | "seasons" => Some(Shape::Season),
        "episode" | "episodes" => Some(Shape::Episode),
        "film-series" | "assembly" => Some(Shape::Collection),
        _ => None,
    }
}

fn detail(href: &str) -> Option<&str> {
    let h = href
        .strip_suffix("watch/")
        .or_else(|| href.strip_suffix("watch"))
        .filter(|s| s.ends_with('/'))
        .unwrap_or(href);
    let key = web::path::<Registration>(h)?;
    shape(key)?;
    Some(key)
}

const SECTIONS: &[(&str, &str)] = &[
    ("home", "h3"),
    ("movies", "movies"),
    ("shows", "Series"),
    ("episodes", "episodes"),
    ("seasons", "seasons"),
    ("international", "category/english-movies"),
    ("dubbed", "category/english-movies/english-movies-dubbed"),
    ("arabic", "category/افلام-عربي"),
    ("turkish", "category/افلام-تركية"),
    ("asian", "category/افلام-اسيوية"),
    ("anime", "category/افلام-انمي"),
    ("cartoons", "category/افلام-كرتون"),
    ("english-series", "series-category/english-series"),
    ("arabic-series", "series-category/arabic-series"),
    ("turkish-series", "series-category/turkish-series"),
    ("asian-series", "series-category/asian-series"),
    ("anime-series", "series-category/anime-series"),
    ("dubbed-series", "series-category/anime-series-dubbed"),
];

fn cards(url: &str, n: u32) -> Result<BookPage> {
    let html = web::fetch::<Registration>(url)?;
    let mut seen = BTreeSet::new();
    let mut page = web::empty();
    for row in web::rows(
        &html,
        "li.movieItem",
        &[
            ("a[href]", "href"),
            (".BottomTitle", ""),
            ("a", "title"),
            ("img", "alt"),
            ("a", ""),
            ("img", "data-src"),
            ("img", "src"),
            (".cat_name", ""),
            (".ribbon,.label", ""),
        ],
        512,
    )? {
        let Some(path) = web::field(&row, 0).and_then(detail) else {
            continue;
        };
        let Some(name) = (1..=4).find_map(|n| web::field(&row, n)) else {
            continue;
        };
        if arabic::blocked(name)
            || [7, 8]
                .into_iter()
                .filter_map(|i| web::field(&row, i))
                .any(arabic::blocked)
        {
            continue;
        }
        let Some(url) = arabic::url(path) else {
            continue;
        };
        let image = web::field(&row, 5).or_else(|| web::field(&row, 6));
        if let Some(item) = web::item::<Registration>(&url, name, image)
            && seen.insert(item.key.clone())
        {
            page.books.push(item);
        }
    }
    page.has_next_page = !page.books.is_empty()
        && (page.books.len() >= 18
            || !web::rows(
                &html,
                &format!(
                    ".pagination a.next, a.next.page-numbers, .pagination a[href*='/page/{}/']",
                    n.saturating_add(1)
                ),
                &[("", "href")],
                32,
            )?
            .is_empty());
    Ok(page)
}

impl Web for Registration {
    const ID: &'static str = "org.omnira.ar.egydead";
    const KEY: &'static str = "egydead";
    const NAME: &'static str = "EgyDead";
    const LANG: &'static str = "ar";
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const BASE: &'static str = "https://tv11.egydead.live";
    const INFO: &'static str = "تصفّح الأفلام والمواسم والحلقات المدبلجة والمترجمة. تحتاج خوادم التشغيل المنفصلة إلى موافقة مستقلة.";
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("home", "آخر الإضافات والمميّز"),
        ("movies", "أحدث الأفلام"),
        ("shows", "جميع المسلسلات"),
        ("episodes", "أحدث الحلقات"),
        ("seasons", "أحدث المواسم"),
        ("international", "أفلام أجنبية"),
        ("dubbed", "أفلام أجنبية مدبلجة"),
        ("arabic", "أفلام عربية"),
        ("turkish", "أفلام تركية"),
        ("asian", "أفلام آسيوية"),
        ("anime", "أفلام أنمي"),
        ("cartoons", "أفلام كرتون"),
        ("english-series", "مسلسلات أجنبية"),
        ("arabic-series", "مسلسلات عربية"),
        ("turkish-series", "مسلسلات تركية"),
        ("asian-series", "مسلسلات آسيوية وكورية"),
        ("anime-series", "مسلسلات أنمي"),
        ("dubbed-series", "مسلسلات أنمي مدبلجة"),
    ];

    fn catalog_path(raw: &str) -> Result<&str> {
        shape(raw).map(|_| raw).ok_or(Failure::InvalidResponse)
    }

    fn list(section: &str, n: u32) -> Result<BookPage> {
        if section == "home" && n != 1 {
            return Ok(web::empty());
        }
        let path = SECTIONS
            .iter()
            .find(|(id, _)| *id == section)
            .ok_or(Failure::Unsupported)?
            .1;
        let mut url = format!("{}/{path}/", Self::BASE);
        if n > 1 {
            url.push_str(&format!("page/{n}/"));
        }
        let mut page = cards(&url, n)?;
        if section == "home" {
            page.has_next_page = false;
        }
        Ok(page)
    }

    fn search(q: &str, n: u32) -> Result<BookPage> {
        let base = if n == 1 {
            format!("{}/", Self::BASE)
        } else {
            format!("{}/page/{n}/", Self::BASE)
        };
        cards(&web::query(&base, "s", q)?, n)
    }

    fn kind(path: &str) -> Result<&'static str> {
        match shape(path) {
            Some(Shape::Film) => Ok("movie"),
            Some(_) => Ok("series"),
            None => Err(Failure::InvalidResponse),
        }
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        let info = web::info::<Self>(
            path,
            body,
            &[
                (
                    ".singleTitle h1,.singleTitle em,h1.entry-title,.singleTitle",
                    "",
                ),
                (
                    "div.infoBox div.extra-content p, div.extra-content, .singleStory p, .story p",
                    "",
                ),
                (
                    ".singleThumbnail img,.single-thumbnail img,.Poster img",
                    "data-src",
                ),
                ("meta[property='og:title']", "content"),
                ("meta[property='og:image']", "content"),
            ],
            Some("div.LeftBox .genres a,.singleInfo .genres a"),
        )?;
        if arabic::blocked(&info.title) || info.genres.iter().any(|g| arabic::blocked(g)) {
            return Err(Failure::Permission);
        }
        Ok(info)
    }

    fn episodes(path: &str, body: &str) -> Result<Vec<Episode>> {
        let info = Self::details(path, body)?;
        match shape(path).ok_or(Failure::InvalidResponse)? {
            Shape::Film | Shape::Episode => arabic::film(path, &info.title),
            Shape::Collection => seasons::collection(body),
            Shape::Series | Shape::Season => seasons::episodes(path, &info.title, body),
        }
    }

    fn playable(key: &str) -> bool {
        if let Some(item) = key.strip_prefix("franchise/") {
            return arabic::expand(item).ok().as_deref().and_then(shape) == Some(Shape::Film);
        }
        matches!(
            arabic::expand(key).ok().as_deref().and_then(shape),
            Some(Shape::Film | Shape::Episode)
        )
    }

    fn selection(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        selected::open(req, edition, target)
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
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;

    fn list(id: &str, n: u32) -> Result<BookPage> {
        Registration::list(id, n)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_routes_only() {
        assert_eq!(
            detail("https://tv11.egydead.live/episodes/river-2/watch/"),
            Some("episodes/river-2/")
        );
        for path in [
            "/category/film/",
            "https://external.example.org/movie/river/",
            "/movie/river/?page=2",
            "/movie/%2e%2e/",
            "/episode/x/watch/admin",
        ] {
            assert_eq!(detail(path), None);
        }
        assert!(!Registration::playable("series/river"));
    }
}
