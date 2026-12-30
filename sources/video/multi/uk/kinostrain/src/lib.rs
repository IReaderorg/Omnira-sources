// SPDX-License-Identifier: GPL-3.0-only
//! Public catalog and episode-specific HLS links. External frame providers
//! require their own review and never receive a request from this guest.
mod nuxt;

use europe_video::{Fail, Result, decode, get, https, identifier, text};
use omnira_regional_video::{
    Guest, Site,
    web::{self, field, rows},
};
use omnira_source_sdk::{
    content::{MetadataValue, Page, Request, Track},
    protocol::{BookDetails, BookItem, BookPage},
    simple::encode_query_component,
    templates::{
        media::{self, Edition},
        playback::load_links,
    },
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

const BASE: &str = "https://kinostrain.com";
const API: &str = "https://api.kinostrain.com";
const KEY: &str = "kinostrain";

struct Kino;
type Kinostrain = Guest<Kino, 5>;
omnira_source_sdk::export_extended_source!(Kinostrain);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Work<'a> {
    Movie(&'a str),
    Series(&'a str, u32),
}

fn number(raw: &str) -> Option<u32> {
    let n: u32 = raw.parse().ok()?;
    ((1..=999_999).contains(&n) && n.to_string() == raw).then_some(n)
}

fn slug(s: &str) -> bool {
    s.len() <= 120 && identifier(s) && !s.contains('.') && web::route(s).is_ok()
}

impl<'a> Work<'a> {
    fn parse(raw: &'a str) -> Option<Self> {
        if let Some(name) = raw.strip_prefix("movie-").filter(|v| slug(v)) {
            return Some(Self::Movie(name));
        }
        let (name, n) = raw.split_once("/season-")?;
        let season = number(n)?;
        slug(name).then_some(Self::Series(name, season))
    }

    fn path(self) -> String {
        match self {
            Self::Movie(name) => format!("movie-{name}"),
            Self::Series(name, n) => format!("{name}/season-{n}"),
        }
    }

    fn slug(self) -> &'a str {
        match self {
            Self::Movie(s) | Self::Series(s, _) => s,
        }
    }

    fn edition(self) -> Edition<'static> {
        match self {
            Self::Movie(_) => Edition::movie(),
            Self::Series(..) => Edition::series(),
        }
    }

    fn from_href(url: &'a str) -> Option<Self> {
        let local = url.strip_prefix(BASE).unwrap_or(url);
        Self::parse(
            local
                .strip_prefix('/')
                .unwrap_or(local)
                .trim_end_matches('/'),
        )
    }

    fn id(self, episode: u32) -> String {
        match self {
            Self::Movie(slug) => format!("movie.{slug}"),
            Self::Series(slug, n) => format!("series.{slug}.{n}.{episode}"),
        }
    }

    fn selected(handle: &'a str) -> Option<(Self, u32)> {
        let mut pieces = handle.strip_prefix("builtin.kinostrain.")?.split('.');
        let kind = pieces.next()?;
        let slug = pieces.next().filter(|s| slug(s))?;
        let result = match kind {
            "movie" => (Self::Movie(slug), 0),
            "series" => (
                Self::Series(slug, number(pieces.next()?)?),
                number(pieces.next()?)?,
            ),
            _ => return None,
        };
        pieces.next().is_none().then_some(result)
    }
}

fn image(src: &str) -> Option<String> {
    let path = src.strip_prefix(BASE).unwrap_or(src).strip_prefix('/')?;
    if path.contains(['?', '#']) || path.starts_with('/') {
        return None;
    }
    https(&format!("{BASE}/{path}")).map(str::to_owned)
}

fn insert(page: &mut BookPage, work: Work<'_>, name: &str, poster: Option<&str>) {
    let Some(title) = text(name, 512) else { return };
    let key = format!("{BASE}/{}", work.path());
    if !page.books.iter().any(|book| book.key == key) {
        page.books.push(BookItem {
            key,
            title: title.into(),
            author: None,
            cover_url: poster.and_then(image),
        });
    }
}

fn details(path: &str, html: &str) -> Result<BookDetails> {
    let body = nuxt::script(
        html,
        &["type=\"application/ld+json\"", "type='application/ld+json'"],
    )?;
    let info: Value = decode(body)?;
    let title = info["name"]
        .as_str()
        .and_then(|v| text(v, 512))
        .ok_or(Fail::InvalidResponse)?;
    let genres = info["genre"]
        .as_array()
        .into_iter()
        .flatten()
        .take(24)
        .filter_map(|name| text(name.as_str()?, 96).map(str::to_owned))
        .collect();
    Ok(BookDetails {
        key: format!("{BASE}/{path}"),
        title: title.into(),
        author: None,
        genres,
        description: info["description"]
            .as_str()
            .and_then(|s| text(s, 8192))
            .map(str::to_owned),
        cover_url: info["image"].as_str().and_then(image),
        status: None,
    })
}

impl Site for Kino {
    const ID: &'static str = "org.omnira.uk.kinostrain";
    const NAME: &'static str = "Kinostrain";
    const LANG: &'static str = "uk";
    const BASE: &'static str = BASE;
    const INFO: &'static str = "Фільми, серіали та аніме українською. Лише відкриті HLS-джерела.";
    const HTML: bool = true;
    const LISTS: &'static [(&'static str, &'static str)] = &[
        ("trends", "В тренді"),
        ("trends-movies", "В тренді фільми"),
        ("trends-serials", "В тренді серіали"),
        ("trends-cartoon-movies", "В тренді мультфільми"),
        ("trends-cartoon-series", "В тренді мультсеріали"),
        ("trends-anime", "В тренді аніме"),
        ("all", "Все"),
        ("movies", "Фільми"),
        ("serials", "Серіали"),
        ("cartoon-movies", "Мультфільми"),
        ("cartoon-series", "Мультсеріали"),
        ("anime", "Аніме"),
    ];

    fn origins() -> Vec<String> {
        vec![BASE.into(), API.into()]
    }

    fn list(section: &str, page: u32) -> Result<BookPage> {
        let trending = section.starts_with("trends");
        if trending && page > 1 {
            return Ok(web::empty());
        }
        let url = if trending {
            format!("{BASE}/{}", section.replacen("trends-", "trends/", 1))
        } else {
            let dir = if section == "all" { "" } else { section };
            format!("{BASE}/{dir}?page={page}")
        };
        let body = get(&url)?;
        let (selector, target) = if trending {
            ("div.grid > a", "")
        } else {
            ("div.grid > article", "a")
        };
        let mut found = web::empty();
        let data = rows(
            &body,
            selector,
            &[
                (target, "href"),
                ("h3.text-foreground", ""),
                (target, ""),
                (target, "aria-label"),
                ("img", "alt"),
                ("img", "src"),
            ],
            128,
        )?;
        for row in data {
            let Some(work) = field(&row, 0).and_then(Work::from_href) else {
                continue;
            };
            if let Some(name) = (1..=4).find_map(|i| field(&row, i)) {
                insert(&mut found, work, name, field(&row, 5));
            }
        }
        if !trending {
            let next = format!("?page={}", page + 1);
            let root = url.split('?').next().ok_or(Fail::InvalidResponse)?;
            let path = root.strip_prefix(BASE).ok_or(Fail::InvalidResponse)?;
            let links = rows(&body, "a[href*='?page=']", &[("", "href")], 128)?;
            found.has_next_page = if links.is_empty() {
                found.books.len() >= 10
            } else {
                links.iter().filter_map(|r| field(r, 0)).any(|href| {
                    let local = href.strip_prefix(BASE).unwrap_or(href);
                    local == next || local.strip_prefix(path) == Some(next.as_str())
                })
            };
        }
        Ok(found)
    }

    fn search(query: &str, page: u32) -> Result<BookPage> {
        if page != 1 {
            return Ok(web::empty());
        }
        let json: Value = decode(&get(&format!(
            "{API}/api/search?q={}&limit=10",
            encode_query_component(query)
        ))?)?;
        let mut found = web::empty();
        let public = |v: &Value| {
            v.is_object()
                && [
                    "locked",
                    "adult",
                    "premium",
                    "isAdult",
                    "isPremium",
                    "requiresLogin",
                    "subscription",
                    "restricted",
                    "expired",
                    "private",
                ]
                .iter()
                .all(|&k| v[k].is_null() || v[k] == false || v[k] == 0)
        };
        if !public(&json) {
            return Err(Fail::Permission);
        }
        for data in json["data"]
            .as_array()
            .ok_or(Fail::InvalidResponse)?
            .iter()
            .take(10)
        {
            if !public(data)
                || (!data["firstReadySeason"].is_null() && !public(&data["firstReadySeason"]))
            {
                continue;
            }
            let Some(slug) = data["slug"].as_str().filter(|s| slug(s)) else {
                continue;
            };
            let Some(name) = data["name"].as_str() else {
                continue;
            };
            let work = if data["type"] == "movie" {
                Work::Movie(slug)
            } else if let Some(n) = data["firstReadySeason"]["number"]
                .as_u64()
                .filter(|n| (1..=999_999).contains(n))
            {
                Work::Series(slug, n as u32)
            } else {
                continue;
            };
            insert(&mut found, work, name, data["posterUrl"].as_str());
        }
        Ok(found)
    }

    fn details(path: &str) -> Result<BookDetails> {
        Self::kind(path)?;
        details(path, &get(&format!("{BASE}/{path}"))?)
    }

    fn kind(path: &str) -> Result<&'static str> {
        match Work::parse(path).ok_or(Fail::Permission)? {
            Work::Movie(_) => Ok("movie"),
            Work::Series(..) => Ok("series"),
        }
    }

    fn episodes(req: &Request) -> Result<Page> {
        let work = Work::parse(&req.work_key).ok_or(Fail::Permission)?;
        let html = get(&format!("{BASE}/{}", work.path()))?;
        index(req, work, html)
    }

    fn links(req: &Request, handle: &str, provider: &str) -> Result<Page> {
        if provider != KEY {
            return Err(Fail::Permission);
        }
        let (work, n) = Work::selected(handle).ok_or(Fail::Permission)?;
        load_links(req, work.edition(), Self::NAME, |_, _, links| {
            let html = get(&format!("{BASE}/{}", work.path()))?;
            for track in nuxt::parts(&html, work, Some(n))?.selected {
                links.add(track)?;
            }
            Ok(None)
        })
    }
}

// Follow only season links published by this same series. The initial page
// plus one selected season is the entire budget per index request.
fn index(req: &Request, anchor: Work<'_>, initial: String) -> Result<Page> {
    let (current, after, next) = match anchor {
        Work::Movie(_) if req.cursor.is_none() => (anchor, None, None),
        Work::Movie(_) => return Err(Fail::Stale),
        Work::Series(name, base) => {
            let mut available = BTreeSet::from([base]);
            for row in rows(
                &initial,
                "div.seasons-grid a.season-item",
                &[("", "href")],
                128,
            )? {
                if let Some(Work::Series(s, n)) = field(&row, 0).and_then(Work::from_href)
                    && s == name
                {
                    available.insert(n);
                }
            }
            let (season, after) = if let Some(cursor) = req.cursor.as_deref() {
                let (s, e) = cursor.split_once('.').ok_or(Fail::Stale)?;
                let season = number(s)
                    .filter(|n| available.contains(n))
                    .ok_or(Fail::Stale)?;
                (
                    season,
                    if e == "0" {
                        None
                    } else {
                        Some(number(e).ok_or(Fail::Stale)?)
                    },
                )
            } else {
                (*available.first().ok_or(Fail::Stale)?, None)
            };
            (
                Work::Series(name, season),
                after,
                available.into_iter().find(|n| *n > season),
            )
        }
    };
    let html = if current == anchor {
        initial
    } else {
        get(&format!("{BASE}/{}", current.path()))?
    };
    let items = nuxt::parts(&html, current, None)?;
    if after.is_some_and(|e| !items.titles.contains_key(&e)) {
        return Err(Fail::Stale);
    }
    let edition = current.edition();
    let mut page: Page = edition.work(&req.work_key, Kino::NAME, vec![]).into();
    page.work.metadata.insert(
        format!("omnira.playback.provider.{KEY}"),
        MetadataValue {
            version: 1,
            values: BTreeMap::from([("origin".into(), BASE.into())]),
        },
    );
    if let Work::Series(_, s) = current {
        page.work.collections.push(media::season(
            &format!("s{s}"),
            &format!("Сезон {s}"),
            Some(s),
        ));
    }
    let mut last = None;
    page.next_cursor = next.map(|n| format!("{n}.0"));
    for (n, title) in items.titles {
        if after.is_some_and(|i| n <= i) {
            continue;
        }
        if page.work.parts.len() == 128 {
            if let (Work::Series(_, s), Some(previous)) = (current, last) {
                page.next_cursor = Some(format!("{s}.{previous}"));
            }
            break;
        }
        let id = current.id(n);
        let handle = format!("builtin.{KEY}.{id}");
        let mut server = Track::playback_server(KEY, "video", Kino::NAME, &handle)?;
        server.seekable = true;
        let segments = vec![edition.segment("main", vec![server])];
        let part = match page.work.collections.first() {
            Some(season) => edition.part_in(season, &id, &title, Some(&n.to_string()), segments),
            None => edition.part(&id, &title, segments),
        };
        page.work.parts.push(part);
        last = Some(n);
    }
    if page.work.parts.is_empty() {
        return Err(Fail::Stale);
    }
    Ok(page)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DATA: &str = r#"<script id="__NUXT_DATA__">[{"content-abc":1},{"data":2},{"slug":"rain","seasons":3},
        [4],{"number":5,"episodes":6,"playerData":7},2,[8],{"3":9},{"number":10,"name":"Clouds"},
        {"ua":11},3,[12,13],{"name":"Voice UA","link":14},{"link":"https://frame.example.org/embed/clip"},
        "https://cdn.example.org/show.m3u8"]</script>"#;

    #[test]
    fn select_by_stable_coordinates_only() {
        let (work, ep) = Work::selected("builtin.kinostrain.series.rain.2.3")
            .expect("decode the season two episode three selection");
        assert_eq!(work.path(), "rain/season-2");
        let parts = nuxt::parts(DATA, work, Some(ep))
            .expect("resolve the selected episode from the Nuxt table");
        assert_eq!(parts.titles[&3], "Clouds");
        assert_eq!(parts.selected.len(), 1);
        assert_eq!(parts.selected[0].server.as_deref(), Some("Voice UA"));
        assert!(nuxt::parts(DATA, Work::Series("rain", 1), Some(ep)).is_err());
        assert!(nuxt::parts(DATA, Work::Series("different", 2), Some(ep)).is_err());
        assert!(nuxt::parts(DATA, work, Some(4)).is_err());
        assert!(Work::selected("builtin.kinostrain.series.rain.2.3.extra").is_none());
    }

    #[test]
    fn table_rejects_ambiguous_content_and_protected_links() {
        let ambiguous = DATA.replace("\"content-abc\":1", "\"content-abc\":1,\"content-def\":1");
        assert!(nuxt::parts(&ambiguous, Work::Series("rain", 2), Some(3)).is_err());
        let protected = DATA.replace("\"link\":14", "\"link\":14,\"drm\":true");
        assert!(matches!(
            nuxt::parts(&protected, Work::Series("rain", 2), Some(3)),
            Err(Fail::Stale)
        ));
        assert!(matches!(
            nuxt::parts(&protected, Work::Series("rain", 2), None),
            Err(Fail::Unavailable)
        ));
        let cyclic = DATA.replace("\"seasons\":3", "\"seasons\":2");
        assert!(nuxt::parts(&cyclic, Work::Series("rain", 2), None).is_err());
    }
}
