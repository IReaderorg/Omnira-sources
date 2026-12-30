// SPDX-License-Identifier: GPL-3.0-or-later
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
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
use std::collections::{BTreeMap, BTreeSet};

fn number(raw: &str) -> Option<u32> {
    if raw.is_empty() || raw.len() > 12 {
        return None;
    }
    let mut n = 0;
    for c in raw.chars() {
        let digit = match c {
            '0'..='9' => c as u32 - '0' as u32,
            '٠'..='٩' => c as u32 - '٠' as u32,
            '۰'..='۹' => c as u32 - '۰' as u32,
            _ => return None,
        };
        n = n * 10 + digit;
        if n > 999_999 {
            return None;
        }
    }
    (n > 0).then_some(n)
}

fn decode_slug(path: &str) -> Option<String> {
    if path.len() > 384 || path.is_empty() || path.contains(['+', '\\', '#', '?']) {
        return None;
    }
    let mut slug = String::new();
    for word in path.strip_suffix('/').unwrap_or(path).split('/') {
        let value = web::form_value(word)?;
        if value.is_empty()
            || !value.chars().all(|c| {
                c.is_ascii_alphanumeric()
                    || matches!(c, '-' | '_')
                    || ('\u{0600}'..='\u{06ff}').contains(&c) && c.is_alphanumeric()
            })
            || matches!(
                value.to_ascii_lowercase().as_str(),
                "admin"
                    | "auth"
                    | "login"
                    | "account"
                    | "logout"
                    | "signin"
                    | "profile"
                    | "api"
                    | "oauth"
                    | "wp-admin"
                    | "wp-json"
                    | "register"
                    | "category"
                    | "session"
                    | "settings"
                    | "reset"
                    | "delete"
                    | "subscribe"
                    | "pay"
                    | "verify"
                    | "see"
                    | "trailer"
            )
        {
            return None;
        }
        if !slug.is_empty() {
            slug.push('/');
        }
        slug.push_str(&value);
    }
    (slug.len() <= 128 && !excluded(&slug)).then_some(slug)
}

fn kind_of(slug: &str) -> Option<&'static str> {
    let text = slug.to_ascii_lowercase();
    let mut movie = false;
    let mut series = false;
    for word in text.split(['/', '_', '-']) {
        match word {
            "movie" | "فيلم" => movie = true,
            "series" | "مسلسل" => series = true,
            _ => {}
        }
    }
    match (movie, series) {
        (true, false) => Some("movie"),
        (false, true) => Some("series"),
        _ => None,
    }
}

fn permalink(slug: &str) -> String {
    use omnira_source_sdk::simple::encode_query_component;
    slug.split('/')
        .map(encode_query_component)
        .collect::<Vec<_>>()
        .join("/")
        + "/"
}

fn target(kind: &str, slug: &str) -> String {
    format!("{kind}/{}", URL_SAFE_NO_PAD.encode(slug))
}

fn selected_path(target: &str) -> Option<(&str, String)> {
    web::route(target).ok()?;
    let (tag, encoded) = target.split_once('/')?;
    let slug = String::from_utf8(URL_SAFE_NO_PAD.decode(encoded).ok()?).ok()?;
    if decode_slug(&slug)? != slug || URL_SAFE_NO_PAD.encode(&slug) != encoded {
        return None;
    }
    match tag {
        "movie" if kind_of(&slug) == Some("movie") => {}
        "series" if kind_of(&slug) != Some("movie") => {}
        _ => return None,
    }
    Some((tag, permalink(&slug)))
}

fn listing(url: &str, section: Option<&str>, next: u32) -> Result<BookPage> {
    let body = web::fetch::<Registration>(url)?;
    let mut page = web::empty();
    let mut seen = BTreeSet::new();
    for row in rows(
        &body,
        "div.load-post article",
        &[("a", "href"), ("a", "title"), ("img", "data-image")],
        512,
    )? {
        let Some(href) = field(&row, 0).filter(|v| v.ends_with('/')) else {
            continue;
        };
        let Some(raw) = web::path::<Registration>(href) else {
            continue;
        };
        let Some(slug) = decode_slug(raw) else {
            continue;
        };
        let Some(kind) = kind_of(&slug) else { continue };
        if section.is_some_and(|s| s != kind) {
            continue;
        }
        let Some(title) = field(&row, 1).filter(|t| !excluded(t)) else {
            continue;
        };
        if let Some(item) = web::item::<Registration>(&permalink(&slug), title, field(&row, 2))
            && seen.insert(item.key.clone())
        {
            page.books.push(item);
        }
    }
    let selector = format!("a[rel=next], a[href*='/page/{next}/'], a[href$='?page={next}']");
    page.has_next_page =
        !page.books.is_empty() && !rows(&body, &selector, &[("", "href")], 32)?.is_empty();
    Ok(page)
}

struct Registration;

impl Web for Registration {
    const ID: &'static str = "org.omnira.ar.esheaq";
    const KEY: &'static str = "esheaq";
    const BASE: &'static str = "https://esheaq.my";
    const LANG: &'static str = "ar";
    const NAME: &'static str = "Esheaq";
    const INFO: &'static str = "مسلسلات وأفلام تركية من الفهرس العربي مع اختيار خادم الحلقة المتاح.";
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const LISTS: &'static [(&'static str, &'static str)] =
        &[("series", "جميع المسلسلات"), ("movies", "أفلام")];

    fn catalog_path(path: &str) -> Result<&str> {
        decode_slug(path).map(|_| path).ok_or(Failure::Permission)
    }

    fn kind(path: &str) -> Result<&'static str> {
        decode_slug(path)
            .as_deref()
            .and_then(kind_of)
            .ok_or(Failure::Unsupported)
    }

    fn list(section: &str, n: u32) -> Result<BookPage> {
        let (path, kind) = match (section, n) {
            ("series", 1) => ("e3blk2h43q/".to_owned(), "series"),
            ("series", _) => (format!("e3blk2h43q/page/{n}/"), "series"),
            ("movies", 1) => ("category/1-movi-tr/".to_owned(), "movie"),
            ("movies", _) => (format!("category/1-movi-tr/?page={n}"), "movie"),
            _ => return Err(Failure::Unsupported),
        };
        listing(&format!("{}/{path}", Self::BASE), Some(kind), n + 1)
    }

    fn search(q: &str, n: u32) -> Result<BookPage> {
        let path = if n == 1 {
            String::new()
        } else {
            format!("page/{n}/")
        };
        listing(
            &web::query(&format!("{}/{path}", Self::BASE), "s", q)?,
            None,
            n + 1,
        )
    }

    fn details(path: &str, body: &str) -> Result<BookDetails> {
        let detail = web::info::<Self>(
            path,
            body,
            &[
                ("h1", ""),
                ("div.story", ""),
                ("meta[property='og:image']", "content"),
            ],
            None,
        )?;
        if excluded(&detail.title) {
            return Err(Failure::Permission);
        }
        Ok(detail)
    }

    fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
        let detail = Self::details(path, html)?;
        let slug = decode_slug(path).ok_or(Failure::Permission)?;
        let kind = Self::kind(path)?;
        let serial = !rows(html, "div#epiList", &[("", "id")], 8)?.is_empty();
        if serial != (kind == "series") {
            return Err(Failure::Stale);
        }
        if kind == "movie" {
            return Ok(vec![Episode {
                target: target(kind, &slug),
                title: detail.title,
                number: None,
                season: None,
            }]);
        }

        let mut entries = BTreeMap::new();
        let mut seen = BTreeSet::new();
        for row in rows(
            html,
            "div#epiList article",
            &[
                ("a", "href"),
                ("a", "title"),
                ("div.episodeNum span + span", ""),
            ],
            512,
        )? {
            let Some(ep) = field(&row, 2).and_then(number) else {
                continue;
            };
            let Some(title) = field(&row, 1).filter(|v| v.len() <= 512 && !excluded(v)) else {
                continue;
            };
            let Some(raw) = field(&row, 0).filter(|v| v.ends_with('/')) else {
                continue;
            };
            let Some(link) = web::path::<Self>(raw).and_then(decode_slug) else {
                continue;
            };
            if link == slug || kind_of(&link) == Some("movie") {
                continue;
            }
            let slot = film_controls::coordinate::Slot::parse(title).ok_or(Failure::Stale)?;
            if slot.episode.is_some_and(|n| n != ep) {
                return Err(Failure::Stale);
            }
            let item = Episode {
                target: target(kind, &link),
                title: title.into(),
                number: Some(ep),
                season: slot.season.map(|s| (s, format!("الموسم {s}"))),
            };
            if !seen.insert(item.target.clone())
                || entries.insert((slot.season, ep), item).is_some()
            {
                return Err(Failure::Stale);
            }
        }
        Ok(entries.into_values().collect())
    }

    fn playable(path: &str) -> bool {
        selected_path(path).is_some()
    }

    fn selection(req: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
        let (kind, route) = selected_path(target).ok_or(Failure::Permission)?;
        if edition.work_kind != kind {
            return Err(Failure::Permission);
        }
        let view = format!("{route}see/");
        let html = web::fetch::<Self>(&format!("{}/{view}", Self::BASE))?;
        let mut frames = Frames::default();
        let mut wrapper = None;
        let controls = format!(
            "div.secContainer ul.serversList li[data-src]{}",
            film_controls::PASSIVE
        );
        for row in rows(&html, &controls, &[("", "data-src"), ("", "")], 64)? {
            let Some(src) = field(&row, 0) else { continue };
            let hint = field(&row, 1).unwrap_or("");
            if excluded(hint) {
                continue;
            }
            if let Some(next) = local_page::<Self>(src, &view) {
                if next != route && web::route(next).is_ok() && wrapper.is_none() {
                    wrapper = Some(next.to_string());
                }
            } else {
                frames.push(src, hint, kind);
            }
        }
        if let Some(page) = wrapper {
            let body = web::fetch::<Self>(&format!("{}/{page}", Self::BASE))?;
            if rows(&body, "iframe", &[("", "src")], 16)?.len() == 1 {
                frames.read(&body, "iframe", kind)?;
            }
        }
        frames.selected(req, edition, Self::NAME)
    }
}

omnira_source_sdk::export_extended_source!(Guest<Hosted<Registration>, 4>);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arabic_routes_are_data_only_and_keep_their_edition() {
        let slug = "مسلسل-الطريق";
        let path = permalink(slug);
        assert_eq!(decode_slug(&path).as_deref(), Some(slug));
        assert_eq!(Registration::kind(&path), Ok("series"));
        assert_eq!(number("٠٣"), Some(3));
        assert_eq!(
            selected_path(&target("series", slug)),
            Some(("series", path))
        );
        assert!(!Registration::playable(&target("movie", slug)));
        for raw in [
            "../",
            "movie-x%2Fnext",
            "login/movie",
            "series%3Fx",
            "movie-x%252Fnext",
            "/movie-x",
            "movie-x//",
            "movie-x/%2e%2e",
        ] {
            assert!(decode_slug(raw).is_none());
        }
    }
}
