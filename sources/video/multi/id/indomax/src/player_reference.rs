// SPDX-License-Identifier: Apache-2.0
//! Only the exact public players registered in Cloudstream's
//! ExtractorApi. No followRedirect requests, page parsing or host aliases.
use omnira_source_sdk::content::Track;

#[path = "../../../../../../extractors/sendnow_public/src/routes.rs"]
pub mod services;

use services::Service;

pub fn frame(url: &str) -> Option<Track> {
    if url.len() > 220 || url.contains(['?', '@', '#', '%', '\\']) {
        return None;
    }
    [Service::Vidoza, Service::Videzz].into_iter().find_map(|site| {
        let track = site.proposed(url).ok()?;
        let asset = track.deferred_key.as_deref()?.rsplit('/').next()?;
        (site.page(asset).ok()? == url).then_some(track)
    })
}

pub fn named(url: &str) -> bool {
    [Service::Vidoza, Service::Videzz].into_iter()
        .any(|s| url.strip_prefix(s.origin()).is_some_and(|v| v.starts_with('/')))
}
