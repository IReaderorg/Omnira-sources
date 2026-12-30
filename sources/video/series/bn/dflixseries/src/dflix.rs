// SPDX-License-Identifier: GPL-3.0-or-later
//! Two independent Dflix registrations share only the site's public HTML
//! protocol. Private FTP, insecure links and arbitrary redirects are refused.
use crate::{ORIGINS, SECTIONS, SERIES, catalog, direct};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    host::utilities::html_rows,
    protocol::*,
    simple::encode_query_component,
};
use serde_json::Value;
use std::collections::BTreeSet;

const ORIGIN: &str = ORIGINS[0];

pub fn kind(_: &str) -> &'static str {
    if SERIES { "series" } else { "movie" }
}

pub fn identify(s: &str) -> Result<&str, Failure> {
    let body = s.strip_suffix('/').unwrap_or(s);
    if body.len() > 142
        || !body.split('/').all(|v| direct::slug(v, 120))
        || body.starts_with(if SERIES { "m/" } else { "s/" })
    {
        return Err(Failure::InvalidResponse);
    }
    Ok(s)
}

fn encode(s: &str) -> Result<String, Failure> {
    Ok(identify(s)?.replace('/', "."))
}

fn restore(encoded: &str) -> Result<String, Failure> {
    let s = encoded.replace('.', "/");
    identify(&s)?;
    Ok(s)
}

fn local(raw: &str) -> Option<String> {
    let url = direct::home_href(raw)?;
    identify(url.strip_prefix(ORIGIN)?.strip_prefix('/')?).ok()?;
    Some(url)
}

// Dflix uses these three directory prefixes with a duplicated separator.
fn poster(raw: &str) -> Option<String> {
    let path = raw
        .replace("media//", "media/")
        .replace("300//", "300/")
        .replace("1080//", "1080/");
    crate::regional::artwork(&path)
}

fn movie_search(q: &str) -> Result<String, Failure> {
    if matches!(q, "." | "..") || q.contains(['/', '\\']) {
        return Err(Failure::InvalidResponse);
    }
    Ok(format!("{ORIGIN}/m/find/{}", encode_query_component(q)))
}

type Rows = Vec<Vec<Option<String>>>;
fn rows(doc: &str, selector: &str, fields: &[(&str, &str)], limit: u32) -> Result<Rows, Failure> {
    html_rows(doc, selector, fields, limit).map_err(|_| Failure::InvalidResponse)
}

pub fn list(section: &str, search: Option<&str>, page: u32) -> Result<BookPage, Failure> {
    let scope = if SERIES { "s" } else { "m" };
    let doc = if let Some(term) = search {
        if page != 1 {
            return Err(Failure::Unsupported);
        }
        if SERIES {
            let mut req = HostHttpRequest::post(
                format!("{ORIGIN}/search"),
                format!("term={}&types=s", encode_query_component(term)),
            );
            req.headers.insert(
                "Content-Type".into(),
                "application/x-www-form-urlencoded".into(),
            );
            catalog::request(req)?
        } else {
            catalog::get(&movie_search(term)?)?
        }
    } else {
        let (_, category) = SECTIONS
            .iter()
            .find(|(key, _)| *key == section)
            .ok_or(Failure::Unsupported)?;
        let path = if section == "foreign" {
            "Foreign"
        } else {
            category
        };
        catalog::get(&format!("{ORIGIN}/{scope}/category/{path}/{page}"))?
    };
    let cards = match (SERIES, search.is_some()) {
        (true, true) => rows(
            &doc,
            "div.moviesearchiteam > a[href]",
            &[("", "href"), (".searchtitle", ""), ("img", "src")],
            128,
        )?,
        (true, false) => rows(
            &doc,
            "div.col-xl-4",
            &[
                ("a[href]", "href"),
                ("div.fcard > div:nth-child(2) > div:first-child", ""),
                ("img", "src"),
            ],
            128,
        )?,
        (false, _) => rows(
            &doc,
            "div.card",
            &[
                ("a[href]", "href"),
                ("h3", ""),
                ("img", "src"),
                ("div.poster.disable", "class"),
                ("div.feedback > span:first-child", ""),
            ],
            128,
        )?,
    };
    let mut seen = BTreeSet::new();
    let mut books = Vec::new();
    for card in &cards {
        let [Some(href), Some(name), image, extra @ ..] = card.as_slice() else {
            continue;
        };
        if extra.first().is_some_and(Option::is_some) {
            continue;
        }
        let Some(key) = local(href) else {
            continue;
        };
        let Some(title) = catalog::text(name) else {
            continue;
        };
        if !seen.insert(key.clone()) {
            continue;
        }
        let title = match extra
            .get(1)
            .and_then(Option::as_deref)
            .and_then(catalog::text)
        {
            Some(year) if year.len() <= 12 => format!("{title} {year}"),
            _ => title.to_owned(),
        };
        books.push(BookItem {
            key,
            title,
            author: None,
            cover_url: image.as_deref().and_then(poster),
        });
    }
    if !cards.is_empty() && books.is_empty() {
        return Err(Failure::InvalidResponse);
    }
    let more = search.is_none() && !books.is_empty() && page < 500;
    Ok(BookPage {
        books,
        has_next_page: more,
    })
}

fn info(doc: &str, key: &str) -> Result<BookDetails, Failure> {
    let found = rows(
        doc,
        "body",
        &[
            (
                ".movie-detail-content-test > h3, .movie-detail-content > h3",
                "",
            ),
            (".movie-detail-banner > img", "src"),
            (".storyline", ""),
        ],
        1,
    )?;
    let [Some(title), cover, plot] = found.first().ok_or(Failure::InvalidResponse)?.as_slice()
    else {
        return Err(Failure::InvalidResponse);
    };
    let genres = rows(doc, ".ganre-wrapper > a", &[("", "")], 48)?
        .into_iter()
        .filter_map(|r| {
            Some(
                catalog::text(r.first()?.as_deref()?)?
                    .trim_end_matches(',')
                    .to_owned(),
            )
        })
        .take(24)
        .collect();
    Ok(BookDetails {
        key: key.into(),
        title: catalog::text(title).ok_or(Failure::InvalidResponse)?.into(),
        author: None,
        description: plot.as_deref().map(|s| s.chars().take(4096).collect()),
        cover_url: cover.as_deref().and_then(poster),
        status: None,
        genres,
    })
}

pub fn details(key: &str, _: &str) -> Result<BookDetails, Failure> {
    info(&catalog::get(key)?, key)
}

// The host never persists the media URL. A deterministic, non-secret row
// tag detects re-ordering; the chosen row is always read from its parent.
fn tag(s: &str) -> String {
    let value = s.bytes().fold(0xcbf29ce484222325_u64, |n, b| {
        (n ^ u64::from(b)).wrapping_mul(0x100000001b3)
    });
    format!("{value:016x}")
}

fn asset(raw: &str) -> Option<(String, Value)> {
    let stream = direct::stream(raw)?;
    let path = stream["url"].as_str()?.split('?').next()?;
    if !direct::public(&stream) {
        return None;
    }
    Some((tag(path), stream))
}

// Denial wins even if a catalog repeats a stale, apparently clear link.
// Keep denied entries in the ordinal calculation so later seasons do not
// acquire a different identity when a publisher disables one control.
fn revoked(doc: &str) -> Result<BTreeSet<String>, Failure> {
    const BLOCKED: &str = concat!(
        ":is([disabled],[aria-disabled=true],[data-locked],[data-license],",
        "[data-drm],[data-protected],[data-paid],[data-premium],[data-encrypted],",
        "[data-requires-login],[data-headers],[data-cookie],.locked,.premium)"
    );
    let denied = rows(
        doc,
        &format!("a[href]{BLOCKED}, {BLOCKED} a[href]"),
        &[("", "href")],
        513,
    )?;
    if denied.len() > 512 {
        return Err(Failure::InvalidResponse);
    }
    Ok(denied
        .into_iter()
        .filter_map(|mut row| row.pop().flatten())
        .map(|url| direct::home_href(&url).unwrap_or(url))
        .collect())
}

fn film(doc: &str) -> Result<(String, Value), Failure> {
    let links = rows(
        doc,
        "div.col-md-12:nth-child(3) > div:first-child > a:first-child",
        &[("", "href"), ("", "disabled"), ("", "aria-disabled")],
        2,
    )?;
    let [row] = links.as_slice() else {
        return Err(Failure::Unavailable);
    };
    let [Some(href), None, disabled] = row.as_slice() else {
        return Err(Failure::Unavailable);
    };
    if disabled.as_deref() == Some("true") {
        return Err(Failure::Permission);
    }
    if revoked(doc)?.contains(&direct::home_href(href).unwrap_or_else(|| href.to_owned())) {
        return Err(Failure::Unavailable);
    }
    asset(href).ok_or(Failure::Unavailable)
}

fn seasons(doc: &str) -> Result<Vec<String>, Failure> {
    let list = rows(
        doc,
        "table.table:first-child > tbody:first-child > tr a[href]",
        &[("", "href")],
        128,
    )?;
    let mut unique = BTreeSet::new();
    let mut selected = Vec::new();
    for item in list.into_iter().rev() {
        let url = item
            .first()
            .and_then(Option::as_deref)
            .and_then(local)
            .ok_or(Failure::Permission)?;
        if unique.insert(url.clone()) {
            selected.push(url);
        }
    }
    if selected.is_empty() {
        return Err(Failure::Unavailable);
    }
    Ok(selected)
}

struct Episode {
    tag: String,
    label: String,
    number: u32,
    stream: Value,
}

fn episodes(season: &str) -> Result<Vec<Episode>, Failure> {
    let doc = catalog::get(season)?;
    let revoked = revoked(&doc)?;
    let found = rows(
        &doc,
        "div.container:nth-child(6) > div, div[style*='background-image'], .card",
        &[
            ("div.mt-2 > h5 > a, a.btn, h5 > a", "href"),
            ("h5, h4", ""),
            ("a[disabled],a[aria-disabled='true']", "href"),
        ],
        512,
    )?;
    let mut seen = BTreeSet::new();
    let mut number = 0;
    let mut result = Vec::new();
    for row in &found {
        let [Some(uri), name, denied] = row.as_slice() else {
            continue;
        };
        if uri.trim().is_empty() || !seen.insert(uri) {
            continue;
        }
        number += 1;
        if denied.is_some()
            || revoked.contains(&direct::home_href(uri).unwrap_or_else(|| uri.to_owned()))
        {
            continue;
        }
        let Some((id, stream)) = asset(uri) else {
            continue;
        };
        if result.iter().any(|e: &Episode| e.tag == id) {
            return Err(Failure::Stale);
        }
        let label = name
            .as_deref()
            .and_then(catalog::text)
            .map(str::to_owned)
            .unwrap_or_else(|| format!("Episode {number}"));
        result.push(Episode {
            tag: id,
            stream,
            number,
            label,
        });
    }
    Ok(result)
}

pub fn index(req: &Request, id: &str) -> Result<Page, Failure> {
    let parent = encode(id)?;
    let url = format!("{ORIGIN}/{id}");
    let doc = catalog::get(&url)?;
    let item = info(&doc, &url)?;
    if !SERIES {
        if req.cursor.is_some() {
            return Err(Failure::Stale);
        }
        let (tag, _) = film(&doc)?;
        return direct::page(
            id,
            vec![direct::Item {
                key: "film".into(),
                label: item.title,
                season: 1,
                number: 1,
                handle: format!("{tag}.{parent}"),
            }],
            None,
            ORIGIN,
        );
    }
    let links = seasons(&doc)?;
    let revoked = revoked(&doc)?;
    // One series request and at most three season reads per invocation.
    // Omnira consumes at most four index pages. A changed listing is stale.
    if links.len() > 12 {
        return Err(Failure::Unsupported);
    }
    let step = links.len().div_ceil(4);
    let revision = tag(&links.join("\n"));
    let start = match req.cursor.as_deref() {
        None => 0,
        Some(cursor) => {
            let (n, version) = cursor.split_once('-').ok_or(Failure::Stale)?;
            if version != revision {
                return Err(Failure::Stale);
            }
            n.parse::<usize>()
                .ok()
                .filter(|&i| i > 0 && i < links.len() && i % step == 0)
                .ok_or(Failure::Stale)?
        }
    };
    let end = (start + step).min(links.len());
    let mut items = Vec::new();
    for (i, url) in links[start..end].iter().enumerate() {
        if revoked.contains(url) {
            continue;
        }
        let group = tag(url);
        let season = (start + i + 1) as u32;
        items.extend(episodes(url)?.into_iter().map(|r| direct::Item {
            key: format!("season-{group}-{}", r.tag),
            label: r.label,
            season,
            number: r.number,
            handle: format!("{}.{group}.{parent}", r.tag),
        }));
    }
    let next = (end < links.len()).then(|| format!("{end}-{revision}"));
    if items.is_empty() && next.is_none() && !revoked.is_empty() {
        return Err(Failure::Permission);
    }
    direct::page(id, items, next, ORIGIN)
}

pub fn resolve(req: &Request, handle: &str) -> Result<Page, Failure> {
    direct::selected(req, handle, kind(""), |s, links| {
        let (file, rest) = s.split_once('.').ok_or(Failure::InvalidResponse)?;
        let (group, parent) = if SERIES {
            rest.split_once('.').ok_or(Failure::InvalidResponse)?
        } else {
            ("", rest)
        };
        if file.len() != 16 || (SERIES && group.len() != 16) {
            return Err(Failure::InvalidResponse);
        }
        let id = restore(parent)?;
        let doc = catalog::get(&format!("{ORIGIN}/{id}"))?;
        let stream = if SERIES {
            let list = seasons(&doc)?;
            let mut matching = list.iter().filter(|u| tag(u) == group);
            let season = matching.next().ok_or(Failure::Stale)?;
            if matching.next().is_some() {
                return Err(Failure::Stale);
            }
            if revoked(&doc)?.contains(season) {
                return Err(Failure::Permission);
            }
            episodes(season)?
                .into_iter()
                .find(|r| r.tag == file)
                .ok_or(Failure::Stale)?
                .stream
        } else {
            let (actual, stream) = film(&doc)?;
            if actual != file {
                return Err(Failure::Stale);
            }
            stream
        };
        direct::emit(&[stream], &[], links)
    })
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
