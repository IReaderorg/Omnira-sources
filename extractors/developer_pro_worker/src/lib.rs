// SPDX-License-Identifier: Apache-2.0
//! One already selected public AnimeDay item. No client emulation or
//! forwarding of a target URL, token, cookie, redirect or header.
#[path = "../../mediafire_public/src/reference.rs"]
mod mediafire;
#[path = "../../mediafire_public/src/page.rs"]
mod page;
#[path = "../../sendnow_public/src/routes.rs"]
pub mod services;
mod list;

use omnira_regional_video::{players::cloud_worker as site, routing, web::Result as WebResult};
use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{Capability, Failure, RESOLVE},
    content::{Page, Request},
    protocol::SourceManifest,
    templates::{extractor, media::Edition},
};

#[derive(Default)]
struct CloudWorker;

impl Source for CloudWorker {
    omnira_source_sdk::extractor_catalog!();

    fn manifest(&self) -> SourceManifest {
        SourceManifest {
            id: site::SERVICE.into(),
            name: site::LABEL.into(),
            description: "Review the available files for a selected public CloudWorker item.".into(),
            lang: "en".into(),
            version: 1,
            nsfw: false,
            base_urls: vec![site::ORIGIN.into()],
            supports_latest: false,
        }
    }
}

impl ExtendedSource for CloudWorker {
    fn capabilities(&self) -> Vec<Capability> {
        let mut features = extractor::required();
        features.extend([RESOLVE.required(), routing::ROUTING.optional(), routing::CHOICES.optional()]);
        features
    }

    fn resolve(&self, request: &Request) -> WebResult<Page> {
        let (asset, cursor) = request.extraction()?;
        if cursor.is_some() {
            return Err(Failure::Unsupported);
        }
        let url = site::page(asset)?;
        let body = page::content(page::response(site::ORIGIN, &url)?)?;
        routing::selected(request, Edition::video(), site::LABEL, list::choices(&body)?)
    }
}

omnira_source_sdk::export_extended_source!(CloudWorker);
