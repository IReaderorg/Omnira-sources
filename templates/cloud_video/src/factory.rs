// SPDX-License-Identifier: GPL-3.0-or-later
//! Optional Cloudstream-style source factory. Keep provider parsing and
//! access rules in the guest. Existing direct SDK sources can call individual
//! helpers without wrapping their source or changing their entry point.

mod catalog;
mod choices;
pub mod clear;
mod index;
pub mod publication;
mod routing;
mod switches;

pub use catalog::{discover, discovery_item, discovery_schema, list, paged, search};
pub use choices::{Choices, EXTRACTOR_CHOICES, PLAYBACK_EDITIONS, mixed_supported};
pub use index::{Index, Server, catalog_work};
pub use routing::{
    EXTRACTOR_ROUTING, Extractor, PLAYBACK_STEPS, Selected, collect, handoff, selected,
    selected_for, selected_listing,
};
pub use switches::{PLAYBACK_SWITCHES, ServerSwitch, add_server_switches, apply_server_switches};

use crate::{PROVIDERS, SERVICES};
use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{
        CONTENT, Capability, DISCOVERY, Failure, PLAYBACK_INDEX, PLAYBACK_LINKS, PREFERENCES,
        RESOLVE,
    },
    content::{Page, Request, Work},
    discovery,
    preferences::Schema,
    protocol::{
        BookDetails, BookItem, BookPage, ChapterPage, ChapterPageContent, FilterDef, FilterValue,
        Listing, SourceManifest,
    },
    templates::playback::Links,
};

/// The implementation owns all IDs, public origins, settings, age gates,
/// service declarations and the set of eligible built-in providers.
pub trait Cloudstream: Default {
    fn manifest(&self) -> SourceManifest;
    fn listings(&self) -> Vec<Listing>;

    fn filters(&self) -> Vec<FilterDef> {
        Vec::new()
    }

    fn home(&self, section: &str, page: u32, filters: &[FilterValue]) -> Result<BookPage, Failure>;

    fn search(&self, query: &str, page: u32, filters: &[FilterValue]) -> Result<BookPage, Failure>;

    fn details(&self, book_url: &str) -> Result<BookDetails, Failure>;

    /// Offline. Parse a stable, relative work key. Use catalog_work or the
    /// SDK directly. This callback may also be used for discovery items.
    fn work(&self, key: &str) -> Result<Work, Failure>;

    /// Online, only after index review. Include each supported server for
    /// this exact movie or episode. Do not resolve media while indexing.
    fn episodes(&self, request: &Request) -> Result<Page, Failure>;

    /// Match the provider-specific rule passed to Index::push_with_steps.
    /// The default admits ordinary short lookups only.
    fn requires_steps(
        &self,
        _provider: &str,
        _kind: crate::identity::Kind,
        _payload: &str,
    ) -> bool {
        false
    }

    /// Direct callbacks for this selected built-in only. Re-read its scoped
    /// public response, match the exact file/edition and add primary media,
    /// audio and captions. Return only an opaque next cursor, if any.
    fn load_links(
        &self,
        _selection: &Selected<'_>,
        _links: &mut Links,
    ) -> Result<Option<String>, Failure> {
        Err(Failure::Unsupported)
    }

    /// Use collect for direct links, handoff for one installed extractor
    /// or Choices for multiple or mixed callbacks on a negotiated host.
    fn resolve_selected(
        &self,
        request: &Request,
        selection: &Selected<'_>,
    ) -> Result<Page, Failure> {
        let mut page = collect(request, selection, &self.manifest().name, |links| {
            self.load_links(selection, links)
        })?;
        clear::retain_direct(&mut page, |url| crate::renditions::candidate(url).is_some())?;
        Ok(page)
    }

    /// Override for service handles, provider-specific formats, or a custom
    /// index. Delegate remaining built-in paths explicitly with resolve.
    fn resolve(&self, request: &Request) -> Result<Page, Failure> {
        resolve(self, request)
    }

    fn content(&self, request: &Request) -> Result<Page, Failure> {
        content(self, request)
    }

    fn discovery_schema(&self) -> discovery::Schema {
        discovery_schema(&self.listings())
    }

    /// Offline mapping from one checked catalog row to discovery. Override
    /// when the saved work key differs from the public path, or to attach
    /// episode mapping, edition or release metadata.
    fn discovery_item(&self, book: BookItem) -> Result<discovery::Item, Failure> {
        discovery_item(self, book)
    }

    fn discover(&self, query: &discovery::Query) -> Result<discovery::Page, Failure> {
        discover(self, query)
    }

    fn server_switches(&self) -> &'static [ServerSwitch] {
        &[]
    }

    fn preferences(&self) -> Result<Schema, Failure> {
        let mut schema = Schema {
            version: 1,
            items: vec![],
        };
        add_server_switches(&mut schema, self.server_switches())?;
        Ok(schema)
    }

    fn capabilities(&self) -> Vec<Capability> {
        let mut features = capabilities();
        if !self.server_switches().is_empty() {
            features.push(PLAYBACK_SWITCHES.optional());
        }
        features
    }
}

/// Defaults for a built-in playback catalog. Add PAGINATION when using
/// paged, and UTILITIES when using host HTML/JSON projections. Declare
/// EXTRACTOR_ROUTING, EXTRACTOR_CHOICES and PLAYBACK_EDITIONS explicitly
/// only for guests using the corresponding callback shapes.
pub fn capabilities() -> Vec<Capability> {
    vec![
        CONTENT.required(),
        RESOLVE.required(),
        PLAYBACK_INDEX.required(),
        PLAYBACK_LINKS.required(),
        PREFERENCES.required(),
        PROVIDERS.required(),
        SERVICES.required(),
        DISCOVERY.optional(),
    ]
}

/// Offline only, with no attempt to enumerate servers or look up a link.
pub fn content<S: Cloudstream>(site: &S, request: &Request) -> Result<Page, Failure> {
    if request.cursor.is_some()
        || request.part_key.is_some()
        || request.asset_key.is_some()
        || request.playback_links()?.is_some()
    {
        return Err(Failure::Unsupported);
    }
    catalog::relative_key(&request.work_key)?;
    let work = site.work(&request.work_key)?;
    if work.key != request.work_key
        || work.title.trim().is_empty()
        || !work.parts.is_empty()
        || !matches!(work.kind.as_str(), "movie" | "series" | "anime")
    {
        return Err(Failure::InvalidResponse);
    }
    Ok(work.into())
}

pub fn resolve<S: Cloudstream>(site: &S, request: &Request) -> Result<Page, Failure> {
    if request.playback_links()?.is_some() {
        let choice = selected_for(request, |provider, kind, payload| {
            site.requires_steps(provider, kind, payload)
        })?;
        return site.resolve_selected(request, &choice);
    }
    if request.part_key.is_some() || request.asset_key.is_some() {
        return Err(Failure::Unsupported);
    }
    catalog::relative_key(&request.work_key)?;
    let mut page = site.episodes(request)?;
    index::validate(request, &page)?;
    apply_server_switches(&mut page.work, site.server_switches())?;
    Ok(page)
}

#[derive(Default)]
pub struct Factory<S>(pub S);

impl<S: Cloudstream> Source for Factory<S> {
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
        section: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> Result<BookPage, String> {
        list(&self.0, section, page, filters).map_err(String::from)
    }

    fn search(&self, query: &str, page: u32, filters: &[FilterValue]) -> Result<BookPage, String> {
        search(&self.0, query, page, filters).map_err(String::from)
    }

    fn get_book_details(&self, key: &str) -> Result<BookDetails, String> {
        catalog::book_key(&self.0.manifest(), key)?;
        let details = self.0.details(key)?;
        if details.key != key || details.title.trim().is_empty() {
            return Err(Failure::InvalidResponse.into());
        }
        Ok(details)
    }

    fn get_chapters(&self, key: &str, _: Option<u32>) -> Result<ChapterPage, String> {
        catalog::book_key(&self.0.manifest(), key)?;
        // Video episodes travel through the reviewed playback index only.
        Ok(ChapterPage {
            chapters: vec![],
            has_next_page: false,
        })
    }

    fn get_chapter_content(&self, _: &str) -> Result<Vec<ChapterPageContent>, String> {
        Err(Failure::Unsupported.into())
    }
}

impl<S: Cloudstream> ExtendedSource for Factory<S> {
    fn capabilities(&self) -> Vec<Capability> {
        self.0.capabilities()
    }

    fn preferences(&self) -> Result<Schema, Failure> {
        self.0.preferences()
    }

    fn content(&self, request: &Request) -> Result<Page, Failure> {
        self.0.content(request)
    }

    fn resolve(&self, request: &Request) -> Result<Page, Failure> {
        self.0.resolve(request)
    }

    fn discovery(&self, request: &discovery::Request) -> Result<discovery::Response, Failure> {
        match request {
            discovery::Request::Schema => {
                Ok(discovery::Response::Schema(self.0.discovery_schema()))
            }
            discovery::Request::Query(query) => {
                self.0.discover(query).map(discovery::Response::Page)
            }
        }
    }
}
