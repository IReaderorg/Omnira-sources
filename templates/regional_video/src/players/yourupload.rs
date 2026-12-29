// SPDX-License-Identifier: Apache-2.0
//! The declared file on a single public Yourupload player. Never run
//! expressions, follow another host or synthesize the player's Referer.
use super::{
    YOURUPLOAD, declarations,
    literal::{self, Layout},
    page_scope, renditions,
};
use crate::{
    episode, media,
    web::{self, Result},
};
use omnira_source_sdk::{capabilities::Failure, content::Track};

fn options(text: &str, scope: episode::Coordinates, height: Option<u32>) -> Result<Vec<Track>> {
    let Some((name, value)) = text.split_once('=') else {
        return Err(Failure::Unavailable);
    };
    if name.trim() != "var jwplayerOptions" || !value.trim_start().starts_with('{') {
        return Err(Failure::Unavailable);
    }
    let mut config = literal::parse(text, Layout::Goodstream)?;
    if config.video.len() != 1 || config.video[0].text("file").is_none() {
        return Err(Failure::Unavailable);
    }
    config.fallback_height = height;
    renditions::collect(
        YOURUPLOAD.origin,
        YOURUPLOAD.name,
        Layout::Goodstream,
        scope,
        config,
    )
}

pub(super) fn listed(body: &str) -> Result<Vec<Track>> {
    let scope = page_scope(body)?;
    let titles = web::rows(body, "title", &[("", "")], 2)?;
    let height = match titles.as_slice() {
        [] => None,
        [title] => web::field(title, 0).and_then(media::quality),
        _ => return Err(Failure::InvalidResponse),
    };
    let scripts = declarations(body)?;
    let mut choices = scripts
        .iter()
        .filter_map(|r| web::field(r, 0))
        .filter(|s| s.starts_with("var jwplayerOptions"));
    let script = choices.next().ok_or(Failure::Unavailable)?;
    if choices.next().is_some() {
        return Err(Failure::InvalidResponse);
    }
    options(script, scope, height)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_quality_is_a_hint_only_for_the_declared_public_file() {
        let src = "var jwplayerOptions = {file:'https://stream.example.org/main.mp4'};";
        let tracks = options(src, (None, None), Some(720)).expect("public literal");
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].label, "720p");
        let file = src.replace("main.mp4", "main.1080p.mp4");
        assert_eq!(
            options(&file, (None, None), Some(720)).expect("explicit quality")[0].label,
            "1080p"
        );
        assert!(
            options(
                "var jwplayerOptions = {file: makeUrl()}",
                (None, None),
                None
            )
            .is_err()
        );
        assert!(options(&src.replace("jwplayerOptions", "other"), (None, None), None).is_err());
    }
}
