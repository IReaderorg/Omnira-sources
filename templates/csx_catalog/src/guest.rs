// SPDX-License-Identifier: GPL-3.0-or-later
//! Keep the existing listing and index implementation, including its compact
//! part handles. Only an approved article refresh may combine link types.
use super::{Articles, Site, playback};
use europe_video::{Fail, Result};
use omnira_cloud_video::factory::{self, EXTRACTOR_CHOICES, PLAYBACK_EDITIONS, PLAYBACK_STEPS};
use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{Capability, Feature, PLAYBACK_LINKS, PREFERENCES},
    content::{Page, Request},
    preferences::Schema,
    protocol::{
        BookDetails, BookPage, ChapterPage, ChapterPageContent, FilterDef, FilterValue, Listing,
        SourceManifest,
    },
};
use video_listings::Listings;

pub struct Guest<S>(Listings<Articles<S>>);

impl<S> Default for Guest<S> {
    fn default() -> Self {
        Self(Listings::default())
    }
}

impl<S: Site> Source for Guest<S> {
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

    fn get_chapters(&self, key: &str, page: Option<u32>) -> std::result::Result<ChapterPage, String> {
        self.0.get_chapters(key, page)
    }

    fn get_chapter_content(
        &self,
        key: &str,
    ) -> std::result::Result<Vec<ChapterPageContent>, String> {
        self.0.get_chapter_content(key)
    }
}

impl<S: Site> ExtendedSource for Guest<S> {
    fn capabilities(&self) -> Vec<Capability> {
        let mut caps = self.0.capabilities();
        if !S::RESOLVERS.is_empty() {
            caps.extend([EXTRACTOR_CHOICES.optional(), PLAYBACK_EDITIONS.optional(), PLAYBACK_STEPS.optional()]);
        }
        caps
    }

    fn preferences(&self) -> Result<Schema> {
        self.0.preferences()
    }

    fn content(&self, request: &Request) -> Result<Page> {
        self.0.content(request)
    }

    fn resolve(&self, request: &Request) -> Result<Page> {
        let Some(handle) = request.playback_links()? else {
            let mut page = self.0.resolve(request)?;
            for track in page.work.parts.iter_mut()
                .flat_map(|part| &mut part.segments)
                .flat_map(|segment| &mut segment.tracks)
            {
                if let Some(tail) = track.deferred_key.as_deref()
                    .and_then(|key| key.strip_prefix("links.v1.builtin.article-pages."))
                {
                    if !PLAYBACK_STEPS.supported() {
                        return Err(Fail::Unsupported);
                    }
                    let key = format!("links.v1.builtin.article-pages.steps.{tail}");
                    if key.len() > 246 {
                        return Err(Fail::InvalidResponse);
                    }
                    track.deferred_key = Some(key);
                }
            }
            return Ok(page);
        };
        let steps = handle.starts_with("builtin.article-pages.");
        if (!steps && !handle.starts_with("builtin.article.")) || S::RESOLVERS.is_empty() {
            return self.0.resolve(request);
        }
        if ![
            Feature::new("source.playback_services", 1),
            Feature::new("source.playback_providers", 1),
            PLAYBACK_LINKS,
            PREFERENCES,
        ].into_iter().all(Feature::supported) {
            return Err(Fail::Unavailable);
        }
        let choice = factory::selected_listing(request, steps)?;
        playback::refresh::<S>(request, &choice)
    }
}
