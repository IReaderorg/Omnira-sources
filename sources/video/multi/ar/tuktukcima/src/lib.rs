// SPDX-License-Identifier: Apache-2.0
//! Independent public-page implementation for mehdigm-stream/TukTukcima (also re-3arabi).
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

const FRAMES: &[&str] = &[
    "iframe#main-video-frame[src]", ".player iframe[src]", ".VideoPlayer iframe[src]",
    ".play-box iframe[src]", "iframe[data-src]", "iframe[src*='/embed/']",
];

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
    const ID: &'static str = "org.omnira.ar.tuktukcima";
    const KEY: &'static str = "tuktukcima";
    const NAME: &'static str = "TukTukCima";
    const LANG: &'static str = "ar";
    const BASE: &'static str = "https://tuktukcinemas.com";
    const INFO: &'static str =
        "البحث في أفلام ومسلسلات توك توك سينما واختيار الحلقة من القائمة المتاحة على الصفحة.";

    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("home", "الرئيسية"),
        ("latest", "المضاف حديثاً"),
        ("movies", "أحدث الأفلام"),
        ("series", "أحدث الحلقات"),
        ("anime", "أنمي"),
    ];
    fn list(section: &str, n: u32) -> Result<BookPage> {
        let path = match section {
            "home" if n == 1 => return catalog(&format!("{}/main/", Self::BASE), None, 2),
            "home" => "main",
            "latest" => "recent",
            "movies" => "category/movies-2",
            "series" => "category/series-1",
            "anime" => "category/anime-6",
            _ => return Err(Failure::Unsupported),
        };
        catalog(&format!("{}/{path}/page/{n}", Self::BASE), None, n + 1)
    }
    fn search(q: &str, n: u32) -> Result<BookPage> {
        let path = if n == 1 {
            String::new()
        } else {
            format!("page/{n}/")
        };
        let link = web::query(&format!("{}/{path}", Self::BASE), "s", q)?;
        catalog(&link, Some(q), n + 1)
    }
    fn kind(path: &str) -> Result<&'static str> {
        match path.split_once('/') {
            Some(("movie" | "movies", slug)) if !slug.is_empty() => Ok("movie"),
            Some(("series" | "show" | "episode" | "episodes", slug)) if !slug.is_empty() => {
                Ok("series")
            }
            _ => Err(Failure::InvalidResponse),
        }
    }
    fn playable(path: &str) -> bool {
        Self::kind(path).is_ok() && !path.starts_with("series/") && !path.starts_with("show/")
    }
    fn details(path: &str, html: &str) -> Result<BookDetails> {
        web::info::<Self>(
            path,
            html,
            &[
                ("h1.post-title, h1.entry-title, .single-title, h1", ""),
                (
                    ".story p, .story, .Story, .description, .Description, .single-description, [itemprop=description]",
                    "",
                ),
                ("meta[property='og:image']", "content"),
                ("meta[property='og:title']", "content"),
                (
                    ".MainSingle .image img, .movie-poster img, img.wp-post-image",
                    "src",
                ),
            ],
            None,
        )
    }
    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        if Self::playable(path) {
            let info = Self::details(path, html)?;
            if excluded(&info.title) { return Err(Failure::Permission); }
            let edition = if Self::kind(path)? == "movie" { Edition::movie() } else { Edition::series() };
            controls::page_offers(html, &info.key, Self::NAME, edition, Self::PLAYER, false, FRAMES)?;
            return web::film::<Self>(path, &info.title);
        }
        let selector = "a.SeriesEpisodeCard, .SeriesEpisodesGrid a, .EpisodesList a, .episodes-list a, .SeriesEpisodeCard a";
        let mut entries = vec![];
        for row in web::rows(
            html,
            selector,
            &[
                ("", "href"),
                ("", "data-url"),
                ("", "data-href"),
                (".title, .Title, h2, h3", ""),
                ("", "title"),
                ("", ""),
                ("", "data-season"),
                ("", "data-episode"),
            ],
            1024,
        )? {
            let Some(url) = (0..=2)
                .find_map(|i| web::field(&row, i))
                .and_then(web::path::<Self>)
            else {
                continue;
            };
            if !url.starts_with("episode/") && !url.starts_with("episodes/") {
                continue;
            }
            let Some(title) = (3..=5).find_map(|i| web::field(&row, i)) else {
                continue;
            };
            let season = web::field(&row, 6)
                .and_then(|s| s.parse().ok())
                .or_else(|| ordinal(title, &["الموسم", "موسم", "season"]));
            let number = web::field(&row, 7)
                .and_then(|s| s.parse().ok())
                .or_else(|| ordinal(title, &["الحلقة", "حلقة", "episode", "ep"]));
            if let Some(mut ep) = web::episode::<Self>(url, title, number) {
                ep.season = season
                    .filter(|n| *n != 0)
                    .map(|s| (s, format!("الموسم {s}")));
                entries.push(ep);
            }
        }
        if entries.iter().all(|e| e.number.is_some()) {
            entries.sort_by_key(|e| (e.season.as_ref().map(|s| s.0), e.number));
        }
        Ok(entries)
    }

    fn selection(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        if req.extraction()?.1.is_some() || edition.work_kind != Self::kind(target)?
            || !Self::playable(target) || excluded(target)
        {
            return Err(Failure::Permission);
        }
        let page = format!("{}/{target}", Self::BASE);
        let body = web::fetch::<Self>(&page)?;
        let slug = target.replace(['-', '_', '/'], " ");
        for row in web::rows(&body, "h1.post-title, h1.entry-title, .single-title, h1", &[("", "")], 4)? {
            if let Some(title) = web::field(&row, 0) {
                if excluded(title) { return Err(Failure::Permission); }
                arabic::compatible(arabic::episode(&slug), arabic::episode(title))?;
                arabic::compatible(arabic::season(&slug), arabic::season(title))?;
            }
        }
        let tracks = controls::page_offers(&body, &page, Self::NAME, edition, Self::PLAYER, false, FRAMES)?;
        omnira_regional_video::routing::selected(req, edition, Self::NAME, tracks)
    }
}
use web::ordinal;
fn catalog(url: &str, q: Option<&str>, n: u32) -> Result<BookPage> {
    let html = web::fetch::<Registration>(url)?;
    let next = !web::rows(
        &html,
        &format!("a[rel=next], a.next[href], .pagination a[href$='/page/{n}/']"),
        &[("", "href")],
        32,
    )?
    .is_empty();
    let mut page = web::catalog::<Registration>(
        &html,
        "li.Small--Box, div.Block--Item, li.AsidePost, li.Slides--Item, .MovieItem, .Movie--Item, .MovieList li, .MoviesList li, .SeriesPosterCard, article.post, article[class*=movie], article[class*=series]",
        &[
            ("a", "href"),
            (".title, .Title, h2, h3, .MovieTitle", ""),
            ("img", "data-src"),
            ("a", "title"),
            ("img", "src"),
            ("img", "alt"),
        ],
        next,
    )?;
    if let Some(q) = q {
        let q = q.to_lowercase();
        page.books.retain(|item| {
            let title = item.title.to_lowercase();
            q.split_whitespace().all(|term| title.contains(term))
        });
        page.has_next_page &= !page.books.is_empty();
    }
    Ok(page)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn uses_only_labeled_season_and_episode_numbers() {
        let label = "عرض 2026 الموسم ٢ الحلقة ۱۴";
        assert_eq!(ordinal(label, &["الموسم"]), Some(2));
        assert_eq!(ordinal(label, &["الحلقة"]), Some(14));
        assert_eq!(ordinal("عرض 2026", &["الحلقة"]), None);
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 2>);
