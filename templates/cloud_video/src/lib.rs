// SPDX-License-Identifier: GPL-3.0-or-later
//! Standalone, one-video-per-result catalogs. The site owns every URL,
//! selector and service rule. The shared code never grants a media origin.
pub mod embedded;
pub mod factory;
pub mod identity;
pub mod renditions;

use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{
        CONTENT, Capability, Failure, Feature, PLAYBACK_INDEX, PLAYBACK_LINKS, PREFERENCES, RESOLVE,
    },
    content::{MetadataValue, Page, Request, Track, Work},
    host::{http, settings},
    preferences::Schema,
    protocol::*,
    templates::{
        media::Edition,
        playback::{Links, load_links},
    },
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

const PROVIDERS: Feature = Feature::new("source.playback_providers", 1);
const SERVICES: Feature = Feature::new("source.playback_services", 1);

pub trait VideoSite: Default {
    const ID: &'static str;
    const NAME: &'static str;
    const DESCRIPTION: &'static str;
    const CATALOG: &'static str;
    const SERVER: &'static str;
    const KEY: &'static str;
    const LISTINGS: &'static [(&'static str, &'static str)];
    const VERSION: u32 = 1;
    const LANGUAGE: &'static str = "en";
    fn valid_id(id: &str) -> bool;
    fn browse(section: &str, query: Option<&str>, page: u32) -> Result<BookPage, Failure>;
    fn details(id: &str) -> Result<BookDetails, Failure>;
    fn resolve(id: &str, links: &mut Links) -> Result<(), Failure>;
}

#[derive(Default)]
pub struct Catalog<S>(S);

/// Public catalog GET only. The active host grant, including the narrower
/// selected server context, decides which origin can be contacted.
pub fn fetch(url: &str) -> Result<String, Failure> {
    let mut req = HostHttpRequest::get(url);
    req.use_cookies = false;
    req.allow_redirects = false;
    let response = http::request(&req).map_err(|s| match s.as_str() {
        "source.permission" => Failure::Permission,
        "source.verification" => Failure::Verification,
        "source.authentication" => Failure::Authentication,
        "source.rate_limited" => Failure::RateLimited,
        "source.stale" => Failure::Stale,
        "source.invalid_response" => Failure::InvalidResponse,
        "source.unavailable" => Failure::Unavailable,
        _ => Failure::Network,
    })?;
    if response.final_url != req.url {
        return Err(Failure::Permission);
    }
    match response.status {
        200 if response.body.len() <= 2 * 1024 * 1024 => Ok(response.body),
        200 => Err(Failure::InvalidResponse),
        401 => Err(Failure::Authentication),
        402 => Err(Failure::Subscription),
        403 => Err(Failure::Permission),
        404 | 410 => Err(Failure::Removed),
        429 => Err(Failure::RateLimited),
        451 => Err(Failure::Region),
        _ => Err(Failure::Unavailable),
    }
}

pub fn json(url: &str) -> Result<Value, Failure> {
    serde_json::from_str(&fetch(url)?).map_err(|_| Failure::InvalidResponse)
}

pub fn text(value: &Value, limit: usize) -> Option<&str> {
    value
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= limit && !s.contains('\0'))
}

fn checked_id<'a>(
    key: &'a str,
    prefix: &str,
    valid: impl FnOnce(&str) -> bool,
) -> Result<&'a str, Failure> {
    key.strip_prefix(prefix)
        .filter(|id| {
            (1..=120).contains(&id.len())
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
                && valid(id)
        })
        .ok_or(Failure::Permission)
}

pub fn key<S: VideoSite>(id: &str) -> String {
    format!("{}/video/{id}", S::CATALOG)
}

pub fn page<S: VideoSite>(
    rows: &[Value],
    id_field: &str,
    has_next_page: bool,
    poster: impl Fn(&str, &Value) -> Option<String>,
) -> Result<BookPage, Failure> {
    if rows.len() > 256 {
        return Err(Failure::InvalidResponse);
    }
    let mut seen = BTreeSet::new();
    let books = rows
        .iter()
        .filter_map(|row| {
            let id = checked_id(row[id_field].as_str()?, "", S::valid_id).ok()?;
            let title = text(&row["title"], 512)?;
            if !seen.insert(id) {
                return None;
            }
            Some(BookItem {
                key: key::<S>(id),
                title: title.to_owned(),
                author: text(&row["author"], 256).map(str::to_owned),
                cover_url: poster(id, row),
            })
        })
        .collect::<Vec<_>>();
    if books.is_empty() && !rows.is_empty() {
        return Err(Failure::InvalidResponse);
    }
    Ok(BookPage {
        has_next_page: has_next_page && !books.is_empty(),
        books,
    })
}

impl<S: VideoSite> Source for Catalog<S> {
    fn manifest(&self) -> SourceManifest {
        SourceManifest {
            id: S::ID.into(),
            name: S::NAME.into(),
            lang: S::LANGUAGE.into(),
            version: S::VERSION,
            nsfw: false,
            base_urls: vec![S::CATALOG.into()],
            supports_latest: S::LISTINGS.iter().any(|x| x.0 == "latest"),
            description: S::DESCRIPTION.into(),
        }
    }
    fn listings(&self) -> Vec<Listing> {
        S::LISTINGS
            .iter()
            .map(|(id, label)| Listing {
                id: (*id).into(),
                label: (*label).into(),
            })
            .collect()
    }
    fn get_book_list(
        &self,
        section: &str,
        page: u32,
        filters: &[FilterValue],
    ) -> Result<BookPage, String> {
        if !(1..=1000).contains(&page)
            || !filters.is_empty()
            || !S::LISTINGS.iter().any(|v| v.0 == section)
        {
            return Err(Failure::Unsupported.into());
        }
        S::browse(section, None, page).map_err(String::from)
    }
    fn search(&self, query: &str, page: u32, filters: &[FilterValue]) -> Result<BookPage, String> {
        let q = query.trim();
        if !(1..=1000).contains(&page)
            || !filters.is_empty()
            || q.is_empty()
            || q.len() > 256
            || q.contains(char::is_control)
        {
            return Err(Failure::Unsupported.into());
        }
        S::browse("search", Some(q), page).map_err(String::from)
    }
    fn get_book_details(&self, book_key: &str) -> Result<BookDetails, String> {
        let id = checked_id(book_key, &key::<S>(""), S::valid_id)?;
        let details = S::details(id)?;
        if details.key != book_key || details.title.trim().is_empty() {
            return Err(Failure::InvalidResponse.into());
        }
        Ok(details)
    }
    fn get_chapters(&self, book_key: &str, _: Option<u32>) -> Result<ChapterPage, String> {
        checked_id(book_key, &key::<S>(""), S::valid_id)?;
        Ok(ChapterPage {
            chapters: Vec::new(),
            has_next_page: false,
        })
    }
    fn get_chapter_content(&self, _: &str) -> Result<Vec<ChapterPageContent>, String> {
        Err(Failure::Unsupported.into())
    }
}

impl<S: VideoSite> ExtendedSource for Catalog<S> {
    fn capabilities(&self) -> Vec<Capability> {
        vec![
            CONTENT.required(),
            RESOLVE.required(),
            PLAYBACK_INDEX.required(),
            PLAYBACK_LINKS.required(),
            PREFERENCES.required(),
            SERVICES.required(),
            PROVIDERS.required(),
        ]
    }
    fn preferences(&self) -> Result<Schema, Failure> {
        Ok(Schema {
            version: 1,
            items: vec![],
        })
    }
    fn content(&self, r: &Request) -> Result<Page, Failure> {
        let id = work_id::<S>(r)?;
        Ok(Work::playback_catalog(r.work_key.clone(), "movie", format!("{} {id}", S::NAME)).into())
    }
    fn resolve(&self, r: &Request) -> Result<Page, Failure> {
        let Some(handle) = r.playback_links()? else {
            return index::<S>(r);
        };
        let id = checked_id(handle, &format!("builtin.{}.movie.", S::KEY), S::valid_id)?;
        if r.cursor.is_some() || settings::get("playback.provider").as_deref() != Some(S::KEY) {
            return Err(Failure::Permission);
        }
        load_links(r, Edition::movie(), S::NAME, |_, _, links| {
            S::resolve(id, links)?;
            Ok(None)
        })
    }
}

fn work_id<S: VideoSite>(r: &Request) -> Result<&str, Failure> {
    if r.part_key.is_some() || r.asset_key.is_some() || r.cursor.is_some() {
        return Err(Failure::Unsupported);
    }
    checked_id(&r.work_key, "video/", S::valid_id)
}

fn index<S: VideoSite>(r: &Request) -> Result<Page, Failure> {
    let id = work_id::<S>(r)?;
    let title = format!("{} {id}", S::NAME);
    let mut server = Track::playback_server(
        S::KEY,
        "video",
        S::NAME,
        &format!("builtin.{}.movie.{id}", S::KEY),
    )?;
    server.seekable = true;
    let edition = Edition::movie();
    let segment = edition.segment("main", vec![server]);
    let part = edition.part("film", &title, vec![segment]);
    let mut work = edition.work(&r.work_key, &title, vec![part]);
    work.metadata.insert(
        format!("omnira.playback.provider.{}", S::KEY),
        MetadataValue {
            version: 1,
            values: BTreeMap::from([("origin".into(), S::SERVER.into())]),
        },
    );
    Ok(work.into())
}

#[cfg(test)]
mod tests;
