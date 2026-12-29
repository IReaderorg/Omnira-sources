// SPDX-License-Identifier: Apache-2.0
//! Public choices shared by the two Arabic guests that explicitly register
//! these services. Never fetch an extractor URL with a catalog grant.
#[path = "../../../../../../extractors/mediafire_public/src/reference.rs"]
pub mod mediafire;
#[path = "../../../../../../extractors/sendnow_public/src/routes.rs"]
pub mod routes;

use crate::{Registration, arabic};
use omnira_regional_video::{
    routing,
    web::{self, Result, Row, Web},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request, Track},
    templates::{media::Edition, playback::Links},
};
use routes::Service;
use std::collections::BTreeMap;


fn known(url: &str) -> bool {
    [mediafire::BASE, Service::FourShared.origin(), Service::Vidoza.origin(), Service::Videzz.origin()]
        .into_iter().any(|base| url.strip_prefix(base).is_some_and(|tail|tail.starts_with('/')))
}

fn approved(url: &str, allowed: &[Service]) -> Result<Option<Track>> {
    if let Some(key) = mediafire::asset(url) {
        let mut choice = Track::extracted("public-file", "video", mediafire::LABEL, mediafire::SERVICE, &key)
            .map_err(|_| Failure::InvalidResponse)?;
        choice.server = Some(mediafire::LABEL.to_owned());
        choice.seekable = true;
        return Ok(Some(choice));
    }
    allowed.iter().find(|service|service.code(url).is_some())
        .map(|s|s.proposed(url)).transpose()
}

fn clean(row: &Row) -> bool {
    let Some(url) = web::field(row,0) else { return false };
    !url.starts_with("//")
        && !url.contains(['?', '#', '@', '%', '\\'])
        && (known(url) || !url.split('/').any(|s| matches!(s.to_ascii_lowercase().as_str(),
            "." | ".." | "embed" | "proxy" | "ads" | "premium" | "login")))
        && !(0..3).filter_map(|i|web::field(row,i)).any(arabic::blocked)
}

pub fn choose(req: &Request, edition: Edition<'_>, page: &str, mut files: Vec<Row>,
              allowed: &[Service]) -> Result<Page> {
    if files.len() > 128 { return Err(Failure::InvalidResponse); }
    files.retain(clean);
    let (services, files): (Vec<_>,Vec<_>) = files.into_iter().partition(|row|
        web::field(row,0).is_some_and(known));
    let mut links = Links::default();
    let has_files = arabic::collect(page, &files, &mut links)?;
    let mut choices = BTreeMap::new();
    if routing::ROUTING.supported() {
        for row in services {
            let Some(url) = web::field(&row,0) else { continue };
            let Some(mut next) = approved(url,allowed)? else { continue };
            let key = next.deferred_key.clone().ok_or(Failure::InvalidResponse)?;
            let quality = [1,2].into_iter().filter_map(|i| web::field(&row,i))
                .find_map(omnira_regional_video::media::quality);
            if let Some(n) = quality { next.label.push_str(&format!(" {n}p")); }
            choices.entry(key).or_insert(next);
        }
    }
    let mut tracks = if has_files {
        links.segment(edition,"renditions")?.tracks
    } else {
        // Links cannot emit a caption-only segment. Carry sidecars when
        // supported alongside an installed player for the same episode.
        let mut captions = BTreeMap::new();
        for row in files {
            if let Some(lang) = web::field(&row,4).or_else(||web::field(&row,5))
                && let Some(url) = web::field(&row,0).and_then(|s|web::direct_url(page,s))
                && let Some(track) = omnira_regional_video::media::caption(&url,lang,web::field(&row,3))
            {
                captions.entry(track.key.clone()).or_insert(track);
            }
        }
        captions.into_values().collect()
    };
    if !has_files && choices.len() == 1 && (tracks.is_empty() || !routing::CHOICES.supported()) {
        let (_,mut track) = choices.pop_first().ok_or(Failure::Unavailable)?;
        if let Some(name) = track.server.as_ref() { track.label.clone_from(name); }
        return routing::handoff(req, edition, track);
    }
    for (resolved,mut track) in choices {
        if track.key == "public-file" {
            // Keep different public files from the same site selectable.
            use std::hash::{DefaultHasher, Hasher};
            let mut id = DefaultHasher::new();
            id.write(resolved.as_bytes());
            track.key = format!("mediafire-{:016x}", id.finish());
        }
        tracks.push(track);
    }
    routing::selected(req, edition, Registration::NAME, tracks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registered_player_choice_requires_the_exact_approved_host_and_shape() {
        let url = "https://vidoza.net/embed-Example01.html";
        let player = approved(url,&[Service::Vidoza]).expect("public URL").expect("identified");
        assert_eq!(player.deferred_key.as_deref(), Some("extract/org.omnira.en.vidozapublic/public1.Example01"));
        assert!(player.url.is_none() && !player.download && !player.cast);
        assert!(approved(url,&[Service::FourShared]).expect("different scope").is_none());
        for input in ["https://vidoza.net.example.org/embed-Example01.html",
                      "https://vidoza.net/embed-Example01.html?user=1",
                      "https://www.mediafire.com/file/Example01/preview.mp4/file"] {
            assert!(approved(input,&[Service::Vidoza]).expect("unavailable").is_none());
        }
    }
}
