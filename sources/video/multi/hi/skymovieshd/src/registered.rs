// SPDX-License-Identifier: Apache-2.0
//! Optional service references for public links on a selected article.
//! Never load a file host from the catalog guest or expand the site grant.
use crate::{Registration, article};
use omnira_regional_video::{
    media, routing,
    web::{Episode, Result, Web},
};
use omnira_source_sdk::{
    content::{Page, Request, Track},
    templates::media::Edition,
};
use std::collections::BTreeSet;

#[path = "../../../../../../extractors/multicloudlinks_com/src/reference.rs"]
mod cloud;
#[path = "../../../../../../extractors/sendnow_public/src/routes.rs"]
pub mod routes;

// Whitelist the shape and origin together. Even when a control labels a
// malformed service URL 'video/mp4', never treat that route as a file.
enum Destination {
    Direct,
    Installed(Option<Box<Track>>),
}

fn destination(source: &str, url: &str) -> Destination {
    use Destination::{Direct, Installed};
    let Some((site, _)) = url
        .strip_prefix("https://")
        .and_then(|tail| tail.split_once('/'))
    else {
        return Installed(None);
    };
    let origin = &url[..8 + site.len()];
    let multi = matches!(source, "katdrama" | "dramaverse" | "skymovieshd");
    let multi2 = matches!(source, "olamovies" | "india4movies");
    let (label, asset) = match site {
        "multicloudlinks.com" if source == "skymovieshd" => {
            ("MultiCloud", cloud::cloud_link(origin, url))
        }
        "new3.multicloudlinks.com" if matches!(source, "mlsbd" | "skymovieshd") => {
            ("MultiCloud", cloud::cloud_link(origin, url))
        }
        "new2.gdflix.cfd" | "new3.gdflix.cfd" | "new4.gdflix.cfd" | "gdflix.vip"
        | "new10.gdflix.io"
            if source == "mlsbd" =>
        {
            ("GDFlix", routing::file_link(origin, url))
        }
        "gdflix.cfd" | "gdflix.dad" | "new9.gdflix.io" | "new10.gdflix.io" if multi => {
            ("GDFlix", routing::file_link(origin, url))
        }
        "hubcloud.club" | "hubcloud.one" | "hubcloud.pw" | "hubcloud.dad" if multi => {
            ("HubCloud", routing::file_link(origin, url))
        }
        "howblogs.xyz" if source == "skymovieshd" => ("HowBlogs", routing::relay_link(origin, url)),
        "goflix.sbs" if source == "katdrama" => ("GoFlix", routing::relay_link(origin, url)),
        "send.now" | "vikingfile.com" | "one.kmcloud.lol" if multi2 => {
            return Installed(routes::km_route(url).and_then(|host| {
                let item = host.proposed(url).ok()?;
                let key = item.deferred_key.as_deref()?.rsplit('/').next()?;
                (host.page(key).ok()? == url).then_some(Box::new(item))
            }));
        }
        "hubcdn.club"
        | "multicloudlinks.com"
        | "hubcloud.mov"
        | "hubcloud.cx"
        | "hubcloud.in"
        | "hubcloud.foo"
        | "gdflix.vip"
            if multi2 =>
        {
            return Installed(routes::km_file(url).map(Box::new));
        }
        _ => return Direct,
    };
    Installed(asset.and_then(|key| {
        routing::by_origin(&format!("{site}-{key}"), label, origin, &key)
            .ok()
            .map(Box::new)
    }))
}

pub fn control(url: &str) -> bool {
    if !url.starts_with('/')
        && let Destination::Installed(item) = destination(Registration::KEY, url)
    {
        return routing::ROUTING.supported() && item.is_some();
    }
    matches!(
        url.rsplit_once('.')
            .map(|(_, s)| s.to_ascii_lowercase())
            .as_deref(),
        Some("m3u8" | "mp4" | "webm" | "vtt" | "srt")
    )
}

fn candidate(url: &str, label: &str, lang: Option<&str>, mime: Option<&str>) -> Option<Track> {
    if label.split(|c: char| !c.is_alphanumeric()).any(|word| {
        matches!(
            word.to_ascii_lowercase().as_str(),
            "paid" | "private" | "members" | "protected" | "encrypted"
        )
    }) {
        return None;
    }
    match destination(Registration::KEY, url) {
        Destination::Direct => article::track(url, label, lang, mime),
        Destination::Installed(Some(mut item))
            if routing::ROUTING.supported()
                && mime.is_none_or(|value| value.eq_ignore_ascii_case("text/html")) =>
        {
            media::describe_choice(&mut item, label, "Multi Audio");
            Some(*item)
        }
        Destination::Installed(_) => None,
    }
}

pub fn episodes(path: &str, html: &str) -> Result<Vec<Episode>> {
    if routing::ROUTING.supported() {
        article::episodes_with(path, html, candidate)
    } else {
        article::episodes(path, html)
    }
}

pub fn select(request: &Request, edition: Edition<'_>, target: &str) -> Result<Page> {
    let items = article::tracks(target, Some(edition.work_kind), candidate)?;
    let mut direct = Vec::new();
    let mut pending = Vec::new();
    let mut seen = BTreeSet::new();
    for track in items {
        if !seen.insert(track.key.clone()) {
            continue;
        }
        if track.deferred_key.is_some() {
            if pending.len() < 16 {
                pending.push(track);
            }
        } else if direct.len() < 64 && (track.kind == "video" || direct.len() < 63) {
            direct.push(track);
        }
    }
    direct.extend(pending);
    routing::selected(request, edition, Registration::NAME, direct)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn service(source: &str, url: &str) -> Option<Box<Track>> {
        match destination(source, url) {
            Destination::Installed(item) => item,
            Destination::Direct => None,
        }
    }

    #[test]
    fn exact_host_and_original_file_shape_are_required() {
        let movie = "https://new4.gdflix.cfd/file/Quiet033";
        let episode = "https://new3.multicloudlinks.com/view/Quiet033";
        assert!(service("mlsbd", movie).is_some());
        assert!(service("skymovieshd", movie).is_none());
        assert!(service("skymovieshd", episode).is_some());
        assert!(service("olamovies", episode).is_none());
        let host = "https://hubcloud.mov/file/Quiet033";
        assert!(service("olamovies", host).is_some());
        assert!(service("dramaverse", host).is_none());
        for url in [
            "https://new4.gdflix.cfd.private.test/file/Quiet033",
            "https://new4.gdflix.cfd/file/token",
            "https://new4.gdflix.cfd/file/Quiet033?auth=1",
            "https://new4.gdflix.cfd/admin/Quiet033",
            "https://new3.multicloudlinks.com/watch/Quiet033",
            "http://new3.multicloudlinks.com/view/Quiet033",
        ] {
            assert!(service("mlsbd", url).is_none());
        }
    }
}
