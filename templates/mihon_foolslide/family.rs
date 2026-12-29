// SPDX-License-Identifier: Apache-2.0
// Keiyoushi FoolSlide.kt. Never post age confirmation or alter session cookies.
use super::*;
include!("../mihon_mangathemesia/calendar.rs");
include!("../mihon_mangathemesia/dated_html.rs");
use omnira_source_sdk::simple::encode_query_component as encode;
include!("../mihon_mangathemesia/html.rs");
include!("../mihon_mangathemesia/label.rs");
include!("../mihon_mangathemesia/attr.rs");

pub const RELATED: Option<Related> = None;

pub fn direct() -> Option<LinkHandler> {
    if matches!(
        SLUG,
        "seinagi" | "seinagies" | "seinagiadulto" | "noranofansub"
    ) {
        Some(from_link)
    } else {
        None
    }
}

pub fn filters() -> Vec<FilterDef> {
    vec![]
}

fn directory(listing: &str, q: &str, n: u32) -> Reply<(Vec<(BookItem, i64)>, bool)> {
    let url = match listing {
        "search" => format!("{BASE}{MODIFIER}/search/"),
        "latest" => format!("{BASE}{MODIFIER}/latest/{n}/"),
        _ => format!("{BASE}{MODIFIER}/directory/{n}/"),
    };
    let doc = if listing == "search" {
        let mut req = HostHttpRequest::post(&url, format!("search={}", encode(q)));
        req.headers.insert(
            "content-type".into(),
            "application/x-www-form-urlencoded".into(),
        );
        Node::parse(&response(http::request(&req)?)?)?
    } else {
        document(&url)?
    };
    let selector = if SLUG == "juinjutsuteamreader" && listing != "latest" {
        "div.series_element"
    } else {
        "div.group"
    };
    let mut rows = vec![];
    for row in doc.select(selector)? {
        let a = first(&row, "a[title]")?;
        let image = row
            .select_first("img")?
            .and_then(|n| n.attr("src"))
            .map(|v| v.replace("/thumb_", "/"));
        let date = if SLUG == "noranofansub" {
            label(&row, "div.element div.meta_r")?
                .and_then(|s| utilities::date(s.split_once(", ")?.1).ok())
                .unwrap_or(0)
        } else {
            0
        };
        rows.push((
            BookItem {
                title: a.text(),
                author: None,
                key: link(&url, &a.attr("href").ok_or(INVALID)?)?,
                cover_url: cover(&url, image),
            },
            date,
        ));
    }
    Ok((
        rows,
        listing != "search" && doc.select_first("div.next")?.is_some(),
    ))
}

pub fn browse(listing: &str, q: &str, n: u32, _: &[FilterValue]) -> Reply<BookPage> {
    if n > 1 && (listing == "search" || listing == "latest" && SLUG == "noranofansub") {
        return Ok(BookPage {
            books: vec![],
            has_next_page: false,
        });
    }
    let (rows, has_next_page) = if SLUG == "noranofansub" && listing == "latest" {
        let mut entries = vec![];
        for i in 1..=8 {
            let (batch, more) = directory("popular", "", i)?;
            entries.extend(batch);
            if !more {
                break;
            }
            if i == 8 {
                return Err(LIMIT.into());
            }
        }
        entries.sort_by_key(|(_, date)| std::cmp::Reverse(*date));
        (entries, false)
    } else {
        directory(listing, q, n)?
    };
    Ok(BookPage {
        books: rows.into_iter().map(|(book, _)| book).collect(),
        has_next_page,
    })
}

fn fact(info: &Node, keys: &[&str]) -> Reply<Option<String>> {
    for b in info.select("b")? {
        if !keys.iter().any(|s| b.text().to_lowercase().contains(s)) {
            continue;
        }
        let html = info.outer_html();
        if let Some((_, s)) = html.split_once(&b.outer_html()) {
            let value = s
                .split('<')
                .next()
                .unwrap_or_default()
                .trim()
                .trim_start_matches(':')
                .trim();
            if !value.is_empty() {
                return Ok(Some(utilities::entities(value)?));
            }
        }
    }
    Ok(None)
}

pub fn details(key: &str) -> Reply<BookDetails> {
    let doc = document(key)?;
    let custom = SLUG == "juinjutsuteamreader";
    let info = doc.select_first(if custom { "div.info_comic" } else { "div.info" })?;
    let image = doc
        .select_first(if custom {
            "div.thumbnail_comic img"
        } else {
            "div.thumbnail img, table.thumb img"
        })?
        .and_then(|n| n.attr("src"))
        .map(|s| s.replace("/thumb_", "/"));
    let title =
        label(&doc, if custom { "div.title_high" } else { "h1.title" })?.unwrap_or_else(|| {
            key.trim_end_matches('/')
                .rsplit('/')
                .next()
                .unwrap_or("")
                .replace('_', " ")
        });
    let (author, description) = match info {
        Some(info) if custom => (label(&info, "div.autore")?, label(&info, "div.trama")?),
        Some(info) => {
            let writer = fact(&info, &["author", "autore"])?;
            let artist = fact(&info, &["artist"])?;
            let credit = match (writer, artist) {
                (Some(a), Some(b)) if a != b => Some(format!("{a}, {b}")),
                (a, b) => a.or(b),
            };
            (credit, fact(&info, &["synopsis", "description", "trama"])?)
        }
        None => (None, None),
    };
    let mut cover_url = cover(key, image);
    if cover_url.is_none() && !custom {
        let rows = doc.select("div.group div.element, div.list div.element")?;
        if let Some(last) = rows.last()
            && let Some(href) = last.select_first("a[title]")?.and_then(|a| a.attr("href"))
            && let Ok(chapter_url) = link(key, &href)
        {
            // A missing cover cannot authorize a different host or age confirmation.
            match pages(&chapter_url) {
                Ok(images) => cover_url = images.into_iter().next().filter(|s| local(s).is_ok()),
                Err(code) if code == INVALID || code == "source.removed" => (),
                Err(code) => return Err(code),
            }
        }
    }
    Ok(BookDetails {
        key: key.into(),
        title,
        cover_url,
        genres: vec![],
        status: None,
        author,
        description,
    })
}

pub fn chapters(key: &str) -> Reply<Vec<ChapterRow>> {
    let custom = SLUG == "juinjutsuteamreader";
    let selector = if custom {
        "div.group_comic div.element"
    } else {
        "div.group div.element, div.list div.element"
    };
    let mut out = vec![];
    let (doc, reference) = dated_document(key)?;
    let names = series_names(
        label(&doc, if custom { "div.title_high" } else { "h1.title" })?,
        None,
    );
    for row in doc.select(selector)?.into_iter().rev() {
        let a = first(&row, "a[title]")?;
        if custom && a.text().trim().bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let mut c = chapter(link(key, &a.attr("href").ok_or(INVALID)?)?, a.text())?;
        c.series = names.clone();
        c.date_upload = label(&row, "div.meta_r")?.and_then(|s| {
            upload_date(&s, reference.as_deref(), false)
                .or_else(|| upload_date(s.split_once(", ")?.1, reference.as_deref(), false))
        });
        if custom {
            let fields: Vec<_> = path(&c.key)?.trim_end_matches('/').split('/').collect();
            c.volume = fields
                .get(3)
                .and_then(|s| s.parse().ok())
                .filter(|n| *n > 0);
            if let Some(number) = fields.get(4) {
                c.number = format!("{number}.{}", fields.get(5).unwrap_or(&"0"))
                    .parse()
                    .ok();
            }
        }
        out.push(c);
    }
    Ok(out)
}

pub fn pages(key: &str) -> Reply<Vec<String>> {
    let body = get(key)?;
    let (_, json) = body.split_once("var pages = ").ok_or(INVALID)?;
    let list = serde_json::Deserializer::from_str(json)
        .into_iter::<Vec<serde_json::Value>>()
        .next()
        .ok_or(INVALID)?
        .map_err(|_| INVALID)?;
    if list.len() > 512 {
        return Err(LIMIT.into());
    }
    list.iter()
        .map(|v| absolute(key, v["url"].as_str().ok_or(INVALID)?))
        .collect()
}

fn from_link(url: &str) -> Reply<BookDetails> {
    let route = path(url)?
        .strip_prefix(MODIFIER.trim_start_matches('/'))
        .ok_or(DENIED)?
        .trim_start_matches('/');
    let mut pieces = route.split('/');
    if !matches!(pieces.next(), Some("series" | "read")) {
        return Err(DENIED.into());
    }
    let slug = pieces.next().ok_or(DENIED)?;
    details(&format!("{BASE}{MODIFIER}/series/{slug}/"))
}
