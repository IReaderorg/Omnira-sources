// SPDX-License-Identifier: GPL-3.0-or-later
//! Results of a single reviewed provider lookup. Group names and track
//! keys are stable public identifiers chosen by the guest, never array
//! positions or temporary URLs. The host still reviews each route.

use super::{
    Extractor, Selected,
    routing::{EXTRACTOR_ROUTING, opaque, same_selection},
};
use crate::{identity::Kind, renditions};
use omnira_source_sdk::{
    capabilities::{Failure, Feature},
    content::{Page, Request, Segment, Track},
    templates::playback::Links,
};

pub const EXTRACTOR_CHOICES: Feature = Feature::new("host.extractor_choices", 1);
pub const PLAYBACK_EDITIONS: Feature = Feature::new("host.playback_editions", 1);
const MAX_GROUPS: usize = 3;
const MAX_TRACKS: usize = 64;
const MAX_EXTRACTORS: usize = 16;

pub fn mixed_supported() -> bool {
    EXTRACTOR_ROUTING.supported() && EXTRACTOR_CHOICES.supported()
}

fn label_valid(label: &str) -> bool {
    !label.trim().is_empty() && label.len() <= 256 && !label.contains(char::is_control)
}

fn direct_valid(track: &Track) -> bool {
    matches!(track.kind.as_str(), "video" | "subtitle")
        && track.deferred_key.is_none()
        && track
            .url
            .as_deref()
            .and_then(renditions::candidate)
            .is_some()
        && !track.cast
        && !track.download
}

/// Assemble direct renditions, associated captions and installed extractor
/// options for this exact selected built-in. No service, continuation, or
/// other request can be substituted at finish time.
pub struct Choices<'a> {
    request: &'a Request,
    kind: Kind,
    groups: Vec<Segment>,
    count: usize,
    deferred: usize,
}

impl<'a> Choices<'a> {
    pub fn new(request: &'a Request, choice: &Selected<'_>) -> Result<Self, Failure> {
        same_selection(request, choice)?;
        if request.cursor.is_some() {
            return Err(Failure::Unsupported);
        }
        Ok(Self {
            request,
            kind: choice.kind,
            groups: Vec::new(),
            count: 0,
            deferred: 0,
        })
    }

    /// Preserve every field of the direct callback, including expiry and
    /// language. This is a shape check only, never an origin approval.
    pub fn direct(&mut self, group: &str, mut track: Track) -> Result<bool, Failure> {
        if !direct_valid(&track) {
            return Err(Failure::Permission);
        }
        super::clear::normalize(&mut track)?;
        self.insert(group, track)
    }

    /// For a provider that publishes multiple files through one endpoint,
    /// bind the public file ID and quality/role before height-only fields
    /// are normalized. Call direct instead for existing unique track keys.
    pub fn direct_variant(
        &mut self,
        group: &str,
        mut track: Track,
        file: &str,
        role: Option<&str>,
    ) -> Result<bool, Failure> {
        if !opaque(file)
            || role.is_some_and(|name| !opaque(name))
            || track.edition.as_deref().is_some_and(|cut| cut != group)
        {
            return Err(Failure::InvalidResponse);
        }
        let id = super::publication::variant(&track, Some(file), role);
        track.key.push_str(&format!("-v{id:016x}"));
        self.direct(group, track)
    }

    /// Import a completed SDK collector. Failure leaves prior results
    /// intact and cannot append half a rendition or caption group.
    pub fn links(&mut self, group: &str, links: Links) -> Result<usize, Failure> {
        self.import(group, links, false)
    }

    /// Independent SDK collectors may use the same local caption or
    /// quality keys. Scope those keys by a stable, provider-defined cut
    /// without changing labels, times, language, track order or URLs.
    pub fn edition_links(&mut self, group: &str, links: Links) -> Result<usize, Failure> {
        self.import(group, links, true)
    }

    fn import(&mut self, group: &str, links: Links, scoped: bool) -> Result<usize, Failure> {
        if !opaque(group) {
            return Err(Failure::InvalidResponse);
        }
        let segment = links.segment(self.kind.edition(), group)?;
        if segment.tracks.len() > MAX_TRACKS {
            return Err(Failure::InvalidResponse);
        }
        let mut pending = Self {
            request: self.request,
            kind: self.kind,
            groups: self.groups.clone(),
            count: self.count,
            deferred: self.deferred,
        };
        for mut track in segment.tracks {
            if scoped {
                track.key = format!("{group}.{}", track.key);
            }
            pending.direct(group, track)?;
        }
        let added = pending.count - self.count;
        *self = pending;
        Ok(added)
    }

    /// Pass only a file identifier from the freshly matched episode and
    /// edition. Always use the same key for the same server and file.
    pub fn extractor(
        &mut self,
        group: &str,
        target: Extractor<'_>,
        key: &str,
        label: &str,
        file: &str,
        expires_at: Option<u64>,
    ) -> Result<bool, Failure> {
        if !opaque(key) || !label_valid(label) {
            return Err(Failure::InvalidResponse);
        }
        let mut track = Track::deferred(key, "video", label, target.reference(file)?);
        track.expires_at = expires_at;
        self.insert(group, track)
    }

    /// Keep the original identity and metadata of a freshly reviewed
    /// referral. The separately matched target and public file ID must
    /// reconstruct its exact handle. No direct URL can be imported here.
    pub fn referral(
        &mut self,
        group: &str,
        target: Extractor<'_>,
        file: &str,
        track: &Track,
    ) -> Result<bool, Failure> {
        let reference = target.reference(file)?;
        if track.kind != "video"
            || track.url.is_some()
            || track.cast
            || track.download
            || track.deferred_key.as_deref() != Some(reference.as_str())
            || track.edition.as_deref().is_some_and(|cut| cut != group)
        {
            return Err(Failure::Permission);
        }
        self.insert(group, track.clone())
    }

    fn insert(&mut self, group: &str, mut track: Track) -> Result<bool, Failure> {
        super::publication::restrict(&mut track, None)?;
        if !opaque(group)
            || group == "selection"
            || !opaque(&track.key)
            || matches!(track.key.as_str(), "selection" | "handoff")
            || track.key == group
            || !label_valid(&track.label)
        {
            return Err(Failure::InvalidResponse);
        }
        for existing in &self.groups {
            if existing.key == track.key {
                return Err(Failure::InvalidResponse);
            }
            for saved in &existing.tracks {
                if saved.key == group {
                    return Err(Failure::InvalidResponse);
                }
                let same_reference =
                    track.deferred_key.is_some() && saved.deferred_key == track.deferred_key;
                if saved.key == track.key || same_reference {
                    // A repeated callback must agree on the original
                    // identity and metadata. Conflicts never replace it.
                    if existing.key == group && equivalent(saved, &track)? {
                        return Ok(false);
                    }
                    return Err(Failure::InvalidResponse);
                }
            }
        }
        let deferred = track.deferred_key.is_some();
        if self.count == MAX_TRACKS || (deferred && self.deferred == MAX_EXTRACTORS) {
            return Err(Failure::InvalidResponse);
        }
        if let Some(existing) = self.groups.iter_mut().find(|item| item.key == group) {
            existing.tracks.push(track);
        } else {
            if self.groups.len() == MAX_GROUPS {
                return Err(Failure::InvalidResponse);
            }
            self.groups
                .push(self.kind.edition().segment(group, vec![track]));
        }
        self.count += 1;
        self.deferred += usize::from(deferred);
        Ok(true)
    }

    /// Negotiate only the features used by the assembled result. Never
    /// discard a user's server choices to fit an older host. A guest may
    /// select a direct-only lookup first if mixed_supported() is false.
    pub fn finish(self, title: &str) -> Result<Page, Failure> {
        self.assemble(title, Feature::supported)
    }

    /// Apply a response-wide end only after checking its start and end
    /// against the publisher response. A narrower file expiry always wins.
    pub fn finish_until(mut self, title: &str, deadline: Option<u64>) -> Result<Page, Failure> {
        self.limit(deadline)?;
        self.finish(title)
    }

    fn limit(&mut self, deadline: Option<u64>) -> Result<(), Failure> {
        for track in self.groups.iter_mut().flat_map(|group| &mut group.tracks) {
            super::publication::restrict(track, deadline)?;
        }
        Ok(())
    }

    fn assemble(
        mut self,
        title: &str,
        supported: impl Fn(Feature) -> bool,
    ) -> Result<Page, Failure> {
        if !label_valid(title) {
            return Err(Failure::InvalidResponse);
        }
        if self.groups.is_empty()
            || self
                .groups
                .iter()
                .any(|group| !group.tracks.iter().any(|track| track.kind == "video"))
        {
            return Err(Failure::Unavailable);
        }
        if (self.deferred > 0 && !supported(EXTRACTOR_ROUTING))
            || (self.deferred > 0 && self.count > 1 && !supported(EXTRACTOR_CHOICES))
            || (self.groups.len() > 1 && !supported(PLAYBACK_EDITIONS))
        {
            return Err(Failure::Unsupported);
        }
        let edition = self.kind.edition();
        let title = if self.deferred == 1 && self.count == 1 {
            self.groups[0].key = "handoff".into();
            self.groups[0].tracks[0].label.clone()
        } else {
            title.to_owned()
        };
        let part = edition.part("selection", &title, self.groups);
        Ok(edition
            .work(&self.request.work_key, &title, vec![part])
            .into())
    }
}

// SDK 0.1.1 Track does not implement PartialEq. Compare the full wire
// representation on a key collision so new optional fields participate too.
fn equivalent(a: &Track, b: &Track) -> Result<bool, Failure> {
    let wire = |track: &Track| serde_json::to_vec(track).map_err(|_| Failure::InvalidResponse);
    Ok(wire(a)? == wire(b)?)
}

#[cfg(test)]
#[path = "choice_cases.rs"]
mod cases;
