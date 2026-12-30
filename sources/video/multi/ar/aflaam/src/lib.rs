// SPDX-License-Identifier: Apache-2.0
//! Independent public-page implementation for cs-ar/Aflaam (also re-3arabi).
//! Upstream attribution and scope are recorded in MIGRATIONS.md#regional-video-drafts.
use omnira_regional_video::{
    Guest,
    web::{self, Episode, Hosted, Result, Web, steps},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    templates::{media::Edition, playback::{Links, load_links}},
    protocol::{BookDetails, BookPage},
};

struct Registration;
impl Web for Registration {
    const ID: &'static str = "org.omnira.ar.aflaam";
    const KEY: &'static str = "aflaam";
    const NAME: &'static str = "Aflaam";
    const LANG: &'static str = "ar";
    const BASE: &'static str = "https://aflaam.com";
    const INFO: &'static str =
        "أفلام ومسلسلات من أفلام. اختر الحلقة لعرض جودات الفيديو المتاحة مباشرة.";

    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("foreign", "أفلام أجنبية"),
        ("arabic", "أفلام عربية"),
        ("indian", "أفلام هندية"),
        ("series", "مسلسلات"),
    ];
    const PLAYER: &'static str = "video#player";
    const STEPS: Option<steps::Handler> = Some(stepped);

    fn step_path(target: &str, path: &str) -> bool {
        web::route(path).is_ok() && (path == target || !Self::playable(path)
            || path.strip_prefix(target.trim_end_matches('/')).is_some_and(|v| v.starts_with('/')))
    }

    fn list(id: &str, page: u32) -> Result<BookPage> {
        let section = match id {
            "foreign" => "search?section=2",
            "arabic" => "search?section=1",
            "indian" => "search?section=3",
            "series" => "series",
            _ => return Err(Failure::Unsupported),
        };
        let mut url = format!("{}/{section}", Self::BASE);
        if page > 1 {
            url = web::query(&url, "page", &page.to_string())?;
        }
        cards(&web::fetch::<Self>(&url)?, true)
    }
    fn search(q: &str, page: u32) -> Result<BookPage> {
        if page != 1 {
            return Ok(web::empty());
        }
        let url = web::query(&format!("{}/search", Self::BASE), "q", q)?;
        cards(&web::fetch::<Self>(&url)?, false)
    }
    fn kind(path: &str) -> Result<&'static str> {
        match path.split_once('/') {
            Some(("movie", slug)) if !slug.is_empty() => Ok("movie"),
            Some(("series", slug)) if !slug.is_empty() => Ok("series"),
            _ => Err(Failure::InvalidResponse),
        }
    }
    fn playable(path: &str) -> bool {
        Self::kind(path).is_ok() || path.starts_with("episode/")
    }
    fn details(path: &str, html: &str) -> Result<BookDetails> {
        web::info::<Self>(
            path,
            html,
            &[
                ("h1.font-size-44", ""),
                ("#movie-tab-2 div.widget-body > p", ""),
                ("a.movie-poster > img", "src"),
            ],
            Some("a.movie-category"),
        )
    }
    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        if Self::kind(path)? == "movie" {
            let title = Self::details(path, html)?.title;
            return web::film::<Self>(path, &title);
        }
        let mut episodes = vec![];
        for row in web::rows(
            html,
            "#movie-tab-1 div.entry-box-3",
            &[
                ("a", "href"),
                ("h3.entry-title", ""),
                ("span.font-size-50", ""),
            ],
            512,
        )? {
            let number = web::field(&row, 2).and_then(|v| v.parse().ok());
            if let Some(url) = web::field(&row, 0)
                && let Some(ep) =
                    web::episode::<Self>(url, web::field(&row, 1).unwrap_or_default(), number)
            {
                episodes.push(ep);
            }
        }
        episodes.reverse();
        Ok(episodes)
    }
    fn resolve(_: &str, html: &str, links: &mut Links) -> Result<()> {
        // This call can follow one explicit watch link. Each player advertises
        // its own renditions. Never fan out to unrelated mirrors.
        web::watch::<Self>(html, "div.qualities a.link-show[href]", links)
    }
}
fn stepped(
    req: &Request, edition: Edition<'_>, target: &str, pages: &mut steps::Pages,
) -> Result<Page> {
    let kind = if target.starts_with("episode/") {
        "series"
    } else {
        Registration::kind(target)?
    };
    if edition.work_kind != kind || req.extraction()?.1.is_some() {
        return Err(Failure::Permission);
    }
    load_links(req, edition, Registration::NAME, |_, _, links| {
        steps::qualities::<Registration>(pages, target, "div.qualities a.link-show[href]", links)?;
        Ok(None)
    })
}

fn cards(html: &str, paginate: bool) -> Result<BookPage> {
    let next = paginate
        && !web::rows(
            html,
            "a[rel=next], .pagination .next a, .pagination a[href*='page=']",
            &[("", "href")],
            64,
        )?
        .is_empty();
    web::catalog::<Registration>(
        html,
        "div.item",
        &[
            ("a.box", "href"),
            ("h3.entry-title", ""),
            ("picture > img", "src"),
        ],
        next,
    )
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 2>);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quality_pages_do_not_switch_work_or_episode() {
        let selected = "episode/show-s2e3";
        for path in [selected, "quality/1080", "episode/show-s2e3/720"] {
            assert!(Registration::step_path(selected, path));
        }
        for path in ["episode/show-s2e4", "series/other", "movie/title", "auth/session",
            "quality/1080?key=x", "https://other.invalid/watch", "//other.invalid/page"]
        {
            assert!(!Registration::step_path(selected, path));
        }
    }
}
