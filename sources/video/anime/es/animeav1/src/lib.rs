// SPDX-License-Identifier: GPL-3.0-or-later
mod servers;

use europe_video::Fail;
use omnira_regional_video::{
    Guest, routing,
    web::{self, Episode, Hosted, Result, Web, field, rows},
};
use omnira_source_sdk::{
    content::{Page, Request},
    protocol::{BookDetails, BookPage},
    simple::encode_query_component,
    templates::media::Edition,
};
use std::collections::BTreeMap;

struct Av1;
type AnimeAv1 = Guest<Hosted<Av1>, 5>;
omnira_source_sdk::export_extended_source!(AnimeAv1);

fn show(path: &str) -> Option<&str> {
    let name = web::route(path).ok()?.strip_prefix("media/")?;
    (!name.is_empty() && !name.contains(['/', '.'])).then_some(path)
}

fn episode(path: &str) -> Option<(&str, u32)> {
    let (work, value) = path.rsplit_once('/')?;
    let n: u32 = value.parse().ok()?;
    ((1..=999_999).contains(&n) && n.to_string() == value).then_some((show(work)?, n))
}

fn local(href: &str) -> Option<&str> {
    web::path::<Av1>(href).map(|p| p.trim_end_matches('/'))
}

fn canonical(html: &str, expected: &str) -> Result<()> {
    for row in rows(html, "link[rel=canonical]", &[("", "href")], 2)? {
        if field(&row, 0).and_then(local) != Some(expected) {
            return Err(Fail::Stale);
        }
    }
    Ok(())
}

fn catalog(body: &str) -> Result<BookPage> {
    let mut result = web::empty();
    let mut seen = std::collections::BTreeSet::new();
    for row in rows(
        body,
        "main section div.grid article",
        &[
            ("a[href*='/media/'],a[href^='media/']", "href"),
            ("header h3", ""),
            ("div figure img", "src"),
        ],
        512,
    )? {
        if let Some(path) = field(&row, 0).and_then(local)
            && let Some(title) = field(&row, 1)
            && let Some(item) = web::item::<Av1>(path, title, field(&row, 2))
            && seen.insert(item.key.clone())
        {
            result.books.push(item);
        }
    }
    Ok(result)
}

impl Web for Av1 {
    const ID: &'static str = "org.omnira.es.animeav1";
    const KEY: &'static str = "animeav1";
    const NAME: &'static str = "AnimeAV1";
    const LANG: &'static str = "es";
    const BASE: &'static str = "https://animeav1.com";
    const INFO: &'static str =
        "Anime subtitulado y doblado para México. Selección por episodio y servidor.";
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("latest", "Últimos episodios"),
        ("films", "Películas"),
        ("anime", "Animes"),
        ("airing", "En emisión"),
    ];

    fn list(id: &str, page: u32) -> Result<BookPage> {
        if page != 1 {
            return Ok(web::empty());
        }
        if id == "latest" {
            let html = web::fetch::<Self>(&format!("{}/", Self::BASE))?;
            let mut entries = web::empty();
            for row in rows(
                &html,
                "main section:nth-child(1) div.grid article",
                &[("a", "href"), ("header div", ""), ("div figure img", "src")],
                128,
            )? {
                let Some((work, _)) = field(&row, 0).and_then(local).and_then(episode) else {
                    continue;
                };
                let Some(name) = field(&row, 1) else { continue };
                if let Some(item) = web::item::<Self>(work, name, field(&row, 2))
                    && !entries.books.iter().any(|book| book.key == item.key)
                {
                    entries.books.push(item);
                }
            }
            return Ok(entries);
        }
        let params = match id {
            "films" => "category=pelicula&order=latest_released",
            "anime" => "category=tv-anime",
            "airing" => "&status=emision&order=score",
            _ => return Err(Fail::Unsupported),
        };
        catalog(&web::fetch::<Self>(&format!(
            "{}/catalogo?{params}",
            Self::BASE
        ))?)
    }
    fn search(query: &str, page: u32) -> Result<BookPage> {
        if page != 1 {
            return Ok(web::empty());
        }
        let url = format!(
            "{}/catalogo?search={}",
            Self::BASE,
            encode_query_component(query)
        );
        catalog(&web::fetch::<Self>(&url)?)
    }
    fn kind(path: &str) -> Result<&'static str> {
        show(path).map(|_| "anime").ok_or(Fail::Permission)
    }
    fn details(path: &str, html: &str) -> Result<BookDetails> {
        canonical(html, path)?;
        web::info::<Self>(
            path,
            html,
            &[
                ("main article h1", ""),
                ("main article div.entry p", ""),
                ("main article figure img", "src"),
            ],
            Some("main article header a.btn-line-o"),
        )
    }
    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        canonical(html, path)?;
        let mut found = BTreeMap::new();
        for row in rows(
            html,
            concat!(
                "main section.from-mute article a[href]:not([onclick])",
                ":not(:is(.locked,.premium,[data-locked],[data-premium],[disabled],[aria-disabled=true]))",
                ":not(:is(.locked,.premium,[data-locked],[data-premium],[disabled],[aria-disabled=true]) *)"
            ),
            &[("", "href"), ("", "")],
            512,
        )? {
            let Some(target) = field(&row, 0).and_then(local) else {
                continue;
            };
            let Some((work, n)) = episode(target) else {
                continue;
            };
            if work != path {
                continue;
            }
            let title = field(&row, 1)
                .map(str::to_owned)
                .unwrap_or_else(|| format!("Episodio {n}"));
            if web::ordinal(&title, &["episodio", "ep"]).is_some_and(|v| v != n) {
                continue;
            }
            if let Some(ep) = web::episode::<Self>(target, &title, Some(n)) {
                found.entry(n).or_insert(ep);
            }
        }
        Ok(found.into_values().collect())
    }
    fn playable(path: &str) -> bool {
        episode(path).is_some()
    }
    fn selection(request: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        if request.cursor.is_some() || edition.work_kind != "anime" {
            return Err(Fail::Permission);
        }
        let html = web::fetch::<Self>(&format!("{}/{target}", Self::BASE))?;
        canonical(&html, target)?;
        routing::selected(request, edition, Self::NAME, servers::list(&html)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_media_article_and_episode_only() {
        assert_eq!(episode("media/air/5"), Some(("media/air", 5)));
        assert!(show("media/air/5").is_none());
        assert!(episode("media/air/5/trailer").is_none());
        assert!(episode("media/air/05").is_none());
        assert!(episode("media/air/0").is_none());
        assert!(episode("media/air/5?voice=1").is_none());
    }
}
