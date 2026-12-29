// SPDX-License-Identifier: GPL-3.0-or-later
use super::{KEY, PAGES, Site, Targets, article, read};
use europe_video::{Fail, Result, identifier};
use omnira_cloud_video::{
    factory::{self, Choices, Extractor, Selected, PLAYBACK_EDITIONS},
    identity::Kind,
};
use omnira_source_sdk::content::{Page, Request};
use std::collections::BTreeSet;
use video_listings::Selection;

pub(crate) fn refresh<S: Site>(request: &Request, choice: &Selected<'_>) -> Result<Page> {
    let (part_key, encoded) = choice.payload.split_once('.').ok_or(Fail::Permission)?;
    let path = encoded.replace('.', "/");
    let item = Selection {
        work_key: &path,
        part_key,
        episode: choice.kind == Kind::Series,
    };
    let steps = choice.provider == PAGES;
    let mut registrations = S::RESOLVERS.iter().filter(|r| r.key == choice.provider);
    let site = registrations.next().ok_or(Fail::Permission)?;
    if !matches!(choice.provider, KEY | PAGES) || registrations.next().is_some()
        || site.origin != S::ORIGINS[0] || site.exchange.is_some()
        || !article(&path) || !identifier(part_key) || !(site.supports)(item)
    {
        return Err(Fail::Permission);
    }
    let mut choices = Choices::new(request, choice)?;
    let mixed = factory::mixed_supported();
    let routing = mixed || factory::EXTRACTOR_ROUTING.supported();
    let (_, mut targets) = read::<S>(&path, Some(part_key), routing, steps)?;
    let mut target = targets.remove(part_key).ok_or(Fail::Stale)?;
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
        choices.extractor(
            track.edition.as_deref().unwrap_or("renditions"),
            Extractor::Host(host),
            &track.key,
            &track.label,
            asset,
            track.expires_at,
        )?;
    }
    Ok(())
}
