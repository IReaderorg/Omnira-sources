// SPDX-License-Identifier: GPL-3.0-or-later
//! Transport never follows redirects. GDFlix can request the same file at
//! its declared delivery host. Other services require a separate handoff.
#[path = "../../fastdlserver_cfd/src/file_button.rs"]
mod file_button;
use crate::{
    SITE,
    controls::{self, View},
    page,
    result::{Results, is_local, service},
};
use omnira_regional_video::{routing, web::Result as WebResult};
use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{Capability, Failure, HTML_ROWS, RESOLVE, UTILITIES},
    content::{Page, Request},
    protocol::{HostHttpResponse, SourceManifest},
    templates::{extractor, media::Edition},
};

use crate::reference::Family;

#[derive(Default)]
pub struct FileService;

fn fastdl_page(key: &str) -> WebResult<String> {
    let id = key.strip_prefix("fd1.").ok_or(Failure::Permission)?;
    if !(86..=88).contains(&id.len()) {
        return Err(Failure::Permission);
    }
    let value = id.replace('-', "+").replace('_', "/");
    let page = format!(
        "{}/?id={value}{}&type=file",
        file_button::FASTDL,
        "=".repeat(88 - id.len())
    );
    if file_button::fastdl_key(&page).as_deref() != Some(key) {
        return Err(Failure::Permission);
    }
    Ok(page)
}

const GD_DELIVERY: &str = "https://new12.gdflix.io";

fn secondary() -> Option<&'static str> {
    match SITE.origin {
        "https://fastdlserver.cfd" => Some(file_button::FASTDL),
        "https://gdflix.dev" => Some(GD_DELIVERY),
        _ => None,
    }
}

impl Source for FileService {
    omnira_source_sdk::extractor_catalog!();

    fn manifest(&self) -> SourceManifest {
        SourceManifest {
            id: SITE.source.into(),
            name: SITE.name.into(),
            lang: "en".into(),
            version: if secondary().is_some() { 3 } else { 2 },
            nsfw: false,
            base_urls: std::iter::once(SITE.origin)
                .chain(secondary())
                .map(str::to_owned)
                .collect(),
            supports_latest: false,
            description: format!(
                "Resolve a selected public {} item under a separate site grant.",
                SITE.name
            ),
        }
    }
}

fn redirect(request: &Request, response: HostHttpResponse) -> WebResult<Page> {
    if !matches!(response.status, 301 | 302 | 303 | 307 | 308) {
        page::content(response)?;
        return Err(Failure::Unavailable);
    }
    // No navigation, custom cookies, or unapproved same-origin continuation.
    // Only a single already recognised public file link can be proposed.
    let mut locations = response
        .headers
        .iter()
        .filter(|(k, _)| k.eq_ignore_ascii_case("location"))
        .map(|(_, v)| v.as_str());
    let next = locations.next().ok_or(Failure::Permission)?;
    if next.len() > 512 || locations.next().is_some() || is_local(SITE.origin, next) {
        return Err(Failure::Permission);
    }
    let track = service(next).ok_or(Failure::Permission)?;
    routing::handoff(request, Edition::video(), track)
}

impl ExtendedSource for FileService {
    fn capabilities(&self) -> Vec<Capability> {
        let mut features = extractor::required();
        features.extend([RESOLVE.required(), routing::ROUTING.optional()]);
        if SITE.family != Family::Redirect {
            features.extend([
                UTILITIES.required(),
                HTML_ROWS.required(),
                routing::CHOICES.optional(),
            ]);
        }
        features
    }

    fn resolve(&self, request: &Request) -> WebResult<Page> {
        let (key, cursor) = request.extraction()?;
        if cursor.is_some() {
            return Err(Failure::Unsupported);
        }
        if secondary() == Some(file_button::FASTDL) && key.starts_with("fd1.") {
            let page = fastdl_page(key)?;
            return redirect(request, page::response(file_button::FASTDL, &page)?);
        }
        let mut site = SITE;
        let mut url = SITE.page(key)?;
        if SITE.family == Family::Redirect {
            return redirect(request, page::response(SITE.origin, &url)?);
        }
        let body = if secondary() == Some(GD_DELIVERY) {
            let response = page::response(SITE.origin, &url)?;
            if matches!(response.status, 301 | 302 | 303 | 307 | 308) {
                let mut locations = response
                    .headers
                    .iter()
                    .filter(|(name, _)| name.eq_ignore_ascii_case("location"));
                let expected = format!("{GD_DELIVERY}{}", &url[SITE.origin.len()..]);
                if locations.next().map(|(_, v)| v.as_str()) != Some(expected.as_str())
                    || locations.next().is_some()
                {
                    return Err(Failure::Permission);
                }
                site.origin = GD_DELIVERY;
                url = expected;
                page::request_page(site.origin, &url)?
            } else {
                page::content(response)?
            }
        } else {
            page::request_page(SITE.origin, &url)?
        };
        let first = controls::controls(site.family, View::Entry, &url, &body)?;
        let hint = first.name.clone();
        let mut result = Results::default();
        result.add(site, first, "")?;
        if let Some((view, next, scope)) = result.continuation() {
            match page::get_text(site.origin, next) {
                Ok(body) => {
                    // A successful GET can still describe an absent,
                    // ambiguous or changed player. Retain the independent
                    // first-page controls only for this local omission.
                    match controls::controls(site.family, view, next, &body) {
                        Ok(second) => result.add_bound(site, second, &hint, scope)?,
                        Err(Failure::Unavailable | Failure::Stale) if result.has_alternative() => {}
                        Err(other) => return Err(other),
                    }
                }
                Err(Failure::Removed | Failure::Unavailable) if result.has_alternative() => {}
                Err(other) => return Err(other),
            }
        }
        result.finish(request, site)
    }
}
