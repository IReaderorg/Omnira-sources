// SPDX-License-Identifier: GPL-3.0-or-later
//! Cinecalidad public articles. The player receives only an embed ID.
//! No domain rewrites, third-party redirects or trailer fallbacks.
use europe_video::{Fail, Result, get, text};
use omnira_regional_video::{
    Guest, Site,
    web::{self, field, rows},
};
use omnira_source_sdk::{
    content::{Page, Request},
    protocol::{BookDetails, BookItem, BookPage},
    simple::encode_query_component,
};
use storm_players::{Episode, Player, local};

struct Cine;
omnira_source_sdk::export_extended_source!(Guest<Cine, 3>);

const PLAYER: Player = Player {
    id: "org.omnira.es.goodstream",
    name: "Goodstream",
    origin: "https://goodstream.one",
    selector: ".linklist ul li[data-option]:not(.dooplay_player_option_trailer)",
    attribute: "data-option",
};

fn cover(raw: &str) -> Option<String> {
    let path = raw
        .strip_prefix(Cine::BASE)
        .unwrap_or(raw)
        .strip_prefix('/')?;
    if path.starts_with('/') || path.contains(['?', '#', ':', '\\']) || path.contains("..") {
        return None;
    }
    europe_video::https(&format!("{}/{path}", Cine::BASE)).map(str::to_owned)
}

fn catalog(html: &str, selector: &str, page: Option<u32>) -> Result<BookPage> {
    let mut out = web::empty();
    for row in rows(
        html,
        selector,
        &[
            ("a", "href"),
            ("div.in_title", ""),
            (".poster.custom img", "data-src"),
        ],
        256,
    )? {
        let Some(path) = field(&row, 0).and_then(|href| local(Cine::BASE, href)) else {
            continue;
        };
        let Some(title) = field(&row, 1).and_then(|t| text(t, 512)) else {
            continue;
        };
        if Cine::kind(path).is_err() || restricted(title) {
            continue;
        }
        let key = format!("{}/{path}", Cine::BASE);
        if !out.books.iter().any(|b| b.key == key) {
            out.books.push(BookItem {
                key,
                title: title.into(),
                author: None,
                cover_url: field(&row, 2).and_then(cover),
            });
        }
    }
    if let Some(n) = page.filter(|p| *p < 1000) {
        let selector = format!("a[href$='/page/{}'], a[href$='/page/{}/']", n + 1, n + 1);
        out.has_next_page =
            !out.books.is_empty() && !rows(html, &selector, &[("", "href")], 32)?.is_empty();
    }
    Ok(out)
}

fn restricted(raw: &str) -> bool {
    let lower = raw.to_lowercase();
    ["18+", "adultos", "nsfw", "hentai", "xxx"]
        .iter()
        .any(|s| lower.contains(*s))
}

fn numbers(raw: &str) -> Option<(u32, u32)> {
    let (s, e) = raw.split_once('-')?;
    let parse = |label: &str, prefix: char| {
        let n = label
            .trim()
            .strip_prefix(prefix)
            .unwrap_or(label.trim())
            .trim();
        n.bytes()
            .all(|c| c.is_ascii_digit())
            .then(|| n.parse::<u32>().ok())?
            .filter(|n| (1..=999_999).contains(n))
    };
    Some((parse(s, 'S')?, parse(e, 'E')?))
}

fn episodes(path: &str) -> Result<Vec<Episode>> {
    let doc = get(&format!("{}/{path}", Cine::BASE))?;
    let mut items = Vec::new();
    for entry in omnira_source_sdk::host::utilities::html_rows(
        &doc,
        &storm_players::available("div.se-c div.se-a ul.episodios li"),
        &[
            (
                &storm_players::available(".episodiotitle a[href]:not([onclick])"),
                "href",
            ),
            (".episodiotitle a", ""),
            (".numerando", ""),
        ],
        1024,
    )
    .map_err(|_| Fail::InvalidResponse)?
    {
        let Some(href) = field(&entry, 0).and_then(|x| local(Cine::BASE, x)) else {
            continue;
        };
        let Some(title) = field(&entry, 1).and_then(|v| text(v, 256)) else {
            continue;
        };
        let Some((season, number)) = field(&entry, 2).and_then(numbers) else {
            continue;
        };
        if href.trim_end_matches('/') == path.trim_end_matches('/')
            || restricted(title)
            || restricted(href)
            || Cine::kind(href).is_ok()
        {
            continue;
        }
        items.push(Episode {
            season,
            number,
            title: title.into(),
            page: format!("{}/{href}", Cine::BASE),
        });
    }
    Ok(items)
}

impl Site for Cine {
    const ID: &'static str = "org.omnira.es.cinecalidad";
    const NAME: &'static str = "Cinecalidad";
    const LANG: &'static str = "es";
    const BASE: &'static str = "https://www.cinecalidad.ec";
    const INFO: &'static str = "Películas y series por temporada. Requiere el módulo Goodstream.";
    const HTML: bool = true;
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("series", "Series"),
        ("estrenos", "Estrenos de 2025"),
        ("animacion", "Animación"),
    ];

    fn list(section: &str, page: u32) -> Result<BookPage> {
        let category = match section {
            "series" => "ver-serie",
            "estrenos" => "fecha-de-lanzamiento/2025",
            "animacion" => "genero-de-la-pelicula/animacion",
            _ => return Err(Fail::Unsupported),
        };
        let html = get(&format!("{}/{category}/page/{page}", Self::BASE))?;
        catalog(&html, ".item.movies", Some(page))
    }

    fn search(query: &str, page: u32) -> Result<BookPage> {
        if restricted(query) {
            return Err(Fail::Permission);
        }
        if page > 1 {
            return Ok(web::empty());
        }
        let html = get(&format!(
            "{}/?s={}",
            Self::BASE,
            encode_query_component(query)
        ))?;
        catalog(&html, "article.item", None)
    }

    fn kind(path: &str) -> Result<&'static str> {
        let (kind, slug) = web::route(path)?
            .trim_end_matches('/')
            .split_once('/')
            .ok_or(Fail::Permission)?;
        if slug.contains('/') || restricted(slug) {
            return Err(Fail::Permission);
        }
        match kind {
            "ver-pelicula" => Ok("movie"),
            "ver-serie" => Ok("series"),
            _ => Err(Fail::Permission),
        }
    }

    fn details(path: &str) -> Result<BookDetails> {
        let key = format!("{}/{path}", Self::BASE);
        let html = get(&key)?;
        let entries = rows(
            &html,
            "html",
            &[
                (".single_left h1", ""),
                ("div.single_left table tbody tr td p", ""),
                (".alignnone", "data-src"),
            ],
            1,
        )?;
        let entry = entries.first().ok_or(Fail::InvalidResponse)?;
        let title = field(entry, 0)
            .and_then(|name| text(name, 512))
            .ok_or(Fail::InvalidResponse)?;
        if restricted(title) {
            return Err(Fail::Permission);
        }
        Ok(BookDetails {
            key,
            title: title.into(),
            cover_url: field(entry, 2).and_then(cover),
            author: None,
            description: field(entry, 1)
                .and_then(|v| text(v, 8192))
                .map(str::to_owned),
            status: None,
            genres: vec![],
        })
    }

    fn episodes(request: &Request) -> Result<Page> {
        storm_players::index::<Self>(request, episodes)
    }

    fn links(request: &Request, handle: &str, provider: &str) -> Result<Page> {
        PLAYER.selected::<Self>(request, handle, provider, episodes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn requires_both_coordinates_and_known_article_types() {
        assert_eq!(numbers("S02 - E009"), Some((2, 9)));
        for invalid in ["S2", "S1-E1-E2", "T2-E3", "S1-E0", "T - trailer"] {
            assert!(numbers(invalid).is_none());
        }
        assert_eq!(
            Cine::kind("ver-pelicula/muestra/").expect("movie article with trailing slash"),
            "movie"
        );
        assert_eq!(
            Cine::kind("ver-serie/muestra").expect("series article"),
            "series"
        );
        for path in [
            "otra/muestra",
            "ver-serie/a/b",
            "ver-serie/../a",
            "ver-pelicula/xxx",
        ] {
            assert!(Cine::kind(path).is_err());
        }
    }
}
