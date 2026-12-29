// SPDX-License-Identifier: Apache-2.0
//! Only the exact public players registered in Cloudstream's
//! ExtractorApi. No followRedirect requests, page parsing or host aliases.
use omnira_source_sdk::content::Track;

#[path = "../../../../../../extractors/sendnow_public/src/routes.rs"]
pub mod services;

pub use services::public_player_origin as named;

pub fn frame(url: &str) -> Option<Track> {
    if url.len() > 220 || url.contains(['?', '@', '#', '%', '\\']) {
        return None;
    }
    services::public_player(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keep_the_literal_server_even_when_a_path_is_unsupported() {
        let frame_url = "https://desustream.me/odvip/Quiet07";
        let track = frame(frame_url).expect("registered identity");
        assert_eq!(
            track.deferred_key.as_deref(),
            Some("extract/org.omnira.en.desustreamme/player1.odvip.p.Quiet07"),
        );
        assert!(named("https://desustream.me/other/watch.mp4"));
        assert!(frame("https://desustream.me/other/watch.mp4").is_none());
        assert!(frame("https://desustream.me/odvip/Quiet07?next=1").is_none());
        assert!(!named("https://desustream.me.example/odvip/Quiet07"));
    }
}
