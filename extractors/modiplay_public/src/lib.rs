// SPDX-License-Identifier: GPL-3.0-or-later
//! CineStream and MovieFox register Modiplay as a selected server relay.
mod controls;
#[path = "../../hubcloud_mov/src/reference.rs"]
pub mod files;
#[path = "../../mediafire_public/src/page.rs"]
mod page;
#[path = "../../sendnow_public/src/routes.rs"]
pub mod services;

use omnira_regional_video::{players::MODIPLAY as SITE, routing, web::Result as WebResult};
use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{Capability, Failure, HTML_ROWS, RESOLVE, UTILITIES},
    content::{Page, Request},
    protocol::SourceManifest,
    templates::{extractor, media::Edition},
};

#[derive(Default)]
struct Modiplay;

impl Source for Modiplay {
    omnira_source_sdk::extractor_catalog!();

    fn manifest(&self) -> SourceManifest {
        SourceManifest {
            id: SITE.id.into(),
            name: SITE.name.into(),
            lang: "en".into(),
            version: 3,
            nsfw: false,
            base_urls: vec![SITE.origin.into()],
            supports_latest: false,
            description: "Review the listed servers on a selected public Modiplay item.".into(),
        }
    }
}

impl ExtendedSource for Modiplay {
    fn capabilities(&self) -> Vec<Capability> {
        let mut features = extractor::required();
        features.extend([
            RESOLVE.required(), UTILITIES.required(), HTML_ROWS.required(),
            routing::ROUTING.required(), routing::CHOICES.optional(),
        ]);
        features
    }

    fn resolve(&self, request: &Request) -> WebResult<Page> {
        let (asset, cursor) = request.extraction()?;
        if cursor.is_some() {
            return Err(Failure::Unsupported);
        }
        let url = SITE.page(asset)?;
        let body = page::request_page(SITE.origin, &url)?;
        let tracks = controls::choices(&body)?;
        routing::selected(request, Edition::video(), SITE.name, tracks)
    }
}

omnira_source_sdk::export_extended_source!(Modiplay);
