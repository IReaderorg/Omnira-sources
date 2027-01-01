//! Rust adaptation of src/all/xkcd. See NOTICE.
use mihon_illustrated::*;
use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{Capability, Failure, HTML_ROWS},
    content::{Page, Request},
};

static SITE: Site = Site {
    id: "org.omnira.multi.xkcd",
    name: "xkcd",
    lang: "multi",
    origins: &[
        "https://xkcd.com",
        "https://es.xkcd.com",
        "https://xkcd.tw",
        "https://xkcd.lapin.org",
        "https://xkcd.ru",
    ],
    nsfw: false,
    latest: false,
    direction: "ltr",
    kind: "manga",
    description: "Archive and translated static comics by Randall Munroe.",
};

mod reader;
use reader::Provider;

#[derive(Default)]
struct Extension(Guest<Provider, 6>);

impl Source for Extension {
    fn manifest(&self) -> SourceManifest {
        let mut manifest = self.0.manifest();
        manifest.base_urls.push(reader::IMAGES.into());
        manifest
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
        let mut capabilities = self.0.capabilities();
        capabilities.push(HTML_ROWS.required());
        capabilities
    }
    fn content(&self, req: &Request) -> Result<Page, Failure> {
        self.0.content(req)
    }
    fn resolve(&self, req: &Request) -> Result<Page, Failure> {
        if req.work_key.starts_with("en/")
            && req.cursor.is_none()
            && req.asset_key.is_none()
            && let Some(key) = &req.part_key
        {
            return reader::selected_english(req, key);
        }
        self.0.resolve(req)
    }
}

omnira_source_sdk::export_extended_source!(Extension);
