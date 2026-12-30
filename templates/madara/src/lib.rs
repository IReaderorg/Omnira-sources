// Adapted from IReader-extensions. This Source Code Form is subject to
// the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL was
// not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Optional, composable WordPress novel operations. Use Factory<Madara<P>>
//! for a conventional site, delegate individual Site hooks to Madara<P> in
//! a custom Site, or call the parsing functions independently from Source.
mod catalog;
mod chapters;
mod prose;

pub use catalog::{catalog, details};
pub use chapters::{chapter_rows, index_document};
pub use prose::content;

use omnira_source_sdk::{
    capabilities::{CHAPTER_HTML, Capability, DATES, Failure, HTML_ROWS},
    page,
    protocol::{
        BookDetails, BookPage, ChapterPage, ChapterPageContent, FilterDef, FilterValue,
        HostHttpRequest, HostHttpResponse, Listing, SourceManifest,
    },
};
use omnira_template_simple_html::factory::{Browse, Definition, Operation, Use};
pub use omnira_template_simple_html::factory::{Factory, Site};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Index {
    /// Public form by book ID, with complete inline lists as a fallback.
    WordPress,
    /// Dedicated per-book POST endpoint.
    PerBook,
    /// Dedicated endpoint with oldest-first rows and no sort options.
    Archive,
    /// Ordered, paginated List Category Posts archive.
    ListCategoryPosts,
}

pub trait Profile {
    const VERSION: u32 = 1;
    const ID: &'static str;
    const NAME: &'static str;
    const LANGUAGE: &'static str;
    const ORIGIN: &'static str;
    const ADULT: bool = false;
    const ARCHIVE: &'static str = "novel";
    const BOOK: &'static str = Self::ARCHIVE;
    const CHAPTER: &'static str = Self::BOOK;
    const HEADING: &'static str = "#chapter-heading, .reading-content .text-center";
    const POPULAR: bool = false;
    /// ReadMtl without a rating ID and WuxiaWorld.site both try the book
    /// itself when its chapter form returns an ordinary empty result.
    const BOOK_POST_FALLBACK: bool = false;
    const INDEX: Index = Index::WordPress;
}

#[derive(Default)]
pub struct Madara<P>(pub P);

// Ksoup's absUrl escapes native-script hrefs. Encode UTF-8 bytes once, leaving
// existing escapes and delimiters intact for the factory's origin/path checks.
fn page_link(def: &Definition<'_>, document: &str, href: &str) -> Result<String, String> {
    use std::fmt::Write as _;
    let href = href.trim();
    if href.is_ascii() {
        return def.link(document, href, Use::Page);
    }
    if href.len() > 4096 {
        return Err(Failure::InvalidResponse.into());
    }
    let mut encoded = String::with_capacity(href.len());
    for byte in href.bytes() {
        if byte.is_ascii() && byte != b' ' {
            encoded.push(byte as char);
        } else {
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    def.link(document, &encoded, Use::Page).map_err(|error| {
        if error == "factory.origin" {
            Failure::Permission.into()
        } else {
            error
        }
    })
}

fn book<P: Profile>(key: &str) -> bool {
    let Some(path) = key
        .strip_prefix(P::ORIGIN)
        .and_then(|path| path.strip_prefix('/'))
        .and_then(|path| path.strip_prefix(P::BOOK))
        .and_then(|path| path.strip_prefix('/'))
    else {
        return false;
    };
    let slug = path.strip_suffix('/').unwrap_or(path);
    !slug.is_empty() && !slug.contains(['/', '?', '#']) && !matches!(slug, "." | "..")
}

fn chapter<P: Profile>(key: &str) -> bool {
    let Some(path) = key
        .strip_prefix(P::ORIGIN)
        .and_then(|path| path.strip_prefix('/'))
    else {
        return false;
    };
    if path.is_empty() || path.contains(['?', '#']) {
        return false;
    }
    if P::INDEX == Index::ListCategoryPosts {
        return !path.starts_with(&format!("{}/", P::BOOK)) && !path.starts_with("wp-");
    }
    let mut fields = path.trim_end_matches('/').split('/');
    fields
        .next()
        .is_some_and(|part| part == P::BOOK || part == P::CHAPTER)
        && fields.next().is_some_and(|s| !s.is_empty())
        && fields.next().is_some_and(|s| !s.is_empty())
}

fn invalid() -> String {
    Failure::InvalidResponse.into()
}

const SORTS: [(&str, &str); 6] = [
    ("Latest", "latest"),
    ("A–Z", "alphabet"),
    ("Rating", "rating"),
    ("Trending", "trending"),
    ("Most views", "views"),
    ("New", "new-manga"),
];

fn sorts<P: Profile>() -> bool {
    matches!(P::INDEX, Index::WordPress | Index::PerBook)
}

impl<P: Profile> Site for Madara<P> {
    fn definition(&self) -> Definition<'_> {
        Definition::custom(SourceManifest {
            id: P::ID.into(),
            name: P::NAME.into(),
            lang: P::LANGUAGE.into(),
            version: P::VERSION,
            nsfw: P::ADULT,
            base_urls: vec![P::ORIGIN.into()],
            supports_latest: true,
            description: format!("Read novels from {}.", P::NAME),
        })
    }

    fn capabilities(&self) -> Vec<Capability> {
        vec![
            CHAPTER_HTML.optional(),
            HTML_ROWS.optional(),
            DATES.optional(),
        ]
    }

    fn listings(&self) -> Vec<Listing> {
        if P::POPULAR {
            vec![Listing::popular(), Listing::latest()]
        } else {
            vec![Listing::latest()]
        }
    }

    fn filters(&self) -> Vec<FilterDef> {
        if sorts::<P>() {
            vec![FilterDef::Select {
                id: "sort".into(),
                label: "Sort by".into(),
                options: SORTS.iter().map(|(label, _)| (*label).into()).collect(),
            }]
        } else {
            Vec::new()
        }
    }

    fn request(
        &self,
        _: &Definition<'_>,
        action: Operation<'_>,
    ) -> Result<HostHttpRequest, String> {
        let url = match action {
            Operation::Catalog(browse, page, filters) => {
                catalog::route::<P>(browse, page, filters)?
            }
            Operation::Details(key) if book::<P>(key) => key.to_owned(),
            Operation::Content(key) if chapter::<P>(key) => key.to_owned(),
            Operation::Chapters(key, page) if book::<P>(key) => {
                let page = page.unwrap_or(1).max(1);
                match P::INDEX {
                    Index::ListCategoryPosts if page <= 100 => format!("{key}?lcp_page0={page}"),
                    _ if page > 1 => return Err(invalid()),
                    Index::WordPress => key.to_owned(),
                    Index::PerBook | Index::Archive => {
                        return Ok(chapters::book_form(key));
                    }
                    _ => return Err(invalid()),
                }
            }
            _ => return Err(invalid()),
        };
        let mut request = HostHttpRequest::get(url);
        request.use_cookies = false;
        request.allow_redirects = false;
        Ok(request)
    }

    fn parse_catalog(
        &self,
        def: &Definition<'_>,
        browse: Browse<'_>,
        page: u32,
        filters: &[FilterValue],
        response: &HostHttpResponse,
    ) -> Result<BookPage, String> {
        catalog::<P>(def, browse, page, filters, response)
    }

    fn parse_details(
        &self,
        def: &Definition<'_>,
        key: &str,
        response: &HostHttpResponse,
    ) -> Result<BookDetails, String> {
        details::<P>(def, key, response)
    }

    fn chapters(&self, key: &str, page: Option<u32>) -> Result<ChapterPage, String> {
        chapters::fetch::<P>(self, key, page)
    }

    fn parse_chapters(
        &self,
        def: &Definition<'_>,
        key: &str,
        page: Option<u32>,
        response: &HostHttpResponse,
    ) -> Result<ChapterPage, String> {
        chapter_rows::<P>(def, key, page.unwrap_or(1).max(1), response)
    }

    fn page_actions(&self) -> Vec<page::Action> {
        if P::INDEX == Index::ListCategoryPosts {
            // A supplied page may be the middle of a multi-page index.
            vec![page::Action::BookDetails]
        } else {
            vec![page::Action::BookDetails, page::Action::Chapters]
        }
    }

    fn parse_content(
        &self,
        _: &Definition<'_>,
        key: &str,
        response: &HostHttpResponse,
    ) -> Result<Vec<ChapterPageContent>, String> {
        content::<P>(key, &response.body)
    }
}
