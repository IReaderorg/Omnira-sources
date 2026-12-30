// SPDX-License-Identifier: GPL-3.0-or-later
//! Only the generic public-iframe branch of AnimeYTX.loadLinks.
#[path = "../../../../../../extractors/mediafire_public/src/reference.rs"]
pub mod mediafire;
#[path = "../../../../../../extractors/sendnow_public/src/routes.rs"]
pub mod routes;

use super::{Anime, safe};
use omnira_regional_video::{
    episode, media, routing,
    web::{Result, Web, field, rows},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request, Track},
    templates::media::Edition,
};
use std::collections::BTreeSet;

fn choice(url: &str, label: &str, number: Option<u32>, edition: Edition<'_>) -> Option<Track> {
    if !url.starts_with("https://")
        || !safe(url)
        || !safe(label)
        || url.contains(['?', '#', '%', '@', '\\'])
        || !episode::agrees((None, number), &[episode::filename(url), label])
    {
        return None;
    }
    let mut track = if let Some(asset) = mediafire::asset(url) {
        let file = mediafire::selected(&asset).ok()?;
        if file.page != url
            || file
                .name
                .is_some_and(|name| !episode::agrees((None, number), &[name]))
        {
            return None;
        }
        let mut track = Track::extracted(
            &format!("mf-{}", file.id),
            "video",
            mediafire::LABEL,
            mediafire::SERVICE,
            &asset,
        )
        .ok()?;
        track.server = Some(mediafire::LABEL.into());
        track.seekable = true;
        track
    } else {
        routes::public_player_for(url, edition)?
    };
    media::describe_choice(&mut track, label, "Multi Audio");
    let text = label.to_lowercase();
    let words = text.split(|ch: char| !ch.is_alphanumeric());
    if words
        .clone()
        .any(|s| matches!(s, "sub" | "subtitulado" | "subtítulos"))
    {
        track.edition = Some("Subtitulado".into());
        if track.language.as_deref() == Some("es") {
            track.language = None;
        }
    } else if track.edition.is_none() && track.language.is_none() {
        let latino = words.clone().any(|s| s == "latino");
        let cast = words.clone().any(|s| s == "castellano");
        if latino != cast {
            track.edition = Some(if latino { "Latino" } else { "Castellano" }.into());
            track.language = Some(if latino { "es-419" } else { "es-ES" }.into());
        }
    }
    Some(track)
}

pub(super) fn selected(
    req: &Request,
    edition: Edition<'_>,
    html: &str,
    number: Option<u32>,
) -> Result<Page> {
    let visible = concat!(
        "iframe:not([srcdoc]):not([hidden]):not([aria-hidden=true]):not([disabled]):not([onclick])",
        ":not([data-token]):not([data-auth]):not([data-locked]):not([data-protected]):not([data-signed])",
        ":not([data-premium]):not([data-key]):not([data-headers]):not([data-cookie]):not([data-referrer])",
        ":not([data-referer]):not([data-drm]):not([data-license]):not([data-encrypted]):not([data-expires])",
        ":not(.ad):not(.trailer):not(.preview)"
    );
    let mut tracks = Vec::new();
    let mut seen = BTreeSet::new();
    for row in rows(
        html,
        visible,
        &[
            ("", "data-src"),
            ("", "src"),
            ("", "title"),
            ("", "aria-label"),
            ("", "class"),
        ],
        64,
    )? {
        let lazy = field(&row, 0);
        let src = field(&row, 1).filter(|s| *s != "about:blank");
        if (lazy.is_some() && src.is_some() && lazy != src)
            || field(&row, 4).is_some_and(|v| !safe(v))
        {
            continue;
        }
        let Some(url) = lazy.or(src) else {
            continue;
        };
        let hint = field(&row, 2)
            .or_else(|| field(&row, 3))
            .unwrap_or_default();
        if let Some(track) = choice(url, hint, number, edition)
            && seen.insert(track.key.clone())
        {
            tracks.push(track);
        }
    }
    if tracks.is_empty() {
        return Err(Failure::Unavailable);
    }
    routing::selected(req, edition, Anime::NAME, tracks)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_foreign_episode_or_implicit_download() {
        let accept = |url: &str| choice(url, "Latino 720p", Some(3), Edition::anime());
        let file = accept("https://www.mediafire.com/file/River003/Rio.E03.mp4/file")
            .expect("public file");
        assert_eq!(file.language.as_deref(), Some("es-419"));
        assert!(file.url.is_none() && !file.download && !file.cast);
        for rejected in [
            "https://www.mediafire.com/file/River003/Rio.E04.mp4/file",
            "https://www.mediafire.com/file/River003?key=fixture",
            "https://mytsumi.com/embed/example",
            "https://example.org/rio.mp4",
        ] {
            assert!(accept(rejected).is_none());
        }
    }
}
