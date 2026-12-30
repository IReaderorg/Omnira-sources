// SPDX-License-Identifier: GPL-3.0-or-later
//! Keep the ABI 1 catalog and playback behavior shared with BingeCloud.
//! These guests have their own release number and expose posters in discovery.
use crate::{ORIGINS, SECTIONS, catalog};
use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{Capability, Failure},
    content::{Page, Request},
    discovery, preferences,
    protocol::*,
};

#[derive(Default)]
pub struct Video<const VERSION: u32>;

impl<const VERSION: u32> Source for Video<VERSION> {
    fn manifest(&self) -> SourceManifest {
        SourceManifest {
            version: VERSION,
            ..catalog::Video.manifest()
        }
    }

    fn listings(&self) -> Vec<Listing> {
        catalog::Video.listings()
    }

    fn get_book_list(
        &self,
        section: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> Result<BookPage, String> {
        catalog::Video.get_book_list(section, page, filters)
    }

    fn search(&self, query: &str, page: u32, filters: &[FilterValue]) -> Result<BookPage, String> {
        catalog::Video.search(query, page, filters)
    }

    fn get_book_details(&self, key: &str) -> Result<BookDetails, String> {
        catalog::Video.get_book_details(key)
    }

    fn get_chapters(&self, key: &str, page: Option<u32>) -> Result<ChapterPage, String> {
        catalog::Video.get_chapters(key, page)
    }

    fn get_chapter_content(&self, key: &str) -> Result<Vec<ChapterPageContent>, String> {
        catalog::Video.get_chapter_content(key)
    }
}

impl<const VERSION: u32> ExtendedSource for Video<VERSION> {
    fn capabilities(&self) -> Vec<Capability> {
        catalog::Video.capabilities()
    }

    fn preferences(&self) -> Result<preferences::Schema, Failure> {
        catalog::Video.preferences()
    }

    fn content(&self, request: &Request) -> Result<Page, Failure> {
        catalog::Video.content(request)
    }

    fn resolve(&self, request: &Request) -> Result<Page, Failure> {
        catalog::Video.resolve(request)
    }

    fn discovery(&self, request: &discovery::Request) -> Result<discovery::Response, Failure> {
        use discovery::{Item, Page, Response};
        let discovery::Request::Query(q) = request else {
            return catalog::Video.discovery(request);
        };
        if q.book_url.is_some()
            || q.target.is_some()
            || q.sort.is_some()
            || q.variant.is_some()
            || q.preferred_edition.is_some()
            || !q.include.is_empty()
            || !q.exclude.is_empty()
            || !SECTIONS.iter().any(|(id, _)| *id == q.section)
        {
            return Err(Failure::Unsupported);
        }
        let prefix = format!("{}-", q.section);
        let page = match q.cursor.as_deref() {
            None => 1,
            Some(cursor) => cursor
                .strip_prefix(&prefix)
                .and_then(|n| n.parse::<u32>().ok())
                .filter(|n| (2..=500).contains(n))
                .ok_or(Failure::Stale)?,
        };
        let query = q.query.as_deref();
        if query.is_some_and(|s| catalog::text(s).is_none() || s.len() > 256) {
            return Err(Failure::InvalidResponse);
        }
        let found = crate::list(&q.section, query.map(str::trim), page)?;
        let mut items = Vec::with_capacity(found.books.len());
        for book in found.books {
            let key = book
                .key
                .strip_prefix(ORIGINS[0])
                .and_then(|s| s.strip_prefix('/'))
                .ok_or(Failure::Permission)?;
            crate::identify(key)?;
            items.push(Item {
                key: key.into(),
                kind: crate::kind(key).into(),
                book_url: book.key,
                title: book.title,
                cover_url: book.cover_url,
                ..Item::default()
            });
        }
        Ok(Response::Page(Page {
            items,
            next_cursor: (found.has_next_page && page < 500)
                .then(|| format!("{prefix}{}", page + 1)),
            ..Page::default()
        }))
    }
}

/// Images may be root-relative, bare paths or refer to an approved origin.
/// Never apply image repairs to navigation or player links.
pub fn artwork(raw: &str) -> Option<String> {
    let raw = raw.trim();
    let absolute = raw
        .strip_prefix("https://")
        .or_else(|| raw.strip_prefix("http://"))
        .or_else(|| raw.strip_prefix("//"));
    let (origin, path) = if let Some(url) = absolute {
        let (host, path) = url.split_once('/')?;
        let origin = ORIGINS
            .iter()
            .find(|o| o.strip_prefix("https://") == Some(host))?;
        (*origin, path)
    } else {
        (ORIGINS[0], raw.strip_prefix('/').unwrap_or(raw))
    };
    if path.is_empty()
        || path.len() > 2048
        || path.contains(['#', '?', '\\', ':', '%'])
        || path.contains(char::is_control)
        || path.contains(char::is_whitespace)
        || path.split('/').any(|s| matches!(s, "" | "." | ".."))
    {
        return None;
    }
    Some(format!("{origin}/{path}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn artwork_never_changes_authority_or_accepts_private_arguments() {
        for bad in [
            "//other.example/art.jpg",
            "//user@other.example/a",
            "https://other.example/a",
            "data:image/png",
            "../image",
            "x/%2e%2e/y",
            "/x?key=value",
            "/x#y",
            "/a\\b",
            "///a",
        ] {
            assert_eq!(artwork(bad), None);
        }
        assert_eq!(
            artwork("posters/test.jpg"),
            Some(format!("{}/posters/test.jpg", ORIGINS[0]))
        );
    }
}
