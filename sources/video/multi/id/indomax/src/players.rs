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

fn visible(body: &str, pattern: &str, out: &mut Vec<Track>) -> Result<()> {
    const CLEAR: &str = concat!(
        ":not([hidden]):not([srcdoc]):not([onclick]):not([aria-hidden=true])",
        ":not([data-drm]):not([data-headers]):not([data-referer]):not([data-license])",
        ":not([data-cookie]):not([data-encrypted]):not([data-key]):not([data-password])"
    );
    let selector = pattern.split(", ").map(|p| format!("{p}{CLEAR}")).collect::<Vec<_>>().join(", ");
    for row in web::rows(body, &selector, &[
        ("", "src"), ("", "data-src"), ("", "data-litespeed-src"),
        ("", "title"), ("", "class"),
    ], 64)? {
        if (3..=4).any(|i| web::field(&row, i).is_some_and(excluded))
        {
            continue;
        }
        // A lazy placeholder may disagree with the actual source. Respect
        // the upstream attribute order; don't fall back on a rejected URL.
        let url = if KEY == "pusatfilm" {
            web::field(&row, 0).or_else(|| web::field(&row, 1)).or_else(|| web::field(&row, 2))
        } else {
            web::field(&row, 2).or_else(|| web::field(&row, 0))
        };
        if let Some(mut track) = url.filter(|raw| !excluded(raw)).and_then(frame) {
            if let Some(label) = web::field(&row, 3) {
                omnira_regional_video::media::describe_choice(&mut track, label, "Multi Audio");
            }
            add(out, track);
        }
    }
    Ok(())
}

fn tab<'a>(target: &str, href: &'a str) -> Option<&'a str> {
    let (page, query) = href.split_once('?')?;
    if page.starts_with("//") || web::path::<Registration>(page)? != target {
        return None;
    }
    let (key, id) = query.split_once('=')?;
    if !matches!(key, "player" | "tab" | "server")
        || !(1..=4).contains(&id.len()) || !id.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    Some(query)
}

const PLAYER: &str = "div.gmr-embed-responsive";

pub(super) fn collect(body: &str, target: &str, out: &mut Vec<Track>) -> Result<Option<String>> {
    let ajax = web::rows(body, "div#muvipro_player_content_id[data-id]", &[("", "data-id")], 8)?
        .iter().any(|row| web::field(row, 0).is_some());
    let mut containers = PLAYER.to_owned();
    let tabs = match KEY {
        "pusatfilm" => {
            containers.push_str(", div.movieplay");
            false
        }
        "pusatmovie" => {
            if ajax { containers = "div.tab-content-ajax".into(); }
            false
        }
        "wgfilm21" => {
            for link in web::rows(body, "ul.muvipro-player-tabs li a[href^='#']:not([onclick]):not([hidden])", &[("", "href"), ("", "")], 16)? {
                if web::field(&link, 1).is_some_and(excluded) { continue; }
                if let Some(id) = web::field(&link, 0).and_then(|v| v.strip_prefix('#'))
                    .filter(|s| s.starts_with(|c: char| c.is_ascii_alphabetic()) && s.len() <= 32
                        && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')))
                {
                    containers.push_str(&format!(", div#{id}"));
                }
            }
            false
        }
        "ngefilm" | "dutamovie" | "sarangfilm" | "kawanfilm"
        | "filmkita" | "filmlokal" | "klikxxi" => !ajax,
        "indomax" | "savefilm" => true,
        _ => false,
    };
    // Keep literal public controls even if another option on the page
    // requires an unsupported AJAX operation. Never issue that operation.
    visible(body, target, &containers, out)?;
    if !tabs { return Ok(None); }
    for row in web::rows(
        body,
        concat!(
            "ul.muvipro-player-tabs li:not(.active):not([hidden]) a[href]:not(.active)",
            ":not([onclick]):not([hidden]):not([data-headers]):not([data-drm]):not([data-cookie])",
            ":not([data-license]):not([data-key]):not([data-encrypted]):not([data-premium])",
            ":not([data-referer]):not([data-expires]):not([data-expiry]):not([data-expires-at])"
        ),
        &[("", "href"), ("", "")], 32,
    )? {
        if web::field(&row, 1).is_some_and(excluded) { continue; }
        if let Some(query) = web::field(&row, 0).and_then(|v| tab(target, v)) {
            return Ok(Some(format!("{BASE}/{target}?{query}")));
        }
    }
    Ok(None)
}

// A second public page is considered only for an explicitly selected item
// at the same path. No fan-out or visits to third-party frames.
pub(super) fn alternative(url: &str, target: &str, out: &mut Vec<Track>) -> Result<()> {
    let body = web::fetch::<Registration>(url)?;
    if web::rows(&body, "h1.entry-title, div.gmr-moviedata a", &[("", "")], 96)?
        .iter().any(|row| web::field(row, 0).is_some_and(excluded))
    {
        return Err(Failure::Permission);
    }
    if let Some((_, season, episode)) = super::part_path(target) {
        for row in web::rows(&body, "h1.entry-title", &[("", "")], 2)? {
            let name = web::field(&row, 0).unwrap_or_default();
            if web::ordinal(name, &["episode"]).is_some_and(|n| n != episode)
                || web::ordinal(name, &["season"]).is_some_and(|n| Some(n) != season)
            {
                return Err(Failure::Stale);
            }
        }
    }
    visible(&body, target, PLAYER, out)
}

// KlikXXi lists the season on an ancestor, not on every link. Refuse
// conflicting coordinates rather than treating the first row as E1.
pub(super) fn season_rows(body: &str) -> Result<Vec<web::Row>> {
    use omnira_source_sdk::host::html::Node;
    let doc = Node::parse(body).map_err(|_| Failure::InvalidResponse)?;
    let blocks = doc.select("div.gmr-season-block").map_err(|_| Failure::InvalidResponse)?;
    if blocks.is_empty() { return Ok(Vec::new()); }
    if blocks.len() > 64 { return Err(Failure::InvalidResponse); }
    let mut rows = Vec::new();
    let mut budget = 512;
    for block in blocks {
        let title = block.select_first(".season-title").map_err(|_| Failure::InvalidResponse)?
            .ok_or(Failure::InvalidResponse)?.text();
        let season = web::ordinal(&title, &["season", "musim"])
            .or_else(|| super::number(title.trim())).ok_or(Failure::InvalidResponse)?;
        let links = block.select("div.gmr-season-episodes a[href]").map_err(|_| Failure::InvalidResponse)?;
        if links.len() > budget { return Err(Failure::InvalidResponse); }
        budget -= links.len();
        for link in links {
            let Some(href) = link.attr("href") else { continue };
            let Some(label) = link.attr("title") else { continue };
            if excluded(&label) || link.text().to_ascii_lowercase().contains("batch") { continue; }
            let Some((_, bound, episode)) = web::path::<Registration>(&href).and_then(super::part_path)
                else { continue };
            if bound != Some(season) || web::ordinal(&label, &["episode"]) != Some(episode)
                || web::ordinal(&label, &["season"]).is_some_and(|n| n != season)
            {
                return Err(Failure::Stale);
            }
            rows.push(vec![Some(href), Some(label), None]);
        }
    }
    if rows.is_empty() { return Err(Failure::Unavailable); }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selector_cannot_switch_episode_or_commit_a_protected_player() {
        let target = "episode/river-episode-2/";
        assert_eq!(tab(target, "/episode/river-episode-2/?server=1"), Some("server=1"));
        for url in ["/episode/river-episode-3/?server=1", "/episode/river-episode-2/?server=1&next=2",
            "https://elsewhere.example.org/episode/river-episode-2/?tab=2", "/episode/river-episode-2/?session=1"]
        {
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
        assert!(tracks.iter().all(|t| t.url.is_none() && t.deferred_key.is_some() && !t.cast && !t.download));
    }
}
