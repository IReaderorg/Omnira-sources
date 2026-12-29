// SPDX-License-Identifier: GPL-3.0-or-later
//! A switch hides a specific built-in from an index. It never authorizes
//! anything. On older hosts the declared baseline remains unchanged.
use super::routing::provider_key;
use omnira_source_sdk::{
    capabilities::{Failure, Feature},
    content::Work,
    host::settings,
    preferences::{Field, Schema},
};
use std::collections::BTreeSet;

pub const PLAYBACK_SWITCHES: Feature = Feature::new("host.playback_switches", 1);

/// The label describes hiding this server, e.g. "Hide public video server".
/// Keep the provider key stable across label and translation changes.
#[derive(Clone, Copy)]
pub struct ServerSwitch {
    pub provider: &'static str,
    pub label: &'static str,
}

impl ServerSwitch {
    fn key(self) -> String {
        format!("catalog.hide_{}", self.provider)
    }
}

/// Add switches to an existing versioned schema without changing the
/// version, replacing other preferences or importing legacy aliases.
pub fn add_server_switches(schema: &mut Schema, switches: &[ServerSwitch]) -> Result<(), Failure> {
    if !switches.is_empty() && PLAYBACK_SWITCHES.supported() {
        append(schema, switches)?;
    }
    Ok(())
}

fn append(schema: &mut Schema, switches: &[ServerSwitch]) -> Result<(), Failure> {
    if schema.version == 0 || switches.len() > 32 || schema.items.len() + switches.len() > 64 {
        return Err(Failure::InvalidResponse);
    }
    let mut keys = BTreeSet::new();
    for item in &schema.items {
        keys.insert(item.key.clone());
        keys.extend(item.aliases.iter().cloned());
    }
    let mut pending = Vec::with_capacity(switches.len());
    for entry in switches {
        let key = entry.key();
        if !provider_key(entry.provider)
            || !keys.insert(key.clone())
            || entry.label.trim().is_empty()
            || entry.label.len() > 128
            || entry.label.contains(char::is_control)
        {
            return Err(Failure::InvalidResponse);
        }
        pending.push(Field {
            key,
            kind: "switch".into(),
            label: entry.label.into(),
            defaults: vec!["false".into()],
            ..Field::default()
        });
    }
    schema.items.extend(pending);
    Ok(())
}

/// Project only explicitly edited switches onto a previously validated
/// playback index. No settings are passed through to selected callbacks.
/// An episode with no remaining video choices stays display-only.
pub fn apply_server_switches(work: &mut Work, switches: &[ServerSwitch]) -> Result<(), Failure> {
    if !switches.is_empty() && PLAYBACK_SWITCHES.supported() {
        apply(work, switches, settings::get)?;
    }
    Ok(())
}

fn apply(
    work: &mut Work,
    switches: &[ServerSwitch],
    read: impl Fn(&str) -> Option<String>,
) -> Result<(), Failure> {
    if switches.len() > 32 || switches.iter().any(|s| !provider_key(s.provider)) {
        return Err(Failure::InvalidResponse);
    }
    let hidden: BTreeSet<_> = switches
        .iter()
        .filter(|s| read(&s.key()).as_deref() == Some("true"))
        .map(|s| s.provider)
        .collect();
    if hidden.is_empty() {
        return Ok(());
    }
    for part in &mut work.parts {
        part.segments.retain_mut(|segment| {
            let previous = segment.tracks.len();
            segment.tracks.retain(|track| {
                !track
                    .deferred_key
                    .as_deref()
                    .and_then(|key| key.strip_prefix("links.v1.builtin."))
                    .and_then(|tail| tail.split_once('.'))
                    .is_some_and(|(key, _)| hidden.contains(key))
            });
            segment.tracks.len() == previous
                || segment.tracks.iter().any(|track| track.kind == "video")
        });
    }
    for provider in hidden {
        for field in ["provider", "context", "exchange"] {
            work.metadata
                .remove(&format!("omnira.playback.{field}.{provider}"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use omnira_source_sdk::{content::Track, templates::media::Edition};

    const HIDE: ServerSwitch = ServerSwitch {
        provider: "public",
        label: "Hide public server",
    };

    #[test]
    fn versioned_switches_are_atomic_and_opt_in() {
        let mut schema = Schema {
            version: 3,
            items: vec![],
        };
        assert!(append(&mut schema, &[HIDE, HIDE]).is_err());
        assert!(schema.items.is_empty());
        append(&mut schema, &[HIDE]).unwrap();
        assert_eq!(schema.version, 3);
        assert_eq!(schema.items[0].key, "catalog.hide_public");
        assert_eq!(schema.items[0].defaults, ["false"]);
        assert!(schema.items[0].aliases.is_empty());
    }

    #[test]
    fn hiding_one_provider_preserves_parts_and_separate_extractor_offers() {
        let edition = Edition::series();
        let offer =
            Track::playback_server("public", "video", "Public", "builtin.public.s.E2.field")
                .unwrap();
        let independent = Track::deferred(
            "other",
            "video",
            "Other",
            "extract/org.example.test/v2".into(),
        );
        let first = edition.segment("first", vec![offer.clone()]);
        let second = edition.segment("second", vec![offer, independent]);
        let mut work = edition.work(
            "field",
            "Field",
            vec![
                edition.part("E1", "First", vec![first]),
                edition.part("E2", "Second", vec![second]),
            ],
        );
        apply(&mut work, &[HIDE], |_| Some("1".into())).unwrap();
        assert_eq!(work.parts[1].segments[0].tracks.len(), 2);
        apply(&mut work, &[HIDE], |_| Some("true".into())).unwrap();
        assert!(work.parts[0].segments.is_empty());
        assert_eq!(work.parts[1].segments[0].tracks.len(), 1);
        assert_eq!(work.parts[1].segments[0].tracks[0].key, "other");
    }
}
