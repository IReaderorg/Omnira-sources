// SPDX-License-Identifier: Apache-2.0
//! KMCloud has an independent origin, installation, and extractor grant.
#[path = "../../mediafire_public/src/page.rs"]
mod page;
#[path = "../../sendnow_public/src/player.rs"]
mod player;
#[path = "../../sendnow_public/src/routes.rs"]
pub mod routes;

use player::PublicService;

const SITE: routes::Service = routes::Service::KmCloud;
omnira_source_sdk::export_extended_source!(PublicService);

#[cfg(test)]
mod tests {
    use super::*;
    use omnira_source_sdk::{ExtendedSource, capabilities::Feature};

    #[test]
    fn scoped_watch_navigation_is_optional_and_never_requests_cookies() {
        let capabilities = PublicService.capabilities();
        assert!(capabilities.contains(&Feature::new("host.extractor_context", 1).optional()));
        assert!(
            !capabilities
                .iter()
                .any(|item| item.id == "host.http.cookies"
                    || item.id == "host.http.write"
                    || item.id == "host.playback_context")
        );
    }
}
