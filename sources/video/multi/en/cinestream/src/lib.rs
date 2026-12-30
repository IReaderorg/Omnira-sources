// SPDX-License-Identifier: GPL-3.0-or-later
//! Private CSX CineStream v487 adaptation. See NOTICE.
mod addon;
mod builtin;
mod catalog;
mod crosswalk;
#[path = "../../../../../../extractors/hubcloud_mov/src/reference.rs"]
pub mod csx_file_players;
#[path = "../../../../../../extractors/fastdlserver_cfd/src/file_button.rs"]
mod file_button;
mod routes;

use omnira_cloud_video::renditions;
use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{
        CONTENT, Capability, DISCOVERY, Failure, Feature, HTML_ROWS, PAGINATION, PLAYBACK_INDEX,
        PLAYBACK_LINKS, PREFERENCES, RESOLVE, UTILITIES,
    },
    content, discovery,
    host::pagination,
    protocol::*,
};

const CONTEXT: Feature = Feature::new("host.playback_context", 1);
const STEPS: Feature = Feature::new("host.playback_steps", 1);
const EDITIONS: Feature = Feature::new("host.playback_editions", 1);
const SWITCHES: Feature = Feature::new("host.playback_switches", 1);
const INDEX_CONTINUATIONS: Feature = Feature::new("host.index_continuations", 1);
const COVER_ORIGINS: Feature = Feature::new("host.cover_origins", 1);
const JSON_PROJECTION: Feature = Feature::new("host.json_projection", 2);
const PROVIDERS: Feature = Feature::new("source.playback_providers", 1);
const SUBTITLES: Feature = content::subtitles::FEATURE;
const SERVICES: Feature = Feature::new("source.playback_services", 1);

#[derive(Default)]
struct CineStream;

omnira_source_sdk::export_extended_source!(CineStream);

impl Source for CineStream {
    fn manifest(&self) -> SourceManifest {
        SourceManifest {
            id: "org.omnira.local.cinestream".into(),
            name: "CineStream".into(),
            lang: "en".into(),
            version: 16,
            nsfw: false,
            base_urls: [
                catalog::META,
                catalog::HOME,
                catalog::ANIME,
                catalog::KITSU,
                crosswalk::ORIGIN,
                crosswalk::EPISODES,
            ]
            .into_iter()
            .map(String::from)
            .collect(),
            supports_latest: true,
            description: "Browse movies, series and anime. Select a built-in server for eligible titles or use an optional HTTPS add-on. Only the selected server is contacted after approval.".into(),
        }
    }

    fn listings(&self) -> Vec<Listing> {
        catalog::SECTIONS
            .into_iter()
            .map(|(id, label)| Listing {
                id: id.into(),
                label: label.into(),
            })
            .collect()
    }

    fn get_book_list(
        &self,
        id: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> Result<BookPage, String> {
        if !filters.is_empty() || !catalog::SECTIONS.iter().any(|(name, _)| *name == id) {
            return Err(Failure::Unsupported.into());
        }
        if !(1..=1000).contains(&page) {
            return Err(Failure::InvalidResponse.into());
        }
        let scope = format!("cinestream/en/{id}");
        let saved = pagination::resume(&scope, page)?;
        let offset = if page == 1 {
            0
        } else {
            saved
                .and_then(|v| v.parse::<u32>().ok())
                .ok_or(Failure::Stale)?
        };
        let (books, next) = catalog::browse(id, offset)?;
        if let Some(n) = next {
            pagination::remember(&scope, page + 1, &n.to_string())?;
        }
        Ok(BookPage {
            books,
            has_next_page: next.is_some(),
        })
    }

    fn search(&self, query: &str, page: u32, filters: &[FilterValue]) -> Result<BookPage, String> {
        if !filters.is_empty() || page != 1 {
            return Err(Failure::Unsupported.into());
        }
        Ok(BookPage {
            books: catalog::search(query)?,
            has_next_page: false,
        })
    }

    fn get_book_details(&self, key: &str) -> Result<BookDetails, String> {
        catalog::details(key).map_err(String::from)
    }

    fn get_chapters(&self, _: &str, _: Option<u32>) -> Result<ChapterPage, String> {
        Ok(ChapterPage {
            chapters: vec![],
            has_next_page: false,
        })
    }

    fn get_chapter_content(&self, _: &str) -> Result<Vec<ChapterPageContent>, String> {
        Err(Failure::Unsupported.into())
    }
}

impl ExtendedSource for CineStream {
    fn capabilities(&self) -> Vec<Capability> {
        vec![
            CONTENT.required(),
            RESOLVE.required(),
            PLAYBACK_INDEX.required(),
            PLAYBACK_LINKS.optional(),
            PAGINATION.required(),
            PREFERENCES.optional(),
            UTILITIES.optional(),
            HTML_ROWS.optional(),
            SERVICES.optional(),
            SUBTITLES.optional(),
            PROVIDERS.optional(),
            CONTEXT.optional(),
            STEPS.optional(),
            EDITIONS.optional(),
            omnira_regional_video::routing::ROUTING.optional(),
            omnira_regional_video::routing::CHOICES.optional(),
            SWITCHES.optional(),
            INDEX_CONTINUATIONS.optional(),
            COVER_ORIGINS.optional(),
            JSON_PROJECTION.optional(),
            DISCOVERY.optional(),
        ]
    }

    fn preferences(&self) -> Result<omnira_source_sdk::preferences::Schema, Failure> {
        // The reader owns service review and storage. The guest has no
        // text preference capable of granting an origin or passing a token.
        Ok(omnira_source_sdk::preferences::Schema {
            version: 1,
            items: vec![crosswalk::preference(), crosswalk::episode_preference()],
        })
    }

    fn content(&self, request: &content::Request) -> Result<content::Page, Failure> {
        routes::index(request, false)
    }

    fn resolve(&self, request: &content::Request) -> Result<content::Page, Failure> {
        match request.playback_links()? {
            Some(handle) => routes::resolve(request, handle),
            None => routes::index(request, true),
        }
    }

    fn discovery(&self, request: &discovery::Request) -> Result<discovery::Response, Failure> {
        use discovery::{Choice, Item, Page, Request, Response, Schema};
        let q = match request {
            Request::Schema => {
                let sections = catalog::SECTIONS
                    .into_iter()
                    .map(|(id, label)| Choice::new(id, "home", label))
                    .collect();
                return Ok(Response::Schema(Schema {
                    sections,
                    ..Schema::default()
                }));
            }
            Request::Query(query) => query,
        };
        if q.book_url.is_some()
            || q.query.is_some()
            || q.target.is_some()
            || q.sort.is_some()
            || q.variant.is_some()
            || q.preferred_edition.is_some()
            || !q.include.is_empty()
            || !q.exclude.is_empty()
        {
            return Err(Failure::Unsupported);
        }
        let prefix = format!("{}-", q.section);
        let offset = match q.cursor.as_deref() {
            None => 0,
            Some(s) => s
                .strip_prefix(&prefix)
                .and_then(|n| n.parse().ok())
                .ok_or(Failure::Stale)?,
        };
        let (books, next) = catalog::browse(&q.section, offset)?;
        let mut items = Vec::new();
        for book in books {
            let path = [catalog::META, catalog::KITSU]
                .into_iter()
                .find_map(|base| book.key.strip_prefix(base)?.strip_prefix('/'))
                .ok_or(Failure::InvalidResponse)?;
            let title = catalog::Title::parse(path)?;
            items.push(Item {
                key: title.path(),
                kind: title.kind.into(),
                book_url: book.key,
                title: book.title,
                cover_url: book.cover_url,
                ..Item::default()
            });
        }
        Ok(Response::Page(Page {
            items,
            next_cursor: next.map(|offset| format!("{prefix}{offset}")),
            ..Page::default()
        }))
    }
}

#[test]
fn shipped_version_matches_catalog() {
    let catalog = include_str!("../source.toml");
    let version = catalog
        .lines()
        .take_while(|line| !line.starts_with('['))
        .find_map(|line| line.strip_prefix("version = "))
        .expect("source version")
        .parse::<u32>()
        .expect("numeric version");
    assert_eq!(CineStream.manifest().version, version);
}
