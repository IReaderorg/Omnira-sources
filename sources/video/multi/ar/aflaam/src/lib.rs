// SPDX-License-Identifier: Apache-2.0
//! Independent public-page implementation for cs-ar/Aflaam (also re-3arabi).
//! Upstream attribution and scope are recorded in MIGRATIONS.md#regional-video-drafts.
use omnira_regional_video::{
    Guest, episode,
    players::public_hint,
    web::{self, Episode, Hosted, Result, Web, steps},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    protocol::{BookDetails, BookPage},
    templates::{
        media::Edition,
        playback::{Links, load_links},
    },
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
        web::route(path).is_ok()
            && (path == target
                || !Self::playable(path)
                || path
                    .strip_prefix(target.trim_end_matches('/'))
                    .is_some_and(|v| v.starts_with('/')))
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
        cards(&web::fetch::<Self>(&url)?, Some(page + 1))
    }
    fn search(q: &str, page: u32) -> Result<BookPage> {
        if page != 1 {
            return Ok(web::empty());
        }
        let url = web::query(&format!("{}/search", Self::BASE), "q", q)?;
        cards(&web::fetch::<Self>(&url)?, None)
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
        let mut details = web::info::<Self>(
            path,
            html,
            &[
                ("h1.font-size-44", ""),
                ("#movie-tab-2 div.widget-body > p", ""),
            ],
            Some("a.movie-category"),
        )?;
        let posters = web::rows(
            html,
            "a.movie-poster > img",
            &[("", "data-src"), ("", "src")],
            1,
        )?;
        if let Some(row) = posters.first() {
            details.cover_url = poster(row, 0);
        }
        Ok(details)
    }
    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        if Self::kind(path)? == "movie" {
            watch_path(path, html)?;
            let title = Self::details(path, html)?.title;
            return web::film::<Self>(path, &title);
        }
        let mut episodes = vec![];
        for row in web::rows(
            html,
            "#movie-tab-1 div.entry-box-3:not([hidden]):not([data-locked]):not([data-premium]):not(.locked)",
            &[
                (
                    "a[href]:not([onclick]):not([hidden]):not([data-locked]):not([data-premium]):not([data-auth]):not([data-subscription]):not(.locked)",
                    "href",
                ),
                ("h3.entry-title", ""),
                ("span.font-size-50", ""),
            ],
            512,
        )? {
            let number = web::field(&row, 2).and_then(episode::number);
            if let Some(url) = web::field(&row, 0).and_then(web::path::<Self>)
                && (url.starts_with("episode/")
                    || url
                        .strip_prefix(path.trim_end_matches('/'))
                        .is_some_and(|rest| rest.starts_with('/') && rest.len() > 1))
                && let Some(ep) =
                    web::episode::<Self>(url, web::field(&row, 1).unwrap_or_default(), number)
            {
                episodes.push(ep);
            }
        }
        episodes.reverse();
        Ok(episodes)
    }
    fn selection(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        check_selection(req, edition, target)?;
        load_links(req, edition, Self::NAME, |_, _, links| {
            Self::load(target, links)?;
            Ok(None)
        })
    }

    fn resolve(page: &str, html: &str, links: &mut Links) -> Result<()> {
        // The legacy budget permits only one player after the work page.
        let target = web::path::<Self>(page).ok_or(Failure::Permission)?;
        let player = watch_path(target, html)?;
        let url = format!("{}/{player}", Self::BASE);
        let body = web::fetch::<Self>(&url)?;
        web::html5(&url, &body, Self::NAME, Self::PLAYER, links)
    }
}

// Keep the appended selector within the host's 512-byte limit.
const QUALITY: &str =
    "div.qualities a.link-show[href]:not(.locked):not(.premium):not([data-subscription])";

fn watch_path(target: &str, html: &str) -> Result<String> {
    let selector = format!(
        "{QUALITY}:not([onclick]):not([disabled]):not([hidden]):not([aria-hidden=true]):not([data-token]):not([data-auth]):not([data-locked]):not([data-protected]):not([data-premium]):not([data-encrypted]):not([data-drm]):not([data-license]):not([data-key]):not([data-headers]):not([data-cookie]):not([data-referer]):not([data-referrer]):not(.ad):not(.trailer)"
    );
    let scope = episode::explicit(
        target
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or_default(),
    )
    .ok_or(Failure::Stale)?;
    for row in web::rows(
        html,
        &selector,
        &[("", "href"), ("", ""), ("", "title")],
        32,
    )? {
        let Some(next) = web::field(&row, 0).and_then(web::path::<Registration>) else {
            continue;
        };
        if next == target || !Registration::step_path(target, next) {
            continue;
        }
        let labels = [
            web::field(&row, 1),
            web::field(&row, 2),
            next.trim_end_matches('/').rsplit('/').next(),
        ];
        if labels.into_iter().flatten().all(public_hint)
            && labels
                .into_iter()
                .flatten()
                .try_fold(scope, episode::include)
                .is_some()
        {
            return Ok(next.to_owned());
        }
    }
    Err(Failure::Unavailable)
}

fn check_selection(req: &Request, edition: Edition<'_>, target: &str) -> Result<()> {
    let kind = if target.starts_with("episode/") {
        "series"
    } else {
        Registration::kind(target)?
    };
    if edition.work_kind != kind || req.extraction()?.1.is_some() {
        return Err(Failure::Permission);
    }
    Ok(())
}
fn stepped(
    req: &Request,
    edition: Edition<'_>,
    target: &str,
    pages: &mut steps::Pages,
) -> Result<Page> {
    check_selection(req, edition, target)?;
    load_links(req, edition, Registration::NAME, |_, _, links| {
        steps::qualities::<Registration>(pages, target, QUALITY, links)?;
        Ok(None)
    })
}

fn poster(row: &web::Row, start: usize) -> Option<String> {
    [start, start + 1].into_iter().find_map(|i| {
        let src = web::field(row, i)?;
        if src.contains(['?', '#', '\\']) || src.split('/').any(|s| s == "..") {
            return None;
        }
        let url = web::direct_url(&format!("{}/", Registration::BASE), src)?;
        url.strip_prefix(Registration::BASE)?.strip_prefix('/')?;
        Some(url)
    })
}

fn cards(html: &str, next_page: Option<u32>) -> Result<BookPage> {
    let mut page = web::empty();
    let mut keys = std::collections::BTreeSet::new();
    for row in web::rows(
        html,
        "div.item",
        &[
            ("a.box", "href"),
            ("h3.entry-title", ""),
            ("picture > img", "data-src"),
            ("picture > img", "src"),
        ],
        512,
    )? {
        let (Some(href), Some(title)) = (web::field(&row, 0), web::field(&row, 1)) else {
            continue;
        };
        if let Some(mut book) = web::item::<Registration>(href, title, None)
            && keys.insert(book.key.clone())
        {
            book.cover_url = poster(&row, 2);
            page.books.push(book);
        }
    }
    if let Some(n) = next_page
        && !page.books.is_empty()
    {
        let expected = format!("page={n}");
        page.has_next_page = web::rows(
            html,
            "a[rel=next], .pagination .next a, .pagination a[href*='page=']",
            &[("", "href"), ("", "rel")],
            64,
        )?
        .iter()
        .any(|row| {
            web::field(row, 0).is_some_and(|href| match href.split_once('?') {
                Some((_, query)) => query.split('&').any(|v| v == expected),
                None => web::field(row, 1) == Some("next"),
            })
        });
    }
    Ok(page)
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 5>);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quality_pages_do_not_switch_work_or_episode() {
        let selected = "episode/show-s2e3";
        for path in [selected, "quality/1080", "episode/show-s2e3/720"] {
            assert!(Registration::step_path(selected, path));
        }
        for path in [
            "episode/show-s2e4",
            "series/other",
            "movie/title",
            "auth/session",
            "quality/1080?key=x",
            "https://other.invalid/watch",
            "//other.invalid/page",
        ] {
            assert!(!Registration::step_path(selected, path));
        }
    }
}
