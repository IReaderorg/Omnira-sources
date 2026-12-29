// SPDX-License-Identifier: GPL-3.0-or-later
//! One independently installed extractor per exact origin. No transport
//! follows a redirect. No additional file service is contacted here.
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

impl Source for FileService {
    omnira_source_sdk::extractor_catalog!();

    fn manifest(&self) -> SourceManifest {
        SourceManifest {
            id: SITE.source.into(),
            name: SITE.name.into(),
            lang: "en".into(),
            version: 1,
            nsfw: false,
            base_urls: vec![SITE.origin.into()],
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
        let url = SITE.page(key)?;
        if SITE.family == Family::Redirect {
            return redirect(request, page::response(SITE.origin, &url)?);
        }
        let body = page::request_page(SITE.origin, &url)?;
        let first = controls::controls(SITE.family, View::Entry, &url, &body)?;
        let hint = first.name.clone();
        let mut result = Results::default();
        result.add(SITE, first, "")?;
        if let Some((view, next, scope)) = result.continuation() {
            match page::get_text(SITE.origin, next) {
                Ok(body) => {
                    // A successful GET can still describe an absent,
                    // ambiguous or changed player. Retain the independent
                    // first-page controls only for this local omission.
                    match controls::controls(SITE.family, view, next, &body) {
                        Ok(second) => result.add_bound(SITE, second, &hint, scope)?,
                        Err(Failure::Unavailable | Failure::Stale) if result.has_alternative() => {}
                        Err(other) => return Err(other),
                    }
                }
                Err(Failure::Removed | Failure::Unavailable) if result.has_alternative() => {}
                Err(other) => return Err(other),
            }
        }
        result.finish(request, SITE)
    }
}
