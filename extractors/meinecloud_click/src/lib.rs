// SPDX-License-Identifier: GPL-3.0-or-later
//! MeineCloudClickExtractor.getUrl — only the public mirror list is fetched.
#[path = "../../mediafire_public/src/page.rs"]
mod page;
pub mod reference;

use omnira_regional_video::{
    routing,
    web::{Result, field, rows},
};
use omnira_source_sdk::{
    ExtendedSource, Source,
    capabilities::{Capability, Failure, HTML_ROWS, RESOLVE, UTILITIES},
    content::{Page, Request},
    protocol::SourceManifest,
    templates::extractor,
};
use reference::{ID, NAME, ORIGIN, Part};

#[derive(Default)]
struct MeineCloud;
omnira_source_sdk::export_extended_source!(MeineCloud);

impl Source for MeineCloud {
    omnira_source_sdk::extractor_catalog!();

    fn manifest(&self) -> SourceManifest {
        SourceManifest {
            id: ID.into(),
            name: NAME.into(),
            lang: "de".into(),
            version: 1,
            nsfw: false,
            base_urls: vec![ORIGIN.into()],
            supports_latest: false,
            description: "Öffentliche Wiedergabequellen eines ausgewählten Films oder einer Folge."
                .into(),
        }
    }
}

impl ExtendedSource for MeineCloud {
    fn capabilities(&self) -> Vec<Capability> {
        let mut features = extractor::required();
        features.extend([
            RESOLVE.required(),
            UTILITIES.required(),
            HTML_ROWS.required(),
            routing::ROUTING.optional(),
            routing::CHOICES.optional(),
        ]);
        features
    }

    fn resolve(&self, request: &Request) -> Result<Page> {
        let (key, cursor) = request.extraction()?;
        if cursor.is_some() || !routing::ROUTING.supported() {
            return Err(Failure::Unsupported);
        }
        let (part, url) = Part::page(key)?;
        let html = page::request_page(ORIGIN, &url)?;
        let gates = concat!(
            "form input[type=password],.paywall,[itemprop=isAccessibleForFree][content=false],",
            "._player-mirrors[data-adult],._player-mirrors[data-nsfw],._player-mirrors[data-requires-login]"
        );
        if !rows(&html, gates, &[("", "class")], 1)?.is_empty() {
            return Err(Failure::Permission);
        }
        let selector = film_controls::public_control(
            "._player-mirrors li[data-link]:not(.ad):not(:is(.ad,.trailer,.preview) *)",
        );
        let mut choices = Vec::new();
        for row in rows(
            &html,
            &selector,
            &[("", "data-link"), ("", ""), ("", "title"), ("", "class")],
            64,
        )? {
            let Some(url) = field(&row, 0) else { continue };
            let hint = row[1..]
                .iter()
                .flatten()
                .map(String::as_str)
                .collect::<Vec<_>>()
                .join(" ");
            // ExtractorApi.fixUrl accepts protocol-relative public links.
            // A relative link on MeineCloud itself cannot create a second relay.
            if url.starts_with("//") && url.len() <= 506 {
                part.offer_player(&mut choices, &hint, &format!("https:{url}"));
            } else {
                part.offer_player(&mut choices, &hint, url);
            }
        }
        routing::selected(request, part.edition(), NAME, choices)
    }
}

#[cfg(test)]
mod tests;
