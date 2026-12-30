// SPDX-License-Identifier: Apache-2.0
//! re-3arabi/5TV/src/main/kotlin/com/tv/5tv.kt at a8fbff3a12d4.
//! Independently written for the site's public page controls only.
pub mod arabic;

#[path = "../../egydead/src/sites.rs"]
pub mod sites;
use omnira_regional_video::{
    Guest,
    web::{self, Episode, Hosted, Result, Web},
};
use omnira_source_sdk::{
    capabilities::Failure,
    protocol::{BookDetails, BookPage},
};
use omnira_source_sdk::{
    content::{Page, Request},
    templates::media::Edition,
};

struct Registration;
impl Web for Registration {
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const ID: &'static str = "org.omnira.ar.fivetv";
    const KEY: &'static str = "fivetv";
    const NAME: &'static str = "5TV";
    const LANG: &'static str = "ar";
    const BASE: &'static str = "https://5tv.rest";
    const INFO: &'static str = "تصفّح الأفلام والمسلسلات واختر ملف الفيديو المتاح للحلقة أو الفيلم.";
    fn catalog_path(raw: &str) -> Result<&str> {
        arabic::route(raw)
    }
    const LISTS: &'static [(&'static str, &'static str)] = &[("home", "الرئيسية")];

    fn list(_: &str, page: u32) -> Result<BookPage> {
        if page != 1 {
            return Ok(web::empty());
        }
        let body = web::fetch::<Self>(&format!("{}/", Self::BASE))?;
        cards(
            &body,
            "section.ftv-home-section article.ftv-home-poster-card, section.ftv-home-section article.ftv-status-row__card",
        )
    }

    fn search(query: &str, page: u32) -> Result<BookPage> {
        if page != 1 || arabic::blocked(query) {
            return Ok(web::empty());
        }
        let url = web::query(&format!("{}/search/", Self::BASE), "q", query)?;
        cards(&web::fetch::<Self>(&url)?, ".ftv-search-grid article")
    }

    fn kind(path: &str) -> Result<&'static str> {
        match path.split_once('/') {
            Some(("movie", rest)) if !rest.is_empty() => Ok("movie"),
            Some(("series" | "show", rest)) if !rest.is_empty() => Ok("series"),
            Some(("anime", rest)) if !rest.is_empty() => Ok("anime"),
            _ => Err(Failure::InvalidResponse),
        }
    }

    fn details(path: &str, html: &str) -> Result<BookDetails> {
        let info = web::info::<Self>(
            path,
            html,
            &[
                ("h1.ftv-content-hero__title", ""),
                (".ftv-content-hero__description p", ""),
                (".ftv-content-hero__poster img", "src"),
            ],
            Some(".ftv-content-hero__genres a"),
        )?;
        if arabic::blocked(&info.title) || info.genres.iter().any(|v| arabic::blocked(v)) {
            return Err(Failure::Permission);
        }
        Ok(info)
    }

    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        let details = Self::details(path, html)?;
        if Self::kind(path)? == "movie" {
            if controls(html)?.is_empty() {
                return Err(Failure::Unavailable);
            }
            return arabic::film(path, &details.title);
        }
        let panels = web::rows(
            html,
            ".ftv-season-tabs__panels .ftv-season-panel, [data-season-panel]",
            &[("", "id")],
            64,
        )?;
        let selector = if panels.is_empty() {
            ".ftv-series-episodes-grid .ftv-episode-completion-item, .ftv-episodes-grid .ftv-episode-completion-item"
        } else {
            ".ftv-season-tabs__panels .ftv-season-panel, [data-season-panel], .ftv-season-panel .ftv-episode-completion-item, [data-season-panel] .ftv-episode-completion-item"
        };
        let records = web::rows(
            html,
            selector,
            &[
                ("", "class"),
                ("", "data-season-panel"),
                ("", "id"),
                ("a.ftv-series-episode-card, a.ftv-episode-card", "href"),
                (
                    ".ftv-series-episode-card__body strong, .ftv-episode-card__text strong",
                    "",
                ),
                (
                    ".ftv-series-episode-card__body small, .ftv-episode-card__text small",
                    "",
                ),
            ],
            512,
        )?;
        sequence(&records, !panels.is_empty())
    }

    fn playable(target: &str) -> bool {
        arabic::expand(target).is_ok_and(
            |p| matches!(p.split_once('/'), Some(("movie" | "episode", rest)) if !rest.is_empty()),
        )
    }

    fn selection(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        let path = arabic::expand(target)?;
        if req.extraction()?.1.is_some()
            || !matches!(
                (path.split('/').next(), edition.work_kind),
                (Some("movie"), "movie") | (Some("episode"), "anime" | "series")
            )
        {
            return Err(Failure::Permission);
        }
        let url = format!("{}/{}", Self::BASE, path);
        let html = web::fetch::<Self>(&url)?;
        let slug = web::form_value(&path)
            .ok_or(Failure::Permission)?
            .replace(['-', '_', '/'], " ");
        for row in web::rows(
            &html,
            "h1.ftv-content-hero__title, .ftv-content-hero__genres a",
            &[("", "")],
            64,
        )? {
            if let Some(title) = web::field(&row, 0) {
                if arabic::blocked(title) {
                    return Err(Failure::Permission);
                }
                arabic::compatible(arabic::episode(&slug), arabic::episode(title))?;
                arabic::compatible(arabic::season(&slug), arabic::season(title))?;
            }
        }
        let downloads = downloadable(&html)?;
        let mut entries = watch(&html)?;
        entries.extend(downloads.iter().cloned());
        match sites::registered(req, edition, &url, entries) {
            Err(Failure::Unavailable) => {}
            result => return result,
        }
        // Preserve the one local file-list fallback. A watch tab is never
        // the download page and cannot authorize a second origin here.
        let mut child = None;
        for row in downloads {
            let Some(value) = web::field(&row, 0).and_then(arabic::url) else {
                continue;
            };
            if row.get(6).is_some_and(Option::is_some)
                || value == url
                || child.as_ref().is_some_and(|previous| previous != &value)
            {
                return Err(Failure::Unavailable);
            }
            child = Some(value);
        }
        let file = child.ok_or(Failure::Unavailable)?;
        let page = web::fetch::<Self>(&file)?;
        sites::registered(
            req,
            edition,
            &file,
            sites::controls(&page, "a[href]", "href")?,
        )
    }
}

fn downloadable(html: &str) -> Result<Vec<web::Row>> {
    sites::controls(
        html,
        ".ftv-download-list article.ftv-download-server a[href]",
        "href",
    )
}

fn watch(html: &str) -> Result<Vec<web::Row>> {
    let mut entries = sites::controls(html, ".ftv-player-iframe[src]", "src")?;
    entries.retain(|row| web::field(row, 0).is_some_and(sites::routes::public_player_origin));
    // data-server-id belongs to an access POST. Do not fall back to that
    // tab's pre-approval URL or substitute a different player's hostname.
    entries.extend(sites::controls(
        html,
        ".ftv-watch-tabs button.ftv-watch-tab[data-server-url]:not([data-server-id])",
        "data-server-url",
    )?);
    Ok(entries)
}

fn controls(body: &str) -> Result<Vec<web::Row>> {
    let mut rows = downloadable(body)?;
    rows.extend(watch(body)?);
    Ok(rows)
}

fn cards(body: &str, selector: &str) -> Result<BookPage> {
    arabic::cards(
        body,
        selector,
        &[
            (
                ".ftv-home-poster-card__image, a.ftv-status-row__link",
                "href",
            ),
            (".ftv-home-poster-card__title, h3", ""),
            ("img", "src"),
            ("img", "data-src"),
            ("", ""),
        ],
        false,
    )
}

fn sequence(rows: &[web::Row], panels: bool) -> Result<Vec<Episode>> {
    let mut result = arabic::Episodes::default();
    let mut season = None;
    for row in rows {
        if !web::field(row, 0).is_some_and(|s| {
            s.split_whitespace()
                .any(|c| c == "ftv-episode-completion-item")
        }) {
            season = web::field(row, 1).and_then(arabic::digits).or_else(|| {
                web::field(row, 2)?
                    .rsplit('-')
                    .next()
                    .and_then(arabic::digits)
            });
            continue;
        }
        let (Some(href), Some(title)) = (web::field(row, 3), web::field(row, 4)) else {
            continue;
        };
        let number =
            web::ordinal(title, &["الحلقة", "حلقة", "episode"]).or_else(|| arabic::digits(title));
        let Some(number) = number else { continue };
        let explicit = web::field(row, 5).and_then(|v| web::ordinal(v, &["الموسم", "season"]));
        if panels && (season.is_none() || explicit.is_some() && season != explicit) {
            continue;
        }
        result.add(href, title, season.or(explicit), number)?;
    }
    Ok(result.finish())
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn broken_panel_does_not_inherit_a_previous_season() {
        let panel = |n: &str| vec![None, Some(n.to_owned())];
        let ep = |n| {
            vec![
                Some("ftv-episode-completion-item".into()),
                None,
                None,
                Some(format!("/episode/{n}/")),
                Some(format!("Episode {n}")),
                None,
            ]
        };
        let items = sequence(&[panel("٢"), ep(4), panel("?"), ep(3)], true).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].number, Some(4));
        assert_eq!(items[0].season.as_ref().unwrap().0, 2);
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 4>);
