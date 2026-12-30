// SPDX-License-Identifier: Apache-2.0
//! Public GMR article controls from CloudX-V2. See NOTICE in the selected
//! guest for attribution. Use only that guest's declared origin, never a
//! runtime replacement from the mutable website list.
use crate::{BASE, HOME, KEY, LISTS, NAME, PATHS, SEARCH, SERIES};
use omnira_regional_video::{
    episode, media, routing,
    web::{self, Episode, Result, Row, Web},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request, Track},
    protocol::{BookDetails, BookPage},
    templates::media::Edition,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    hash::{DefaultHasher, Hasher},
};

#[path = "../../indomax/src/players.rs"]
pub mod players;

#[path = "evidence.rs"]
mod evidence;

pub struct Registration;

fn excluded(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.contains("18+")
        || lower.contains("18-plus")
        || lower.split(|c: char| !c.is_alphanumeric()).any(|word| {
            matches!(
                word,
                "adult"
                    | "semi"
                    | "erotic"
                    | "erotica"
                    | "erotis"
                    | "dewasa"
                    | "nsfw"
                    | "xxx"
                    | "uncensored"
                    | "unrated"
                    | "trailer"
                    | "preview"
                    | "teaser"
                    | "sample"
                    | "premium"
                    | "locked"
                    | "drm"
            )
        })
}

// Only report a next page we can reconstruct locally. A sidebar or a
// different search term never controls the URL of a later request.
fn same_page(href: &str, expected: &str) -> bool {
    let Some(path) = href.strip_prefix(BASE).unwrap_or(href).strip_prefix('/') else {
        return false;
    };
    fn split(value: &str) -> (&str, &str) {
        value.split_once('?').unwrap_or((value, ""))
    }
    let (actual_path, actual_query) = split(path);
    let (next_path, next_query) = split(expected);
    actual_path.trim_end_matches('/') == next_path.trim_end_matches('/')
        && actual_query.replace("post_type[]=", "post_type%5B%5D=") == next_query
}

fn has_next(html: &str, expected: &str) -> Result<bool> {
    Ok(web::rows(
        html,
        &format!(
            ":is(link[rel~=next],a[rel~=next],a.page-numbers,a[href*='/page/'])[href]{PUBLIC}"
        ),
        &[("", "href")],
        128,
    )?
    .iter()
    .any(|row| web::field(row, 0).is_some_and(|url| same_page(url, expected))))
}

fn cards(url: &str, selector: &str, next: Option<&str>) -> Result<BookPage> {
    let html = web::fetch::<Registration>(url)?;
    let mut seen = BTreeSet::new();
    let mut page = web::empty();
    for row in web::rows(
        &html,
        &format!("{selector}:not(.type-episode,.type-episodes){PUBLIC}"),
        &[
            ("h2.entry-title a", "href"),
            ("h2.entry-title a", ""),
            ("div.content-thumbnail img, img.wp-post-image", "data-src"),
            ("div.content-thumbnail img, img.wp-post-image", "src"),
            ("", "class"),
            ("", ""),
            ("a[href*='/semi-']", "href"),
            ("div.content-thumbnail a[href]", "href"),
            (
                "div.content-thumbnail img, img.wp-post-image",
                "data-lazy-src",
            ),
            ("h2.entry-title", ""),
        ],
        256,
    )? {
        // On some layouts the title is text-only and the thumbnail
        // carries the permalink. Never borrow a link from a genre or ad.
        let title_url = web::field(&row, 0);
        let thumbnail = web::field(&row, 7);
        let Some(href) = (if KEY == "klikxxi" {
            thumbnail
        } else {
            title_url.or(thumbnail)
        }) else {
            continue;
        };
        let Some(title) = web::field(&row, 1).or_else(|| web::field(&row, 9)) else {
            continue;
        };
        if let (Some(left), Some(right)) = (title_url, thumbnail)
            && web::path::<Registration>(left) != web::path::<Registration>(right)
        {
            continue;
        }
        let classes = web::field(&row, 4).unwrap_or_default();
        if classes.split_ascii_whitespace().any(|c| c == "type-tv")
            && !web::path::<Registration>(href).is_some_and(|path| path.starts_with("tv/"))
        {
            continue;
        }
        if excluded(title)
            || [4, 5]
                .into_iter()
                .any(|i| web::field(&row, i).is_some_and(excluded))
            || web::field(&row, 6).is_some()
        {
            continue;
        }
        if let Some(item) = web::item::<Registration>(
            href,
            title,
            web::field(&row, 2)
                .or_else(|| web::field(&row, 8))
                .or_else(|| web::field(&row, 3)),
        ) && seen.insert(item.key.clone())
        {
            page.books.push(item);
        }
    }
    if let Some(expected) = next {
        page.has_next_page = !page.books.is_empty() && has_next(&html, expected)?;
    }
    Ok(page)
}

// Keep card and episode filters identical, including ancestor denials.
pub(super) const PUBLIC: &str = concat!(
    ":not([disabled],[hidden],[aria-disabled=true],.locked,[data-paid],[data-locked],",
    "[data-requires-login],[data-premium],[data-protected],[data-private],[data-drm])",
    ":not(:is([disabled],[hidden],[aria-disabled=true],.locked,[data-paid],[data-locked],",
    "[data-requires-login],[data-premium],[data-protected],[data-private],[data-drm]) *)"
);

fn number(raw: &str) -> Option<u32> {
    if !(1..=6).contains(&raw.len()) || !raw.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    raw.parse().ok().filter(|&n| n > 0)
}

fn part_path(path: &str) -> Option<(&str, Option<u32>, u32)> {
    let path = path.strip_suffix('/').unwrap_or(path);
    let path = path.strip_prefix("episode/").unwrap_or(path);
    if path.contains('/') || excluded(path) {
        return None;
    }
    let (name, suffix) = path.rsplit_once("-episode-")?;
    let episode = number(suffix)?;
    let (slug, season) = match name.rsplit_once("-season-") {
        Some((slug, n)) => (slug, Some(number(n)?)),
        None => (name, None),
    };
    if slug.is_empty() || slug.contains("-episode-") {
        return None;
    }
    Some((slug, season, episode))
}

fn grouped(path: &str, rows: &[Row]) -> Result<Vec<Episode>> {
    let slug = path
        .strip_prefix("tv/")
        .ok_or(Failure::Stale)?
        .trim_end_matches('/');
    let mut by_episode = BTreeMap::new();
    for row in rows {
        let Some(href) = web::field(row, 0) else {
            continue;
        };
        let Some(target) = web::path::<Registration>(href) else {
            continue;
        };
        let Some((parent, season, number)) = part_path(target) else {
            continue;
        };
        let Some(label) = web::field(row, 1).or_else(|| web::field(row, 2)) else {
            continue;
        };
        let label = label.strip_prefix("Permalink to ").unwrap_or(label);
        // A season-specific series permalink already contains the suffix.
        // Require an exact numeric season match, never a title prefix.
        let same_series = slug == parent
            || slug.rsplit_once("-season-").is_some_and(|(base, n)| {
                base == parent && season.is_some() && self::number(n) == season
            });
        // Bare numbered buttons are explicit evidence too. They cannot
        // contradict the permalink, even when a title attribute agrees.
        let wrong_button = [Some(label), web::field(row, 2)]
            .into_iter()
            .flatten()
            .any(|text| {
                text.bytes().all(|b| b.is_ascii_digit()) && self::number(text) != Some(number)
            });
        if !same_series
            || wrong_button
            || !episode::agrees(
                (season, Some(number)),
                &[label, web::field(row, 2).unwrap_or_default()],
            )
            || excluded(label)
            || web::ordinal(label, &["episode"]).is_some_and(|n| n != number)
            || web::ordinal(label, &["season"]).is_some_and(|n| Some(n) != season)
        {
            continue;
        }
        let Some(mut item) = web::episode::<Registration>(href, label, Some(number)) else {
            continue;
        };
        item.season = season.map(|n| (n, format!("Season {n}")));
        let key = (season, number);
        if let Some(old) = by_episode.insert(key, item)
            && old.target != target
        {
            return Err(Failure::Stale);
        }
    }
    Ok(by_episode.into_values().collect())
}

// An unwrapped public file control is an offer, not permission to visit its
// host. Never unwrap a player, fetch a frame, or treat it as a fallback URL.
fn offers(body: &str, target: &str) -> Result<(Vec<Track>, Vec<String>)> {
    let mut output = Vec::new();
    if players::has_downloads() {
        downloads(body, players::edition(target), &mut output)?;
    }
    let tabs = players::collect(body, target, &mut output)?;
    evidence::retain(body, target, &mut output)?;
    if tabs.is_empty() && !output.iter().any(|v| v.kind == "video") {
        return Err(Failure::Unavailable);
    }
    Ok((output, tabs))
}

fn stepped(
    req: &Request,
    edition: Edition<'_>,
    target: &str,
    pages: &mut web::steps::Pages,
) -> Result<Page> {
    selected(req, edition, target, pages.remaining(), |path| {
        pages.get(path)
    })
}

fn selected(
    req: &Request,
    edition: Edition<'_>,
    target: &str,
    budget: usize,
    mut read: impl FnMut(&str) -> Result<String>,
) -> Result<Page> {
    let kind = if part_path(target).is_some() {
        "series"
    } else {
        Registration::kind(target)?
    };
    if edition.work_kind != kind {
        return Err(Failure::Permission);
    }
    let html = read(target)?;
    let details = Registration::details(target, &html)?;
    if let Some((_, season, episode)) = part_path(target)
        && (!episode::agrees((season, Some(episode)), &[&details.title])
            || web::ordinal(&details.title, &["episode"]).is_some_and(|n| n != episode)
            || web::ordinal(&details.title, &["season"]).is_some_and(|n| Some(n) != season))
    {
        return Err(Failure::Stale);
    }
    if kind == "movie" && KEY == "klikxxi" && !players::season_rows(&html)?.is_empty() {
        return Err(Failure::Stale);
    }
    let (mut tracks, tabs) = offers(&html, target)?;
    let mut failure = Failure::Unavailable;
    for path in tabs.into_iter().take(budget.saturating_sub(1)) {
        if tracks.iter().any(|t| t.kind == "video")
            && !(routing::ROUTING.supported() && routing::CHOICES.supported())
        {
            break;
        }
        // Commit a tab atomically. An absent tab can have a working
        // sibling. A challenge or stale item ends this lookup immediately.
        let mut more = Vec::new();
        if let Err(error) =
            read(&path).and_then(|body| players::alternative(&body, target, &mut more))
        {
            failure = error;
            if !web::steps::missing(&failure) {
                break;
            }
            continue;
        }
        if more.iter().any(|t| t.kind == "video") {
            for track in more {
                players::add(&mut tracks, track);
            }
        }
    }
    if !tracks.iter().any(|t| t.kind == "video") {
        return Err(failure);
    }
    routing::selected(req, edition, NAME, tracks)
}

fn downloads(body: &str, edition: Edition<'_>, output: &mut Vec<Track>) -> Result<()> {
    let entries = web::rows(
        body,
        concat!(
            "ul.gmr-download-list li a[href]:not([hidden]):not([onclick]):not([data-cookie])",
            ":not([data-referer]):not([data-headers]):not([data-license]):not([data-key])",
            ":not([data-encrypted]):not([data-drm]):not(.trailer):not([data-locked])",
            ":not([data-premium]):not([data-expiry]):not([data-expires]):not([data-expires-at])",
            ":not([expires]):not([data-token]):not([data-protected]):not([data-referrer])"
        ),
        &[
            ("", "href"),
            ("", ""),
            ("", "type"),
            ("", "hreflang"),
            ("", "title"),
        ],
        64,
    )?;
    for row in entries {
        let Some(raw) = web::field(&row, 0) else {
            continue;
        };
        let label = web::field(&row, 1)
            .or_else(|| web::field(&row, 4))
            .unwrap_or_default();
        if raw.starts_with("//")
            || raw.contains(['?', '#', '%', '\\'])
            || raw.split('/').any(|part| matches!(part, "." | ".."))
            || excluded(raw)
            || excluded(label)
        {
            continue;
        }
        let url = if raw.starts_with('/') {
            format!("{BASE}{raw}")
        } else {
            raw.to_owned()
        };
        if players::named(&url) {
            if routing::ROUTING.supported()
                && let Some(mut track) = players::frame_for(&url, edition)
            {
                media::describe_choice(&mut track, label, "Multi Audio");
                players::add(output, track);
            }
            continue;
        }
        let mime = web::field(&row, 2);
        let mut hash = DefaultHasher::new();
        hash.write(url.as_bytes());
        let id = format!("{:x}", hash.finish());
        if let Some(language) = web::field(&row, 3)
            && let Some(mut cc) = media::caption(&url, language, mime)
        {
            cc.key.push_str(&format!(":{id}"));
            players::add(output, cc);
        } else {
            let (language, multi) = media::audio_hint(label);
            if let Some(mut track) =
                media::video(&url, mime, NAME, media::quality(label), None, language, &id)
            {
                if multi {
                    track.edition = Some("Multi Audio".into());
                }
                players::add(output, track);
            }
        }
    }
    Ok(())
}

impl Web for Registration {
    const ID: &'static str = crate::ID;
    const KEY: &'static str = crate::KEY;
    const NAME: &'static str = crate::NAME;
    const LANG: &'static str = "id";
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const STEPS: Option<web::steps::Handler> = if players::TABS { Some(stepped) } else { None };

    fn step_path(target: &str, path: &str) -> bool {
        path == target
            || path
                .split_once('?')
                .is_some_and(|(base, query)| base == target && web::steps::player_tab(query))
    }
    const BASE: &'static str = crate::BASE;
    const INFO: &'static str = crate::DESCRIPTION;
    const LISTS: &'static [(&'static str, &'static str)] = crate::LISTS;

    fn list(section: &str, n: u32) -> Result<BookPage> {
        let i = LISTS
            .iter()
            .position(|(id, _)| *id == section)
            .ok_or(Failure::Unsupported)?;
        let path = PATHS.get(i).ok_or(Failure::InvalidResponse)?;
        let url = format!("{BASE}/{}", path.replace("%d", &n.to_string()));
        let next = path.replace("%d", &(n + 1).to_string());
        cards(&url, HOME, (n < 1000).then_some(next.as_str()))
    }

    fn search(query: &str, page: u32) -> Result<BookPage> {
        if !(1..=1000).contains(&page) || excluded(query) {
            return Ok(web::empty());
        }
        let mut url = web::query(&format!("{BASE}/"), "s", query)?;
        url.push_str("&post_type%5B%5D=post");
        if KEY != "filmlokal" {
            url.push_str("&post_type%5B%5D=tv");
        }
        let params = url
            .strip_prefix(BASE)
            .and_then(|s| s.strip_prefix('/'))
            .ok_or(Failure::InvalidResponse)?;
        let current = if page == 1 {
            url.clone()
        } else {
            format!("{BASE}/page/{page}/{params}")
        };
        let next = format!("page/{}/{params}", page + 1);
        cards(&current, SEARCH, (page < 1000).then_some(next.as_str()))
    }

    fn kind(path: &str) -> Result<&'static str> {
        let slug = web::route(path)?.trim_end_matches('/');
        if excluded(slug) || slug.contains('.') || slug.contains("-episode-") {
            return Err(Failure::Permission);
        }
        match slug.split_once('/') {
            Some(("tv", name)) if SERIES && !name.contains('/') => Ok("series"),
            None if !matches!(
                slug,
                "page" | "category" | "genre" | "country" | "search" | "tv"
            ) =>
            {
                Ok("movie")
            }
            _ => Err(Failure::InvalidResponse),
        }
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        evidence::canonical(body, path)?;
        let info = web::info::<Self>(
            path,
            body,
            &[
                ("h1.entry-title", ""),
                (
                    "div[itemprop=description] p, .entry-content-single p, div.gmr-moviedata p",
                    "",
                ),
                ("div.gmr-movie-data figure img", "data-src"),
                ("h1.entry-title", ""),
                ("div.gmr-movie-data figure img", "src"),
            ],
            Some("div.gmr-moviedata a"),
        )?;
        if excluded(&info.title) || info.genres.iter().any(|g| excluded(g)) {
            return Err(Failure::Permission);
        }
        Ok(info)
    }

    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        let info = Self::details(path, html)?;
        if KEY == "klikxxi" {
            let seasons = players::season_rows(html)?;
            if !seasons.is_empty() {
                if Self::kind(path)? != "series" {
                    return Err(Failure::Stale);
                }
                return grouped(path, &seasons);
            }
            if Self::kind(path)? == "series" {
                return Err(Failure::Unavailable);
            }
        }
        if Self::kind(path)? == "movie" {
            offers(html, path)?;
            return web::film::<Self>(path, &info.title);
        }
        let entries = web::rows(
            html,
            &format!(":is(div.vid-episodes, div.gmr-listseries) a[href]{PUBLIC}"),
            &[("", "href"), ("", "title"), ("", "")],
            512,
        )?;
        grouped(path, &entries)
    }

    fn playable(target: &str) -> bool {
        web::route(target).is_ok()
            && (Self::kind(target) == Ok("movie") || SERIES && part_path(target).is_some())
    }

    fn selection(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        // Old hosts and retained handles keep the original two-GET budget.
        selected(req, edition, target, 2, |path| {
            web::fetch::<Self>(&format!("{BASE}/{path}"))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn episodes_do_not_join_titles_by_prefix_or_input_order() {
        if !SERIES {
            assert!(!Registration::playable("episode/quiet-river-episode-3/"));
            return;
        }
        let row = |path: &str| vec![Some(path.to_owned()), Some("Quiet River".into()), None];
        let items = grouped(
            "tv/quiet-river/",
            &[
                row("episode/quiet-river-extended-episode-1/"),
                row("episode/quiet-river-season-2-episode-7/"),
                row("episode/quiet-river-season-2-episode-3/"),
                row("//other.example.org/episode/quiet-river-season-2-episode-4/"),
            ],
        )
        .expect("group the matching season two episodes");
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].number, Some(3));
        assert_eq!(items[1].number, Some(7));
    }

    #[test]
    fn exact_season_and_compact_title_must_agree() {
        if !SERIES {
            return;
        }
        let row = |label: &str| {
            vec![
                Some("episode/river-season-02-episode-3/".into()),
                Some(label.into()),
                None,
            ]
        };
        assert_eq!(
            grouped("tv/river-season-2/", &[row("S02E03")])
                .expect("series")
                .len(),
            1
        );
        assert!(
            grouped("tv/river-season-2/", &[row("S02E04")])
                .expect("series")
                .is_empty()
        );
        assert!(
            grouped("tv/river-season-3/", &[row("S02E03")])
                .expect("series")
                .is_empty()
        );
    }

    #[test]
    fn next_page_must_keep_origin_section_and_query() {
        let path = "category/action/page/3/";
        assert!(same_page(&format!("{BASE}/{path}"), path));
        assert!(same_page("/category/action/page/3", path));
        for bad in [
            "https://elsewhere.example/category/action/page/3/",
            "//elsewhere.example/category/action/page/3/",
            "/category/action/page/3/?s=other",
            "/category/drama/page/3/",
            "/category/action/page/2/",
        ] {
            assert!(!same_page(bad, path));
        }
        assert!(same_page(
            "/page/2/?s=River&post_type[]=post",
            "page/2/?s=River&post_type%5B%5D=post"
        ));
    }

    #[test]
    fn malformed_and_mature_routes_fail_closed() {
        for route in [
            "login",
            "../admin",
            "semi-film/",
            "preview/",
            "/outside/film/",
        ] {
            assert!(!Registration::playable(route));
        }
    }
}
