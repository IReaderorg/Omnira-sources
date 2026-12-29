// SPDX-License-Identifier: GPL-3.0-or-later
//! Aurora keeps its original listing parser, resolver, exchange and grants.
//! The optional visibility preference affects only the published index.
use super::{Aurora, Channel};
use europe_video::Result;
use omnira_cloud_video::factory::{
    PLAYBACK_SWITCHES, ServerSwitch, add_server_switches, apply_server_switches,
};
use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::Capability,
    content::{Page, Request},
    preferences::Schema,
    protocol::{
        BookDetails, BookPage, ChapterPage, ChapterPageContent, FilterDef, FilterValue, Listing,
        SourceManifest,
    },
};
use video_listings::Listings;

pub struct Guest<C>(Listings<Aurora<C>>);

impl<C> Default for Guest<C> {
    fn default() -> Self {
        Self(Listings::default())
    }
}

impl<C: Channel> Guest<C> {
    const VISIBILITY: [ServerSwitch; 1] = [ServerSwitch {
        provider: C::ENVIRONMENT,
        label: "Öffentlichen Videoserver ausblenden",
    }];
}

impl<C: Channel> Source for Guest<C> {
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
        id: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> std::result::Result<BookPage, String> {
        self.0.get_book_list(id, page, filters)
    }

    fn search(
        &self,
        query: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> std::result::Result<BookPage, String> {
        self.0.search(query, page, filters)
    }

    fn get_book_details(&self, key: &str) -> std::result::Result<BookDetails, String> {
        self.0.get_book_details(key)
    }

    fn get_chapters(
        &self,
        key: &str,
        page: Option<u32>,
    ) -> std::result::Result<ChapterPage, String> {
        self.0.get_chapters(key, page)
    }

    fn get_chapter_content(
        &self,
        key: &str,
    ) -> std::result::Result<Vec<ChapterPageContent>, String> {
        self.0.get_chapter_content(key)
    }
}

impl<C: Channel> ExtendedSource for Guest<C> {
    fn capabilities(&self) -> Vec<Capability> {
        let mut capabilities = self.0.capabilities();
        capabilities.push(PLAYBACK_SWITCHES.optional());
        capabilities
    }

    fn preferences(&self) -> Result<Schema> {
        let mut schema = self.0.preferences()?;
        add_server_switches(&mut schema, &Self::VISIBILITY)?;
        Ok(schema)
    }

    fn content(&self, request: &Request) -> Result<Page> {
        self.0.content(request)
    }

    fn resolve(&self, request: &Request) -> Result<Page> {
        let mut page = self.0.resolve(request)?;
        if request.playback_links()?.is_none() {
            apply_server_switches(&mut page.work, &Self::VISIBILITY)?;
        }
        Ok(page)
    }
}
