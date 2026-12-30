// SPDX-License-Identifier: GPL-3.0-or-later
use film_controls::{PASSIVE, frames::local_page};
use film_controls::{coordinate::excluded, frames::Frames};
use omnira_regional_video::{
    Guest, episode,
    web::{self, Episode, Hosted, Result, Web, field, rows, steps},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    protocol::{BookDetails, BookPage},
    templates::media::Edition,
};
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
        || !episode::agrees((Some(s), Some(e)), &[path])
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
    let mut result = web::empty();
    let mut seen = BTreeSet::new();
    for row in rows(&body, query, &fields, 512)? {
        let (Some(url), Some(title)) = (field(&row, 0), field(&row, 1).or_else(|| field(&row, 3)))
        else {
            continue;
        };
        if excluded(title) {
            continue;
        }
        // A lazy poster may sit behind a valid but unrelated placeholder.
        let Some(mut book) = web::item::<Registration>(url, title, field(&row, 4)) else {
            continue;
        };
        if book.cover_url.is_none() {
            book.cover_url =
                web::item::<Registration>(url, title, field(&row, 2)).and_then(|b| b.cover_url);
        }
        if seen.insert(book.key.clone()) {
            result.books.push(book);
        }
    }
    result.has_next_page = page < 1000 && !result.books.is_empty();
    Ok(result)
}

fn item_id(raw: &str) -> bool {
    (1..=12).contains(&raw.len())
        && !raw.starts_with('0')
        && raw.bytes().all(|v| v.is_ascii_digit())
}

fn options(body: &str, kind: &str, scope: episode::Coordinates) -> Result<Vec<(String, String)>> {
    let query = format!(
        "li.dooplay_player_option{PASSIVE}:not([disabled]):not([data-auth]):not([data-premium]):not([data-token]):not([data-locked]):not([data-protected]):not([aria-hidden=true])"
    );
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
            || !episode::agrees(scope, &[title])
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
        let url = format!("wp-json/dooplayer/v2/{post}/{media}/{num}");
        if options.iter().any(|(prior, _)| prior == &url) {
            continue;
        }
        options.push((url, title.to_owned()));
    }
    Ok(options)
}

fn step_path(target: &str, path: &str) -> bool {
    let Some((item, kind)) = split(target) else {
        return false;
    };
    if path == item {
        return true;
    }
    let Some(option) = path.strip_prefix("wp-json/dooplayer/v2/") else {
        return false;
    };
    let mut parts = option.split('/');
    matches!((parts.next(),parts.next(),parts.next(),parts.next()),
        (Some(post),Some(media),Some(num),None) if item_id(post) && item_id(num)
            && matches!((kind,media),("movie","movie")|("series","tv"|"episode"|"tvshow")))
}

fn add(frames: &mut Frames, json: &str, label: &str, kind: &str) -> Result<()> {
    let data: serde_json::Value =
        serde_json::from_str(json).map_err(|_| Failure::InvalidResponse)?;
    let fields = data.as_object().ok_or(Failure::InvalidResponse)?;
    if fields.iter().any(|(key, value)| {
        !value.is_null()
            && value.as_bool() != Some(false)
            && matches!(
                key.to_ascii_lowercase().as_str(),
                "drm"
                    | "headers"
                    | "license"
                    | "encrypted"
                    | "authorization"
                    | "requiresauth"
                    | "requireslogin"
                    | "locked"
                    | "premium"
                    | "protected"
                    | "token"
                    | "signed"
                    | "cookie"
                    | "cookies"
                    | "referrer"
                    | "referer"
                    | "proxy"
                    | "password"
                    | "expires"
                    | "expiresat"
            )
    }) {
        return Err(Failure::Permission);
    }
    let url = data["embed_url"].as_str().ok_or(Failure::InvalidResponse)?;
    frames.push(url, label, kind);
    Ok(())
}

// The first response establishes the post. Only its visible numbered choices
// may use the remaining GETs. A failed transfer never authorizes a new host.
fn check_page(path: &str, body: &str) -> Result<()> {
    for row in rows(body, "link[rel='canonical']", &[("", "href")], 2)? {
        let current = field(&row, 0).and_then(web::path::<Registration>);
        if current.map(|p| p.trim_end_matches('/')) != Some(path.trim_end_matches('/')) {
            return Err(Failure::Stale);
        }
    }
    Ok(())
}

fn matches_series(path: &str, link: &str) -> bool {
    let Some((_, work)) = local(path) else {
        return false;
    };
    let Some((name, pair)) = link.trim_end_matches('/').rsplit_once('-') else {
        return true;
    };
    // Other permalink styles carry no series slug. Compare only explicit
    // series-seasonxepisode links, with the numeric slot checked in split().
    if let Some((s, e)) = pair.split_once('x')
        && episode::number(s).is_some()
        && episode::number(e).is_some()
    {
        return name
            .split_once('/')
            .is_some_and(|(_, series)| series == work);
    }
    true
}

fn resolve(
    req: &Request,
    edition: Edition<'_>,
    target: &str,
    mut pages: Option<&mut steps::Pages>,
) -> Result<Page> {
    let (path, kind) = split(target).ok_or(Failure::Permission)?;
    if edition.work_kind != kind || req.extraction()?.1.is_some() {
        return Err(Failure::Permission);
    }
    let scope = target
        .split_once('/')
        .and_then(|(tag, _)| coords(tag))
        .map_or((None, None), |(s, e)| (Some(s), Some(e)));
    let limit = pages
        .as_ref()
        .map_or(1, |p| p.remaining().saturating_sub(1));
    let mut read = |route: &str| match &mut pages {
        Some(p) => p.get(route),
        None => web::fetch::<Registration>(&format!("{}/{route}", Registration::BASE)),
    };
    let body = read(path)?;
    check_page(path, &body)?;
    let mut frames = Frames::default();
    let mut failure = Failure::Unavailable;
    for (route, label) in options(&body, kind, scope)?.into_iter().take(limit) {
        let json = match read(&route) {
            Ok(json) => json,
            Err(err) if steps::missing(&err) => {
                failure = err;
                continue;
            }
            Err(err) => {
                failure = err;
                break;
            }
        };
        if let Err(err) = add(&mut frames, &json, &label, kind) {
            failure = err;
        }
    }
    match frames.selected(req, edition, Registration::NAME) {
        Err(Failure::Unavailable) => Err(failure),
        other => other,
    }
}

fn stepped(
    req: &Request,
    edition: Edition<'_>,
    target: &str,
    pages: &mut steps::Pages,
) -> Result<Page> {
    resolve(req, edition, target, Some(pages))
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
    const STEPS: Option<steps::Handler> = Some(stepped);
    fn step_path(target: &str, path: &str) -> bool {
        step_path(target, path)
    }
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
        check_page(path, body)?;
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
        let mut result = BTreeMap::<_, Episode>::new();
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
            if !Self::playable(&target) || field(&row, 2).is_some_and(excluded) {
                continue;
            }
            let title = field(&row, 2)
                .filter(|v| v.len() <= 256)
                .map_or_else(|| format!("Episodio {ep}"), str::to_owned);
            let entry = Episode {
                target,
                title,
                number: Some(ep),
                season: Some((s, format!("Temporada {s}"))),
            };
            if result
                .get(&(s, ep))
                .is_some_and(|prior| prior.target == entry.target && prior.title == entry.title)
            {
                continue;
            }
            if !pages.insert(link.to_string()) || result.insert((s, ep), entry).is_some() {
                return Err(Failure::Stale);
            }
        }
        // Competing links for a single slot remain stale even if one
        // names a different work. Never publish an unrelated episode.
        Ok(result
            .into_values()
            .filter(|entry| split(&entry.target).is_some_and(|(url, _)| matches_series(path, url)))
            .collect())
    }

    fn playable(target: &str) -> bool {
        split(target).is_some()
    }

    fn selection(req: &Request, edition: Edition<'_>, raw: &str) -> Result<Page> {
        resolve(req, edition, raw, None)
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 5>);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_guess_an_episode_from_missing_or_mixed_numbers() {
        assert_eq!(coords("2 - 03"), Some((2, 3)));
        assert!(split("2-3/episodes/river-2x3/").is_some());
        assert!(split("2-3/episodes/river-2x4/").is_none());
        for raw in ["", "0-1", "2", "2--1", "2-1-3", "3-5-6"] {
            assert_eq!(coords(raw), None);
        }
        assert!(!item_id("2/next"));
        assert!(!item_id("trailer"));
        assert!(!item_id("0"));
    }
}
