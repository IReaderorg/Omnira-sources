// SPDX-License-Identifier: GPL-3.0-or-later
use super::{KEY, PAGES, Site, Targets, read};
use europe_video::{Fail, Result};
use omnira_cloud_video::factory::{self, Choices, Extractor, PLAYBACK_EDITIONS};
use omnira_source_sdk::content::{Page, Request};
use std::collections::BTreeSet;
use video_listings::{Resolver, Selection};

pub(crate) fn refresh<S: Site>(
    request: &Request,
    site: &Resolver,
    item: Selection<'_>,
) -> Result<Page> {
    if !matches!(site.key, KEY | PAGES) || site.origin != S::ORIGINS[0] || site.exchange.is_some() {
        return Err(Fail::Permission);
    }
    let steps = site.key == PAGES;
    item.require_selection(request, site, steps)?;
    let choice = factory::selected_listing(request, steps)?;
    let mut choices = Choices::new(request, &choice)?;
    let mixed = factory::mixed_supported();
    let routing = mixed || factory::EXTRACTOR_ROUTING.supported();
    let (_, mut targets) = read::<S>(item.work_key, Some(item.part_key), routing, steps)?;
    let mut target = targets.remove(item.part_key).ok_or(Fail::Stale)?;
    if target.overflow {
        return Err(Fail::InvalidResponse);
    }
    // A direct fallback is independent of the pre-indexed extractors. An
    // older host cannot replace several refreshed mirrors with its first.
    if !mixed && target.has_video() {
        target.extractors.clear();
    }
    collect(&mut choices, target, PLAYBACK_EDITIONS.supported())?;
    choices.finish(site.label)
}

fn collect(choices: &mut Choices<'_>, target: Targets, editions: bool) -> Result<()> {
    let cuts: BTreeSet<String> = target.media.iter().chain(&target.extractors)
        .filter(|t| t.kind == "video")
        .map(|t| t.edition.clone().unwrap_or_else(|| "renditions".into()))
        .collect();
    if cuts.is_empty() {
        return Err(Fail::Unavailable);
    }
    if cuts.len() > 1 && !editions {
        return Err(Fail::Unsupported);
    }
    for track in target.media {
        let cut = match (&track.edition, track.kind.as_str()) {
            (Some(cut), _) => cut.clone(),
            (None, "subtitle") if cuts.len() == 1 => {
                cuts.first().cloned().ok_or(Fail::Unavailable)?
            }
            // No evidence that an unscoped subtitle belongs to any
            // particular cut. Do not silently attach it to every edition.
            (None, "subtitle") => continue,
            _ => "renditions".into(),
        };
        if cuts.contains(&cut) {
            choices.direct(&cut, track)?;
        }
    }
    for track in target.extractors {
        let (host, asset) = track.deferred_key.as_deref()
            .and_then(|value| value.strip_prefix("extract/host/"))
            .and_then(|tail| tail.split_once('/')).ok_or(Fail::InvalidResponse)?;
        if !target.reviewed.contains(&track.key) {
            return Err(Fail::Permission);
        }
        choices.referral(
            track.edition.as_deref().unwrap_or("renditions"),
            Extractor::Host(host),
            asset,
            &track,
        )?;
    }
    Ok(())
}
