// SPDX-License-Identifier: Apache-2.0
//! Only the selected Moviehab Asia item may initiate its own navigation.
#[path = "../../mediafire_public/src/page.rs"]
mod page;
#[path = "../../jwplayer_public/src/guest.rs"]
mod guest;

use guest::VisiblePlayer;
use omnira_regional_video::players;

const SITE: players::Player = players::MOVIEHAB_ASIA;
omnira_source_sdk::export_extended_source!(VisiblePlayer);

#[cfg(test)]
mod tests {
    use super::*;
    use omnira_source_sdk::ExtendedSource;

    #[test]
    fn context_is_optional_and_has_no_cookie_or_write_grant() {
        let features = VisiblePlayer.capabilities();
        assert!(features.contains(&players::moviehab::CONTEXT.optional()));
        assert!(!features.iter().any(|cap| {
            matches!(cap.id.as_str(), "host.http.cookies" | "host.http.write" | "host.playback_context")
        }));
    }
}
