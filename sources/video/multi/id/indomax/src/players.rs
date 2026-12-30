// SPDX-License-Identifier: Apache-2.0
//! CloudX-V2 d59a0061. Public player tabs only. Never visit an iframe,
//! send a form, forward a referer or let a tab change the selected episode.
use super::{BASE, KEY, NAME, Registration, excluded};
use omnira_regional_video::web::{self, Result};
use omnira_source_sdk::{capabilities::Failure, content::Track, templates::media::Edition};

#[path = "player_reference.rs"]
pub mod reference;

#[path = "controls.rs"]
pub mod controls;

pub(super) use controls::add;
pub(super) use reference::{frame_for, named};

pub(super) fn has_downloads() -> bool {
    !matches!(KEY, "indomax" | "klikxxi" | "ngefilm" | "pusatfilm")
}

pub(super) fn edition(target: &str) -> Edition<'static> {
    if super::part_path(target).is_some() {
        Edition::series()
    } else {
        Edition::movie()
    }
}

fn visible(body: &str, target: &str, containers: &str, out: &mut Vec<Track>) -> Result<()> {
    // Keep the guest's attribute precedence. The first nonempty value is
    // authoritative even if the selected service rejects it.
    let attributes: &[&str] = if KEY == "pusatfilm" {
        &["src", "data-src", "data-litespeed-src"]
    } else {
        &["data-litespeed-src", "src"]
    };
    controls::collect(
        body,
        &format!("{BASE}/{target}"),
        NAME,
        edition(target),
        containers,
        attributes,
        out,
    )
}

fn tab<'a>(target: &str, href: &'a str) -> Option<&'a str> {
    let (page, query) = href.split_once('?')?;
    if !page.is_empty() && (page.starts_with("//") || web::path::<Registration>(page)? != target) {
        return None;
    }
    web::steps::player_tab(query).then_some(query)
}

const PLAYER: &str = "div.gmr-embed-responsive";

// Only these registrations enumerate ordinary public GET tabs.
pub(super) const TABS: bool = matches!(
    KEY.as_bytes(),
    b"indomax"
        | b"savefilm"
        | b"ngefilm"
        | b"dutamovie"
        | b"sarangfilm"
        | b"kawanfilm"
        | b"filmkita"
        | b"filmlokal"
        | b"klikxxi"
);

pub(super) fn collect(body: &str, target: &str, out: &mut Vec<Track>) -> Result<Vec<String>> {
    let ajax = web::rows(
        body,
        "div#muvipro_player_content_id[data-id]",
        &[("", "data-id")],
        8,
    )?
    .iter()
    .any(|row| web::field(row, 0).is_some());
    // These two providers select a different player via an unsupported
    // AJAX action. The surrounding frame is not evidence for that selection.
    if ajax && matches!(KEY, "klikxxi" | "ngefilm") {
        return Err(Failure::Unavailable);
    }
    let mut containers = PLAYER.to_owned();
    let tabs = match KEY {
        "pusatfilm" => {
            containers.push_str(", div.movieplay");
            false
        }
        "pusatmovie" => {
            if ajax {
                containers = "div.tab-content-ajax".into();
            }
            false
        }
        "wgfilm21" => {
            for link in web::rows(
                body,
                "ul.muvipro-player-tabs li a[href^='#']:not([onclick]):not([hidden])",
                &[("", "href"), ("", "")],
                16,
            )? {
                if web::field(&link, 1).is_some_and(excluded) {
                    continue;
                }
                if let Some(id) = web::field(&link, 0)
                    .and_then(|v| v.strip_prefix('#'))
                    .filter(|s| {
                        s.starts_with(|c: char| c.is_ascii_alphabetic())
                            && s.len() <= 32
                            && s.bytes()
                                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
                    })
                {
                    containers.push_str(&format!(", div#{id}"));
                }
            }
            false
        }
        "indomax" | "savefilm" => true,
        _ => TABS && !ajax,
    };
    // Keep literal public controls even if another option on the page
    // requires an unsupported AJAX operation. Never issue that operation.
    visible(body, target, &containers, out)?;
    let mut paths = Vec::new();
    if !tabs {
        return Ok(paths);
    }
    for row in web::rows(
        body,
        concat!(
            "ul.muvipro-player-tabs:not([hidden]) li:not(.active):not([hidden]):not([aria-hidden=true])",
            ":not([data-locked]):not([data-premium]):not([data-protected]) a[href]:not(.active)",
            ":not([onclick]):not([hidden]):not([data-headers]):not([data-drm]):not([data-cookie])",
            ":not([data-license]):not([data-key]):not([data-encrypted]):not([data-premium])",
            ":not([data-referer]):not([data-token]):not([data-locked]):not([data-referrer])",
            ":not([aria-disabled=true]):not([disabled]):not([aria-hidden=true]):not([srcdoc])"
        ),
        &[
            ("", "href"),
            ("", ""),
            ("", "expires"),
            ("", "data-expires"),
            ("", "data-expiry"),
            ("", "data-expires-at"),
            ("", "data-protected"),
            ("", "data-auth"),
            ("", "data-signed"),
            ("", "data-secure-url"),
            ("", "data-crypt"),
            ("", "data-password"),
        ],
        32,
    )? {
        if row.iter().skip(2).any(Option::is_some) || web::field(&row, 1).is_some_and(excluded) {
            continue;
        }
        if let Some(query) = web::field(&row, 0).and_then(|v| tab(target, v)) {
            let path = format!("{target}?{query}");
            if !paths.contains(&path) {
                paths.push(path);
            }
        }
    }
    Ok(paths)
}

pub(super) fn alternative(body: &str, target: &str, out: &mut Vec<Track>) -> Result<()> {
    // A successful HTTP response can still be a different item's page.
    super::evidence::canonical(body, target)?;
    if web::rows(body, "h1.entry-title, div.gmr-moviedata a", &[("", "")], 96)?
        .iter()
        .any(|row| web::field(row, 0).is_some_and(excluded))
    {
        return Err(Failure::Permission);
    }
    if let Some((_, season, episode)) = super::part_path(target) {
        for row in web::rows(body, "h1.entry-title", &[("", "")], 2)? {
            let name = web::field(&row, 0).unwrap_or_default();
            if !omnira_regional_video::episode::agrees((season, Some(episode)), &[name])
                || web::ordinal(name, &["episode"]).is_some_and(|n| n != episode)
                || web::ordinal(name, &["season"]).is_some_and(|n| Some(n) != season)
            {
                return Err(Failure::Stale);
            }
        }
    }
    visible(body, target, PLAYER, out)?;
    super::evidence::retain(body, target, out)
}

// KlikXXi lists the season on an ancestor, not on every link. Refuse
// conflicting coordinates rather than treating the first row as E1.
pub(super) fn season_rows(body: &str) -> Result<Vec<web::Row>> {
    use omnira_source_sdk::host::html::Node;
    let doc = Node::parse(body).map_err(|_| Failure::InvalidResponse)?;
    // Selecting inside a season node loses ancestors above that node.
    // Check block visibility in the document before entering that scope.
    let blocks = doc
        .select(&format!("div.gmr-season-block{}", super::PUBLIC))
        .map_err(|_| Failure::InvalidResponse)?;
    if blocks.is_empty() {
        if doc
            .select_first("div.gmr-season-block")
            .map_err(|_| Failure::InvalidResponse)?
            .is_some()
        {
            return Err(Failure::Unavailable);
        }
        return Ok(Vec::new());
    }
    if blocks.len() > 64 {
        return Err(Failure::InvalidResponse);
    }
    let mut rows = Vec::new();
    let mut budget = 512;
    for block in blocks {
        let title = block
            .select_first(".season-title")
            .map_err(|_| Failure::InvalidResponse)?
            .ok_or(Failure::InvalidResponse)?
            .text();
        let season = web::ordinal(&title, &["season", "musim"])
            .or_else(|| super::number(title.trim()))
            .ok_or(Failure::InvalidResponse)?;
        let links = block
            .select(&format!("div.gmr-season-episodes a[href]{}", super::PUBLIC))
            .map_err(|_| Failure::InvalidResponse)?;
        if links.len() > budget {
            return Err(Failure::InvalidResponse);
        }
        budget -= links.len();
        for link in links {
            let Some(href) = link.attr("href") else {
                continue;
            };
            let text = link.text();
            let label = link
                .attr("title")
                .filter(|v| !v.trim().is_empty())
                .unwrap_or_else(|| text.clone());
            if excluded(&label) || text.to_ascii_lowercase().contains("batch") {
                continue;
            }
            let Some((_, bound, episode)) =
                web::path::<Registration>(&href).and_then(super::part_path)
            else {
                continue;
            };
            if web::ordinal(&label, &["episode", "ep"]).is_none() {
                continue;
            }
            if bound != Some(season)
                || web::ordinal(&label, &["episode", "ep"]) != Some(episode)
                || web::ordinal(&label, &["season"]).is_some_and(|n| n != season)
            {
                return Err(Failure::Stale);
            }
            rows.push(vec![Some(href), Some(label), Some(text)]);
        }
    }
    if rows.is_empty() {
        return Err(Failure::Unavailable);
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selector_cannot_switch_episode_or_commit_a_protected_player() {
        let target = "episode/river-episode-2/";
        assert_eq!(edition(target).work_kind, "series");
        assert_eq!(edition("river/").work_kind, "movie");
        let series_only = "https://sendvid.com/embed/River456";
        assert!(frame_for(series_only, edition(target)).is_some());
        assert!(frame_for(series_only, edition("river/")).is_none());
        assert_eq!(
            tab(target, "/episode/river-episode-2/?server=1"),
            Some("server=1")
        );
        assert_eq!(tab(target, "?player=3"), Some("player=3"));
        for url in [
            "/episode/river-episode-3/?server=1",
            "/episode/river-episode-2/?server=1&next=2",
            "https://elsewhere.example.org/episode/river-episode-2/?tab=2",
            "/episode/river-episode-2/?session=1",
        ] {
            assert_eq!(tab(target, url), None);
        }
        let mut tracks = Vec::new();
        // Host HTML parsing, including data-drm and lazy attributes, is
        // exercised by the WASM cases. Keep this native branch pure.
        for raw in [
            "https://elsewhere.example.org/movie.mp4",
            "https://vidoza.net/embed-Quiet001.html",
            "https://videzz.net/embed-Quiet002.html",
            "https://vidoza.net/embed-Quiet001.html",
        ] {
            if let Some(track) = frame_for(raw, edition(target)) {
                add(&mut tracks, track);
            }
        }
        assert_eq!(tracks.len(), 2);
        assert_ne!(tracks[0].key, tracks[1].key);
        assert!(
            tracks
                .iter()
                .all(|t| t.url.is_none() && t.deferred_key.is_some() && !t.cast && !t.download)
        );
    }
}
