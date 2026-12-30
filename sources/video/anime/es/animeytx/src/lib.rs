// SPDX-License-Identifier: GPL-3.0-or-later
//! AnimeYTX v12, Spanish catalog. See NOTICE for attribution and limits.
pub mod players;
use omnira_regional_video::{
    Guest, episode,
    players::public_hint,
    web::{self, Episode, Hosted, Result, Web, field, rows},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    protocol::{BookDetails, BookPage},
    simple::encode_query_component,
    templates::media::Edition,
};
use std::collections::{BTreeMap, BTreeSet};

struct Anime;
type Package = Guest<Hosted<Anime>>;
omnira_source_sdk::export_extended_source!(Package);

fn safe(text: &str) -> bool {
    public_hint(text)
        && !text.eq_ignore_ascii_case("Database Error")
        && !text
            .to_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .any(|s| matches!(s, "hentai" | "adultos" | "privado" | "restringido"))
}

fn local(raw: &str) -> Option<&str> {
    let value = web::path::<Anime>(raw)?;
    let path = value.trim_end_matches('/');
    if !safe(path)
        || path.len() > 128
        || path.split('/').count() > 3
        || path.split('/').any(|word| {
            matches!(
                word.to_ascii_lowercase().as_str(),
                "-" | "--"
                    | "page"
                    | "genres"
                    | "tag"
                    | "feed"
                    | "verify"
                    | "checkout"
                    | "subscribe"
                    | "wp-content"
                    | "wp-json"
                    | "author"
                    | "category"
                    | "members"
                    | "update"
                    | "delete"
                    | "profile"
                    | "api"
            )
        })
        || path == "tv"
    {
        return None;
    }
    Some(value)
}

fn catalog(route: &str, latest: bool, number: u32) -> Result<BookPage> {
    let html = web::fetch::<Anime>(&format!("{}/{route}", Anime::BASE))?;
    let (selector, link, title, img) = if latest {
        (
            "article.aniyt-episode-card",
            "a.aniyt-episode-media",
            ".aniyt-episode-body h3 a",
            ".aniyt-episode-media img",
        )
    } else {
        (
            "article.aniyt-anime-card",
            "a.aniyt-anime-poster",
            ".aniyt-anime-body h3 a",
            ".aniyt-anime-poster img",
        )
    };
    let prefix = if route.starts_with("tv/") { "tv/" } else { "" };
    let query = route.find('?').map_or("", |i| &route[i..]);
    let more = number < 1000
        && rows(
            &html,
            ".aniyt-pagination a.next:not([disabled],[aria-disabled=true],.disabled)",
            &[("", "href")],
            8,
        )?
        .iter()
        .any(|row| {
            // Some older layouts expose only the next control. When its
            // URL is present require the same search or directory filter.
            let Some(href) = field(row, 0) else {
                return true;
            };
            let expected = format!("{}/{prefix}page/{}/{query}", Anime::BASE, number + 1);
            web::direct_url(Anime::BASE, href)
                .is_some_and(|url| url.replace("%20", "+") == expected)
        });
    let mut page = web::catalog::<Anime>(
        &html,
        selector,
        &[
            (link, "href"),
            (title, ""),
            (img, "data-src"),
            (title, ""),
            (img, "src"),
        ],
        more,
    )?;
    page.books.retain(|b| safe(&b.title));
    page.has_next_page &= !page.books.is_empty();
    Ok(page)
}

fn parent(html: &str) -> Result<Option<String>> {
    let links = rows(html, ".aniyt-watch-series-poster[href]", &[("", "href")], 8)?;
    let mut target = None;
    for row in links {
        let path = field(&row, 0)
            .and_then(|href| href.split('#').next())
            .and_then(local)
            .ok_or(Failure::Permission)?;
        if target.as_deref().is_some_and(|s| s != path) {
            return Err(Failure::Stale);
        }
        target = Some(path.to_owned());
    }
    Ok(target)
}

fn overview<T>(path: &str, html: &str, read: impl FnOnce(&str, &str) -> Result<T>) -> Result<T> {
    match parent(html)? {
        Some(show) if show != path => {
            if path.starts_with("tv/") {
                return Err(Failure::Stale);
            }
            let body = web::fetch::<Anime>(&format!("{}/{show}", Anime::BASE))?;
            if parent(&body)?.is_some_and(|p| p != show) {
                return Err(Failure::Stale);
            }
            read(&show, &body)
        }
        _ => read(path, html),
    }
}

fn info(path: &str, html: &str) -> Result<BookDetails> {
    let book = web::info::<Anime>(
        path,
        html,
        &[
            (".aniyt-detail-copy h1, h1.entry-title", ""),
            (
                ".aniyt-detail-synopsis p, .entry-content[itemprop=description] p, .aniyt-detail-summary",
                "",
            ),
            (".aniyt-detail-poster img, .thumb img", "data-src"),
            ("meta[property='og:title']", "content"),
            (".aniyt-detail-poster img, .thumb img", "src"),
        ],
        Some(".aniyt-meta-list a[href*='/genres/'], .genxed a"),
    )?;
    if !safe(&book.title) || book.genres.iter().any(|g| !safe(g)) {
        return Err(Failure::Permission);
    }
    Ok(book)
}

fn ordinal(raw: &str) -> Option<u32> {
    episode::number(raw)
        .or_else(|| web::ordinal(raw, &["Episodio", "Capítulo", "Ep"]))
        .filter(|n| (1..=999_999).contains(n))
}

// Keep both the catalog and player path in the opaque key. An episode
// number alone must not retarget an old selection after a catalog edit.
fn target(tag: &str, work: &str, watch: &str) -> String {
    if work == watch {
        return format!("{tag}/{work}");
    }
    let divider = if work.ends_with('/') { "-" } else { "--" };
    format!("{tag}/{}/{divider}/{watch}", work.trim_end_matches('/'))
}

fn parse(target: &str) -> Option<(String, &str, Option<u32>)> {
    web::route(target).ok()?;
    let (tag, path) = target.split_once('/')?;
    let (work, watch) = if let Some((p, q)) = path.split_once("/-/") {
        (format!("{p}/"), q)
    } else if let Some((p, q)) = path.split_once("/--/") {
        (p.to_owned(), q)
    } else {
        (path.to_owned(), path)
    };
    local(&work)?;
    local(watch)?;
    let number = if work.starts_with("tv/") {
        let n = episode::number(tag.strip_prefix('e')?)?;
        if tag != format!("e{n}") || work == watch {
            return None;
        }
        Some(n)
    } else {
        if tag != "film" {
            return None;
        }
        None
    };
    Some((work, watch, number))
}

fn entries(path: &str, html: &str) -> Result<Vec<Episode>> {
    let book = info(path, html)?;
    let links = rows(
        html,
        ":is(.aniyt-episode-card,.eplister ul li):not(.disabled,[disabled],[aria-disabled=true],[hidden],.locked,.premium,[data-locked],[data-premium])",
        &[
            ("a", "href"),
            (".aniyt-card-code, .epl-num", ""),
            (".epl-title, .aniyt-episode-body h3", ""),
        ],
        512,
    )?;
    if !path.starts_with("tv/") {
        if links.len() > 1 {
            return Err(Failure::Stale);
        }
        let player = match links.first() {
            Some(row) => field(row, 0).and_then(local).ok_or(Failure::Permission)?,
            None => path,
        };
        let target = target("film", path, player);
        if parse(&target).is_none() {
            return Err(Failure::Unavailable);
        }
        return Ok(vec![Episode {
            target,
            title: book.title,
            number: None,
            season: None,
        }]);
    }
    let mut indexed = BTreeMap::<_, Episode>::new();
    let mut seen = BTreeSet::new();
    for row in &links {
        let (Some(player), Some(n)) = (
            field(row, 0).and_then(local),
            field(row, 1).and_then(ordinal),
        ) else {
            continue;
        };
        let title = field(row, 2).map_or_else(|| format!("Episodio {n}"), str::to_owned);
        let target = target(&format!("e{n}"), path, player);
        if !safe(&title)
            || !episode::agrees((None, Some(n)), &[&title, player])
            || parse(&target).is_none()
        {
            continue;
        }
        if indexed
            .get(&n)
            .is_some_and(|ep| ep.target == target && ep.title == title)
        {
            continue;
        }
        if !seen.insert(player)
            || indexed
                .insert(
                    n,
                    Episode {
                        target,
                        title,
                        number: Some(n),
                        season: None,
                    },
                )
                .is_some()
        {
            return Err(Failure::Stale);
        }
    }
    Ok(indexed.into_values().collect())
}

impl Web for Anime {
    const ID: &'static str = "org.omnira.es.animeytx";
    const NAME: &'static str = "AnimeYTX";
    const LANG: &'static str = "es";
    const KEY: &'static str = "animeytx";
    const INFO: &'static str =
        "Anime en emisión, películas y episodios con enlaces públicos seleccionados.";
    const BASE: &'static str = "https://animeyt.cc";
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("latest", "Últimos episodios"),
        ("tv", "Directorio"),
        ("airing", "En emisión"),
    ];
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    fn list(key: &str, page: u32) -> Result<BookPage> {
        let mut route = if key == "latest" {
            String::new()
        } else {
            "tv/".to_owned()
        };
        if page > 1 {
            route.push_str(&format!("page/{page}/"));
        }
        if key == "airing" {
            route.push_str("?estado=emision");
        }
        catalog(&route, key == "latest", page)
    }
    fn search(q: &str, page: u32) -> Result<BookPage> {
        if !safe(q) {
            return Ok(web::empty());
        }
        let route = if page > 1 {
            format!("page/{page}/")
        } else {
            String::new()
        };
        let q = encode_query_component(q).replace("%20", "+");
        catalog(&format!("{route}?s={q}"), false, page)
    }
    fn kind(path: &str) -> Result<&'static str> {
        if local(path) != Some(path) {
            return Err(Failure::Permission);
        }
        Ok("anime")
    }
    fn details(path: &str, html: &str) -> Result<BookDetails> {
        let mut book = overview(path, html, info)?;
        book.key = format!("{}/{path}", Self::BASE);
        Ok(book)
    }
    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        overview(path, html, entries)
    }
    fn playable(raw: &str) -> bool {
        parse(raw).is_some()
    }
    fn selection(req: &Request, edition: Edition<'_>, raw: &str) -> Result<Page> {
        if edition.work_kind != "anime" || req.extraction()?.1.is_some() {
            return Err(Failure::Permission);
        }
        let (work, watch, number) = parse(raw).ok_or(Failure::Permission)?;
        let html = web::fetch::<Self>(&format!("{}/{work}", Self::BASE))?;
        if parent(&html)?.is_some_and(|p| p != work)
            || !entries(&work, &html)?.iter().any(|e| e.target == raw)
        {
            return Err(Failure::Stale);
        }
        let player = if work == watch {
            html
        } else {
            web::fetch::<Self>(&format!("{}/{watch}", Self::BASE))?
        };
        for row in rows(&player, "link[rel=canonical]", &[("", "href")], 2)? {
            if field(&row, 0)
                .and_then(local)
                .map(|p| p.trim_end_matches('/'))
                != Some(watch.trim_end_matches('/'))
            {
                return Err(Failure::Stale);
            }
        }
        if parent(&player)?.is_some_and(|p| p.trim_end_matches('/') != work.trim_end_matches('/')) {
            return Err(Failure::Stale);
        }
        players::selected(req, edition, &player, number)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserve_both_slugs() {
        for show in ["tv/rio", "tv/rio/"] {
            let key = target("e3", show, "rio-3/");
            assert_eq!(parse(&key), Some((show.to_owned(), "rio-3/", Some(3))));
        }
        for key in [
            "e03/tv/rio/-/rio-3/",
            "film/tv/rio/",
            "e3/tv/rio/-/login/",
            "e3/tv/rio/-/../",
        ] {
            assert!(parse(key).is_none());
        }
    }
}
