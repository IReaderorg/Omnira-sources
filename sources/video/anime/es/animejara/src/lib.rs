// SPDX-License-Identifier: GPL-3.0-or-later
use film_controls::frames::local_page;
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

fn slug(path: &str) -> Option<&str> {
    let slug = web::route(path)
        .ok()?
        .strip_prefix("anime/")?
        .trim_end_matches('/');
    (slug.len() <= 128 && !slug.contains('/') && !excluded(slug)).then_some(slug)
}

fn number(raw: &str) -> Option<u32> {
    if !(1..=6).contains(&raw.len()) || !raw.bytes().all(|v| v.is_ascii_digit()) {
        return None;
    }
    raw.parse::<u32>().ok().filter(|v| *v > 0)
}

fn episode(path: &str) -> Option<(&str, u32, u32)> {
    let value = web::route(path)
        .ok()?
        .strip_prefix("episode/")?
        .trim_end_matches('/');
    let (id, pair) = value.rsplit_once('-')?;
    let (s, e) = pair.split_once('x')?;
    if id.is_empty() || id.len() > 128 || id.contains('/') || excluded(id) {
        return None;
    }
    Some((id, number(s)?, number(e)?))
}

fn catalog(url: &str, latest: bool, page: u32) -> Result<BookPage> {
    let body = web::fetch::<Registration>(url)?;
    let mut found = web::empty();
    let mut seen = BTreeSet::new();
    let (selector, columns) = if latest {
        (
            "div.anime-grid a.ep-card",
            [
                ("", "href"),
                ("div.ep-info div.ep-name", ""),
                ("div.ep-poster-wrap img", "data-src"),
                ("div.ep-poster-wrap img", "src"),
            ],
        )
    } else {
        (
            "div.anime-grid div.anime-card-wrapper",
            [
                ("a.anime-card", "href"),
                ("h3.card-title", ""),
                ("img.card-poster", "data-src"),
                ("img.card-poster", "src"),
            ],
        )
    };
    for row in rows(&body, selector, &columns, 256)? {
        let (Some(path), Some(title)) = (
            field(&row, 0).and_then(web::path::<Registration>),
            field(&row, 1),
        ) else {
            continue;
        };
        if excluded(title) {
            continue;
        }
        let Some(id) = episode(path).map(|v| v.0).or_else(|| slug(path)) else {
            continue;
        };
        let work = format!("/anime/{id}");
        if let Some(mut book) = web::item::<Registration>(&work, title, field(&row, 2))
            && seen.insert(book.key.clone())
        {
            if book.cover_url.is_none() {
                book.cover_url = web::item::<Registration>(&work, title, field(&row, 3))
                    .and_then(|b| b.cover_url);
            }
            found.books.push(book);
        }
    }
    found.has_next_page = !latest && page < 1000 && !found.books.is_empty();
    Ok(found)
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Coordinate {
    Digits(String),
    Integer(u32),
}

impl Coordinate {
    fn get(&self) -> Option<u32> {
        match self {
            Self::Digits(raw) => number(raw),
            Self::Integer(n) => (1..=999_999).contains(n).then_some(*n),
        }
    }
}

#[derive(Deserialize)]
struct Season {
    numero_temporada: Coordinate,
    episodios: Option<Vec<Item>>,
}

#[derive(Deserialize)]
struct Item {
    numero_episodio: Option<Coordinate>,
    nombre_episodio: Option<String>,
}

fn metadata(body: &str, expected: &str) -> Result<Vec<Season>> {
    let mut data = None;
    let mut seen_slug = false;
    for row in rows(body, "script:not([src])", &[("", "")], 128)? {
        let Some(script) = field(&row, 0) else {
            continue;
        };
        // Semicolons inside JSON episode names are not statement boundaries.
        let mut quote = None;
        let mut escaped = false;
        for statement in script.split(|c| {
            if escaped {
                escaped = false;
            } else if let Some(end) = quote {
                if c == '\\' {
                    escaped = true;
                } else if c == end {
                    quote = None;
                }
            } else if matches!(c, '\'' | '"' | '\x60') {
                quote = Some(c);
            } else {
                return c == ';';
            }
            false
        }) {
            let Some(rest) = statement.trim().strip_prefix("const ") else {
                continue;
            };
            let Some((name, value)) = rest.split_once('=') else {
                continue;
            };
            let value = value.trim();
            match name.trim() {
                "ANIME_SLUG" => {
                    let literal = ['\'', '"']
                        .into_iter()
                        .find_map(|q| value.strip_prefix(q)?.strip_suffix(q));
                    if seen_slug || literal != Some(expected) {
                        return Err(Failure::Stale);
                    }
                    seen_slug = true;
                }
                "TEMPORADAS_DATA" => {
                    if data.is_some() || value.len() > 384 * 1024 {
                        return Err(Failure::InvalidResponse);
                    }
                    data = Some(serde_json::from_str(value).map_err(|_| Failure::InvalidResponse)?);
                }
                _ => {}
            }
        }
    }
    data.ok_or(Failure::Unavailable)
}

// Only literal single-argument button values. No dynamic expressions,
// additional statements or evaluator, and never pass a URL as a work key.
fn literal(button: &str) -> Option<&str> {
    let call = button
        .trim()
        .strip_suffix(';')
        .unwrap_or(button.trim())
        .trim_end();
    let value = call.strip_prefix("playVideo(")?.strip_suffix(')')?.trim();
    let quote @ ('\'' | '"') = value.chars().next()? else {
        return None;
    };
    let uri = value.strip_prefix(quote)?.strip_suffix(quote)?.trim();
    (uri.starts_with("https://")
        && uri.len() < 512
        && !uri.contains(['\'', '"', '\\', '(', ')', ';'])
        && !uri.chars().any(char::is_whitespace))
    .then_some(uri)
}

struct Registration;

impl Web for Registration {
    const ID: &'static str = "org.omnira.es.animejara";
    const KEY: &'static str = "animejara";
    const BASE: &'static str = "https://animejara.com";
    const LANG: &'static str = "es";
    const NAME: &'static str = "Animejara";
    const INFO: &'static str =
        "Series y episodios subtitulados. Selecciona un servidor para el episodio elegido.";
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const NSFW: bool = true;
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("latest", "Episodios nuevos"),
        ("catalogo", "Catálogo"),
        ("accion", "Acción"),
        ("amor", "Amor"),
        ("artes-marciales", "Artes marciales"),
        ("aventura", "Aventura"),
        ("carreras", "Carreras"),
        ("ciencia-ficcion", "Ciencia ficción"),
        ("comedia", "Comedia"),
        ("comidas", "Comidas"),
        ("crimen", "Crimen"),
        ("demonios", "Demonios"),
        ("deportes", "Deportes"),
        ("drama", "Drama"),
        ("escolar", "Escolar"),
        ("espacial", "Espacial"),
        ("espadachin", "Espadachín"),
        ("familia", "Familia"),
        ("fantasia", "Fantasía"),
        ("historico", "Histórico"),
        ("isekai", "Isekai"),
        ("josei", "Josei"),
        ("juegos", "Juegos"),
        ("magia", "Magia"),
        ("mecha", "Mecha"),
        ("militar", "Militar"),
        ("misterio", "Misterio"),
        ("musica", "Música"),
        ("parodia", "Parodia"),
        ("psicologico", "Psicológico"),
        ("recuerdos", "Recuerdos"),
        ("robots", "Robots"),
        ("romance", "Romance"),
        ("samurai", "Samurai"),
        ("seinen", "Seinen"),
        ("shoujo", "Shoujo"),
        ("shounen", "Shounen"),
        ("sobrenatural", "Sobrenatural"),
        ("studio-ghibli", "Studio Ghibli"),
        ("superpoderes", "Superpoderes"),
        ("suspenso", "Suspenso"),
        ("terror", "Terror"),
        ("vampiros", "Vampiros"),
        ("yaoi", "Yaoi"),
        ("yuri", "Yuri"),
        ("zombies", "Zombies"),
    ];

    fn list(section: &str, page: u32) -> Result<BookPage> {
        if section == "latest" {
            return if page == 1 {
                catalog(&format!("{}/inicio", Self::BASE), true, 1)
            } else {
                Ok(web::empty())
            };
        }
        let mut url = format!("{}/catalogo", Self::BASE);
        if section != "catalogo" {
            let (tag, _) = Self::LISTS
                .iter()
                .find(|s| s.0 == section)
                .ok_or(Failure::Permission)?;
            let mut name = tag.replace('-', "+");
            name[..1].make_ascii_uppercase();
            url.push_str(&format!("?tag={name}"));
        }
        if page > 1 {
            url.push(if url.contains('?') { '&' } else { '?' });
            url.push_str(&format!("paged={page}"));
        }
        catalog(&url, false, page)
    }

    fn search(query: &str, page: u32) -> Result<BookPage> {
        if excluded(query) {
            return Ok(web::empty());
        }
        let q = omnira_source_sdk::simple::encode_query_component(query);
        let mut url = format!("{}/catalogo/?q={q}", Self::BASE);
        if page > 1 {
            url.push_str(&format!("&paged={page}"));
        }
        catalog(&url, false, page)
    }

    fn kind(path: &str) -> Result<&'static str> {
        slug(path).map(|_| "anime").ok_or(Failure::Permission)
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        let info = web::info::<Self>(
            path,
            body,
            &[
                ("h1.anime-title-desktop", ""),
                ("div.anime-sinopsis-contenedor div", ""),
                (
                    "div.poster-container img.main-poster-img[data-src^='/']:not([data-src^='//'])",
                    "data-src",
                ),
                ("h1.anime-title-mobile", ""),
                ("div.poster-container img.main-poster-img", "src"),
            ],
            Some("div.anime-categorias span"),
        )?;
        if excluded(&info.title)
            || info.genres.iter().any(|v| {
                excluded(v)
                    || matches!(
                        v.to_ascii_lowercase().as_str(),
                        "ecchi" | "gore" | "hentai" | "harem"
                    )
            })
        {
            return Err(Failure::Permission);
        }
        Ok(info)
    }

    fn episodes(path: &str, body: &str) -> Result<Vec<Episode>> {
        Self::details(path, body)?;
        let id = slug(path).ok_or(Failure::Permission)?;
        let mut all = BTreeMap::new();
        for season in metadata(body, id)? {
            let s = season
                .numero_temporada
                .get()
                .ok_or(Failure::InvalidResponse)?;
            for row in season.episodios.unwrap_or_default() {
                let Some(n) = row.numero_episodio.as_ref().and_then(Coordinate::get) else {
                    continue;
                };
                let title = row
                    .nombre_episodio
                    .filter(|v| {
                        !v.trim().is_empty() && v.len() <= 256 && !v.chars().any(char::is_control)
                    })
                    .unwrap_or_else(|| format!("Temporada {s} - Episodio {n}"));
                if excluded(&title) {
                    continue;
                }
                let entry = Episode {
                    title,
                    target: format!("episode/{id}-{s}x{n}/"),
                    number: Some(n),
                    season: Some((s, format!("Temporada {s}"))),
                };
                if all.insert((s, n), entry).is_some() {
                    return Err(Failure::Stale);
                }
                if all.len() > 512 {
                    return Err(Failure::InvalidResponse);
                }
            }
        }
        Ok(all.into_values().collect())
    }

    fn playable(raw: &str) -> bool {
        episode(raw).is_some_and(|(slug, s, e)| raw == format!("episode/{slug}-{s}x{e}/"))
    }

    fn selection(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        if edition.work_kind != "anime" || !Self::playable(target) {
            return Err(Failure::Permission);
        }
        let body = web::fetch::<Self>(&format!("{}/{target}", Self::BASE))?;
        let selector = format!(
            "div#reproductor-wrapper iframe#iframe-video:not([srcdoc]){}",
            film_controls::PASSIVE
        );
        let rows_frame = rows(&body, &selector, &[("", "src")], 1)?;
        let url = rows_frame
            .first()
            .and_then(|r| field(r, 0))
            .ok_or(Failure::Unavailable)?;
        let mut choices = Frames::default();
        if let Some(player) = local_page::<Self>(url, target) {
            // An explicit player slug must describe the selected episode.
            if let Some(name) = player.strip_prefix("player/")
                && let Some(actual) = episode(&format!("episode/{name}"))
                && Some(actual) != episode(target)
            {
                return Err(Failure::Stale);
            }
            let inner = web::fetch::<Self>(&format!("{}/{player}", Self::BASE))?;
            let selector = concat!(
                "ul#logo-list li[onclick]:not([hidden]):not([data-license]):not([data-drm])",
                ":not([data-headers]):not([data-key]):not([data-cookie]):not([data-referer]):not([data-encrypted])"
            );
            for row in rows(
                &inner,
                selector,
                &[("", "onclick"), ("", "title"), ("", "")],
                64,
            )? {
                if let Some(url) = field(&row, 0).and_then(literal) {
                    let hint = field(&row, 1).or_else(|| field(&row, 2)).unwrap_or("");
                    choices.push(url, hint, "anime");
                }
            }
        } else {
            choices.push(url, "", "anime");
        }
        choices.selected(req, edition, Self::NAME)
    }
}

#[path = "../../../../../../templates/regional_genres/reader.rs"]
mod genres;

type Catalog = Guest<Hosted<Registration>, 5>;
omnira_source_sdk::export_extended_source!(genres::Grouped<Catalog, 2>);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_literal_only() {
        assert_eq!(
            literal("playVideo('https://host.example.org/abc');"),
            Some("https://host.example.org/abc")
        );
        for value in [
            "playVideo(location)",
            "playVideo('https://example.org/' + id)",
            "playVideo('http://host.example.org/abc')",
            "playVideo('https://host.example.org/abc'); next()",
        ] {
            assert!(literal(value).is_none());
        }
    }
}
