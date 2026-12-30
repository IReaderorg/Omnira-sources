// SPDX-License-Identifier: Apache-2.0
//! Independent public-page implementation for mehdigm-stream/ShahiidAnime.
//! Upstream attribution and scope are recorded in MIGRATIONS.md#regional-video-drafts.
use omnira_regional_video::arabic_anime as catalog;
use omnira_regional_video::{
    Guest,
    web::{self, Episode, Hosted, Result, Web},
};
use omnira_source_sdk::templates::playback::Links;
use omnira_source_sdk::{
    capabilities::Failure,
    protocol::{BookDetails, BookPage},
};

#[path = "../../animephoenix/src/mirrors.rs"]
pub mod mirrors;
use omnira_source_sdk::{content::{Page, Request}, templates::media::Edition};

struct Registration;
impl Web for Registration {
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const ID: &'static str = "org.omnira.ar.shahiidanime";
    const KEY: &'static str = "shahiidanime";
    const NAME: &'static str = "Shahiid Anime";
    const LANG: &'static str = "ar";
    const BASE: &'static str = "https://shahiid-anime.net";
    const INFO: &'static str =
        "تصفّح أفلام الأنمي والمسلسلات المدبلجة والمترجمة مع فصل الحلقات حسب النسخة.";

    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("home", "الرئيسية"),
        ("series", "الأنمي المترجم"),
        ("dubbed", "الأنمي المدبلج"),
        ("movies", "أفلام الأنمي"),
        ("latest", "أحدث الحلقات المترجمة"),
        ("latest-dubbed", "أحدث الحلقات المدبلجة"),
    ];
    fn list(section: &str, n: u32) -> Result<BookPage> {
        let dir = match section {
            "home" => "",
            "series" => "series/",
            "dubbed" => "seriesDubbed/",
            "movies" => "anime/",
            "latest" => "episodes/",
            "latest-dubbed" => "episodesDubbed/",
            _ => return Err(Failure::Unsupported),
        };
        let page = if n == 1 {
            String::new()
        } else {
            format!("page/{n}/")
        };
        cards(&format!("{}/{dir}{page}", Self::BASE), n)
    }
    fn search(q: &str, n: u32) -> Result<BookPage> {
        if n != 1 {
            return Ok(web::empty());
        }
        let mut results = cards(&web::query(&format!("{}/", Self::BASE), "s", q)?, n)?;
        results.has_next_page = false;
        Ok(results)
    }
    fn kind(path: &str) -> Result<&'static str> {
        let (kind, _) = catalog::target(path).ok_or(Failure::InvalidResponse)?;
        match kind.to_ascii_lowercase().as_str() {
            "series" | "seriesdubbed" | "episodes" | "episodesdubbed" | "seasons"
            | "seasonsdubbed" => Ok("anime"),
            "anime" => Ok("movie"),
            _ => Err(Failure::InvalidResponse),
        }
    }
    fn playable(path: &str) -> bool {
        catalog::target(path).is_some_and(|(kind, _)| {
            matches!(
                kind.to_ascii_lowercase().as_str(),
                "anime" | "episodes" | "episodesdubbed"
            )
        })
    }
    fn details(path: &str, html: &str) -> Result<BookDetails> {
        web::info::<Self>(
            path,
            html,
            &[
                ("h1", ""),
                ("meta[property='og:description']", "content"),
                ("meta[property='og:image']", "content"),
                ("meta[property='og:title']", "content"),
                (".head-s-movie-thumb img", "src"),
            ],
            Some("a[href*='series-cats'], a[href*='movies-cats'], a[href*='series_types']"),
        )
    }
    fn episode_page(
        req: &omnira_source_sdk::content::Request,
        html: &str,
    ) -> Result<omnira_source_sdk::content::Page> {
        let (route, _) = catalog::target(&req.work_key).ok_or(Failure::InvalidResponse)?;
        let season = if route.to_ascii_lowercase().ends_with("dubbed") {
            "seasonsDubbed"
        } else {
            "seasons"
        };
        catalog::season_page::<Self>(req, html, season)
    }
    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        let (route, _) = catalog::target(path).ok_or(Failure::InvalidResponse)?;
        if route.to_ascii_lowercase().ends_with("dubbed") {
            catalog::episodes::<Self>(
                path,
                html,
                "seasonsDubbed",
                "episodesDubbed",
                "a[href*='/episodesDubbed/'], a[href*='/episodesdubbed/']",
            )
        } else {
            catalog::episodes::<Self>(path, html, "seasons", "episodes", "a[href*='/episodes/']")
        }
    }
    fn resolve(page: &str, html: &str, links: &mut Links) -> Result<()> {
        catalog::player::<Self>(
            page,
            html,
            "iframe[src$='.mp4'], iframe[src$='.m3u8'], source[src]",
            &[("", "src"), ("", "title"), ("", "label")],
            links,
        )
    }

    fn selection(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        if Self::kind(target)? != edition.work_kind {
            return Err(Failure::Permission);
        }
        mirrors::selected::<Self>(req, edition, target, &[
            "iframe[src]",
            "iframe[data-src]",
            "[data-frameserver][data-url]",
            "[data-frameserver][data-link]",
        ])
    }
}
fn cards(url: &str, n: u32) -> Result<BookPage> {
    catalog::catalog::<Registration>(
        url,
        ".one-poster, article, .search-item",
        &[
            ("a[href]", "href"),
            ("h2,h3", ""),
            ("img", "data-src"),
            ("a[href]", "title"),
            ("img", "src"),
            ("img", "alt"),
        ],
        n,
    )
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 2>);
