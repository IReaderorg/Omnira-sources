// SPDX-License-Identifier: Apache-2.0
//! Shared ABI entry points for independent regional video guests.
//! Passive previews carry only a catalog marker. Link resolution must be
//! explicitly selected and receives the host's separate provider scope.
pub mod arabic_anime;
pub mod artwork;
pub mod episode;
pub mod media;
pub mod plavio;
pub mod players;
pub mod raghav;
pub mod routing;
pub mod services;
pub mod subtitles;
pub mod web;

use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{
        CONTENT, Capability, DISCOVERY, Failure, Feature, HTML_ROWS, PLAYBACK_INDEX,
        PLAYBACK_LINKS, PREFERENCES, RESOLVE, UTILITIES,
    },
    content::{MetadataValue, Page, Request, Work},
    discovery,
    host::{http, settings},
    preferences,
    protocol::{
        BookDetails, BookItem, BookPage, ChapterPage, ChapterPageContent, FilterValue,
        HostHttpRequest, HostHttpResponse, Listing, SourceManifest,
    },
};
use std::{collections::BTreeMap, marker::PhantomData};

const COVER_ORIGINS: Feature = Feature::new("host.cover_origins", 1);

pub trait Site {
    const ID: &'static str;
    const NAME: &'static str;
    const LANG: &'static str;
    const BASE: &'static str;
    const INFO: &'static str;
    const LISTS: &'static [(&'static str, &'static str)];
    const NSFW: bool = false;
    const HTML: bool = false;
    const EXTRACTOR_ROUTING: bool = false;
    const EXTRACTOR_CHOICES: bool = false;
    const PLAYBACK_STEPS: bool = false;
    const STREAM_SERVICES: bool = false;
    const SUBTITLE_IDS: subtitles::Ids = subtitles::Ids::None;
    fn origins() -> Vec<String> {
        vec![Self::BASE.into()]
    }

    fn list(section: &str, page: u32) -> Result<BookPage, Failure>;
    fn search(query: &str, page: u32) -> Result<BookPage, Failure>;
    fn details(path: &str) -> Result<BookDetails, Failure>;
    fn kind(path: &str) -> Result<&'static str, Failure>;
    fn episodes(request: &Request) -> Result<Page, Failure>;
    fn links(request: &Request, handle: &str, provider: &str) -> Result<Page, Failure>;
}

pub struct Guest<S, const VERSION: u32 = 1>(PhantomData<S>);

impl<S, const VERSION: u32> Default for Guest<S, VERSION> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

fn path<S: Site>(key: &str) -> Result<&str, Failure> {
    let key = key
        .strip_prefix(S::BASE)
        .and_then(|s| s.strip_prefix('/'))
        .ok_or(Failure::Permission)?;
    S::kind(key)?;
    Ok(key)
}

fn browse<S: Site>(id: &str, page: u32) -> Result<BookPage, Failure> {
    if !(1..=1000).contains(&page) || !S::LISTS.iter().any(|(key, _)| *key == id) {
        return Err(Failure::InvalidResponse);
    }
    S::list(id, page)
}

impl<S: Site, const VERSION: u32> Source for Guest<S, VERSION> {
    fn manifest(&self) -> SourceManifest {
        SourceManifest {
            id: S::ID.into(),
            name: S::NAME.into(),
            lang: S::LANG.into(),
            version: VERSION,
            base_urls: S::origins(),
            supports_latest: S::LISTS.iter().any(|(key, _)| *key == "latest"),
            nsfw: S::NSFW,
            description: S::INFO.into(),
        }
    }

    fn listings(&self) -> Vec<Listing> {
        S::LISTS
            .iter()
            .map(|&(id, label)| Listing {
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
        if !filters.is_empty() {
            return Err(Failure::Unsupported.into());
        }
        browse::<S>(id, page).map_err(String::from)
    }

    fn search(&self, query: &str, page: u32, filters: &[FilterValue]) -> Result<BookPage, String> {
        if !filters.is_empty() {
            return Err(Failure::Unsupported.into());
        }
        let query = query.trim();
        if query.is_empty()
            || query.len() > 256
            || query.chars().any(char::is_control)
            || !(1..=1000).contains(&page)
        {
            return Err(Failure::InvalidResponse.into());
        }
        S::search(query, page).map_err(String::from)
    }

    fn get_book_details(&self, key: &str) -> Result<BookDetails, String> {
        S::details(path::<S>(key)?).map_err(String::from)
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

impl<S: Site, const VERSION: u32> ExtendedSource for Guest<S, VERSION> {
    fn capabilities(&self) -> Vec<Capability> {
        let mut capabilities = vec![
            CONTENT.required(),
            RESOLVE.required(),
            PLAYBACK_INDEX.required(),
            PLAYBACK_LINKS.required(),
            PREFERENCES.required(),
            UTILITIES.required(),
            Capability::required("source.playback_services", 1),
            Capability::required("source.playback_providers", 1),
            DISCOVERY.optional(),
            COVER_ORIGINS.optional(),
        ];
        if S::EXTRACTOR_ROUTING || S::EXTRACTOR_CHOICES {
            capabilities.push(routing::ROUTING.optional());
        }
        if S::EXTRACTOR_CHOICES {
            capabilities.push(routing::CHOICES.optional());
        }
        if S::PLAYBACK_STEPS {
            capabilities.push(web::steps::FEATURE.optional());
        }
        if S::SUBTITLE_IDS != subtitles::Ids::None {
            capabilities.push(omnira_source_sdk::content::subtitles::FEATURE.optional());
        }
        if S::HTML {
            capabilities.push(HTML_ROWS.required());
        }
        capabilities
    }

    fn preferences(&self) -> Result<preferences::Schema, Failure> {
        Ok(preferences::Schema {
            version: 1,
            items: vec![],
        })
    }

    fn content(&self, request: &Request) -> Result<Page, Failure> {
        if request.cursor.is_some() || request.asset_key.is_some() || request.part_key.is_some() {
            return Err(Failure::Unsupported);
        }
        let key = &request.work_key;
        Ok(Work::playback_catalog(key, S::kind(key)?, format!("{} {key}", S::NAME)).into())
    }

    fn resolve(&self, request: &Request) -> Result<Page, Failure> {
        if request.asset_key.is_some() || request.part_key.is_some() {
            return Err(Failure::Unsupported);
        }
        if let Some(handle) = request.playback_links()? {
            if S::STREAM_SERVICES && services::target(handle).is_some() {
                return services::resolve(request);
            }
            if S::SUBTITLE_IDS != subtitles::Ids::None && handle.starts_with("svc.") {
                return subtitles::resolve(S::SUBTITLE_IDS, request, handle);
            }
            let key = settings::get("playback.provider").ok_or(Failure::Permission)?;
            let (provider, _) = handle
                .strip_prefix("builtin.")
                .and_then(|s| s.split_once('.'))
                .ok_or(Failure::Permission)?;
            if key != provider || request.cursor.is_some() {
                return Err(Failure::Permission);
            }
            return S::links(request, handle, provider);
        }
        let kind = S::kind(&request.work_key)?;
        let mut page = S::episodes(request)?;
        if page.work.key != request.work_key || page.work.kind != kind {
            return Err(Failure::Stale);
        }
        page.work.title = format!("{} {}", S::NAME, request.work_key);
        Ok(page)
    }

    fn discovery(&self, request: &discovery::Request) -> Result<discovery::Response, Failure> {
        use discovery::{Choice, Item, Response, Schema};
        let q = match request {
            discovery::Request::Schema => {
                let sections = S::LISTS
                    .iter()
                    .map(|&(id, name)| Choice::new(id, "home", name))
                    .collect();
                return Ok(Response::Schema(Schema {
                    sections,
                    ..Default::default()
                }));
            }
            discovery::Request::Query(query) => query,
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
        let n = match q.cursor.as_deref() {
            None => 1,
            Some(cursor) => cursor
                .strip_prefix(&prefix)
                .and_then(|v| v.parse::<u32>().ok())
                .filter(|n| *n > 1)
                .ok_or(Failure::Stale)?,
        };
        let result = browse::<S>(&q.section, n)?;
        // A current host can drop a denied poster without rejecting its title.
        // Keep discovery usable on older hosts by sending only local artwork.
        let optional_covers = COVER_ORIGINS.supported();
        let mut items = Vec::new();
        for book in result.books {
            let path = path::<S>(&book.key)?;
            items.push(Item {
                kind: S::kind(path)?.into(),
                key: path.trim_end_matches('/').into(),
                title: book.title,
                book_url: book.key,
                cover_url: book.cover_url.filter(|url| {
                    optional_covers
                        || url
                            .strip_prefix(S::BASE)
                            .is_some_and(|p| p.starts_with('/'))
                }),
                ..Default::default()
            });
        }
        Ok(Response::Page(discovery::Page {
            items,
            next_cursor: (result.has_next_page && n < 1000).then(|| format!("{prefix}{}", n + 1)),
            ..Default::default()
        }))
    }
}

fn provider(work: &mut Work, key: &str, origin: &str) {
    work.metadata.insert(
        format!("omnira.playback.provider.{key}"),
        MetadataValue {
            version: 1,
            values: BTreeMap::from([("origin".into(), origin.to_owned())]),
        },
    );
}

fn text(value: &str, max: usize) -> Option<&str> {
    let value = value.trim();
    (!value.is_empty() && value.len() <= max && !value.chars().any(char::is_control))
        .then_some(value)
}

fn body(response: HostHttpResponse, expected: &str) -> Result<String, Failure> {
    if response.final_url != expected {
        return Err(Failure::Permission);
    }
    if response
        .headers
        .iter()
        .any(|(k, v)| k.eq_ignore_ascii_case("cf-mitigated") && v.eq_ignore_ascii_case("challenge"))
        || response.body.contains("<title>Just a moment...</title>")
        || response
            .body
            .contains("challenges.cloudflare.com/turnstile")
    {
        return Err(Failure::Verification);
    }
    match response.status {
        200 if response.body.is_empty() || response.body.len() > 2 * 1024 * 1024 => {
            Err(Failure::InvalidResponse)
        }
        200 => Ok(response.body),
        401 => Err(Failure::Authentication),
        402 => Err(Failure::Subscription),
        300..=399 | 403 => Err(Failure::Permission),
        404 | 410 => Err(Failure::Removed),
        429 => Err(Failure::RateLimited),
        451 => Err(Failure::Region),
        _ => Err(Failure::Unavailable),
    }
}

fn get(url: &str) -> Result<String, Failure> {
    send(HostHttpRequest::get(url))
}

fn send(mut request: HostHttpRequest) -> Result<String, Failure> {
    request.allow_redirects = false;
    request.use_cookies = false;
    let response = http::request(&request).map_err(|e| match e.as_str() {
        "source.permission" => Failure::Permission,
        "source.verification" => Failure::Verification,
        "source.authentication" => Failure::Authentication,
        "source.rate_limited" => Failure::RateLimited,
        "source.region" => Failure::Region,
        "source.removed" => Failure::Removed,
        "source.unavailable" => Failure::Unavailable,
        "source.invalid_response" => Failure::InvalidResponse,
        "source.stale" => Failure::Stale,
        _ => Failure::Network,
    })?;
    body(response, &request.url)
}
