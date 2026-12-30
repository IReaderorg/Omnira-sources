//! Rust adaptation of Keiyoushi src/all/gocomics. See NOTICE.
use mihon_illustrated::*;
use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{Capability, Failure, Feature},
    content::{Page, Request},
};
const COVER_HOSTS: Feature = Feature::new("host.cover_origins", 1);

static SITE: Site = Site {
    id: "org.omnira.multi.gocomics",
    name: "GoComics",
    lang: "multi",
    origins: &["https://www.gocomics.com"],
    nsfw: false,
    latest: true,
    direction: "ltr",
    kind: "manga",
    description: "English and Spanish comic strips from the public two-week window.",
};

mod reader;
// Keep the ordinary catalog and legacy chapter path on the original grant set.
// Only a selected illustrated chapter can propose a new image origin for review.
#[derive(Default)]
struct Extension(Guest<reader::Provider, 1>);

impl Source for Extension {
    fn manifest(&self) -> SourceManifest {
        self.0.manifest()
    }
    fn listings(&self) -> Vec<Listing> {
        self.0.listings()
    }
    fn filters(&self) -> Vec<FilterDef> {
        self.0.filters()
    }
    fn get_book_list(&self, id: &str, page: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
        self.0.get_book_list(id, page, filters)
    }
    fn search(&self, query: &str, page: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
        self.0.search(query, page, filters)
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

impl ExtendedSource for Extension {
    fn capabilities(&self) -> Vec<Capability> {
        let mut caps = self.0.capabilities();
        caps.push(COVER_HOSTS.optional());
        caps
    }
    fn content(&self, req: &Request) -> Result<Page, Failure> {
        self.0.content(req)
    }
    fn resolve(&self, req: &Request) -> Result<Page, Failure> {
        if req.cursor.is_none()
            && req.asset_key.is_none()
            && let Some(key) = &req.part_key
        {
            return reader::selected(req, key);
        }
        self.0.resolve(req)
    }
}

omnira_source_sdk::export_extended_source!(Extension);
