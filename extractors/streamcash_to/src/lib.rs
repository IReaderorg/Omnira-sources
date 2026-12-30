// SPDX-License-Identifier: Apache-2.0
//! The registered Streamcash service has a fixed HLS path for an
//! already selected public item. Only the player can review or fetch it.
use omnira_regional_video::{
    media, players::STREAMCASH as SITE, routing, web::Result as WebResult,
};
use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{Capability, Failure, RESOLVE},
    content::{Page, Request, Track},
    protocol::SourceManifest,
    templates::{extractor, media::Edition},
};

#[derive(Default)]
struct Streamcash;

impl Source for Streamcash {
    omnira_source_sdk::extractor_catalog!();

    fn manifest(&self) -> SourceManifest {
        SourceManifest {
            id: SITE.id.into(),
            name: SITE.name.into(),
            description: "Review the HLS playlist for a selected public Streamcash item.".into(),
            lang: "en".into(),
            version: 3,
            nsfw: false,
            base_urls: vec![SITE.origin.into()],
            supports_latest: false,
        }
    }
}

fn manifest_track(asset: &str) -> WebResult<Track> {
    let page = SITE.page(asset)?;
    // Preserve the last segment exactly as the registered getUrl does.
    // The public page grammar already excludes arbitrary paths and queries.
    let id = page
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .ok_or(Failure::Permission)?;
    if !routing::public_id(id.strip_suffix(".html").unwrap_or(id)) {
        return Err(Failure::Permission);
    }
    let url = format!("https://cdn.streamcash.to/videos/{id}/index.m3u8");
    let mut track = media::video(&url, None, SITE.name, None, None, None, "index")
        .ok_or(Failure::InvalidResponse)?;
    track.seekable = true;
    Ok(track)
}

impl ExtendedSource for Streamcash {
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
        routing::selected(
            request,
            Edition::video(),
            SITE.name,
            vec![manifest_track(asset)?],
        )
    }
}

omnira_source_sdk::export_extended_source!(Streamcash);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_selected_item_maps_only_to_its_fixed_playlist_without_network_access() {
        let key = SITE
            .asset("https://streamcash.to/e/River09/")
            .expect("listed item");
        let track = manifest_track(&key).expect("public playlist");
        assert_eq!(
            track.url.as_deref(),
            Some("https://cdn.streamcash.to/videos/River09/index.m3u8")
        );
        assert_eq!(track.format.as_deref(), Some("hls"));
        assert!(track.adaptive && track.seekable && !track.cast && !track.download);
        assert!(
            Streamcash
                .capabilities()
                .iter()
                .all(|item| !item.id.starts_with("host.http"))
        );
        for bad in [
            "player1.e.p.private",
            "player1.e.p.A/B",
            "player1.e.p.River09?p=1",
        ] {
            assert!(manifest_track(bad).is_err());
        }
    }
}
