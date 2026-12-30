// SPDX-License-Identifier: GPL-3.0-or-later
use film_controls::{PASSIVE, frames::local_page};
use film_controls::{coordinate::excluded, frames::Frames};
use omnira_regional_video::{
    Guest,
    web::{self, Episode, Hosted, Result, Web, field, rows},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    protocol::{BookDetails, BookPage},
    templates::media::Edition,
};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

fn local(raw: &str) -> Option<(&str, &str)> {
    let path = web::route(raw).ok()?.trim_end_matches('/');
    let (section, slug) = path.split_once('/')?;
    if slug.contains('/') || slug.len() > 140 || excluded(slug) || slug == "page" {
        return None;
    }
    Some((section, slug))
}

fn coords(raw: &str) -> Option<(u32, u32)> {
    let (s, e) = raw.split_once('-')?;
    let positive = |v: &str| {
        v.trim()
            .parse::<u32>()
            .ok()
            .filter(|n| (1..=999_999).contains(n))
    };
    Some((positive(s)?, positive(e)?))
}

fn split(raw: &str) -> Option<(&str, &'static str)> {
    let (slot, path) = raw.split_once('/')?;
    if slot == "film" && Registration::kind(path).ok()? == "movie" {
        return Some((path, "movie"));
    }
    let (s, e) = coords(slot)?;
    if slot != format!("{s}-{e}")
        || !matches!(local(path)?.0, "episodes" | "episodios" | "episodio")
    {
        return None;
    }
    Some((path, "series"))
}

fn catalog(url: &str, search: bool, page: u32) -> Result<BookPage> {
    let body = web::fetch::<Registration>(url)?;
    let (query, fields) = if search {
        (
            "div.result-item article",
            [
                ("div.details div.title a", "href"),
                ("div.details div.title a", ""),
                ("div.image div.thumbnail img", "src"),
                ("div.details div.title a", "title"),
                ("div.image div.thumbnail img", "data-src"),
            ],
        )
    } else {
        (
            "article.item",
            [
                ("div.poster a", "href"),
                ("div.data h3 a", ""),
                ("div.poster img", "src"),
                ("div.poster a", "title"),
                ("div.poster img", "data-src"),
            ],
        )
    };
    let mut result = web::catalog::<Registration>(&body, query, &fields, page < 1000)?;
    result.books.retain(|v| !excluded(&v.title));
    result.has_next_page &= !result.books.is_empty();
    Ok(result)
}

#[derive(Deserialize)]
struct OptionPage {
    embed_url: String,
    #[serde(default)]
    drm: Option<serde_json::Value>,
    #[serde(default)]
    headers: Option<serde_json::Value>,
    #[serde(default)]
    license: Option<serde_json::Value>,
}

fn item_id(raw: &str) -> bool {
    (1..=12).contains(&raw.len())
        && !raw.starts_with('0')
        && raw.bytes().all(|v| v.is_ascii_digit())
}

fn resolve(body: &str, kind: &str) -> Result<Frames> {
    let query = format!("li.dooplay_player_option{PASSIVE}");
    let mut post_id = None;
    let mut options = Vec::new();
    for row in rows(
        body,
        &query,
        &[
            ("", "data-post"),
            ("", "data-type"),
            ("", "data-nume"),
            ("", ""),
        ],
        64,
    )? {
        let (Some(post), Some(media), Some(num)) = (field(&row, 0), field(&row, 1), field(&row, 2))
        else {
            continue;
        };
        let title = field(&row, 3).unwrap_or("");
        if excluded(title)
            || !item_id(post)
            || !item_id(num)
            || !matches!(
                (kind, media),
                ("movie", "movie") | ("series", "tv" | "episode" | "tvshow")
            )
        {
            continue;
        }
        if post_id.as_deref().is_some_and(|id| id != post) {
            return Err(Failure::Stale);
        }
        post_id = Some(post.to_owned());
        let url = format!(
            "{}/wp-json/dooplayer/v2/{post}/{media}/{num}",
            Registration::BASE
        );
        if options.iter().any(|(prior, _)| prior == &url) {
            continue;
        }
        options.push((url, title.to_owned()));
    }
    // One remaining approved request after the episode HTML. The returned
    // public embed is a proposal for the player, never a cross-origin GET.
    let (url, label) = options.first().ok_or(Failure::Unavailable)?;
    let json = web::fetch::<Registration>(url)?;
    let data: OptionPage = serde_json::from_str(&json).map_err(|_| Failure::InvalidResponse)?;
    if data.drm.is_some() || data.license.is_some() || data.headers.is_some() {
        return Err(Failure::Permission);
    }
    let mut frames = Frames::default();
    frames.push(&data.embed_url, label, kind);
    Ok(frames)
}

struct Registration;

impl Web for Registration {
    const ID: &'static str = "org.omnira.es.doramaslatinox";
    const KEY: &'static str = "doramaslatinox";
    const BASE: &'static str = "https://doramafox.es";
    const LANG: &'static str = "es";
    const NAME: &'static str = "DoramasLatinoX";
    const INFO: &'static str =
        "Elige una película o un episodio y revisa el servidor antes de reproducirlo.";
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("movies", "Todas las películas"),
        ("completo", "Completos"),
        ("emision", "En emisión"),
        ("latino", "Latino"),
        ("subtitulado", "Subtitulado"),
        ("dorama", "Doramas"),
        ("serie", "Series"),
        ("corea-del-sur", "Corea del Sur"),
        ("china", "China"),
        ("japon", "Japón"),
        ("tailandia", "Tailandia"),
        ("taiwan", "Taiwán"),
        ("singapur", "Singapur"),
        ("estados-unidos", "Estados Unidos"),
        ("series", "Todas las series"),
    ];

    fn list(section: &str, n: u32) -> Result<BookPage> {
        let root = match section {
            "movies" | "series" => format!("{section}/"),
            "completo" | "emision" => format!("estado/{section}/"),
            "latino" => "audio/latino/".to_string(),
            "subtitulado" => "audio/subtitulado".to_string(),
            "dorama" | "serie" => format!("tipo/{section}/"),
            "corea-del-sur" | "china" | "japon" | "tailandia" | "taiwan" | "singapur"
            | "estados-unidos" => format!("pais/{section}/"),
            _ => return Err(Failure::Permission),
        };
        let path = if n == 1 {
            root
        } else {
            format!("{}/page/{n}/", root.trim_end_matches('/'))
        };
        catalog(&format!("{}/{path}", Self::BASE), false, n)
    }

    fn search(query: &str, n: u32) -> Result<BookPage> {
        if excluded(query) {
            return Ok(web::empty());
        }
        let middle = if n == 1 {
            String::new()
        } else {
            format!("page/{n}/")
        };
        let q = omnira_source_sdk::simple::encode_query_component(query);
        catalog(&format!("{}/{middle}?s={q}", Self::BASE), true, n)
    }

    fn kind(path: &str) -> Result<&'static str> {
        match local(path).map(|v| v.0) {
            Some("movies" | "peliculas") => Ok("movie"),
            Some("series" | "tvshows" | "doramas") => Ok("series"),
            _ => Err(Failure::Permission),
        }
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        let book = web::info::<Self>(
            path,
            body,
            &[
                ("h1", ""),
                ("meta[property='og:description']", "content"),
                ("meta[property='og:image']", "content"),
            ],
            Some("div.sgeneros a"),
        )?;
        if excluded(&book.title) || book.genres.iter().any(|v| excluded(v)) {
            return Err(Failure::Permission);
        }
        Ok(book)
    }

    fn episodes(path: &str, body: &str) -> Result<Vec<Episode>> {
        let details = Self::details(path, body)?;
        let episodic = !rows(body, "ul.episodios", &[("", "id")], 64)?.is_empty();
        if (Self::kind(path)? == "series") != episodic {
            return Err(Failure::Stale);
        }
        if !episodic {
            return Ok(vec![Episode {
                target: format!("film/{path}"),
                title: details.title,
                number: None,
                season: None,
            }]);
        }
        let mut result = BTreeMap::new();
        let mut pages = BTreeSet::new();
        for row in rows(
            body,
            "ul.episodios a[href]",
            &[
                ("", "href"),
                ("div.numerando", ""),
                ("div.episodiotitle", ""),
            ],
            512,
        )? {
            let Some((s, ep)) = field(&row, 1).and_then(coords) else {
                continue;
            };
            let Some(link) = field(&row, 0).and_then(|v| local_page::<Self>(v, path)) else {
                continue;
            };
            let target = format!("{s}-{ep}/{link}");
            if !Self::playable(&target) {
                continue;
            }
            let title = field(&row, 2)
                .filter(|v| v.len() <= 256 && !excluded(v))
                .map_or_else(|| format!("Episodio {ep}"), str::to_owned);
            let entry = Episode {
                target,
                title,
                number: Some(ep),
                season: Some((s, format!("Temporada {s}"))),
            };
            if !pages.insert(link.to_string()) || result.insert((s, ep), entry).is_some() {
                return Err(Failure::Stale);
            }
        }
        Ok(result.into_values().collect())
    }

    fn playable(target: &str) -> bool {
        split(target).is_some()
    }

    fn selection(req: &Request, edition: Edition<'_>, raw: &str) -> Result<Page> {
        let (page, kind) = split(raw).ok_or(Failure::Permission)?;
        if edition.work_kind != kind {
            return Err(Failure::Permission);
        }
        let body = web::fetch::<Self>(&format!("{}/{page}", Self::BASE))?;
        resolve(&body, kind)?.selected(req, edition, Self::NAME)
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 3>);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_guess_an_episode_from_missing_or_mixed_numbers() {
        assert_eq!(coords("2 - 03"), Some((2, 3)));
        for raw in ["", "0-1", "2", "2--1", "2-1-3", "3-5-6"] {
            assert_eq!(coords(raw), None);
        }
        assert!(!item_id("2/next"));
        assert!(!item_id("trailer"));
        assert!(!item_id("0"));
    }
}
