// SPDX-License-Identifier: GPL-3.0-or-later
//! The index reads one selected season. Replay its membership before
//! returning any independent player, never an unreviewed intermediary.
use base64::{
    Engine as _,
    engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE_NO_PAD},
};
use europe_video::{Fail, Result, get, text};
use film_controls::{coordinate::excluded, frames::Frames, public_control};
use omnira_cloud_video::{
    factory::{self, Index, Server},
    identity::{Episode, Ids, Kind},
};
use omnira_regional_video::{
    Guest, Site, routing,
    web::{self, field, rows},
};
use omnira_source_sdk::{
    content::{Page, Request},
    protocol::{BookDetails, BookItem, BookPage},
    simple::encode_query_component,
};
use std::collections::{BTreeMap, BTreeSet};

struct Series;
omnira_source_sdk::export_extended_source!(Guest<Series,3>);

fn number(raw: &str) -> Option<u32> {
    let n = raw.parse::<u32>().ok()?;
    ((1..=999999).contains(&n) && n.to_string() == raw).then_some(n)
}

fn path(raw: &str) -> Option<&str> {
    let path = storm_players::local(Series::BASE, raw)?;
    (path.len() <= 135 && !path.contains('.') && !excluded(path)).then_some(path)
}

fn kind(route: &str) -> Result<Kind> {
    let (section, slug) = web::route(route)?
        .trim_end_matches('/')
        .split_once('/')
        .ok_or(Fail::Permission)?;
    if path(route) != Some(route) || slug.contains('/') {
        return Err(Fail::Permission);
    }
    match section {
        "movies" | "pelicula" => Ok(Kind::Movie),
        "serie" | "series" => Ok(Kind::Series),
        _ => Err(Fail::Permission),
    }
}

fn page(route: &str) -> Result<String> {
    let html = get(&format!("{}/{route}", Series::BASE))?;
    for row in rows(&html, "link[rel=canonical]", &[("", "href")], 2)? {
        if field(&row, 0)
            .and_then(path)
            .map(|p| p.trim_end_matches('/'))
            != Some(route.trim_end_matches('/'))
        {
            return Err(Fail::Stale);
        }
    }
    Ok(html)
}

fn label(raw: &str) -> Option<&str> {
    text(raw, 256).filter(|s| !excluded(s))
}

fn cover(raw: &str) -> Option<String> {
    let file = raw
        .strip_prefix(Series::BASE)
        .unwrap_or(raw)
        .strip_prefix('/')?;
    if file.contains(['?', '#', ':', '\\']) || file.split('/').any(|s| matches!(s, "" | "." | ".."))
    {
        return None;
    }
    let url = format!("{}/{file}", Series::BASE);
    europe_video::https(&url)?;
    Some(url)
}

fn catalog(url: &str) -> Result<BookPage> {
    let mut result = web::empty();
    let mut known = BTreeSet::new();
    for row in rows(
        &get(url)?,
        "article.TPost.B",
        &[
            (
                "a[href*='/serie/'],a[href*='/series/'],a[href*='/movies/'],a[href*='/pelicula/'],a[href^='serie/'],a[href^='series/'],a[href^='movies/'],a[href^='pelicula/']",
                "href",
            ),
            ("h2.Title", ""),
            ("img", "data-src"),
        ],
        256,
    )? {
        let Some(route) = field(&row, 0).and_then(path) else {
            continue;
        };
        let Some(name) = field(&row, 1).and_then(label) else {
            continue;
        };
        if kind(route).is_err() || !known.insert(route.to_owned()) {
            continue;
        }
        result.books.push(BookItem {
            key: format!("{}/{route}", Series::BASE),
            title: name.into(),
            author: None,
            cover_url: field(&row, 2).and_then(cover),
        });
    }
    Ok(result)
}

fn info(route: &str, body: &str) -> Result<BookDetails> {
    let rows = rows(
        body,
        "html",
        &[
            ("h1.Title", ""),
            ("div.Description > p", ""),
            ("img.TPostBg", "src"),
        ],
        1,
    )?;
    let row = rows.first().ok_or(Fail::InvalidResponse)?;
    Ok(BookDetails {
        key: format!("{}/{route}", Series::BASE),
        title: field(row, 0)
            .and_then(label)
            .ok_or(Fail::Unavailable)?
            .into(),
        description: field(row, 1).and_then(|s| text(s, 8192)).map(str::to_owned),
        author: None,
        cover_url: field(row, 2).and_then(cover),
        genres: vec![],
        status: None,
    })
}

// One page cannot identify two ordinal slots and vice versa.
fn unique(rows: Vec<web::Row>, series: bool) -> BTreeMap<u32, (String, String)> {
    let mut entries = BTreeMap::<u32, (String, String)>::new();
    let mut occupied = BTreeMap::new();
    let mut rejected = BTreeSet::new();
    for row in rows {
        let Some(n) = field(&row, 0)
            .and_then(|s| s.parse::<u32>().ok())
            .filter(|n| (1..=999999).contains(n))
        else {
            continue;
        };
        let Some(href) = field(&row, 1).and_then(path) else {
            continue;
        };
        if kind(href).is_ok() || !href.contains('/') {
            continue;
        }
        let title = if series {
            String::new()
        } else {
            let Some(s) = field(&row, 2).and_then(label) else {
                continue;
            };
            s.into()
        };
        if let Some(other) = occupied.insert(href.to_owned(), n)
            && n != other
        {
            rejected.extend([other, n]);
        }
        if let Some((old, _)) = entries.insert(n, (href.to_owned(), title))
            && old != href
        {
            rejected.insert(n);
        }
    }
    entries.retain(|k, _| !rejected.contains(k));
    entries
}

fn belongs(work: &str, href: &str, season: u32, episode: Option<u32>) -> bool {
    let Some((_, slug)) = work.trim_end_matches('/').split_once('/') else {
        return false;
    };
    let Some((_, target)) = href.trim_end_matches('/').split_once('/') else {
        return false;
    };
    let Some((name, slot)) = target.rsplit_once('-') else {
        return true;
    };
    let decimal = |s: &str| {
        s.bytes()
            .all(|c| c.is_ascii_digit())
            .then(|| s.parse::<u32>().ok())
            .flatten()
    };
    match episode {
        Some(n) => {
            let Some((s, e)) = slot.split_once('x') else {
                return true;
            };
            match (decimal(s), decimal(e)) {
                (Some(s), Some(e)) => name == slug && s == season && e == n,
                _ => true,
            }
        }
        None => decimal(slot).is_none_or(|s| s == season && name == slug),
    }
}

fn seasons(body: &str, work: &str) -> Result<BTreeMap<u32, (String, String)>> {
    let selector = public_control("main > section.SeasonBx > div > div.Title > a[href]");
    let mut data = unique(
        rows(body, &selector, &[("span", ""), ("", "href")], 256)?,
        true,
    );
    data.retain(|&n, (href, _)| belongs(work, href, n, None));
    Ok(data)
}

fn chapters(route: &str, work: &str, season: u32) -> Result<BTreeMap<u32, (String, String)>> {
    let selector = public_control("td.MvTbTtl > a[href]");
    let rows = omnira_source_sdk::host::utilities::html_rows(
        &page(route)?,
        "table > tbody > tr",
        &[("td > span.Num", ""), (&selector, "href"), (&selector, "")],
        256,
    )
    .map_err(|_| Fail::InvalidResponse)?;
    let mut data = unique(rows, false);
    data.retain(|&n, (href, _)| belongs(work, href, season, Some(n)));
    Ok(data)
}

fn service(payload: &str) -> Server<'_> {
    Server {
        provider: "seriesflix",
        label: Series::NAME,
        origin: Series::BASE,
        payload,
    }
}

fn player(body: &str, req: &Request, format: Kind) -> Result<Page> {
    if !routing::ROUTING.supported() {
        return Err(Fail::Unsupported);
    }
    let mut choices = Frames::default();
    let selector = public_control("li div.Button.sgty[data-url]");
    for row in rows(
        body,
        &selector,
        &[("", "data-url"), ("span:not(.nmopt)", "")],
        64,
    )? {
        let Some(encoded) = field(&row, 0).filter(|s| s.len() <= 384) else {
            continue;
        };
        let Ok(bytes) = STANDARD
            .decode(encoded)
            .or_else(|_| STANDARD_NO_PAD.decode(encoded))
        else {
            continue;
        };
        let Ok(url) = std::str::from_utf8(&bytes) else {
            continue;
        };
        if url.contains("/watch/") || url.contains("/iframe/") {
            continue;
        }
        choices.push(url, field(&row, 1).unwrap_or_default(), format.as_str());
    }
    choices.selected(req, format.edition(), Series::NAME)
}

impl Site for Series {
    const ID: &'static str = "org.omnira.es.seriesflix";
    const NAME: &'static str = "Seriesflix";
    const LANG: &'static str = "es";
    const BASE: &'static str = "https://seriesflixhd.ink";
    const INFO: &'static str = "Películas y series por temporada. Cada reproductor requiere una instalación y permisos propios.";
    const HTML: bool = true;
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const PLAYBACK_STEPS: bool = true;
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("series", "Series"),
        ("accion", "Acción"),
        ("ciencia-ficcion", "Ciencia ficción"),
    ];

    fn list(section: &str, n: u32) -> Result<BookPage> {
        if n > 1 {
            return Ok(web::empty());
        }
        let folder = match section {
            "series" => "series-online/",
            "accion" => "genero/accion/",
            "ciencia-ficcion" => "genero/ciencia-ficcion/",
            _ => return Err(Fail::Unsupported),
        };
        catalog(&format!("{}/{folder}", Self::BASE))
    }
    fn search(query: &str, n: u32) -> Result<BookPage> {
        if n > 1 || excluded(query) {
            return Ok(web::empty());
        }
        catalog(&format!(
            "{}/?s={}",
            Self::BASE,
            encode_query_component(query)
        ))
    }
    fn details(route: &str) -> Result<BookDetails> {
        kind(route)?;
        info(route, &page(route)?)
    }
    fn kind(route: &str) -> Result<&'static str> {
        Ok(kind(route)?.as_str())
    }

    fn episodes(req: &Request) -> Result<Page> {
        let key = &req.work_key;
        let format = kind(key)?;
        let article = page(key)?;
        let name = info(key, &article)?.title;
        let mut index = Index::new(key, &name, format, &Ids::default())?;
        let root = URL_SAFE_NO_PAD.encode(key);
        if format == Kind::Movie {
            if req.cursor.is_some() {
                return Err(Fail::Stale);
            }
            index.push("movie", &name, Episode::Movie, &[service(&root)])?;
            return index.finish(None);
        }
        if !factory::PLAYBACK_STEPS.supported() {
            return Err(Fail::Unsupported);
        }
        let all = seasons(&article, key)?;
        let season = match req.cursor.as_deref() {
            Some(c) => c
                .split_once('.')
                .filter(|(_, id)| *id == root)
                .and_then(|(n, _)| number(n))
                .ok_or(Fail::Stale)?,
            None => *all.keys().next().ok_or(Fail::Unavailable)?,
        };
        let (route, _) = all.get(&season).ok_or(Fail::Stale)?;
        let next = all
            .keys()
            .find(|s| **s > season)
            .map(|n| format!("{n}.{root}"));
        for (episode, (url, title)) in chapters(route, key, season)? {
            let payload = format!("{root}.{season}.{episode}.{}", URL_SAFE_NO_PAD.encode(url));
            if payload.len() > 212 {
                continue;
            }
            index.push_with_steps(
                &format!("s{season}e{episode}"),
                &title,
                Episode::Season { season, episode },
                &[service(&payload)],
                |_, _, _| true,
            )?;
        }
        index.finish(next)
    }
    fn links(req: &Request, _: &str, provider: &str) -> Result<Page> {
        if provider != "seriesflix" {
            return Err(Fail::Permission);
        }
        let selection = factory::selected_for(req, |_, kind, _| kind == Kind::Series)?;
        let mut parts = selection.payload.split('.');
        let root = parts.next().ok_or(Fail::Permission)?;
        let key = String::from_utf8(URL_SAFE_NO_PAD.decode(root).map_err(|_| Fail::Permission)?)
            .map_err(|_| Fail::Permission)?;
        if kind(&key)? != selection.kind || URL_SAFE_NO_PAD.encode(&key) != root {
            return Err(Fail::Permission);
        }
        if selection.kind == Kind::Movie {
            if parts.next().is_some() {
                return Err(Fail::Permission);
            }
            let body = page(&key)?;
            info(&key, &body)?;
            return player(&body, req, Kind::Movie);
        }
        let season = parts.next().and_then(number).ok_or(Fail::Permission)?;
        let ep = parts.next().and_then(number).ok_or(Fail::Permission)?;
        let bound = parts.next().ok_or(Fail::Permission)?;
        if parts.next().is_some() {
            return Err(Fail::Permission);
        }
        let article = page(&key)?;
        info(&key, &article)?;
        let (route, _) = seasons(&article, &key)?
            .remove(&season)
            .ok_or(Fail::Stale)?;
        let (url, _) = chapters(&route, &key, season)?
            .remove(&ep)
            .ok_or(Fail::Stale)?;
        if URL_SAFE_NO_PAD.encode(&url) != bound || url == route {
            return Err(Fail::Stale);
        }
        player(&page(&url)?, req, Kind::Series)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sorted_slots_drop_ambiguous_pairs_and_unapproved_origins() {
        let row = |n: &str, link: &str| vec![Some(n.into()), Some(link.into()), Some("Uno".into())];
        let values = unique(
            vec![
                row("1", "/episodio/a"),
                row("1", "/episodio/b"),
                row("2", "/episodio/c"),
                row("3", "https://example.org/episodio/z"),
            ],
            false,
        );
        assert_eq!(values.len(), 1);
        assert_eq!(values[&2].0, "episodio/c");
    }
}
