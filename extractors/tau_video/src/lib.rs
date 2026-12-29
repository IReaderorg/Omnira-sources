// SPDX-License-Identifier: Apache-2.0
//! Only the selected TauVideo player page uses this extractor's host grant.
#[path = "../../mediafire_public/src/page.rs"]
mod page;
#[path = "../../jwplayer_public/src/guest.rs"]
mod guest;

use guest::VisiblePlayer;
use omnira_regional_video::players;

const SITE: players::Player = players::TAU_VIDEO;
omnira_source_sdk::export_extended_source!(VisiblePlayer);

#[cfg(test)]
mod tests {
    use super::*;
    use omnira_source_sdk::ExtendedSource;

    #[test]
    fn anonymous_read_scope_is_specific_to_this_service() {
        let declared = VisiblePlayer.capabilities();
        assert!(!declared.contains(&players::CONTEXT.optional()));
        assert!(!declared.iter().any(|c| {
            matches!(c.id.as_str(), "host.http.cookies" | "host.http.write" | "host.playback_context")
        }));
    }
}
