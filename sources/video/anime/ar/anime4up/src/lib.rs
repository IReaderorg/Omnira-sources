// SPDX-License-Identifier: Apache-2.0
//! re-3arabi/Anime4up/src/main/kotlin/com/anime4up/anime4up.kt at a8fbff3a12d4.
//! Independently written for the site's public page controls only.
#[path = "../../../../multi/ar/fivetv/src/arabic.rs"]
pub mod arabic;
#[path = "../../../../multi/ar/egydead/src/sites.rs"]
pub mod sites;

use omnira_regional_video::{
    Guest,
    web::{self, Episode, Hosted, Result, Web},
};
use omnira_source_sdk::{
    capabilities::Failure,
    protocol::{BookDetails, BookPage},
    content::{Page, Request},
    templates::media::Edition,
};

struct Registration;
impl Web for Registration {
    const ID: &'static str = "org.omnira.ar.anime4up";
    const KEY: &'static str = "anime4up";
    const NAME: &'static str = "Anime4Up";
    const LANG: &'static str = "ar";
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const BASE: &'static str = "https://w1.anime4up.rest";
    const INFO: &'static str = "تصفّح الأنمي واختر الحلقات والأفلام التي تعرض روابط فيديو مباشرة.";
    fn catalog_path(raw: &str) -> Result<&str> {
        arabic::route(raw)
    }
    const LISTS: &'static [(&'static str, &'static str)] = &[("home", "الرئيسية")];

    fn list(_: &str, n: u32) -> Result<BookPage> {
        if n != 1 {
            return Ok(web::empty());
        }
        let body = web::fetch::<Self>(&format!("{}/", Self::BASE))?;
        arabic::cards(&body, ".main-widget .themexblock, .main-widget .anime-card-container", &[
            ("a[href*='/anime/']", "href"), ("h3", ""), ("img", "data-image"),
            ("img", "src"), ("", ""),
        ], false)
    }

    fn search(query: &str, n: u32) -> Result<BookPage> {
        if n != 1 || arabic::blocked(query) {
            return Ok(web::empty());
        }
        let url = web::query(&format!("{}/", Self::BASE), "s", query)?;
        let body = web::fetch::<Self>(&url)?;
        arabic::cards(
            &body, "div.anime-grid div.anime-card-themex, div.anime-grid div.anime-card-container",
            &[
                (".anime-card-title h3 a[href*='/anime/']", "href"), (".anime-card-title h3 a", ""),
                ("img", "data-image"), ("img", "src"), ("", ""),
            ], false,
        )
    }

    fn kind(path: &str) -> Result<&'static str> {
        slug(path, "anime").map(|_| "anime").ok_or(Failure::InvalidResponse)
    }

    fn details(path: &str, html: &str) -> Result<BookDetails> {
        let details = web::info::<Self>(
            path, html,
            &[
                ("h1.anime-details-title, div.anime-details h1", ""),
                ("p.anime-story", ""), (".anime-thumbnail img", "data-image"),
                ("h1.entry-title", ""), (".anime-thumbnail img", "src"),
            ],
            Some("ul.anime-genres li a"),
        )?;
        if arabic::blocked(&details.title)
            || details.genres.iter().any(|v| arabic::blocked(v))
            || web::rows(html, ".anime-info", &[("", "")], 64)?.iter()
                .any(|row| web::field(row, 0).is_some_and(arabic::blocked))
        {
            return Err(Failure::Permission);
        }
        Ok(details)
    }

    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        let details = Self::details(path, html)?;
        let id = slug(path, "anime").ok_or(Failure::InvalidResponse)?;
        let listed = web::rows(
            html, "#episodesList .themexblock, ul#ULEpisodesList li",
            &[("a[href*='/episode/']", "href"), (".badge.light-soft span", ""), ("a", "")],
            512,
        )?;
        let direct = group(id, &listed)?;
        if !direct.is_empty() {
            return Ok(direct);
        }
        let first = web::rows(
            html, "a.anime-first-ep[href*='/episode/']", &[("", "href")], 2,
        )?;
        let [first] = first.as_slice() else { return Err(Failure::Unavailable) };
        let href = web::field(first, 0).ok_or(Failure::Unavailable)?;
        let url = arabic::url(href).ok_or(Failure::Permission)?;
        let page = web::fetch::<Self>(&url)?;
        let parent = web::rows(
            &page, ".anime-page-link a[href*='/anime/'], .episode-Watch-navigation a[href*='/anime/']",
            &[("", "href")], 4,
        )?;
        if parent.is_empty() || parent.iter().any(|row| {
            web::field(row, 0).and_then(web::path::<Self>).and_then(|v| slug(v, "anime")) != Some(id)
        }) {
            return Err(Failure::Stale);
        }
        let sidebar = web::rows(
            &page, "ul.all-episodes-list li a, ul#ULEpisodesList li a, div.episodes-list-wrapper li a",
            &[("", "href"), ("", ""), ("", "title")], 512,
        )?;
        if !sidebar.is_empty() {
            return group(id, &sidebar);
        }
        let info = web::rows(html, ".anime-info", &[("", "")], 64)?;
        if info.iter().any(|row| web::field(row, 0).is_some_and(|v| {
            v.contains("فيلم") || v.to_ascii_lowercase().contains("movie")
        })) {
            let path = web::path::<Self>(href).ok_or(Failure::Permission)?;
            return arabic::film(path, &details.title);
        }
        Err(Failure::Unavailable)
    }

    fn playable(target: &str) -> bool {
        arabic::expand(target).is_ok_and(|path| slug(&path, "episode").is_some())
    }

    fn selection(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        if edition.work_kind != "anime" {return Err(Failure::Permission);}
        let url = format!("{}/{}", Self::BASE, arabic::expand(target)?);
        let html = web::fetch::<Self>(&url)?;
        // Old pages expose literal destinations. A4SL buttons and opaque
        // identifiers must not become requests or extractor arguments.
        let mut files = arabic::files(&html,
            "li[data-watch^='https://']:not([data-a4sl-download]):not([data-premium])", "data-watch")?;
        for parent in ["div#episode-watch-content","noscript","div.player-iframe"] {
            files.extend(arabic::files(&html, &format!("{parent} iframe[src]:not([data-premium])"), "src")?);
        }
        for target in [
            "div.download-list table tbody tr td.td-link a",
            "div#download table tbody tr td.td-link a",
            "div.episode-download-container table tbody tr td.td-link a",
            "div.download-links a", "a.btn-download",
        ] {
            files.extend(arabic::files(&html, &format!(
                "{target}[href]:not([data-a4sl-download]):not([data-premium])"
            ),"href")?);
        }
        sites::choose(req,edition,&url,files,&[sites::routes::Service::FourShared])
    }
}

fn slug<'a>(path: &'a str, role: &str) -> Option<&'a str> {
    let (prefix, slug) = path.trim_end_matches('/').split_once('/')?;
    (role == prefix && !slug.is_empty() && !slug.contains('/')).then_some(slug)
}

fn group(id: &str, rows: &[web::Row]) -> Result<Vec<Episode>> {
    let mut episodes = arabic::Episodes::default();
    for row in rows {
        let Some(href) = web::field(row, 0) else { continue };
        let Some(path) = web::path::<Registration>(href) else { continue };
        let Some(rest) = slug(path, "episode").and_then(|slug| slug.strip_prefix(id))
            .and_then(|v| v.strip_prefix('-')).and_then(web::form_value) else { continue };
        let Some(label) = web::field(row, 1).or_else(|| web::field(row, 2)) else { continue };
        let markers = ["الحلقة", "حلقة", "episode", "ep"];
        let Some(n) = arabic::digits(label).or_else(|| web::ordinal(label, &markers)) else {
            continue;
        };
        let Some(last) = rest.rsplit('-').next().and_then(arabic::digits) else { continue };
        if last != n || (rest.contains('-') && !markers.iter().any(|word| {
            rest.strip_prefix(word).and_then(|v| v.strip_prefix('-')).and_then(arabic::digits) == Some(n)
        })) {
            continue;
        }
        episodes.add(href, label, None, n)?;
    }
    Ok(episodes.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sidebar_rejects_variant_and_mismatched_coordinates() {
        let row = |key: &str, title: &str| vec![Some(key.into()), Some(title.into()), None];
        let episodes = group("quiet-river", &[
            row("/episode/quiet-river-extended-episode-3/", "3"),
            row("/episode/quiet-river-episode-30/", "3"),
            row("/episode/quiet-river-episode-3/", "٣"),
        ]).unwrap();
        assert_eq!(episodes.len(), 1);
        assert_eq!(episodes[0].target, "episode/quiet-river-episode-3/");
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 2>);
