// SPDX-License-Identifier: Apache-2.0
// Keiyoushi src/en/vyvymanga at 79b9d048. Public v2 HTML only.
use super::reader_helpers::{Node, cover, document};
use super::*;
use omnira_source_sdk::simple::encode_query_component as encode;
include!("indexed_series.rs");

pub const RELATED: Option<Related> = None;
const PREFIX: &str = "manga/";
const STATUS: &[(&str, &str)] = &[("All", "2"), ("Ongoing", "0"), ("Completed", "1")];
const SORT: &[(&str, &str)] = &[
    ("Default", ""),
    ("Viewed", "viewed"),
    ("Scored", "scored"),
    ("Newest", "created_at"),
    ("Latest update", "updated_at"),
];
const ORDER: &[(&str, &str)] = &[("Descending", "desc"), ("Ascending", "asc")];

pub fn filters() -> Vec<FilterDef> {
    vec![
        options("status", "Status", STATUS),
        options("sort", "Sort by", SORT),
        options("order", "Direction", ORDER),
    ]
}

fn clean(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn thumbnail(base: &str, row: &Node, selector: &str) -> Reply<Option<String>> {
    let Some(img) = row.select_first(selector)? else {
        return Ok(None);
    };
    let raw = img
        .attr("data-src")
        .filter(|v| !v.trim().is_empty())
        .or_else(|| img.attr("src"));
    Ok(cover(base, raw))
}

pub fn browse(listing: &str, q: &str, n: u32, values: &[FilterValue]) -> Reply<BookPage> {
    let mut args = vec![];
    if listing == "search" {
        args.push(format!("q={}", encode(q)));
    }
    if listing == "latest" {
        args.push("sort=updated_at".into());
    }
    if n > 1 || listing == "search" {
        args.push(format!("page={n}"));
    }
    for (id, param, choices) in [
        ("status", "completed", STATUS),
        ("sort", "sort", SORT),
        ("order", "sort_type", ORDER),
    ] {
        let value = selection(values, id, choices)?;
        if !value.is_empty() && !(id == "sort" && listing == "latest") {
            args.push(format!("{param}={value}"));
        }
    }
    let mut url = format!("{SITE}/search");
    if !args.is_empty() {
        url.push('?');
        url.push_str(&args.join("&"));
    }
    let doc = document(&url)?;
    let mut books = vec![];
    for a in doc.select(".book-list .comic-card > a")? {
        let Some(target) = a.attr("href").and_then(|s| link(&url, &s).ok()) else {
            continue;
        };
        let Some(id) = target
            .strip_prefix(SITE)
            .and_then(|s| s.strip_prefix("/manga/"))
            .and_then(|s| s.split(['/', '?']).next())
            .and_then(|s| segment(s).ok())
        else {
            continue;
        };
        let Some(title) = a.select_first("h3")? else {
            continue;
        };
        books.push(BookItem {
            key: format!("{SITE}/manga/{id}"),
            title: clean(&title.text()),
            author: None,
            cover_url: thumbnail(&url, &a, "img.v2-cover")?,
        });
    }
    Ok(BookPage {
        books,
        has_next_page: doc.select_first("[rel=next]")?.is_some(),
    })
}

pub fn details(key: &str) -> Reply<BookDetails> {
    slug(key)?;
    let doc = document(key)?;
    let labels = |selector: &str| -> Reply<Vec<String>> {
        Ok(doc
            .select(selector)?
            .iter()
            .map(|n| clean(&n.text()))
            .filter(|s| !s.is_empty())
            .collect())
    };
    // Pair labels and values within the same definition list. The guest
    // selector engine supports CSS, not Jsoup's :contains extension.
    let mut authors = vec![];
    let mut genres = vec![];
    for dl in doc.select("dl")? {
        let terms = dl.select("dt")?;
        let values = dl.select("dt + dd")?;
        if terms.len() != values.len() {
            continue;
        }
        for (term, value) in terms.iter().zip(values) {
            let list = match clean(&term.text())
                .trim_end_matches(':')
                .to_ascii_lowercase()
                .as_str()
            {
                "author" | "authors" => &mut authors,
                "genre" | "genres" => &mut genres,
                _ => continue,
            };
            list.extend(
                value
                    .select("a")?
                    .iter()
                    .map(|n| clean(&n.text()))
                    .filter(|v| !v.is_empty()),
            );
        }
    }
    let author = authors.join(", ");
    Ok(BookDetails {
        key: key.into(),
        title: clean(&doc.select_first("h1")?.ok_or(INVALID)?.text()),
        cover_url: thumbnail(key, &doc, "img.manga-cover-main")?,
        author: (!author.is_empty()).then_some(author),
        genres,
        status: labels(".v2-hero-head span")?
            .into_iter()
            .find(|v| matches!(v.as_str(), "Ongoing" | "Completed")),
        description: doc
            .select_first(".summary > .content")?
            .map(|v| clean(&v.text())),
    })
}

pub fn chapters(key: &str) -> Reply<Vec<ChapterRow>> {
    slug(key)?;
    let mut rows = vec![];
    for a in document(key)?.select(".list-group > a")? {
        let Some(id) = a.attr("id") else {
            continue;
        };
        let Some(n) = id.strip_prefix("chapter-").and_then(|s| segment(s).ok()) else {
            continue;
        };
        let Some(number) = n.parse::<f32>().ok().filter(|n| n.is_finite() && *n >= 0.) else {
            continue;
        };
        let Some(href) = a.attr("href").and_then(|s| link(key, &s).ok()) else {
            continue;
        };
        if href == key || href == format!("{SITE}/") {
            continue;
        }
        let Some(name) = a.select_first(".v2-ch-name")? else {
            continue;
        };
        let mut title = clean(&name.text());
        if let Some(vol) = a.select_first(".v2-ch-vol")? {
            title = format!("{} {title}", clean(&vol.text()));
        }
        let mut row = chapter(format!("{key}/chapter/{n}"), title)?;
        row.number = Some(number);
        row.reader = Some(IndexedReader {
            id: href,
            pages: strip,
        });
        rows.push(row);
    }
    rows.reverse();
    Ok(rows)
}

fn strip(_: &str, url: &str) -> Reply<Vec<String>> {
    document(url)?
        .select("img.d-block")?
        .iter()
        .map(|img| {
            let raw = img
                .attr("data-src")
                .filter(|s| !s.trim().is_empty())
                .or_else(|| img.attr("src"))
                .ok_or(INVALID)?;
            absolute(url, &raw)
        })
        .collect()
}
