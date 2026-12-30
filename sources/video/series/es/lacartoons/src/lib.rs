// SPDX-License-Identifier: GPL-3.0-or-later
//! Only explicitly linked, public Sendvid players. No short-link rewrite,
//! download-tier requests, browser simulation or cross-site metadata calls.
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

struct Cartoons;
omnira_source_sdk::export_extended_source!(Guest<Cartoons, 5>);

const PLAYER: Player = Player {
    id: "org.omnira.es.sendvid",
    name: "Sendvid",
    origin: "https://sendvid.com",
    selector: ".serie-video-informacion iframe[src]:not([srcdoc])",
    attribute: "src",
};

fn picture(page: &str, row: &web::Row) -> Option<String> {
    [2, 3].into_iter().find_map(|i| {
        let raw = field(row, i)?;
        if raw.contains(['?', '#', '\\']) || raw.contains("..") || raw.contains('%') {
            return None;
        }
        let url = web::direct_url(page, raw)?;
        let path = url.strip_prefix(Cartoons::BASE)?.strip_prefix('/')?;
        if path.starts_with('/') || path.contains(':') {
            return None;
        }
        europe_video::https(&url)?;
        Some(url)
    })
}

fn restricted(value: &str) -> bool {
    let lower = value.to_lowercase();
    ["18+", "nsfw", "hentai", "adultos", "xxx"]
        .iter()
        .any(|s| lower.contains(*s))
}

fn catalog(html: &str, next: Option<(usize, u32)>) -> Result<BookPage> {
    let mut result = web::empty();
    for entry in rows(
        html,
        ".categorias .conjuntos-series a",
        &[
            ("", "href"),
            ("p.nombre-serie", ""),
            ("img", "data-src"),
            ("img", "src"),
        ],
        256,
    )? {
        let Some(path) = field(&entry, 0).and_then(|x| local(Cartoons::BASE, x)) else {
            continue;
        };
        let Some(title) = field(&entry, 1).and_then(|label| text(label, 512)) else {
            continue;
        };
        if Cartoons::kind(path).is_err() || restricted(title) {
            continue;
        }
        let key = format!("{}/{path}", Cartoons::BASE);
        if result.books.iter().any(|v| v.key == key) {
            continue;
        }
        result.books.push(BookItem {
            key,
            title: title.into(),
            author: None,
            cover_url: picture(Cartoons::BASE, &entry),
        });
    }
    if let Some((category, n)) = next {
        let expected = format!("{}/?Categoria_id={category}&page={n}", Cartoons::BASE);
        let reversed = format!("{}/?page={n}&Categoria_id={category}", Cartoons::BASE);
        let selector = format!("a[href$='&page={n}'], a[href*='?page={n}&Categoria_id=']");
        result.has_next_page = !result.books.is_empty()
            && rows(html, &selector, &[("", "href")], 32)?
                .iter()
                .any(|row| {
                    field(row, 0)
                        .and_then(|href| web::direct_url(Cartoons::BASE, href))
                        .is_some_and(|v| v == expected || v == reversed)
                });
    }
    Ok(result)
}

fn positive(s: &str) -> Option<u32> {
    if !(1..=6).contains(&s.len()) || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok().filter(|n| *n > 0)
}

fn episode_url(raw: &str) -> Option<(String, u32)> {
    let (stem, fields) = raw.split_once('?')?;
    let path = local(Cartoons::BASE, stem)?;
    if restricted(path) || fields.len() > 120 {
        return None;
    }
    let mut season = None;
    let mut seen = std::collections::BTreeSet::new();
    for pair in fields.split('&') {
        let (key, value) = pair.split_once('=')?;
        let name = key.to_ascii_lowercase();
        if !seen.insert(name.clone())
            || !(1..=20).contains(&name.len())
            || !name.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
        {
            return None;
        }
        if name == "t" {
            season = Some(positive(value)?);
        } else if name != "id" || positive(value).is_none() {
            return None;
        }
    }
    Some((format!("{}/{path}?{fields}", Cartoons::BASE), season?))
}

fn chapter(raw: &str) -> Option<u32> {
    let folded = raw.to_lowercase();
    let title = folded
        .strip_prefix("capitulo")
        .or_else(|| folded.strip_prefix("capítulo"))?;
    let title = title.trim_start_matches([' ', '.', ':', '-']);
    let title = title.strip_prefix('#').unwrap_or(title).trim_start();
    let digits = title.bytes().take_while(u8::is_ascii_digit).count();
    let suffix = title[digits..].trim_start();
    if !suffix.is_empty() && !suffix.starts_with(['-', '–', ':']) {
        return None;
    }
    if let Some(after) = suffix.strip_prefix(['-', '–'])
        && after.trim_start().starts_with(|c: char| c.is_ascii_digit())
    {
        return None;
    }
    positive(&title[..digits])
}

fn series(path: &str) -> Result<String> {
    let html = get(&format!("{}/{path}", Cartoons::BASE))?;
    for row in rows(&html, "link[rel='canonical']", &[("", "href")], 2)? {
        let canonical = field(&row, 0).and_then(|href| local(Cartoons::BASE, href));
        if canonical.map(|p| p.trim_end_matches('/')) != Some(path.trim_end_matches('/')) {
            return Err(Fail::Stale);
        }
    }
    Ok(html)
}

fn episodes(path: &str) -> Result<Vec<Episode>> {
    let html = series(path)?;
    let mut entries = Vec::new();
    for row in rows(
        &html,
        &storm_players::available("ul.listas-de-episodion li a[href]:not([onclick])"),
        &[("", "href"), ("", "")],
        1024,
    )? {
        let Some((page, season)) = field(&row, 0).and_then(episode_url) else {
            continue;
        };
        let Some(title) = field(&row, 1)
            .and_then(|s| text(s, 256))
            .filter(|v| !restricted(v))
        else {
            continue;
        };
        let Some(number) = chapter(title) else {
            continue;
        };
        entries.push(Episode {
            season,
            number,
            title: title
                .split_once("- ")
                .map(|(_, rest)| rest.trim())
                .filter(|s| !s.is_empty())
                .unwrap_or(title)
                .into(),
            page,
        });
    }
    Ok(entries)
}

impl Site for Cartoons {
    const ID: &'static str = "org.omnira.es.lacartoons";
    const NAME: &'static str = "LACartoons";
    const BASE: &'static str = "https://www.lacartoons.com";
    const LANG: &'static str = "es";
    const INFO: &'static str =
        "Series animadas con capítulos por temporada. Requiere el módulo Sendvid.";
    const HTML: bool = true;
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("nick", "Nickelodeon"),
        ("cartoon", "Cartoon Network"),
        ("fox", "Fox Kids"),
        ("hanna", "Hanna Barbera"),
        ("disney", "Disney"),
        ("warner", "Warner Channel"),
        ("marvel", "Marvel"),
        ("otros", "Otros"),
    ];

    fn list(section: &str, page: u32) -> Result<BookPage> {
        let category = Self::LISTS
            .iter()
            .position(|(id, _)| *id == section)
            .ok_or(Fail::Unsupported)?
            + 1;
        let html = get(&format!(
            "{}/?Categoria_id={category}&page={page}",
            Self::BASE
        ))?;
        catalog(&html, (page < 1000).then_some((category, page + 1)))
    }

    fn search(query: &str, page: u32) -> Result<BookPage> {
        if restricted(query) {
            return Err(Fail::Permission);
        }
        if page > 1 {
            return Ok(web::empty());
        }
        let html = get(&format!(
            "{}/?Titulo={}",
            Self::BASE,
            encode_query_component(query)
        ))?;
        catalog(&html, None)
    }

    fn kind(path: &str) -> Result<&'static str> {
        let stem = web::route(path)?.trim_end_matches('/');
        if restricted(stem) || stem.len() > 156 || stem.split('/').count() > 3 {
            return Err(Fail::Permission);
        }
        Ok("series")
    }

    fn details(path: &str) -> Result<BookDetails> {
        let key = format!("{}/{path}", Self::BASE);
        let html = series(path)?;
        let items = rows(
            &html,
            "html",
            &[
                ("h2.text-center", ""),
                ("h2.text-center span", ""),
                (".imagen-serie img", "data-src"),
                (".imagen-serie img", "src"),
            ],
            1,
        )?;
        let row = items.first().ok_or(Fail::InvalidResponse)?;
        let title = field(row, 0).ok_or(Fail::InvalidResponse)?;
        let tag = field(row, 1).and_then(|v| text(v, 80));
        if restricted(title) || tag.is_some_and(restricted) {
            return Err(Fail::Permission);
        }
        let main = tag.and_then(|s| title.strip_suffix(s)).unwrap_or(title);
        let description = rows(&html, ".informacion-serie-seccion p", &[("", "")], 32)?
            .into_iter()
            .find_map(|value| {
                field(&value, 0)?
                    .strip_prefix("Reseña:")
                    .and_then(|v| text(v, 8192))
                    .map(str::to_owned)
            });
        Ok(BookDetails {
            cover_url: picture(&key, row),
            key,
            title: text(main, 512).ok_or(Fail::InvalidResponse)?.into(),
            description,
            author: None,
            status: None,
            genres: tag.into_iter().map(str::to_owned).collect(),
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
    fn episode_must_have_one_season_and_one_number() {
        let (_, season) = episode_url("/visit/a?t=03").expect("single zero-padded season");
        assert_eq!(season, 3);
        assert_eq!(chapter("Capítulo 04 - Ejemplo"), Some(4));
        for url in [
            "/visit/a",
            "/visit/a?t=2&t=1",
            "/visit/a?t=2&next=3",
            "/watch/a?user_id=8&t=1",
            "//other/visit/a?t=2",
        ] {
            assert!(episode_url(url).is_none());
        }
        for bad in [
            "01",
            "Tráiler 3",
            "Capitulo 1-2",
            "Capitulo 3–4",
            "Capítulo 3a",
            "Capitulo 0",
        ] {
            assert!(chapter(bad).is_none());
        }
    }
}
