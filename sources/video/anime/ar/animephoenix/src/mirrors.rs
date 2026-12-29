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

fn add(
    tracks: &mut Vec<Track>, url: &str, label: &str, edition: Edition<'_>, end: Option<u64>,
) {
    if let Some(mut track) = reference::frame_for(url, edition) {
        if let Some(old) = tracks.iter_mut().find(|t| t.deferred_key == track.deferred_key) {
            old.expires_at = old.expires_at.into_iter().chain(end).min();
            return;
        }
        media::describe_choice(&mut track, label, "Multi Audio");
        track.expires_at = end;
        tracks.push(track);
    }
}

pub fn public_control(node: &omnira_source_sdk::host::html::Node) -> bool {
    [
        "hidden", "srcdoc", "onclick", "data-drm", "data-license", "data-encrypted",
        "data-premium", "data-locked", "data-protected", "data-headers", "data-cookie",
        "data-key", "data-referer", "data-referrer", "data-auth", "data-token",
    ].iter().all(|field| node.attr(field).is_none())
        && !node.attr("aria-hidden").is_some_and(|value| value.eq_ignore_ascii_case("true"))
        && !node.attr("class").is_some_and(|names| {
            names.split_whitespace().any(|name| matches!(name, "trailer" | "ad" | "premium" | "locked"))
        })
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
        use omnira_source_sdk::host::html::Node;
        let doc = Node::parse(&html).map_err(|_| Failure::InvalidResponse)?;
        let nodes = doc.select(&controls.join(", ")).map_err(|_| Failure::InvalidResponse)?;
        if nodes.len() > 64 { return Err(Failure::InvalidResponse); }
        for node in nodes {
            if !public_control(&node) { continue; }
            let Some(end) = reference::expiry(&node, None) else { continue };
            let row = [
                "src", "data-src", "data-lazy-src", "data-url", "data-embed", "data-embed-url",
                "data-server-url", "data-player-url", "data-link", "title", "data-quality",
                "data-server-name",
            ].into_iter().map(|field| node.attr(field)).collect::<web::Row>();
            let Some(url) = candidate(&row) else { continue };
            let label = (9..12).filter_map(|i| web::field(&row, i))
                .collect::<Vec<_>>().join(" ");
            add(&mut tracks, url, &label, edition, end);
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
            add(&mut tracks, url, "720p", Edition::anime(), None);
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

    #[test]
    fn anime_server_stays_anime_and_repeated_controls_keep_the_shorter_lifetime() {
        let mut tracks = vec![];
        let csst = "https://csst.online/embed/River07";
        add(&mut tracks, csst, "720p", Edition::movie(), None);
        add(&mut tracks, "https://sendvid.com/embed/River456", "720p", Edition::anime(), None);
        assert!(tracks.is_empty());
        add(&mut tracks, csst, "720p", Edition::anime(), Some(2_100_000_000));
        add(&mut tracks, csst, "720p", Edition::anime(), Some(2_000_000_000));
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].expires_at, Some(2_000_000_000));
        assert_eq!(tracks[0].deferred_key.as_deref(), Some("extract/org.omnira.uk.csst/csst.River07"));
    }
}
