// SPDX-License-Identifier: Apache-2.0
//! Only explicit public iframe and player controls on the selected page.
//! Resolution of a frame is a second, separately approved operation.
#[path = "../../../../multi/id/indomax/src/player_reference.rs"]
pub mod reference;

use omnira_regional_video::{
    media, routing,
    web::{self, Result, Web},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request, Track},
    templates::{media::Edition, playback::Links},
};

pub fn add(tracks: &mut Vec<Track>, url: &str, label: &str) {
    if let Some(mut track) = reference::frame(url) {
        if tracks.iter().any(|t| t.deferred_key == track.deferred_key) {
            return;
        }
        media::describe_choice(&mut track, label, "Multi Audio");
        tracks.push(track);
    }
}

// A data-src and a literal src are alternatives on one control, not two
// server identities. Do not follow a conflicting or scripted control.
fn candidate(row: &web::Row) -> Option<&str> {
    if row.iter().skip(12).any(Option::is_some) { return None; }
    let mut sources = (0..9).filter_map(|i| web::field(row, i))
        .filter(|s| *s != "about:blank");
    let url = sources.next()?;
    sources.all(|other| other == url).then_some(url)
}

pub fn selected<T: Web>(
    req: &Request,
    edition: Edition<'_>,
    target: &str,
    controls: &[&str],
) -> Result<Page> {
    if req.extraction()?.1.is_some() { return Err(Failure::Permission); }
    let page = format!("{}/{target}", T::BASE);
    let html = web::fetch::<T>(&page)?;
    let mut links = Links::default();
    let mut tracks = match T::resolve(&page, &html, &mut links)
        .and_then(|_| links.segment(edition, "renditions"))
    {
        Ok(main) => main.tracks,
        Err(Failure::Unavailable) => Vec::new(),
        Err(reason) => return Err(reason),
    };
    if routing::ROUTING.supported() {
        let safe = ":not([hidden]):not(.trailer):not(.ad):not([srcdoc])";
        let selector = controls.iter().map(|prefix| format!("{prefix}{safe}"))
            .collect::<Vec<_>>().join(", ");
        for row in web::rows(&html, &selector, &[
            ("", "src"), ("", "data-src"), ("", "data-lazy-src"), ("", "data-url"),
            ("", "data-embed"), ("", "data-embed-url"), ("", "data-server-url"),
            ("", "data-player-url"), ("", "data-link"),
            ("", "title"), ("", "data-quality"), ("", "data-server-name"),
            ("", "data-drm"), ("", "data-encrypted"), ("", "data-license"), ("", "data-premium"),
        ], 64)? {
            let Some(url) = candidate(&row) else { continue };
            let label = (9..12).filter_map(|i| web::field(&row, i))
                .collect::<Vec<_>>().join(" ");
            add(&mut tracks, url, &label);
        }
    }
    routing::selected(req, edition, T::NAME, tracks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_public_reference_per_mirror_even_when_buttons_repeat() {
        let mut tracks = vec![];
        for url in [
            "https://vidoza.net/embed-Example01.html",
            "https://videzz.net/embed-Example01.html",
            "https://vidoza.net/embed-Example01.html",
            "https://vidoza.net/embed-Example02.html?other=1",
            "https://videzz.net.other.example/embed-Example01.html",
        ] {
            add(&mut tracks, url, "720p");
        }
        assert_eq!(tracks.len(), 2);
        assert_ne!(tracks[0].key, tracks[1].key);
        assert_eq!(tracks[0].label, "Vidoza 720p");
        assert!(tracks.iter().all(|t| t.url.is_none() && !t.cast && !t.download));
        let row = vec![Some("about:blank".into()), Some("public".into())];
        assert_eq!(candidate(&row), Some("public"));
        let ambiguous = vec![Some("left".into()), Some("right".into())];
        assert_eq!(candidate(&ambiguous), None);
    }
}
