// SPDX-License-Identifier: Apache-2.0
//! Adapted from Keiyoushi src/ja/zerosumonline. See NOTICE.
const SITE: &str = "https://zerosumonline.com";
const ORIGINS: &[&str] = &["https://zerosumonline.com", "https://api.zerosumonline.com"];
const LANGUAGE: &str = "ja";
const NAME: &str = "Zerosum Online";
const ID: &str = "org.omnira.ja.zerosumonline";
const KIND: &str = "manga";
const DESCRIPTION: &str =
    "ゼロサムオンラインの連載作品と公開エピソード。閲覧には API への送信許可が必要です。";
const MATURE: bool = false;
const LATEST: bool = false;

mod provider;
#[path = "../../../../../templates/mihon_regional/reader.rs"]
pub mod reader;

mod wire;

use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{Capability, Failure, HTTP_V2, WRITES},
    content::{Page, Request},
};
use reader::{
    BookDetails, BookPage, ChapterPage, ChapterPageContent, FilterDef, FilterValue, Listing,
    ResultOf, SourceManifest,
};

// Keep the binary transport confined to this registration. All book and
// chapter keys still pass the same catalog and membership checks as HTML sites.
#[derive(Default)]
struct Zerosum(reader::Reader);

impl Source for Zerosum {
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

impl ExtendedSource for Zerosum {
    fn capabilities(&self) -> Vec<Capability> {
        let mut features = self.0.capabilities();
        features.extend([HTTP_V2.required(), WRITES.required()]);
        features
    }

    fn content(&self, request: &Request) -> Result<Page, Failure> {
        self.0.content(request)
    }

    fn resolve(&self, request: &Request) -> Result<Page, Failure> {
        self.0.resolve(request)
    }
}

omnira_source_sdk::export_extended_source!(Zerosum);
