// SPDX-License-Identifier: Apache-2.0
//! Public player controls from cartoonyrepo bfdd4775. A registered
//! iframe is an independent proposal. It is never fetched here.
#[path = "../../../../../../extractors/sendnow_public/src/routes.rs"]
pub mod services;
use omnira_regional_video::{
    media, routing,
    web::{Result, Web},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request, Track},
    templates::{media::Edition, playback::Links},
};

pub fn controls(selectors: &str) -> String {
    const CLEAR: &str = concat!(
        ":not([srcdoc]):not([data-cookie]):not([data-referer]):not([data-key])",
        ":not([data-password]):not([data-premium])"
    );
    selectors
        .split(", ")
        .map(|s| format!("{s}{CLEAR}"))
        .collect::<Vec<_>>()
        .join(", ")
}

#[derive(Default)]
pub struct Choices {
    pub direct: Links,
    mirrors: Vec<Track>,
    typed: Vec<(String, String)>,
}

impl Choices {
    // True also on a malformed URL for a known service. It must not
    // accidentally go to the player as if it were a direct file.
    pub fn registered(&mut self, url: &str, label: Option<&str>) -> bool {
        if !services::public_player_origin(url) {
            return false;
        }
        // These two registrations constrain the work kind. Wait for
        // the approved edition rather than recasting a film as a series.
        if url.len() <= 220
            && !url.contains(['?', '#', '@', '%', '\\'])
            && (url.starts_with("https://sendvid.com/") || url.starts_with("https://csst.online/"))
        {
            if self.typed.len() < 16 && !self.typed.iter().any(|(listed, _)| listed == url) {
                let name = label.filter(|s| s.len() <= 128).unwrap_or_default();
                self.typed.push((url.to_owned(), name.to_owned()));
            }
            return true;
        }
        if self.mirrors.len() < 16
            && let Some(mut track) = services::public_player(url)
            && !self
                .mirrors
                .iter()
                .any(|t| t.deferred_key == track.deferred_key)
        {
            if let Some(name) = label {
                media::describe_choice(&mut track, name, "Multi Audio");
            }
            self.mirrors.push(track);
        }
        true
    }

    fn tracks(mut self, edition: Edition<'_>) -> Result<Vec<Track>> {
        for (url, label) in self.typed {
            if let Some(mut track) = services::public_player_for(&url, edition)
                && !self
                    .mirrors
                    .iter()
                    .any(|old| old.deferred_key == track.deferred_key)
            {
                if self.mirrors.len() >= 16 {
                    return Err(Failure::InvalidResponse);
                }
                media::describe_choice(&mut track, &label, "Multi Audio");
                self.mirrors.push(track);
            }
        }
        let mut tracks = match self.direct.segment(edition, "renditions") {
            Ok(segment) => segment.tracks,
            Err(Failure::Unavailable) => vec![],
            Err(reason) => return Err(reason),
        };
        tracks.retain(|t| !t.url.as_deref().is_some_and(services::public_player_origin));
        if !tracks.iter().any(|t| t.kind == "video") {
            if self.mirrors.is_empty()
                || !routing::ROUTING.supported()
                || self.mirrors.len() > 1 && !routing::CHOICES.supported()
            {
                return Err(Failure::Unavailable);
            }
            // A discarded inline player's captions are not mirror captions.
            tracks.clear();
        }
        tracks.extend(self.mirrors);
        Ok(tracks)
    }

    pub fn available(self, kind: &str) -> Result<()> {
        let edition = match kind {
            "movie" => Edition::movie(),
            "series" => Edition::series(),
            "anime" => Edition::anime(),
            _ => return Err(Failure::Permission),
        };
        self.tracks(edition).map(|_| ())
    }

    pub fn selected<T: Web>(self, request: &Request, edition: Edition<'_>) -> Result<Page> {
        routing::selected(request, edition, T::NAME, self.tracks(edition)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sendvid_is_an_explicit_series_choice_only() {
        let make = || {
            let mut offers = Choices::default();
            assert!(offers.registered("https://sendvid.com/embed/River456", None));
            let file = media::video(
                "https://media.example.org/story.mp4",
                None,
                "River",
                None,
                None,
                None,
                "file",
            )
            .expect("direct MP4 test track");
            offers
                .direct
                .add(file)
                .expect("add direct fallback before selecting a series");
            offers
        };
        let series = make()
            .tracks(Edition::series())
            .expect("series with direct and Sendvid choices");
        assert_eq!(series.len(), 2);
        assert_eq!(
            series[1].deferred_key.as_deref(),
            Some("extract/org.omnira.es.sendvid/e.River456")
        );
        assert_eq!(
            make()
                .tracks(Edition::movie())
                .expect("movie keeps the direct track")
                .len(),
            1
        );
        assert_eq!(
            make()
                .tracks(Edition::anime())
                .expect("anime keeps the direct track")
                .len(),
            1
        );
    }

    #[test]
    fn never_fall_back_to_a_file_for_a_recognized_player_or_lose_direct_video() {
        let mut choices = Choices::default();
        assert!(choices.registered("https://vidoza.net/unsafe.mp4", None));
        assert!(choices.mirrors.is_empty());
        assert!(!choices.registered("https://media.example.org/story.mp4", None));
        let track = media::video(
            "https://media.example.org/story.mp4",
            None,
            "River",
            Some(720),
            None,
            None,
            "one",
        )
        .expect("direct 720p MP4 track");
        choices
            .direct
            .add(track)
            .expect("retain direct video alongside mirrors");
        let video = "https://vidoza.net/embed-River107.html";
        assert!(choices.registered(video, Some("720p")));
        assert!(choices.registered(video, Some("duplicate")));
        assert!(choices.registered("https://videzz.net/embed-River107.html", None));
        let tracks = choices
            .tracks(Edition::movie())
            .expect("direct movie with two distinct mirrors");
        assert_eq!(tracks.len(), 3);
        assert!(tracks[0].url.is_some());
        assert_eq!(tracks[1].label, "Vidoza 720p");
        assert_ne!(tracks[1].deferred_key, tracks[2].deferred_key);
        assert!(tracks.iter().all(|t| !t.cast && !t.download));
    }
}
