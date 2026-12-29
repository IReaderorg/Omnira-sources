// SPDX-License-Identifier: Apache-2.0
//! One anonymous GET of the selected public item. The guest never
//! requests a manifest, video or caption, or adopts a redirected origin.
use crate::{SITE, page::request_page};
use omnira_regional_video::{players, routing, web::Result};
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
            description: format!("Read the selected public {} file list and timed text.", SITE.name),
            lang: "en".into(),
            version: 1,
            nsfw: false,
            base_urls: vec![SITE.origin.into()],
            supports_latest: false,
        }
    }
}

impl ExtendedSource for VisiblePlayer {
    fn capabilities(&self) -> Vec<Capability> {
        let mut capabilities = extractor::required();
        capabilities.extend([RESOLVE.required(), UTILITIES.required(), HTML_ROWS.required()]);
        capabilities
    }

    fn resolve(&self, request: &Request) -> Result<Page> {
        let (item, cursor) = request.extraction()?;
        if cursor.is_some() {
            return Err(Failure::Unsupported);
        }
        let url = SITE.page(item)?;
        let body = request_page(SITE.origin, &url)?;
        let scope = players::page_scope(&body)?;
        let tracks = players::tracks(SITE.origin, SITE.name, players::Layout::Jw, scope, &body)?;
        routing::selected(request, Edition::video(), SITE.name, tracks)
    }
}
