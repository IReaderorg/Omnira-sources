// SPDX-License-Identifier: GPL-3.0-or-later
//! The workspace BigBull Public alias pins v4. Forward its public operations
//! intact while releasing just these revised catalogues independently.
use bigbull_public::{Provider, Public};
use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{Capability, Failure},
    content, discovery, preferences,
    protocol::{
        BookDetails, BookPage, ChapterPage, ChapterPageContent, FilterDef, FilterValue, Listing,
        SourceManifest,
    },
};

pub struct Catalog<T: Provider, const VERSION: u32>(Public<T>);
impl<T: Provider, const VERSION: u32> Default for Catalog<T, VERSION> {
    fn default() -> Self {
        Self(Public::<T>::default())
    }
}

impl<T: Provider, const VERSION: u32> Source for Catalog<T, VERSION> {
    fn manifest(&self) -> SourceManifest {
        SourceManifest {
            version: VERSION,
            ..self.0.manifest()
        }
    }
    fn listings(&self) -> Vec<Listing> {
        self.0.listings()
    }
    fn filters(&self) -> Vec<FilterDef> {
        self.0.filters()
    }
    fn get_book_list(
        &self,
        id: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> Result<BookPage, String> {
        self.0.get_book_list(id, page, filters)
    }
    fn search(&self, query: &str, page: u32, filters: &[FilterValue]) -> Result<BookPage, String> {
        self.0.search(query, page, filters)
    }
    fn get_book_details(&self, key: &str) -> Result<BookDetails, String> {
        self.0.get_book_details(key)
    }
    fn get_chapters(&self, key: &str, page: Option<u32>) -> Result<ChapterPage, String> {
        self.0.get_chapters(key, page)
    }
    fn get_chapter_content(&self, key: &str) -> Result<Vec<ChapterPageContent>, String> {
        self.0.get_chapter_content(key)
    }
}

impl<T: Provider, const VERSION: u32> ExtendedSource for Catalog<T, VERSION> {
    fn capabilities(&self) -> Vec<Capability> {
        self.0.capabilities()
    }
    fn preferences(&self) -> Result<preferences::Schema, Failure> {
        self.0.preferences()
    }
    fn content(&self, r: &content::Request) -> Result<content::Page, Failure> {
        self.0.content(r)
    }
    fn resolve(&self, r: &content::Request) -> Result<content::Page, Failure> {
        self.0.resolve(r)
    }
    fn discovery(&self, r: &discovery::Request) -> Result<discovery::Response, Failure> {
        self.0.discovery(r)
    }
}
