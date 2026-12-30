// SPDX-License-Identifier: Apache-2.0
//! Keep the ordinary catalog and chapter membership policy for protobuf
//! readers. The binary response capability never implies permission to POST.
use crate::reader;
use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{Capability, Failure, HTTP_V2, WRITES},
    content::{Page, Request},
};
use reader::{
    BookDetails, BookPage, ChapterPage, ChapterPageContent, FilterDef, FilterValue, Listing,
    ResultOf, SourceManifest,
};

#[derive(Default)]
pub struct Binary<const WRITE: bool>(reader::Reader);
impl<const WRITE: bool> Source for Binary<WRITE> {
    fn manifest(&self) -> SourceManifest {
        self.0.manifest()
    }

    fn listings(&self) -> Vec<Listing> {
        self.0.listings()
    }

    fn filters(&self) -> Vec<FilterDef> {
        self.0.filters()
    }

    fn get_book_list(
        &self,
        listing: &str,
        page: u32,
        values: &[FilterValue],
    ) -> ResultOf<BookPage> {
        self.0.get_book_list(listing, page, values)
    }

    fn search(&self, query: &str, page: u32, values: &[FilterValue]) -> ResultOf<BookPage> {
        self.0.search(query, page, values)
    }

    fn get_book_details(&self, key: &str) -> ResultOf<BookDetails> {
        self.0.get_book_details(key)
    }

    fn get_chapters(&self, key: &str, page: Option<u32>) -> ResultOf<ChapterPage> {
        self.0.get_chapters(key, page)
    }

    fn get_chapter_content(&self, key: &str) -> ResultOf<Vec<ChapterPageContent>> {
        self.0.get_chapter_content(key)
    }
}

impl<const WRITE: bool> ExtendedSource for Binary<WRITE> {
    fn capabilities(&self) -> Vec<Capability> {
        let mut features = self.0.capabilities();
        features.push(HTTP_V2.required());
        if WRITE {
            features.push(WRITES.required());
        }
        features
    }

    fn content(&self, request: &Request) -> Result<Page, Failure> {
        self.0.content(request)
    }

    fn resolve(&self, request: &Request) -> Result<Page, Failure> {
        self.0.resolve(request)
    }
}
