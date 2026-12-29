// SPDX-License-Identifier: Apache-2.0
//! CloudX-V2 d59a0061. Public player tabs only. Never visit an iframe,
//! send a form, forward a referer or let a tab change the selected episode.
use super::{BASE, KEY, Registration, excluded};
use omnira_regional_video::web::{self, Result};
use omnira_source_sdk::{capabilities::Failure, content::Track};

#[path = "../../../../../../extractors/sendnow_public/src/routes.rs"]
pub mod services;

use services::Service;

pub(super) fn frame(url: &str) -> Option<Track> {
    if url.len() > 220 || url.contains(['?', '@', '#', '%', '\\']) || excluded(url) {
        return None;
    }
    [Service::Vidoza, Service::Videzz].into_iter().find_map(|site| {
        let track = site.proposed(url).ok()?;
        let asset = track.deferred_key.as_deref()?.rsplit('/').next()?;
        (site.page(asset).ok()? == url).then_some(track)
    })
}

pub(super) fn named(url: &str) -> bool {
    [Service::Vidoza, Service::Videzz].into_iter()
        .any(|s| url.strip_prefix(s.origin()).is_some_and(|v| v.starts_with('/')))
}

pub(super) fn add(out: &mut Vec<Track>, track: Track) {
    if out.len() < 64 && out.iter().all(|v| v.key != track.key) {
        out.push(track);
    }
}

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
        if let Some(track) = url.and_then(frame) {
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

const PLAYER: &str = "div.gmr-embed-responsive iframe";

pub(super) fn collect(body: &str, target: &str, out: &mut Vec<Track>) -> Result<Option<String>> {
    let mut tabs = true;
    let ajax = web::rows(body, "div#muvipro_player_content_id[data-id]", &[("", "data-id")], 8)?
        .iter().any(|row| web::field(row, 0).is_some());
    match KEY {
        "pusatfilm" => {
            visible(body, "div.gmr-embed-responsive iframe, div.movieplay iframe", out)?;
            tabs = false;
        }
        "pusatmovie" => {
            visible(body, if ajax { "div.tab-content-ajax iframe" } else { PLAYER }, out)?;
            tabs = false;
        }
        "wgfilm21" => {
            visible(body, PLAYER, out)?;
            for link in web::rows(body,"ul.muvipro-player-tabs li a[href^='#']", &[("", "href")], 16)? {
                if let Some(id) = web::field(&link, 0).and_then(|v| v.strip_prefix('#'))
                    .filter(|s| s.starts_with(|c: char| c.is_ascii_alphabetic()) && s.len() <= 32
                        && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')))
                {
                    visible(body, &format!("div#{id} iframe"), out)?;
                }
            }
            tabs = false;
        }
        "ngefilm" | "dutamovie" | "sarangfilm" if !ajax => {}
        "kawanfilm" | "indomax" | "savefilm" => {
            visible(body, PLAYER, out)?;
            tabs = KEY != "kawanfilm" || !ajax;
        }
        "filmkita" | "filmlokal" | "layarwarna" | "klikxxi" if !ajax => {
            visible(body, PLAYER, out)?;
            tabs = KEY != "layarwarna";
        }
        _ => return Ok(None),
    }
    if !tabs { return Ok(None); }
    for row in web::rows(
        body,
        "ul.muvipro-player-tabs a[href]:not(.active):not([onclick]):not([hidden]):not([data-headers]):not([data-drm])",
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
// without any usable offer. No fan-out or visits to third-party frames.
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
    visible(&body, PLAYER, out)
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
        visible(r#"<div class="gmr-embed-responsive">
            <iframe src="https://vidoza.net/embed-Quiet009.html" data-drm="1"></iframe>
            <iframe src="https://elsewhere.example.org/movie.mp4"></iframe>
            <iframe src="https://vidoza.net/embed-Quiet001.html"></iframe>
            <iframe src="https://videzz.net/embed-Quiet002.html"></iframe>
            <iframe src="https://vidoza.net/embed-Quiet001.html"></iframe></div>"#, PLAYER, &mut tracks).unwrap();
        assert_eq!(tracks.len(), 2);
        assert_ne!(tracks[0].key, tracks[1].key);
        assert!(tracks.iter().all(|t| t.url.is_none() && t.deferred_key.is_some() && !t.cast && !t.download));
    }
}
