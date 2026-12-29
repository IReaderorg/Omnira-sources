// SPDX-License-Identifier: Apache-2.0
//! Only the exact public players registered in Cloudstream's
//! ExtractorApi. No followRedirect requests, page parsing or host aliases.
use omnira_source_sdk::{content::Track, host::html::Node, templates::media::Edition};

#[path = "../../../../../../extractors/sendnow_public/src/routes.rs"]
pub mod services;

pub use services::public_player_origin as named;

fn literal(url: &str) -> Option<&str> {
    if url.len() > 220 || url.contains(['?', '@', '#', '%', '\\']) {
        return None;
    }
    Some(url)
}

pub fn frame(url: &str) -> Option<Track> {
    services::public_player(literal(url)?)
}

pub fn frame_for(url: &str, edition: Edition<'_>) -> Option<Track> {
    services::public_player_for(literal(url)?, edition)
}

// A server may shorten the containing player's lifetime, never extend it.
// Accept only absolute Unix seconds. The host checks the clock.
pub fn expiry(node: &Node, parent: Option<u64>) -> Option<Option<u64>> {
    let mut end = parent;
    for attr in ["expires", "data-expiry", "data-expires", "data-expires-at"] {
        if let Some(value) = node.attr(attr) {
            let seconds = value.parse::<u64>().ok()?;
            if !(1..=253_402_300_799).contains(&seconds) || seconds.to_string() != value {
                return None;
            }
            end = Some(end.map_or(seconds, |outer| outer.min(seconds)));
        }
    }
    Some(end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_registered_service_cannot_relabel_the_selected_work() {
        let show = "https://sendvid.com/embed/River456";
        let anime = "https://csst.online/embed/River07";
        assert!(named(show) && named(anime));
        let track = frame_for(show, Edition::series()).expect("Sendvid supports this series frame");
        assert_eq!(
            track.deferred_key.as_deref(),
            Some("extract/org.omnira.es.sendvid/e.River456")
        );
        assert!(frame_for(show, Edition::movie()).is_none());
        assert!(frame_for(show, Edition::anime()).is_none());
        assert!(frame_for(anime, Edition::series()).is_none());
        assert!(frame_for(anime, Edition::anime()).is_some());
        assert!(
            frame_for(
                "https://sendvid.com/embed/River456?alt=1",
                Edition::series()
            )
            .is_none()
        );
    }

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
