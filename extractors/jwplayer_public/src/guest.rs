// SPDX-License-Identifier: Apache-2.0
//! A selected public item, plus at most one approved same-origin metadata
//! request. A returned Location never grants another navigation.
use crate::{SITE, page::request_page};
use omnira_regional_video::{players, routing, web::Result as WebResult};
use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{Capability, Failure, HTML_ROWS, RESOLVE, UTILITIES},
    content::{Page, Request},
    protocol::SourceManifest,
    templates::{extractor, media::Edition},
};

#[derive(Default)]
pub struct VisiblePlayer;

impl Source for VisiblePlayer {
    omnira_source_sdk::extractor_catalog!();

    fn manifest(&self) -> SourceManifest {
        SourceManifest {
            id: SITE.id.into(),
            name: SITE.name.into(),
            description: if [players::GUPLOAD, players::VIDS, players::SEEN, players::EMTURBOVID]
                .contains(&SITE)
            {
                format!("Review the file on one selected public {} player.", SITE.name)
            } else if [players::VOXZER, players::TAU_VIDEO].contains(&SITE) {
                format!("Review the public video list for a selected {} item.", SITE.name)
            } else {
                format!("Read the selected public {} file list and timed text.", SITE.name)
            },
            lang: "en".into(),
            version: 2,
            nsfw: false,
            base_urls: vec![SITE.origin.into()],
            supports_latest: false,
        }
    }
}

impl ExtendedSource for VisiblePlayer {
    fn capabilities(&self) -> Vec<Capability> {
        let mut capabilities = extractor::required();
        capabilities.push(RESOLVE.required());
        if SITE != players::TAU_VIDEO {
            capabilities.extend([UTILITIES.required(), HTML_ROWS.required()]);
        }
        if players::moviehab::handles(SITE) || SITE == players::VOXZER {
            capabilities.push(players::CONTEXT.optional());
        }
        capabilities
    }

    fn resolve(&self, request: &Request) -> WebResult<Page> {
        let (item, cursor) = request.extraction()?;
        if cursor.is_some() {
            return Err(Failure::Unsupported);
        }
        let url = SITE.page(item)?;
        if SITE == players::TAU_VIDEO {
            let tracks = players::lists::tau_video(&url, request_page)?;
            return routing::selected(request, Edition::video(), SITE.name, tracks);
        }
        if SITE == players::VOXZER && !players::CONTEXT.supported() {
            return Err(Failure::Unavailable);
        }
        let body = request_page(SITE.origin, &url)?;
        let tracks = if SITE == players::USERVIDEO {
            players::uservideo::listed(&url, &body, request_page)?
        } else if SITE == players::VOXZER {
            players::lists::voxzer(&url, &body, request_page)?
        } else if players::moviehab::handles(SITE) {
            players::moviehab::listed(SITE, &url, &body, |next| {
                // The host alone derives context from the preceding successful
                // GET. No cookies, copied headers, or cross-site continuation.
                if !players::moviehab::CONTEXT.supported() {
                    return Err(Failure::Unavailable);
                }
                let reply = crate::page::response(SITE.origin, next)?;
                if !matches!(reply.status, 301 | 302 | 303 | 307 | 308) {
                    crate::page::content(reply)?;
                    return Err(Failure::Unavailable);
                }
                let mut locations = reply.headers.iter()
                    .filter(|(name, _)| name.eq_ignore_ascii_case("location"));
                let (_, target) = locations.next().ok_or(Failure::Permission)?;
                if locations.next().is_some() {
                    return Err(Failure::Permission);
                }
                Ok(target.to_owned())
            })?
        } else {
            SITE.listed(&url, &body)?
        };
        routing::selected(request, Edition::video(), SITE.name, tracks)
    }
}
