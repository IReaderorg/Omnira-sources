// SPDX-License-Identifier: Apache-2.0
//! Route only an individual file advertised on the selected article.
//! No origin matching by suffix, service lookup or implicit media grant.
use crate::{Registration, article};
use omnira_regional_video::{
    media, routing,
    web::{Result, Web},
};
use omnira_source_sdk::{
    content::{Page, Request, Track},
    templates::media::Edition,
};
use std::collections::BTreeSet;

pub(super) fn restricted(label: &str) -> bool {
    label.split(|c: char| !c.is_ascii_alphanumeric()).any(|w| {
        matches!(
            w,
            "private"
                | "members"
                | "paid"
                | "encrypted"
                | "protected"
                | "premium"
                | "locked"
                | "login"
                | "subscribe"
                | "password"
                | "token"
                | "drm"
        )
    })
}

fn service(url: &str) -> Option<(&'static str, &'static str)> {
    match url.strip_prefix("https://")?.split_once('/')?.0 {
        "hubcloud.ist" => Some(("https://hubcloud.ist", "HubCloud")),
        "hubdrive.pics" => Some(("https://hubdrive.pics", "HubDrive")),
        "hblinks.lol" => Some(("https://hblinks.lol", "HBLinks")),
        _ => None,
    }
}

fn proposal(url: &str) -> Option<Track> {
    let (origin, name) = service(url)?;
    let asset = if name == "HBLinks" {
        routing::relay_link(origin, url)?
    } else {
        routing::file_link(origin, url)?
    };
    routing::by_origin(&format!("{name}-{asset}"), name, origin, &asset).ok()
}

pub(super) fn control(href: &str, label: &str) -> bool {
    if service(href).is_some() {
        return routing::ROUTING.supported() && proposal(href).is_some();
    }
    href.ends_with(".m3u8") && (label.contains("watch") || label.contains("player"))
}

pub(super) fn candidate(
    url: &str,
    label: &str,
    lang: Option<&str>,
    mime: Option<&str>,
) -> Option<Track> {
    if service(url).is_none() {
        return article::track(url, label, lang, mime);
    }
    if !routing::ROUTING.supported() || mime.is_some_and(|v| !v.eq_ignore_ascii_case("text/html")) {
        return None;
    }
    let mut item = proposal(url)?;
    media::describe_choice(&mut item, label, "Multi Audio");
    Some(item)
}

pub(super) fn select(request: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
    let mut items = article::tracks(target, Some(edition.work_kind), candidate)?;
    let mut seen = BTreeSet::new();
    items.retain(|item| seen.insert(item.key.clone()));
    items.sort_by_key(|item| item.deferred_key.is_some());
    items.truncate(64);
    routing::selected(request, edition, Registration::NAME, items)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_public_file_only() {
        for (url, expected) in [
            (
                "https://hubcloud.ist/video/River_09",
                "extract/host/hubcloud.ist/csx1.video.River_09",
            ),
            (
                "https://hubdrive.pics/file/River_09",
                "extract/host/hubdrive.pics/csx1.file.River_09",
            ),
            (
                "https://hblinks.lol/River_09",
                "extract/host/hblinks.lol/relay1.p.River_09",
            ),
        ] {
            let track = proposal(url).expect("recognized public reference");
            assert_eq!(track.deferred_key.as_deref(), Some(expected));
            assert!(track.url.is_none() && !track.download && !track.cast);
        }
        for url in [
            "https://hubcloud.ist.example.org/video/River_09",
            "https://hubdrive.pics/file/token",
            "https://hblinks.lol/River_09?key=example",
            "https://hubcloud.ist/video/one/two",
            "http://hubdrive.pics/file/River_09",
        ] {
            assert!(proposal(url).is_none());
        }
    }
}
