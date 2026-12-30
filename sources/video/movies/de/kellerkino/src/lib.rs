// SPDX-License-Identifier: GPL-3.0-or-later
//! Bnyro GermanProviders, KellerKino v1. See NOTICE for reuse terms.
use omnira_regional_video::{
    Guest, routing,
    web::{self, Episode, Hosted, Result, Web, field, rows},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request, Track},
    protocol::{BookDetails, BookPage},
    simple::encode_query_component,
    templates::media::Edition,
};

struct Kellerkino;
type Source = Guest<Hosted<Kellerkino>>;
omnira_source_sdk::export_extended_source!(Source);

fn movie_page(path: &str, body: &str) -> Result<String> {
    let roots = rows(body, "article.movie-detail", &[("h1", "")], 2)?;
    let [root] = roots.as_slice() else {
        return Err(Failure::Unavailable);
    };
    let title = field(root, 0).ok_or(Failure::Unavailable)?;
    for row in rows(body, "link[rel=canonical]", &[("", "href")], 2)? {
        let href = field(&row, 0).ok_or(Failure::Stale)?;
        if href
            .strip_prefix(Kellerkino::BASE)
            .unwrap_or(href)
            .trim_end_matches('/')
            != format!("/{}", path.trim_end_matches('/'))
        {
            return Err(Failure::Stale);
        }
    }
    let blocked = concat!(
        ".paywall, .locked, .premium, [data-premium=true]:not(iframe), [data-locked=true]:not(iframe), ",
        "[data-drm]:not(iframe), [data-license]:not(iframe), [data-encrypted]:not(iframe), [data-requires-login], ",
        "form input[type=password], [itemprop=isAccessibleForFree][content=false]"
    );
    if !rows(body, blocked, &[("", "class")], 64)?.is_empty() {
        return Err(Failure::Permission);
    }
    Ok(title.to_owned())
}

fn choices(path: &str, body: &str) -> Result<(String, Vec<Track>)> {
    let title = movie_page(path, body)?;
    let tracks =
        german_players::frames(body, "article.movie-detail iframe[src]", Edition::movie())?;
    Ok((title, tracks))
}

impl Web for Kellerkino {
    const ID: &'static str = "org.omnira.de.kellerkino";
    const KEY: &'static str = "kellerkino";
    const NAME: &'static str = "Kellerkino";
    const LANG: &'static str = "de";
    const BASE: &'static str = "https://www.kellerkino.com";
    const INFO: &'static str = "Filme mit separat freizugebenden Wiedergabequellen.";
    const LISTS: &'static [(&'static str, &'static str)] = &[("filme", "Filme")];
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;

    fn list(_: &str, page: u32) -> Result<BookPage> {
        if page != 1 {
            return Ok(web::empty());
        }
        let body = web::fetch::<Self>(&format!("{}/", Self::BASE))?;
        web::catalog::<Self>(
            &body,
            "section.top-strip a.top-cover, section.movie-list-section a.movie-thumb",
            &[
                ("", "href"),
                ("img", "alt"),
                ("img", "src"),
                ("", "title"),
                ("img", "data-dmt-theme-src"),
            ],
            false,
        )
    }

    fn search(query: &str, page: u32) -> Result<BookPage> {
        let query = encode_query_component(query);
        let body = web::fetch::<Self>(&format!("{}/seite/{page}/?s={query}", Self::BASE))?;
        let next = format!("/seite/{}/?s=", page + 1);
        let more = page < 1000
            && rows(
                &body,
                "a.next[href], a[rel~=next], link[rel~=next]",
                &[("", "href")],
                32,
            )?
            .iter()
            .filter_map(|row| field(row, 0))
            .any(|href| {
                href.strip_prefix(Self::BASE)
                    .unwrap_or(href)
                    .strip_prefix(&next)
                    .is_some_and(|encoded| encoded.replace('+', "%20") == query)
            });
        web::catalog::<Self>(
            &body,
            "article.movie-card",
            &[("h2 a", "href"), ("h2", ""), (".movie-thumb img", "src")],
            more,
        )
    }

    fn kind(path: &str) -> Result<&'static str> {
        if web::route(path)?.split('/').any(|part| {
            matches!(
                part.to_ascii_lowercase().as_str(),
                "seite"
                    | "suche"
                    | "genre"
                    | "tag"
                    | "kontakt"
                    | "premium"
                    | "wp-json"
                    | "user"
                    | "profil"
                    | "register"
                    | "password"
            )
        }) {
            return Err(Failure::Permission);
        }
        Ok("movie")
    }

    fn playable(path: &str) -> bool {
        Self::kind(path).is_ok()
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        movie_page(path, body)?;
        let mut info = web::info::<Self>(
            path,
            body,
            &[
                ("article.movie-detail h1", ""),
                ("section.movie-description", ""),
                (".poster-box img", "src"),
            ],
            None,
        )?;
        for row in rows(body, ".info-list > div", &[("dt", ""), ("dd", "")], 32)? {
            if field(&row, 0).is_some_and(|s| s.trim_end_matches(':') == "Genre")
                && let Some(tags) = field(&row, 1)
            {
                info.genres = tags
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty() && s.len() <= 96 && !s.contains(char::is_control))
                    .take(32)
                    .map(str::to_owned)
                    .collect();
                break;
            }
        }
        Ok(info)
    }

    fn episodes(path: &str, body: &str) -> Result<Vec<Episode>> {
        let (title, _) = choices(path, body)?;
        web::film::<Self>(path, &title)
    }

    fn selection(request: &Request, edition: Edition<'_>, path: &str) -> Result<Page> {
        if edition.work_kind != Self::kind(path)? {
            return Err(Failure::Permission);
        }
        let body = web::fetch::<Self>(&format!("{}/{path}", Self::BASE))?;
        let (title, tracks) = choices(path, &body)?;
        routing::selected(request, edition, &title, tracks)
    }
}
