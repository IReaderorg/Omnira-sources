// SPDX-License-Identifier: GPL-3.0-or-later
//! ProjectFreeTV/PrimeSrc call loadExtractor on a returned URL in CSX.
//! Here a selected server may propose one independently reviewed public
//! player. No returned URL is ever fetched by CineStream.
use super::{primesrc, projectfreetv};
use omnira_regional_video::routing;
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request, Track},
    host::settings,
    templates::{media::Edition, playback::Links},
};

#[path = "../../../../../../../../extractors/sendnow_public/src/routes.rs"]
mod registered;
#[path = "../../../../../../../../extractors/mediafire_public/src/reference.rs"]
mod mediafire;

fn proposal(url: &str) -> Option<Track> {
    use registered::Service;
    if url.len() > 512 || url.contains(['?', '#', '%', '\\'])
        || !url.starts_with("https://") || super::anizone::preview(url)
    {
        return None;
    }
    if let Some(asset) = mediafire::asset(url) {
        let page = mediafire::selected(&asset).ok()?;
        if page.page != url || page.id.is_empty()
            || page.name.is_some_and(|n| !mediafire::permitted_name(n))
        {
            return None;
        }
        let mut track = Track::extracted(
            "mediafire", "video", mediafire::LABEL, mediafire::SERVICE, &asset,
        ).ok()?;
        track.server = Some(mediafire::LABEL.into());
        track.seekable = true;
        return Some(track);
    }
    let site = registered::km_route(url).or_else(|| {
        [Service::Vidoza, Service::Videzz, Service::FourShared].into_iter()
            .find(|svc| svc.code(url).is_some())
    })?;
    let track = site.proposed(url).ok()?;
    let key = track.deferred_key.as_deref()?.rsplit('/').next()?;
    // This dispatcher accepts the exact published embed, not a conversion
    // between a file listing, a download, a share or a different hostname.
    (site.page(key).ok()? == url).then_some(track)
}

#[derive(Default)]
pub(super) struct Fallback {
    first: Option<Track>,
    conflict: bool,
}

impl Fallback {
    pub(super) fn consider(&mut self, url: &str) {
        if self.conflict { return; }
        let Some(next) = proposal(url) else { return };
        match &self.first {
            None => self.first = Some(next),
            Some(first) if first.deferred_key == next.deferred_key => {}
            Some(_) => self.conflict = true,
        }
    }

    pub(super) fn unique(self) -> Result<Track, Failure> {
        if self.conflict { return Err(Failure::Unavailable); }
        self.first.ok_or(Failure::Unavailable)
    }
}

// The existing direct-only caller must not report success for a handoff.
pub(super) fn direct(selected: Option<Track>) -> Result<(), Failure> {
    if selected.is_some() { Err(Failure::Unavailable) } else { Ok(()) }
}

/// Called after the standard registry has validated steps and the handle.
/// The normal direct route remains available on hosts without routing v1.
pub(crate) fn selected(
    request: &Request,
    provider: &str,
    kind: &str,
    id: &str,
    edition: Edition<'_>,
) -> Result<Page, Failure> {
    if request.cursor.is_some() { return Err(Failure::Stale); }
    if settings::get("playback.provider").as_deref() != Some(provider)
        || !request.playback_links()?.is_some_and(|h| h.strip_prefix("builtin.")
            .and_then(|v| v.split_once('.')).is_some_and(|(k, _)| k == provider))
    {
        return Err(Failure::Permission);
    }
    let mut links = Links::default();
    let handoff = match provider {
        projectfreetv::KEY => projectfreetv::routed(kind, id, &mut links),
        primesrc::KEY => primesrc::routed(kind, id, &mut links),
        _ => return Err(Failure::Unsupported),
    }?;
    match handoff {
        None => {
            let segment = links.segment(edition, "renditions")?;
            let part = edition.part("selection", "CineStream", vec![segment]);
            Ok(edition.work(&request.work_key, "CineStream", vec![part]).into())
        }
        Some(track) => routing::handoff(request, edition, track),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_public_link_is_a_single_choice_but_conflicting_hosts_are_not() {
        let mut one = Fallback::default();
        for _ in 0..2 { one.consider("https://vidoza.net/embed-UnitCase1.html"); }
        let t = one.unique().unwrap();
        assert_eq!(t.deferred_key.as_deref(), Some("extract/org.omnira.en.vidozapublic/public1.UnitCase1"));
        assert!(t.url.is_none() && !t.download && !t.cast);

        let mut two = Fallback::default();
        two.consider("https://vidoza.net/embed-UnitCase1.html");
        two.consider("https://videzz.net/embed-UnitCase1.html");
        assert!(two.unique().is_err());
    }

    #[test]
    fn rejects_foreign_queries_private_files_and_rewritten_player_addresses() {
        for url in [
            "https://send.now.invalid/Unit01", "https://vikingfile.com/f/Unit01?ref=123",
            "http://one.kmcloud.lol/s/Unit01", "https://www.mediafire.com/file/Unit01/trailer.mp4/file",
            "https://www.4shared.com/file/Unit01", "https://player.example.org/embed-UnitCase1.html",
        ] {
            assert!(proposal(url).is_none());
        }
    }
}
