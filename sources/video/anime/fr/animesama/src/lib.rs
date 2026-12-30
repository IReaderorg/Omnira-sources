// SPDX-License-Identifier: Apache-2.0
use omnira_regional_video::{
    Guest, Site, media, routing,
    web::{self, Episode, Hosted, Result, Web},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    protocol::{BookDetails, BookPage},
    templates::media::Edition,
};
use std::collections::BTreeSet;

mod player_origin;
mod players;
#[path = "../../../../../../extractors/sendnow_public/src/routes.rs"]
pub mod routes;
mod search;

struct AnimeSama;
struct Catalog;

fn anchor(raw: &str) -> Option<(&str, Option<&str>)> {
    let path = raw.trim_end_matches('/');
    let value = path.strip_prefix("catalogue/")?;
    if path.len() > 140
        || value.split('/').count() > 6
        || !value.split('/').all(|s| {
            (1..=131).contains(&s.len())
                && !s.contains("..")
                && !s.ends_with('.')
                && s.as_bytes()[0].is_ascii_alphanumeric()
                && s.bytes().all(|b| {
                    b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'-' | b'_')
                })
                && !matches!(
                    s,
                    "register"
                        | "admin"
                        | "login"
                        | "logout"
                        | "account"
                        | "session"
                        | "auth"
                        | "oauth"
                        | "password"
                        | "wp-admin"
                        | "wp-login"
                )
        })
    {
        return None;
    }
    let Some((work, group)) = value.split_once('/') else {
        return Some((path, None));
    };
    let (_, lang) = group.rsplit_once('/')?;
    if group.starts_with("scan")
        || !matches!(
            lang,
            "vostfr" | "vf" | "vf1" | "vf2" | "vo" | "vosteng" | "va"
        )
    {
        return None;
    }
    Some((&path[.."catalogue/".len() + work.len()], Some(lang)))
}

fn wire(path: &str, slot: usize, number: u32) -> Option<String> {
    anchor(path)?.1?;
    let encoded = path.replace('_', "_u").replace('.', "_d");
    let target = format!("{encoded}/slot/{slot}/{number}");
    web::route(&target).ok()?;
    Some(target)
}

fn selected(handle: &str) -> Option<(String, usize, u32)> {
    let (prefix, pair) = handle.rsplit_once("/slot/")?;
    let (slot, number) = pair.split_once('/')?;
    let slot = slot.parse::<usize>().ok().filter(|i| *i < 512)?;
    let ordinal = number
        .parse::<u32>()
        .ok()
        .filter(|n| (1..=5000).contains(n))?;
    let path = prefix.replace("_d", ".").replace("_u", "_");
    (wire(&path, slot, ordinal)? == handle).then_some((path, slot, ordinal))
}

fn query(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .map(|c| match c {
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'à' | 'â' | 'ä' => 'a',
            'í' | 'ï' | 'î' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'ü' | 'û' => 'u',
            'ç' => 'c',
            v => v,
        })
        .collect()
}

fn recent_section(rows: &[web::Row]) -> &[web::Row] {
    let heading = |row: &web::Row| web::field(row, 0).is_none();
    let Some(start) = rows.iter().position(|row| {
        heading(row) && web::field(row, 3).is_some_and(|s| query(s).contains("derniersepisodes"))
    }) else {
        return rows;
    };
    let after = &rows[start + 1..];
    &after[..after.iter().position(heading).unwrap_or(after.len())]
}

fn cards(n: u32, recent: bool) -> Result<BookPage> {
    let suffix = match (n, recent) {
        (1, true) => "/".to_owned(),
        (_, true) => return Ok(web::empty()),
        (1, false) => "/catalogue/".to_owned(),
        _ => format!("/catalogue/?page={n}"),
    };
    let html = web::fetch::<AnimeSama>(&format!("{}{suffix}", AnimeSama::BASE))?;
    let mut page = web::empty();
    let mut seen = BTreeSet::new();
    let selector = if recent {
        "h2, a[href*='/catalogue/']"
    } else {
        "a[href*='/catalogue/']"
    };
    let rows = web::rows(
        &html,
        selector,
        &[
            ("", "href"),
            ("h2,h3,h4,.titre,.title", ""),
            ("img", "alt"),
            ("", ""),
            ("img", "data-src"),
            ("img", "src"),
        ],
        1024,
    )?;
    let visible = if recent { recent_section(&rows) } else { &rows };
    for row in visible {
        let Some((root, _)) = web::field(row, 0)
            .and_then(web::path::<AnimeSama>)
            .and_then(anchor)
        else {
            continue;
        };
        let Some(name) = (1..=3).find_map(|i| web::field(row, i)) else {
            continue;
        };
        if let Some(item) = web::item::<AnimeSama>(
            root,
            name,
            web::field(row, 4).or_else(|| web::field(row, 5)),
        ) && seen.insert(root.to_string())
        {
            page.books.push(item);
        }
        if recent && page.books.len() == 16 {
            break;
        }
        if page.books.len() > 512 {
            return Err(Failure::InvalidResponse);
        }
    }
    if !recent && !page.books.is_empty() {
        let next = (n + 1).to_string();
        page.has_next_page = web::rows(
            &html,
            "a[rel=next], a[href*='page='], a[href*='?p=']",
            &[("", "href")],
            128,
        )?
        .iter()
        .filter_map(|r| web::field(r, 0))
        .any(|url| {
            let Some((prefix, arg)) = url.split_once('?') else {
                return false;
            };
            (matches!(prefix, "" | "/catalogue" | "/catalogue/")
                || prefix.trim_end_matches('/') == format!("{}/catalogue", AnimeSama::BASE))
                && arg.strip_prefix("page=").or_else(|| arg.strip_prefix("p="))
                    == Some(next.as_str())
        });
    }
    Ok(page)
}

fn panel(call: &str) -> Option<&str> {
    let args = call
        .strip_prefix("panneauAnime")?
        .trim()
        .strip_prefix('(')?
        .strip_suffix(')')?;
    let args = args.trim_start();
    let delimiter = args.chars().next().filter(|c| matches!(c, '\'' | '"'))?;
    let (title, tail) = args[1..].split_once(delimiter)?;
    let raw = tail.trim_start().strip_prefix(',')?;
    if title
        .trim()
        .trim_matches(['\'', '"'])
        .eq_ignore_ascii_case("nom")
    {
        return None;
    }
    let arg = raw.trim();
    let quote = arg.chars().next().filter(|c| matches!(c, '\'' | '"'))?;
    arg.strip_prefix(quote)?.strip_suffix(quote)
}

fn verify(path: &str, body: &str) -> Result<()> {
    if !web::rows(body,"[data-locked=true], [data-premium=true], [data-drm], [data-private=true], input[type=password]",&[("","id")],32)?.is_empty() {return Err(Failure::Permission);}
    for row in web::rows(body, "link[rel~=canonical]", &[("", "href")], 4)? {
        if web::field(&row, 0).and_then(web::path::<AnimeSama>) != Some(path.trim_end_matches('/'))
        {
            return Err(Failure::Stale);
        }
    }
    Ok(())
}

fn editions(root: &str, body: &str) -> Result<Vec<String>> {
    verify(root, body)?;
    let mut paths = vec![];
    let mut seen = BTreeSet::new();
    let mut add = |value: &str| -> Result<()> {
        if value.len() > 256 || value.contains(['?', '#', '\\', '%']) {
            return Ok(());
        }
        let path = if value.starts_with('/')
            || value.starts_with("https://")
            || value.starts_with("catalogue/")
        {
            let Some(path) = web::path::<AnimeSama>(value) else {
                return Ok(());
            };
            path.to_owned()
        } else {
            format!("{root}/{}", value.strip_prefix("./").unwrap_or(value))
        };
        let path = path.trim_end_matches('/').to_owned();
        let Some((work, Some(_))) = anchor(&path) else {
            return Ok(());
        };
        if work != root || !seen.insert(path.clone()) {
            return Ok(());
        }
        if paths.len() >= 128 {
            return Err(Failure::InvalidResponse);
        }
        paths.push(path);
        Ok(())
    };
    for block in players::code(body) {
        for raw in players::statements(block).filter_map(panel) {
            add(raw)?;
        }
    }
    for row in web::rows(
        body,
        "a[href], [data-href], [data-url], option[value]",
        &[
            ("", "href"),
            ("", "data-href"),
            ("", "data-url"),
            ("", "value"),
            ("", "disabled"),
            ("", "hidden"),
            ("", "data-locked"),
            ("", "data-premium"),
            ("", "aria-disabled"),
        ],
        1024,
    )? {
        if row[4..8].iter().any(Option::is_some)
            || web::field(&row, 8).is_some_and(|v| v.eq_ignore_ascii_case("true"))
        {
            continue;
        }
        for value in row[..4].iter().flatten() {
            add(value)?;
        }
    }
    Ok(paths)
}

fn group(path: &str) -> Result<(String, String, Option<u32>)> {
    let (root, Some(language)) = anchor(path).ok_or(Failure::InvalidResponse)? else {
        return Err(Failure::InvalidResponse);
    };
    let (name, _) = path[root.len() + 1..]
        .rsplit_once('/')
        .ok_or(Failure::InvalidResponse)?;
    let season = name
        .strip_prefix("saison")
        .and_then(|v| v.trim_start_matches(['-', '_']).parse().ok())
        .filter(|n| (1..=999999).contains(n));
    let title = season.map_or_else(
        || name.replace(['-', '_', '/'], " "),
        |s| format!("Saison {s}"),
    );
    Ok((title, language.to_ascii_uppercase(), season))
}

impl Web for AnimeSama {
    const ID: &'static str = "org.omnira.fr.animesama";
    const KEY: &'static str = "animesama";
    const NAME: &'static str = "Anime-Sama";
    const LANG: &'static str = "fr";
    const BASE: &'static str = "https://animes-sama.fr";
    const INFO: &'static str = "Catalogue et éditions publiées, avec les lecteurs directs disponibles pour chaque épisode.";
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("catalogue", "Catalogue Anime-Sama"),
        ("recent", "Derniers ajouts"),
    ];

    fn catalog_path(raw: &str) -> Result<&str> {
        anchor(raw)
            .map(|_| raw.trim_end_matches('/'))
            .ok_or(Failure::InvalidResponse)
    }
    fn kind(path: &str) -> Result<&'static str> {
        anchor(path)
            .map(|_| "anime")
            .ok_or(Failure::InvalidResponse)
    }
    fn search(q: &str, n: u32) -> Result<BookPage> {
        search::search(q, n)
    }
    fn list(id: &str, n: u32) -> Result<BookPage> {
        match id {
            "catalogue" => cards(n, false),
            "recent" => cards(n, true),
            _ => Err(Failure::Unsupported),
        }
    }
    fn details(path: &str, html: &str) -> Result<BookDetails> {
        web::info::<Self>(
            path,
            html,
            &[
                ("#titreOeuvre, h1", ""),
                ("#synopsisText, .oe-synopsis", ""),
                (
                    ".oe-affiche img, #afficheOeuvre img, img#coverOeuvre",
                    "src",
                ),
                ("meta[property='og:title']", "content"),
                ("meta[property='og:image']", "content"),
            ],
            None,
        )
    }
    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        let (_, lang, _) = group(path)?;
        let film = path
            .split('/')
            .nth(2)
            .is_some_and(|s| s.starts_with("film"));
        let label = if film { "Film" } else { "Épisode" };
        let mut rows = vec![];
        for (index, number) in players::table(html)?.episodes()? {
            let target = wire(path, index, number).ok_or(Failure::InvalidResponse)?;
            rows.push(Episode {
                target,
                title: format!("{label} {number} · {lang}"),
                number: Some(number),
                season: None,
            });
        }
        Ok(rows)
    }
    fn playable(handle: &str) -> bool {
        selected(handle).is_some()
    }
    fn selection(req: &Request, edition: Edition<'_>, handle: &str) -> Result<Page> {
        if req.extraction()?.1.is_some() || edition.work_kind != "anime" {
            return Err(Failure::Permission);
        }
        let (path, index, number) = selected(handle).ok_or(Failure::Permission)?;
        let language = anchor(&path).and_then(|a| a.1).ok_or(Failure::Permission)?;
        let mut budget = 2;
        let document = players::document(&path, &mut budget)?;
        let tracks = players::table(&document)?.deliver(index, number, language)?;
        routing::selected(req, edition, Self::NAME, tracks)
    }
}

impl Site for Catalog {
    const ID: &'static str = AnimeSama::ID;
    const NAME: &'static str = AnimeSama::NAME;
    const LANG: &'static str = AnimeSama::LANG;
    const BASE: &'static str = AnimeSama::BASE;
    const INFO: &'static str = AnimeSama::INFO;
    const LISTS: &'static [(&'static str, &'static str)] = AnimeSama::LISTS;
    const HTML: bool = true;
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    fn list(id: &str, n: u32) -> Result<BookPage> {
        AnimeSama::list(id, n)
    }
    fn search(q: &str, n: u32) -> Result<BookPage> {
        AnimeSama::search(q, n)
    }
    fn kind(path: &str) -> Result<&'static str> {
        AnimeSama::kind(path)
    }
    fn details(key: &str) -> Result<BookDetails> {
        let (root, _) = anchor(key).ok_or(Failure::InvalidResponse)?;
        let html = web::fetch::<AnimeSama>(&format!("{}/{root}", Self::BASE))?;
        verify(root, &html)?;
        if key.trim_end_matches('/') != root
            && !editions(root, &html)?
                .iter()
                .any(|v| v == key.trim_end_matches('/'))
        {
            return Err(Failure::Stale);
        }
        AnimeSama::details(key, &html)
    }
    fn links(req: &Request, handle: &str, key: &str) -> Result<Page> {
        if key != AnimeSama::KEY {
            return player_origin::links(req, handle, key);
        }
        if !handle.starts_with("builtin.animesama.anime.") {
            return Err(Failure::Permission);
        }
        Hosted::<AnimeSama>::links(req, handle, key)
    }
    fn episodes(req: &Request) -> Result<Page> {
        let (root, language) = anchor(&req.work_key).ok_or(Failure::InvalidResponse)?;
        let mut budget = 4;
        let choices = if language.is_some() {
            vec![req.work_key.trim_end_matches('/').to_owned()]
        } else {
            budget -= 1;
            editions(
                root,
                &web::fetch::<AnimeSama>(&format!("{}/{root}", Self::BASE))?,
            )?
        };
        let (start, mut after) = match req.cursor.as_deref() {
            Some(cursor) => {
                let (edition, part) = cursor.split_once(':').ok_or(Failure::Stale)?;
                let pos = choices
                    .iter()
                    .position(|q| q == edition)
                    .ok_or(Failure::Stale)?;
                (pos, (!part.is_empty()).then(|| part.to_owned()))
            }
            None => (0, None),
        };
        for (i, edition) in choices.iter().enumerate().skip(start) {
            if budget == 0 {
                break;
            }
            let doc = players::document(edition, &mut budget)?;
            let mut page = match AnimeSama::episode_page(
                &Request {
                    work_key: edition.clone(),
                    cursor: after.take(),
                    ..req.clone()
                },
                &doc,
            ) {
                Ok(page) => page,
                Err(Failure::Unavailable) => continue,
                Err(err) => return Err(err),
            };
            if doc.contains("sendvid.com") || doc.contains("ansembed.net") {
                player_origin::attach(&mut page, &players::table(&doc)?)?;
            }
            let (name, lang, n) = group(edition)?;
            let collection = omnira_source_sdk::templates::media::season(
                &edition.replace('/', ":"),
                &format!("{name} · {lang}"),
                n,
            );
            for ep in &mut page.work.parts {
                ep.collection_key = Some(collection.key.clone());
                if matches!(lang.as_str(), "VF" | "VF1" | "VF2") {
                    ep.language = Some("fr".to_owned());
                }
            }
            page.work.collections.push(collection);
            page.work.key = req.work_key.clone();
            page.next_cursor = match page.next_cursor {
                Some(inner) => Some(format!("{edition}:{inner}")),
                None => choices.get(i + 1).map(|next| format!("{next}:")),
            };
            return Ok(page);
        }
        Err(Failure::Unavailable)
    }
}

omnira_source_sdk::export_extended_source!(Guest<Catalog, 5>);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selected_edition_cannot_switch_languages_or_silently_drop_a_suffix() {
        let value = "catalogue/river_2/saison1/vf1";
        assert_eq!(
            wire(value, 7, 16).as_deref(),
            Some("catalogue/river_u2/saison1/vf1/slot/7/16")
        );
        assert_eq!(
            selected("catalogue/river_u2/saison1/vf1/slot/7/16"),
            Some((value.into(), 7, 16))
        );
        for path in [
            "catalogue/river/scan/vf",
            "catalogue/river/../vf",
            "catalogue/river/saison1/xx",
            "catalogue/river/admin/vo",
        ] {
            assert!(anchor(path).is_none());
        }
    }
}
