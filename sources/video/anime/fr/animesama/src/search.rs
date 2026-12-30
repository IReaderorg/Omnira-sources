// SPDX-License-Identifier: Apache-2.0
//! Restrict search to the public catalogue on the installed origin. Ordinary
//! keywords stay local even when the provider uses a sitemap index.
use super::{AnimeSama, BookPage, Failure, Result, Web, anchor, cards, editions, query, web};
use std::collections::BTreeSet;

const PER_PAGE: usize = 48;
const MAX_READS: usize = 4;

fn direct(path: &str, n: u32) -> Result<BookPage> {
    let mut page = web::empty();
    if n != 1 {
        return Ok(page);
    }
    let Some(path) = web::path::<AnimeSama>(path) else {
        return Ok(page);
    };
    let Some((root, language)) = anchor(path) else {
        return Ok(page);
    };
    let html = web::fetch::<AnimeSama>(&format!("{}/{root}", AnimeSama::BASE))?;
    let offered = editions(root, &html)?;
    if offered.is_empty() || language.is_some() && !offered.iter().any(|s| s == path) {
        return Ok(page);
    }
    let details = AnimeSama::details(root, &html)?;
    if let Some(item) = web::item::<AnimeSama>(path, &details.title, details.cover_url.as_deref()) {
        page.books.push(item);
    }
    Ok(page)
}

fn child_map(url: &str) -> bool {
    let Some(path) = url
        .strip_prefix(AnimeSama::BASE)
        .and_then(|v| v.strip_prefix('/'))
    else {
        return false;
    };
    let name = path.strip_prefix("sitemaps/").unwrap_or(path);
    let Some(stem) = name.strip_suffix(".xml") else {
        return false;
    };
    !matches!(path, "sitemap.xml" | "sitemap_index.xml")
        && (path != name || stem.starts_with("sitemap") || stem.starts_with("catalogue"))
        && (1..=96).contains(&stem.len())
        && stem.as_bytes()[0].is_ascii_alphanumeric()
        && stem
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

fn locations(xml: &str) -> impl Iterator<Item = &str> {
    xml.split("<loc>")
        .skip(1)
        .take(20_000)
        .filter_map(|v| v.split_once("</loc>").map(|(loc, _)| loc.trim()))
        .map(|v| {
            v.strip_prefix("<![CDATA[")
                .and_then(|s| s.strip_suffix("]]>"))
                .unwrap_or(v)
                .trim()
        })
}

fn document(url: &str) -> Result<String> {
    match web::fetch::<AnimeSama>(url) {
        Err(Failure::Removed) => Ok(String::new()),
        result => result,
    }
}

pub(super) fn search(term: &str, n: u32) -> Result<BookPage> {
    if term.contains("://") || term.starts_with('/') || term.starts_with("catalogue/") {
        return direct(term, n);
    }
    let needle = query(term);
    if needle.is_empty() {
        return Ok(web::empty());
    }
    let mut page = web::empty();
    let mut seen = BTreeSet::new();
    let terms = term
        .split_whitespace()
        .map(query)
        .filter(|v| !v.is_empty())
        .collect::<Vec<_>>();
    let matches = |candidate: &str| {
        let value = query(candidate);
        value.contains(&needle) || terms.iter().all(|term| value.contains(term))
    };
    let mut skip = (n as usize - 1) * PER_PAGE;
    let mut reads = 0;
    for name in ["sitemap.xml", "sitemap_index.xml"] {
        let xml = document(&format!("{}/{name}", AnimeSama::BASE))?;
        reads += 1;
        let mut children = Vec::new();
        if xml.contains("<sitemapindex") {
            for url in locations(&xml).filter(|url| child_map(url)) {
                if !children.contains(&url) {
                    children.push(url);
                    if children.len() == MAX_READS - reads {
                        break;
                    }
                }
            }
        }
        let mut collect = |body: &str| {
            for url in locations(body) {
                let Some((root, _)) = web::path::<AnimeSama>(url).and_then(anchor) else {
                    continue;
                };
                let slug = &root["catalogue/".len()..];
                if !matches(slug) || !seen.insert(root.to_owned()) {
                    continue;
                }
                if skip > 0 {
                    skip -= 1;
                    continue;
                }
                if page.books.len() == PER_PAGE {
                    page.has_next_page = true;
                    return true;
                }
                if let Some(item) =
                    web::item::<AnimeSama>(root, &slug.replace(['-', '_'], " "), None)
                {
                    page.books.push(item);
                }
            }
            false
        };
        if collect(&xml) {
            return Ok(page);
        }
        if !children.is_empty() {
            for url in children {
                if collect(&document(url)?) {
                    break;
                }
            }
            return Ok(page);
        }
        if !seen.is_empty() {
            return Ok(page);
        }
    }
    let mut catalog = cards(n, false)?;
    catalog
        .books
        .retain(|b| matches(&b.title) || b.key.rsplit('/').next().is_some_and(matches));
    Ok(catalog)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sitemap_is_a_single_same_site_document_not_an_arbitrary_route() {
        for path in [
            "/sitemaps/part-01.xml",
            "/sitemap_2.xml",
            "/catalogue-3.xml",
        ] {
            assert!(child_map(&format!("{}{path}", AnimeSama::BASE)));
        }
        for path in [
            "/sitemap.xml",
            "/sitemap_index.xml",
            "/sitemap/private.xml",
            "/login.xml",
            "/sitemaps/../a.xml",
            "/sitemaps/%2e.xml",
            "/sitemap_2.xml?key=example",
            ".example.org/sitemap_2.xml",
        ] {
            assert!(!child_map(&format!("{}{path}", AnimeSama::BASE)));
        }
    }
}
