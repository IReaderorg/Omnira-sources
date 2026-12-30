// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared ABI 1 entry points for the standalone CloudStream video drafts.
//! Sites own their URL grammars, HTTP requests, index and link selectors.
use crate::{DESCRIPTION, ID, LANG, NAME, ORIGINS, SECTIONS};
use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{
        CONTENT, Capability, DISCOVERY, Failure, Feature, HTML_ROWS, PLAYBACK_INDEX,
        PLAYBACK_LINKS, PREFERENCES, RESOLVE, UTILITIES,
    },
    content::{Page, Request, Work},
    discovery,
    host::http,
    protocol::*,
};
use serde_json::Value;

const COVER_ORIGINS: Feature = Feature::new("host.cover_origins", 1);
const SERVICES: Feature = Feature::new("source.playback_services", 1);
const PROVIDERS: Feature = Feature::new("source.playback_providers", 1);

pub fn field(v: &Value) -> Option<&str> {
    text(v.as_str()?)
}

pub fn text(raw: &str) -> Option<&str> {
    let s = raw.trim();
    (!s.is_empty() && s != "null" && s.len() <= 512 && !s.contains(char::is_control)).then_some(s)
}

pub fn request(mut req: HostHttpRequest) -> Result<String, Failure> {
    req.allow_redirects = false;
    req.use_cookies = false;
    let response = http::request(&req).map_err(|e| match e.as_str() {
        "source.authentication" => Failure::Authentication,
        "source.verification" => Failure::Verification,
        "source.rate_limited" => Failure::RateLimited,
        "source.permission" => Failure::Permission,
        "source.invalid_response" => Failure::InvalidResponse,
        "source.removed" => Failure::Removed,
        "source.unavailable" => Failure::Unavailable,
        "source.stale" => Failure::Stale,
        "source.subscription" => Failure::Subscription,
        "source.region" => Failure::Region,
        _ => Failure::Network,
    })?;
    if response.final_url != req.url {
        return Err(Failure::Permission);
    }
    if response
        .headers
        .iter()
        .any(|(k, v)| k.eq_ignore_ascii_case("cf-mitigated") && v.eq_ignore_ascii_case("challenge"))
    {
        return Err(Failure::Verification);
    }
    match response.status {
        200 if response.body.len() <= 2 * 1024 * 1024 => Ok(response.body),
        200 => Err(Failure::InvalidResponse),
        401 => Err(Failure::Authentication),
        402 => Err(Failure::Subscription),
        403 | 300..=399 => Err(Failure::Permission),
        404 | 410 => Err(Failure::Removed),
        429 => Err(Failure::RateLimited),
        451 => Err(Failure::Region),
        _ => Err(Failure::Unavailable),
    }
}

pub fn get(url: &str) -> Result<String, Failure> {
    request(HostHttpRequest::get(url))
}

fn path(key: &str) -> Result<&str, Failure> {
    let path = key
        .strip_prefix(ORIGINS[0])
        .and_then(|p| p.strip_prefix('/'))
        .ok_or(Failure::Permission)?;
    crate::identify(path)?;
    Ok(path)
}

fn query(section: &str, search: Option<&str>, page: u32) -> Result<BookPage, Failure> {
    if !(1..=500).contains(&page) {
        return Err(Failure::InvalidResponse);
    }
    match search {
        None if !SECTIONS.iter().any(|(id, _)| *id == section) => Err(Failure::Unsupported),
        Some(s) if text(s).is_none() || s.len() > 256 => Err(Failure::InvalidResponse),
        _ => crate::list(section, search.map(str::trim), page),
    }
}

pub type Links = fn(&Request, &str) -> Result<Page, Failure>;

#[derive(Default)]
pub struct Video<const VERSION: u32>;

impl<const VERSION: u32> Source for Video<VERSION> {
    fn manifest(&self) -> SourceManifest {
        SourceManifest {
            id: ID.into(),
            name: NAME.into(),
            lang: LANG.into(),
            version: VERSION,
            nsfw: crate::NSFW,
            base_urls: ORIGINS.iter().copied().map(String::from).collect(),
            supports_latest: SECTIONS.iter().any(|(id, _)| *id == "latest"),
            description: DESCRIPTION.into(),
        }
    }

    fn listings(&self) -> Vec<Listing> {
        SECTIONS
            .iter()
            .map(|&(id, label)| Listing {
                id: id.into(),
                label: label.into(),
            })
            .collect()
    }

    fn get_book_list(
        &self,
        section: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> Result<BookPage, String> {
        if !filters.is_empty() {
            return Err(Failure::Unsupported.into());
        }
        Ok(query(section, None, page)?)
    }

    fn search(&self, search: &str, page: u32, filters: &[FilterValue]) -> Result<BookPage, String> {
        if !filters.is_empty() {
            return Err(Failure::Unsupported.into());
        }
        Ok(query("", Some(search), page)?)
    }

    fn get_book_details(&self, key: &str) -> Result<BookDetails, String> {
        let details = crate::details(key, crate::identify(path(key)?)?)?;
        if details.key != key {
            return Err(Failure::Stale.into());
        }
        Ok(details)
    }

    fn get_chapters(&self, key: &str, _: Option<u32>) -> Result<ChapterPage, String> {
        path(key)?;
        Ok(ChapterPage {
            chapters: vec![],
            has_next_page: false,
        })
    }

    fn get_chapter_content(&self, _: &str) -> Result<Vec<ChapterPageContent>, String> {
        Err(Failure::Unsupported.into())
    }
}

pub fn label(key: &str) -> String {
    format!("{NAME} {key}")
}

impl<const VERSION: u32> ExtendedSource for Video<VERSION> {
    fn capabilities(&self) -> Vec<Capability> {
        let mut features = vec![
            CONTENT.required(),
            RESOLVE.required(),
            PLAYBACK_INDEX.required(),
            UTILITIES.required(),
            HTML_ROWS.required(),
            DISCOVERY.optional(),
            COVER_ORIGINS.optional(),
        ];
        if crate::LINKS.is_some() {
            features.extend([
                PLAYBACK_LINKS.optional(),
                PREFERENCES.optional(),
                SERVICES.optional(),
                PROVIDERS.optional(),
            ]);
        }
        features
    }

    fn preferences(&self) -> Result<omnira_source_sdk::preferences::Schema, Failure> {
        Ok(omnira_source_sdk::preferences::Schema {
            version: 1,
            items: vec![],
        })
    }

    fn content(&self, request: &Request) -> Result<Page, Failure> {
        if request.part_key.is_some() || request.asset_key.is_some() || request.cursor.is_some() {
            return Err(Failure::Unsupported);
        }
        let key = &request.work_key;
        crate::identify(key)?;
        Ok(Work::playback_catalog(key.clone(), crate::kind(key), label(key)).into())
    }

    fn resolve(&self, request: &Request) -> Result<Page, Failure> {
        if crate::LINKS.is_some()
            && (!PLAYBACK_LINKS.supported() || !SERVICES.supported() || !PROVIDERS.supported())
        {
            return Err(Failure::Unsupported);
        }
        if let Some(handle) = request.playback_links()? {
            return crate::LINKS.ok_or(Failure::Unsupported)?(request, handle);
        }
        if request.part_key.is_some() || request.asset_key.is_some() {
            return Err(Failure::Unsupported);
        }
        let id = crate::identify(&request.work_key)?;
        crate::index(request, id)
    }

    fn discovery(&self, request: &discovery::Request) -> Result<discovery::Response, Failure> {
        use discovery::{Choice, Item, Page, Request, Response, Schema};
        let q = match request {
            Request::Schema => {
                let sections = SECTIONS
                    .iter()
                    .map(|&(key, label)| Choice::new(key, "home", label))
                    .collect();
                return Ok(Response::Schema(Schema {
                    sections,
                    ..Schema::default()
                }));
            }
            Request::Query(q) => q,
        };
        if q.book_url.is_some()
            || q.target.is_some()
            || q.sort.is_some()
            || q.variant.is_some()
            || q.preferred_edition.is_some()
            || !q.include.is_empty()
            || !q.exclude.is_empty()
            || !SECTIONS.iter().any(|(id, _)| *id == q.section)
        {
            return Err(Failure::Unsupported);
        }
        let prefix = format!("{}-", q.section);
        let page = match q.cursor.as_deref() {
            None => 1,
            Some(c) => c
                .strip_prefix(&prefix)
                .and_then(|n| n.parse::<u32>().ok())
                .filter(|n| (2..=500).contains(n))
                .ok_or(Failure::Stale)?,
        };
        let found = query(&q.section, q.query.as_deref(), page)?;
        let optional_covers = COVER_ORIGINS.supported();
        let mut items = Vec::with_capacity(found.books.len());
        for book in found.books {
            let key = path(&book.key)?;
            items.push(Item {
                key: key.into(),
                kind: crate::kind(key).into(),
                book_url: book.key,
                title: book.title,
                cover_url: book.cover_url.filter(|url| {
                    optional_covers
                        || ORIGINS.iter().any(|origin| {
                            url.strip_prefix(*origin)
                                .is_some_and(|p| p.starts_with('/'))
                        })
                }),
                ..Item::default()
            });
        }
        Ok(Response::Page(Page {
            items,
            next_cursor: (found.has_next_page && page < 500)
                .then(|| format!("{prefix}{}", page + 1)),
            ..Page::default()
        }))
    }
}
