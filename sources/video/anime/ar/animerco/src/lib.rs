// SPDX-License-Identifier: Apache-2.0
//! Independent public-page implementation for mehdigm-stream/Animerco (also re-3arabi).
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
    const ID: &'static str = "org.omnira.ar.animerco";
    const KEY: &'static str = "animerco";
    const NAME: &'static str = "Animerco";
    const LANG: &'static str = "ar";
    const BASE: &'static str = "https://jet.animerco.org";
    const INFO: &'static str =
        "تصفّح الأنمي والأفلام على أنيمركو واختر الحلقة لعرض روابط الفيديو المباشرة.";

    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("home", "الرئيسية"),
        ("animes", "الأنمي"),
        ("movies", "الأفلام"),
        ("latest", "أحدث الحلقات"),
    ];
    fn list(section: &str, n: u32) -> Result<BookPage> {
        let dir = match section {
            "home" => "",
            "latest" => "episodes/",
            "animes" => "animes/",
            "movies" => "movies/",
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
        let page = if n == 1 {
            String::new()
        } else {
            format!("page/{n}/")
        };
        cards(&web::query(&format!("{}/{page}", Self::BASE), "s", q)?, n)
    }
    fn kind(path: &str) -> Result<&'static str> {
        match catalog::target(path) {
            Some(("animes" | "episodes" | "seasons", _)) => Ok("anime"),
            Some(("movies", _)) => Ok("movie"),
            _ => Err(Failure::InvalidResponse),
        }
    }
    fn playable(path: &str) -> bool {
        matches!(catalog::target(path), Some(("episodes" | "movies", _)))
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
                ("img.wp-post-image", "src"),
            ],
            Some("nav.Nvgnrs a, .genres a, .genre a"),
        )
    }
    fn episode_page(
        req: &omnira_source_sdk::content::Request,
        html: &str,
    ) -> Result<omnira_source_sdk::content::Page> {
        catalog::season_page::<Self>(req, html, "seasons")
    }
    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        catalog::episodes::<Self>(
            path,
            html,
            "seasons",
            "episodes",
            ".episodes-lists a[href], .episodes-list a[href], .episode-list a[href], .season-episodes a[href], .episodes-container a[href], .episode-container a[href], #episodes-list a[href], [data-episodes-list] a[href]",
        )
    }
    fn resolve(page: &str, html: &str, links: &mut Links) -> Result<()> {
        catalog::player::<Self>(
            page,
            html,
            "#playeroptions [data-file], .player-options [data-file], .server-list [data-file], .servers [data-file]",
            &[("", "data-file"), ("", "title"), ("", "data-quality")],
            links,
        )
    }

    fn selection(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        if Self::kind(target)? != edition.work_kind {
            return Err(Failure::Permission);
        }
        mirrors::selected::<Self>(req, edition, target, &[
            "#player iframe",
            "#playeroptions iframe",
            ".player-container iframe",
            ".video-player iframe",
            ".player-embed iframe",
            "#playeroptions [data-embed-url]",
            "#playeroptions [data-player-url]",
            "#playeroptions [data-server-url]",
        ])
    }
}
fn cards(url: &str, n: u32) -> Result<BookPage> {
    catalog::catalog::<Registration>(
        url,
        "a[href*='/animes/'], a[href*='/episodes/'], a[href*='/seasons/'], a[href*='/movies/']",
        &[
            ("", "href"),
            ("h2,h3,h4,.title,.name", ""),
            ("img", "data-src"),
            ("", "title"),
            ("img", "src"),
            ("img", "alt"),
        ],
        n,
    )
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 4>);
