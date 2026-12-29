// SPDX-License-Identifier: Apache-2.0
//! Explicit named-site routes and generic public iframe registration are
//! distinct. The catalog never requests or lends its grant to another site.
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


// Only literal player controls. A signed or credential-bound row may
// advertise a real-looking URL and still require a different callback.
pub fn controls(body: &str, selector: &str, field: &'static str) -> Result<Vec<Row>> {
    let visible = format!(
        "{selector}{}:not([data-signed]):not([data-token]):not([data-auth]):not([data-secure-url])\
         :not([data-premium]):not([data-protected]):not([data-locked]):not([data-referrer])\
         :not([disabled]):not([aria-hidden=true]):not([srcdoc]):not(.paid)",
        arabic::PUBLIC,
    );
    let rows = web::rows(body, &visible, &[
        ("", field), ("", "label"), ("", ""), ("", "type"), ("", "hreflang"),
        ("", "srclang"), ("", "data-quality"), ("", "title"), ("strong", ""),
        ("", "data-expiry"), ("", "data-expires"), ("", "data-expires-at"), ("", "expires"),
    ], 64)?;
    Ok(rows.into_iter().filter_map(control).collect())
}

fn control(row: Row) -> Option<Row> {
    let raw = web::field(&row, 0)?;
    let label = [1, 6, 7, 8].into_iter().find_map(|i| web::field(&row, i));
    let hint = web::field(&row, 2);
    if label.into_iter().chain(hint).any(|s| arabic::blocked(s)
        || s.to_ascii_lowercase().split(|c: char| !c.is_alphanumeric())
            .any(|word| matches!(word, "vip" | "premium" | "private" | "locked")))
    {
        return None;
    }
    let mut end = None;
    for value in row.iter().skip(9).flatten() {
        let n = value.parse::<u64>().ok()?;
        if !(1..=253_402_300_799).contains(&n) || n.to_string() != *value { return None; }
        end = Some(end.map_or(n, |old: u64| old.min(n)));
    }
    let mime = web::field(&row, 3).filter(|s| !s.eq_ignore_ascii_case("button"));
    let mut file = [Some(raw), label, hint, mime, web::field(&row, 4), web::field(&row, 5)]
        .into_iter().map(|s| s.map(str::to_owned)).collect::<Row>();
    file.push(end.map(|n| n.to_string()));
    Some(file)
}

fn expiry(row: &Row) -> Option<u64> {
    if row.len() != 7 { return None; }
    web::field(row, 6)?.parse().ok()
}

fn known(url: &str) -> bool {
    routes::public_player_origin(url) || [mediafire::BASE, Service::FourShared.origin(), Service::KoramaUp.origin()]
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

pub fn choose(req: &Request, edition: Edition<'_>, page: &str, files: Vec<Row>,
              allowed: &[Service]) -> Result<Page> {
    selected(req, edition, page, files, |url| approved(url, allowed))
}

// Only for providers that explicitly delegate to Cloudstream's general
// extractor registry. Preserve the listed site *and* its exact page.
pub fn registered(req: &Request, edition: Edition<'_>, page: &str, files: Vec<Row>) -> Result<Page> {
    selected(req, edition, page, files, |url| {
        if routes::public_player_origin(url) {
            Ok(routes::public_player_for(url,edition))
        } else {
            approved(url, &[])
        }
    })
}

fn selected(req: &Request, edition: Edition<'_>, page: &str, mut files: Vec<Row>,
            resolve: impl Fn(&str) -> Result<Option<Track>>) -> Result<Page> {
    if files.len() > 128 { return Err(Failure::InvalidResponse); }
    files.retain(clean);
    let (services, files): (Vec<_>,Vec<_>) = files.into_iter().partition(|row|
        web::field(row,0).is_some_and(known));
    let mut deadlines = BTreeMap::<String, u64>::new();
    for row in &files {
        if let Some(end) = expiry(row)
            && let Some(url) = web::field(row, 0).and_then(|v| web::direct_url(page, v))
        {
            deadlines.entry(url).and_modify(|old| *old = (*old).min(end)).or_insert(end);
        }
    }
    let mut links = Links::default();
    let has_files = arabic::collect(page, &files, &mut links)?;
    let mut choices = BTreeMap::new();
    if routing::ROUTING.supported() {
        for row in services {
            let Some(url) = web::field(&row,0) else { continue };
            let Some(mut next) = resolve(url)? else { continue };
            let key = next.deferred_key.clone().ok_or(Failure::InvalidResponse)?;
            let label = [1,2].into_iter().filter_map(|i| web::field(&row,i))
                .collect::<Vec<_>>().join(" ");
            omnira_regional_video::media::describe_choice(&mut next, &label, "Multi Audio");
            let track = choices.entry(key).or_insert(next);
            track.expires_at = track.expires_at.into_iter().chain(expiry(&row)).min();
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
    for track in &mut tracks {
        if let Some(end) = track.url.as_ref().and_then(|v| deadlines.get(v)) {
            track.expires_at = Some(track.expires_at.unwrap_or(*end).min(*end));
        }
    }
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
    fn public_controls_keep_the_shortest_expiry_and_reject_unknown_time_formats() {
        let mut row = vec![None; 13];
        row[0] = Some("https://media.example.org/show.webm".into());
        row[9] = Some("2100000000".into());
        row[10] = Some("2000000000".into());
        assert_eq!(expiry(&control(row.clone()).unwrap()), Some(2_000_000_000));
        row[11] = Some("today".into());
        assert!(control(row.clone()).is_none());
        row[11] = None;
        row[7] = Some("Private".into());
        assert!(control(row).is_none());
    }

    #[test]
    fn named_approval_does_not_grant_a_different_registered_site() {
        let url = "https://desustream.me/odchan/River007";
        assert!(known(url));
        assert!(routes::public_player(url).is_some());
        assert!(approved(url, &[Service::Vidoza]).expect("named").is_none());
        assert!(known("https://desustream.me/no/direct.mp4"));
        assert!(routes::public_player("https://desustream.me/no/direct.mp4").is_none());
    }

    #[test]
    fn exact_public_korama_page_is_only_an_egydead_choice() {
        let listed = "https://koramaup.com/Film908.html";
        assert!(known(listed));
        assert!(approved(listed,&[Service::Vidoza]).unwrap().is_none());
        let track = approved(listed,&[Service::KoramaUp]).unwrap().unwrap();
        assert_eq!(track.deferred_key.as_deref(),
            Some("extract/org.omnira.en.koramauppublic/relay1.h.Film908"));
        assert!(track.url.is_none() && !track.cast && !track.download);
    }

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
