// SPDX-License-Identifier: Apache-2.0
//! A descriptor only. The reader reviews the media origin before any I/O.
use crate::SITE;
use omnira_regional_video::{routing, web::Result as WebResult};
use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{Capability, Failure, RESOLVE},
    content::{Page, Request},
    protocol::SourceManifest,
    templates::{extractor, media::Edition},
};

#[derive(Default)]
pub struct PublicFile;

impl Source for PublicFile {
    omnira_source_sdk::extractor_catalog!();

    fn manifest(&self) -> SourceManifest {
        SourceManifest {
            id: SITE.source().into(),
            name: SITE.label().into(),
            description: format!("Review one explicitly typed video at {}.", SITE.label()),
            lang: "en".into(),
            version: 1,
            nsfw: false,
            base_urls: vec![SITE.origin().into()],
            supports_latest: false,
        }
    }
}

impl ExtendedSource for PublicFile {
    fn capabilities(&self) -> Vec<Capability> {
        let mut features = extractor::required();
        features.push(RESOLVE.required());
        features
    }

    fn resolve(&self, request: &Request) -> WebResult<Page> {
        let (asset, cursor) = request.extraction()?;
        if cursor.is_some() {
            return Err(Failure::Unsupported);
        }
        let track = SITE.file(asset)?;
        routing::selected(request, Edition::video(), SITE.label(), vec![track])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolving_the_descriptor_never_needs_network_state() {
        assert!(
            PublicFile
                .capabilities()
                .iter()
                .all(|c| !c.id.starts_with("host.http"))
        );
        let track = SITE.file("pd1.webm.Film09").unwrap();
        assert_eq!(track.format.as_deref(), Some("webm"));
        assert_eq!(
            track.url.unwrap(),
            format!("{}/api/file/Film09?download", SITE.origin())
        );
        assert!(!track.cast && !track.download);
        assert!(SITE.file("pd1.video.Film09").is_err());
    }
}
