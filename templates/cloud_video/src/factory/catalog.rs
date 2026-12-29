// SPDX-License-Identifier: GPL-3.0-or-later
use super::Cloudstream;
use omnira_source_sdk::{
    capabilities::Failure,
    discovery::{Choice, Item, Page, Query, Schema},
    host::pagination,
    protocol::{BookItem, BookPage, FilterDef, FilterValue, Listing, SourceManifest},
};
use std::collections::BTreeSet;

const MAX_PAGE: u32 = 1000;

pub(super) fn relative_key(key: &str) -> Result<(), Failure> {
    if key.is_empty()
        || key.len() > 256
        || key.contains(['?', '#', '\\'])
        || key.contains("://")
        || key.starts_with("links.v1.")
        || key.starts_with("extract/")
        || key.chars().any(|c| c.is_control() || c.is_whitespace())
        || key
            .trim_end_matches('/')
            .split('/')
            .any(|s| matches!(s, "" | "." | "..") || s.to_ascii_lowercase().contains("%2e"))
    {
        return Err(Failure::Permission);
    }
    Ok(())
}

pub(super) fn book_key<'a>(manifest: &SourceManifest, url: &'a str) -> Result<&'a str, Failure> {
    let relative = manifest
        .base_urls
        .iter()
        .filter(|base| base.starts_with("https://"))
        .find_map(|base| {
            url.strip_prefix(base.trim_end_matches('/'))?
                .strip_prefix('/')
        })
        .ok_or(Failure::Permission)?;
    relative_key(relative)?;
    Ok(relative)
}

fn parameters<S: Cloudstream>(site: &S, page: u32, filters: &[FilterValue]) -> Result<(), Failure> {
    if !(1..=MAX_PAGE).contains(&page) || filters.len() > 128 {
        return Err(Failure::InvalidResponse);
    }
    let schema = site.filters();
    let mut seen = BTreeSet::new();
    for input in filters {
        if !seen.insert(&input.id)
            || input.value.len() > 512
            || input.value.contains(char::is_control)
        {
            return Err(Failure::InvalidResponse);
        }
        if !schema.iter().any(|def| match def {
            FilterDef::Select { id, options, .. } => {
                id == &input.id && options.contains(&input.value)
            }
            FilterDef::Toggle { id, .. } => {
                id == &input.id && matches!(input.value.as_str(), "true" | "false")
            }
            FilterDef::Text { id, .. } => id == &input.id,
        }) {
            return Err(Failure::Unsupported);
        }
    }
    Ok(())
}

fn checked(manifest: &SourceManifest, page: u32, result: BookPage) -> Result<BookPage, Failure> {
    if result.books.len() > 256 || (result.has_next_page && result.books.is_empty()) {
        return Err(Failure::InvalidResponse);
    }
    let mut keys = BTreeSet::new();
    for item in &result.books {
        book_key(manifest, &item.key)?;
        if !keys.insert(&item.key) || item.title.trim().is_empty() || item.title.len() > 512 {
            return Err(Failure::InvalidResponse);
        }
    }
    if page == MAX_PAGE && result.has_next_page {
        return Err(Failure::InvalidResponse);
    }
    Ok(result)
}

pub fn list<S: Cloudstream>(
    site: &S,
    section: &str,
    page: u32,
    filters: &[FilterValue],
) -> Result<BookPage, Failure> {
    if !site.listings().iter().any(|listing| listing.id == section) {
        return Err(Failure::Unsupported);
    }
    parameters(site, page, filters)?;
    checked(&site.manifest(), page, site.home(section, page, filters)?)
}

pub fn search<S: Cloudstream>(
    site: &S,
    query: &str,
    page: u32,
    filters: &[FilterValue],
) -> Result<BookPage, Failure> {
    if query.len() > 256
        || query.contains(char::is_control)
        || (query.trim().is_empty() && filters.is_empty())
    {
        return Err(Failure::InvalidResponse);
    }
    parameters(site, page, filters)?;
    checked(
        &site.manifest(),
        page,
        site.search(query.trim(), page, filters)?,
    )
}

/// Bridge a numbered ABI listing to the host's volatile pagination store.
/// Scope must identify the exact request, including filters. Only store a
/// public continuation token. Never infer an offset on a cache miss.
pub fn paged(
    scope: &str,
    page: u32,
    fetch: impl FnOnce(Option<&str>) -> Result<(Vec<BookItem>, Option<String>), Failure>,
) -> Result<BookPage, Failure> {
    if !(1..=MAX_PAGE).contains(&page)
        || scope.is_empty()
        || scope.len() > 512
        || scope.contains(char::is_control)
    {
        return Err(Failure::InvalidResponse);
    }
    let cursor = pagination::resume(scope, page).map_err(|_| Failure::Stale)?;
    if page != 1 && cursor.is_none() {
        return Err(Failure::Stale);
    }
    let (books, next) = fetch(cursor.as_deref())?;
    if books.len() > 256 {
        return Err(Failure::InvalidResponse);
    }
    if let Some(value) = next.as_deref() {
        if page == MAX_PAGE
            || books.is_empty()
            || cursor.as_deref() == Some(value)
            || value.trim().is_empty()
            || value.len() > 1024
            || value.contains("://")
            || value.contains(char::is_control)
        {
            return Err(Failure::InvalidResponse);
        }
        pagination::remember(scope, page + 1, value).map_err(|_| Failure::Stale)?;
    }
    Ok(BookPage {
        books,
        has_next_page: next.is_some(),
    })
}

pub fn discovery_schema(listings: &[Listing]) -> Schema {
    let mut sections = Vec::new();
    for row in listings.iter().filter(|row| row.id != "search").take(31) {
        let kind = match row.id.as_str() {
            "popular" | "latest" | "trending" | "ranking" | "recommendations" | "calendar" => {
                row.id.as_str()
            }
            _ => "home",
        };
        sections.push(Choice::new(&row.id, kind, &row.label));
    }
    sections.push(Choice::new("search", "search", "Search"));
    Schema {
        sections,
        ..Schema::default()
    }
}

/// Project one item without resolving an episode or fetching details.
pub fn discovery_item<S: Cloudstream>(site: &S, book: BookItem) -> Result<Item, Failure> {
    let key = book_key(&site.manifest(), &book.key)?;
    let work = site.work(key)?;
    if work.key != key || !work.parts.is_empty() {
        return Err(Failure::InvalidResponse);
    }
    Ok(Item {
        key: work.key,
        kind: work.kind,
        title: book.title,
        author: book.author,
        cover_url: book.cover_url,
        book_url: book.key,
        ..Item::default()
    })
}

/// Default discovery uses numbered home and title-search callbacks. Override
/// for facets, provider cursors, external IDs, direct links and relations.
pub fn discover<S: Cloudstream>(site: &S, query: &Query) -> Result<Page, Failure> {
    if !query.include.is_empty()
        || !query.exclude.is_empty()
        || query.book_url.is_some()
        || query.target.is_some()
        || query.variant.is_some()
        || query.preferred_edition.is_some()
        || query.sort.is_some()
        || !site
            .discovery_schema()
            .sections
            .iter()
            .any(|s| s.key == query.section)
    {
        return Err(Failure::Unsupported);
    }
    let prefix = format!("{}/", query.section);
    let n = match query.cursor.as_deref() {
        None => 1,
        Some(cursor) => cursor
            .strip_prefix(&prefix)
            .and_then(|v| v.parse::<u32>().ok())
            .filter(|n| (2..=MAX_PAGE).contains(n))
            .ok_or(Failure::Stale)?,
    };
    let result = if query.section == "search" {
        search(
            site,
            query.query.as_deref().ok_or(Failure::Unsupported)?,
            n,
            &[],
        )?
    } else {
        if query.query.is_some() {
            return Err(Failure::Unsupported);
        }
        list(site, &query.section, n, &[])?
    };
    if result.books.len() > 128 {
        return Err(Failure::InvalidResponse);
    }
    let manifest = site.manifest();
    let mut items = Vec::with_capacity(result.books.len());
    let mut keys = BTreeSet::new();
    for book in result.books {
        let item = site.discovery_item(book)?;
        relative_key(&item.key)?;
        book_key(&manifest, &item.book_url)?;
        if !keys.insert(item.key.clone())
            || item.title.trim().is_empty()
            || item.title.len() > 512
            || !matches!(item.kind.as_str(), "movie" | "series" | "anime")
        {
            return Err(Failure::InvalidResponse);
        }
        items.push(item);
    }
    Ok(Page {
        items,
        next_cursor: result.has_next_page.then(|| format!("{prefix}{}", n + 1)),
        ..Page::default()
    })
}
