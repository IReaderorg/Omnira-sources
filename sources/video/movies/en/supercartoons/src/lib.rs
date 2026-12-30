// SPDX-License-Identifier: Apache-2.0
//! Independent public-page implementation for Cs-Karma/Supercartoons.
//! Upstream attribution and scope are recorded in MIGRATIONS.md#regional-video-drafts.
use omnira_regional_video::{
    Guest,
    web::{self, Episode, Hosted, Result, Web},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request, Track},
    protocol::{BookDetails, BookPage},
    templates::{media::Edition, playback::load_links},
};

struct Registration;
impl Web for Registration {
    const ID: &'static str = "org.omnira.en.supercartoons";
    const KEY: &'static str = "supercartoons";
    const NAME: &'static str = "SuperCartoons";
    const LANG: &'static str = "en";
    const BASE: &'static str = "https://www.supercartoons.net";
    const INFO: &'static str = "Search cartoon shorts and browse by series. Choose a short to load its public video player.";

    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("latest", "Latest Cartoons"),
        ("tom-and-jerry", "Tom and Jerry"),
        ("looney-tunes", "Looney Tunes"),
        ("the-looney-tunes-show", "The Looney Tunes Show"),
        ("the-pink-panther-show", "The Pink Panther Show"),
        ("popeye-the-sailor", "Popeye the Sailor"),
        ("disney", "Disney"),
        ("duck-dodgers", "Duck Dodgers"),
        ("the-tom-and-jerry-show", "The Tom and Jerry Show"),
        ("tom-and-jerry-tales", "Tom and Jerry Tales"),
        ("merrie-melodies", "Merrie Melodies"),
    ];
    fn list(id: &str, n: u32) -> Result<BookPage> {
        let mut url = format!("{}/", Self::BASE);
        if id != "latest" {
            url.push_str(&format!("serie/{id}/"));
        }
        if n > 1 {
            url.push_str(&format!("page/{n}/"));
        }
        catalog(&url, true)
    }
    fn search(q: &str, n: u32) -> Result<BookPage> {
        if n != 1 {
            return Ok(web::empty());
        }
        catalog(
            &web::query(&format!("{}/search/", Self::BASE), "s", q)?,
            false,
        )
    }
    fn kind(path: &str) -> Result<&'static str> {
        if web::route(path)?.split('/').any(|part| {
            matches!(part.to_ascii_lowercase().as_str(), "serie" | "page" | "search" | "category" | "tag")
        }) {
            Err(Failure::InvalidResponse)
        } else {
            Ok("movie")
        }
    }
    fn playable(path: &str) -> bool {
        Self::kind(path).is_ok()
    }
    fn details(path: &str, html: &str) -> Result<BookDetails> {
        web::info::<Self>(
            path,
            html,
            &[
                ("meta[property='og:title']", "content"),
                ("div.post-content p", ""),
                ("meta[property='og:image']", "content"),
                ("h1", ""),
            ],
            Some("ul.single-video-categories li a, ul.single-video-tags li a"),
        )
    }
    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        // The same public player must supply a video both at discovery and
        // on selection. A poster, subtitle or locked control is insufficient.
        player(path, html)?;
        web::film::<Self>(path, &Self::details(path, html)?.title)
    }
    fn selection(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        if edition.work_kind != Self::kind(target)? {
            return Err(Failure::Permission);
        }
        load_links(req, edition, Self::NAME, |_, _, links| {
            let html = web::fetch::<Self>(&format!("{}/{target}", Self::BASE))?;
            for track in player(target, &html)? {
                links.add(track)?;
            }
            Ok(None)
        })
    }
}

fn player(path: &str, html: &str) -> Result<Vec<Track>> {
    Registration::kind(path)?;
    let page = format!("{}/{path}", Registration::BASE);
    let tracks = web::html5_tracks(
        &page,
        html,
        Registration::NAME,
        "video:not([data-locked]):not([aria-disabled=true]):not(.locked):not(.premium)",
    )?;
    if !tracks.iter().any(|track| track.kind == "video") {
        return Err(Failure::Unavailable);
    }
    Ok(tracks)
}
fn catalog(url: &str, paginate: bool) -> Result<BookPage> {
    let html = web::fetch::<Registration>(url)?;
    let next = paginate
        && !web::rows(
            &html,
            "a.next, a[rel=next], link[rel=next]",
            &[("", "href")],
            16,
        )?
        .is_empty();
    web::catalog::<Registration>(
        &html,
        "a.c",
        &[("", "href"), ("b", ""), ("img", "src")],
        next,
    )
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 2>);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn navigation_is_never_a_short() {
        for route in ["serie/series/", "en/serie/series/", "page/2/", "tag/name/", "short/?id=2"] {
            assert!(!Registration::playable(route));
        }
        assert!(Registration::playable("short/episode-one/"));
    }
}
