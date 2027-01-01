//! Rust adaptation of src/en/loadingartist. See NOTICE.
use mihon_archive::Family;
use mihon_illustrated::*;
use std::{cell::RefCell, collections::HashMap};

static SITE: Site = Site {
    id: "org.omnira.en.loadingartist",
    name: "Loading Artist",
    lang: "en",
    origins: &["https://loadingartist.com"],
    nsfw: false,
    latest: false,
    direction: "ltr",
    kind: "manga",
    description: "Loading Artist comics, games and illustrations.",
};

#[derive(Default)]
struct Provider;

impl mihon_archive::Config for Provider {
    fn site() -> &'static Site {
        &SITE
    }
    const ARCHIVE: mihon_archive::Archive = mihon_archive::Archive::Loading;
    const AUTHOR: &'static str = "Loading Artist";
    const COVER: &'static str = "https://loadingartist.com/img/bg/logo-text_dark.png";
    const INDEX: &'static str = "/search.json";
    const ROWS: Option<&'static str> = None;
    const IMAGES: &'static str = "div.main-image-container img";
}

#[derive(Default)]
struct Loading {
    archive: Family<Provider>,
    // Guest::resolve supplies an item from this call's fresh archive.
    listed: RefCell<HashMap<String, String>>,
}

impl Reader for Loading {
    fn site(&self) -> &'static Site {
        &SITE
    }

    fn browse(
        &self,
        listing: &str,
        query: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> ResultOf<BookPage> {
        self.archive.browse(listing, query, page, filters)
    }

    fn details(&self, work: &str) -> ResultOf<BookDetails> {
        self.archive.details(work)
    }

    fn chapters(&self, work: &str) -> ResultOf<Vec<ChapterItem>> {
        let mut listed = self.listed.borrow_mut();
        listed.clear();
        Ok(self
            .archive
            .chapters_with_paths(work)?
            .into_iter()
            .map(|(item, path)| {
                listed.insert(item.key.clone(), path);
                item
            })
            .collect())
    }

    fn images(&self, work: &str, chapter: &str) -> ResultOf<Vec<String>> {
        self.archive.images(work, chapter)
    }

    fn listed_pages(
        &self,
        _: &str,
        chapter: &ChapterItem,
    ) -> ResultOf<Vec<(String, Option<String>)>> {
        let path = self
            .listed
            .borrow_mut()
            .remove(&chapter.key)
            .ok_or(DENIED)?;
        let url = self.archive.first_image_at(&path)?;
        Ok(vec![(url, None)])
    }
}

type Extension = Guest<Loading, 4>;
omnira_source_sdk::export_extended_source!(Extension);
