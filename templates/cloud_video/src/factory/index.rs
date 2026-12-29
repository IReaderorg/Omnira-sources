// SPDX-License-Identifier: GPL-3.0-or-later
use super::{
    catalog::relative_key,
    routing::{host_name, opaque, provider_key},
};
use crate::identity::{Episode, Ids, Kind};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{MetadataValue, Page, Request, Track, Work},
    templates::media::season,
};
use std::collections::{BTreeMap, BTreeSet};

pub fn catalog_work(key: &str, title: &str, kind: Kind, ids: &Ids) -> Result<Work, Failure> {
    relative_key(key)?;
    if title.trim().is_empty() || title.len() > 512 || title.contains(char::is_control) {
        return Err(Failure::InvalidResponse);
    }
    let mut work = Work::playback_catalog(key, kind.as_str(), title);
    work.external_ids = ids.external_ids();
    Ok(work)
}

/// A single eligible, built-in server. Construct these only from the
/// provider's own registered rules and a scoped public catalog response.
/// The payload is an opaque, stable source identifier, never a location.
#[derive(Clone, Copy)]
pub struct Server<'a> {
    pub provider: &'a str,
    pub label: &'a str,
    pub origin: &'a str,
    pub payload: &'a str,
}

impl Server<'_> {
    pub fn track(self, kind: Kind) -> Result<Track, Failure> {
        self.route(kind, false)
    }

    pub fn stepped_track(self, kind: Kind) -> Result<Track, Failure> {
        self.route(kind, true)
    }

    fn route(self, kind: Kind, stepped: bool) -> Result<Track, Failure> {
        if !provider_key(self.provider)
            || !self.origin.strip_prefix("https://").is_some_and(host_name)
            || !opaque(self.payload)
            || self.label.trim().is_empty()
            || self.label.len() > 256
            || self.label.contains(char::is_control)
        {
            return Err(Failure::InvalidResponse);
        }
        if stepped && !super::PLAYBACK_STEPS.supported() {
            return Err(Failure::Unsupported);
        }
        let prefix = if stepped { "steps." } else { "" };
        Track::playback_server(
            self.provider,
            "video",
            self.label,
            &format!(
                "builtin.{}.{prefix}{}.{}",
                self.provider,
                kind.as_str(),
                self.payload
            ),
        )
    }
}

/// One index page. Preserve source part keys across renumbering and include
/// every referenced season on each page. No selection triggers an HTTP call.
pub struct Index {
    kind: Kind,
    work: Work,
    handles: BTreeSet<String>,
    film: bool,
}

impl Index {
    pub fn new(key: &str, title: &str, kind: Kind, ids: &Ids) -> Result<Self, Failure> {
        Self::from_work(catalog_work(key, title, kind, ids)?)
    }

    /// Preserve aliases, external IDs, language and other public metadata from
    /// the same offline work. Do not accept pre-populated playback choices.
    pub fn from_work(mut work: Work) -> Result<Self, Failure> {
        relative_key(&work.key)?;
        let kind = match work.kind.as_str() {
            "movie" => Kind::Movie,
            "series" => Kind::Series,
            "anime" => Kind::Anime,
            _ => return Err(Failure::Unsupported),
        };
        if !work.parts.is_empty()
            || !work.collections.is_empty()
            || work.title.trim().is_empty()
            || work.title.len() > 512
            || work.title.contains(char::is_control)
            || work
                .metadata
                .keys()
                .any(|key| key.starts_with("omnira.playback."))
        {
            return Err(Failure::InvalidResponse);
        }
        work.metadata.remove("omnira.playback");
        Ok(Self {
            kind,
            work,
            handles: BTreeSet::new(),
            film: false,
        })
    }

    /// Add one eligible part, validating every choice before mutation.
    /// Leave blocked providers out and retain any independent valid ones.
    pub fn push(
        &mut self,
        key: &str,
        title: &str,
        episode: Episode,
        servers: &[Server<'_>],
    ) -> Result<(), Failure> {
        self.push_with_steps(key, title, episode, servers, |_, _, _| false)
    }

    /// Reuse the resolver's precise provider rule. Filter unavailable
    /// stepped-only offers before indexing on a host without this feature.
    pub fn push_with_steps(
        &mut self,
        key: &str,
        title: &str,
        episode: Episode,
        servers: &[Server<'_>],
        requires_steps: impl Fn(&str, Kind, &str) -> bool,
    ) -> Result<(), Failure> {
        episode.validate(self.kind)?;
        relative_key(key)?;
        if self.work.parts.len() >= 256
            || title.trim().is_empty()
            || title.len() > 512
            || self.work.parts.iter().any(|part| part.key == key)
            || servers.len() > 128
            || self.handles.len() + servers.len() > 1024
            || self.film
            || (episode == Episode::Movie && !self.work.parts.is_empty())
        {
            return Err(Failure::InvalidResponse);
        }
        if servers.is_empty() {
            return Err(Failure::Unavailable);
        }
        let mut tracks = Vec::with_capacity(servers.len());
        let mut metadata = BTreeMap::new();
        let mut handles = BTreeSet::new();
        for server in servers {
            let stepped = requires_steps(server.provider, self.kind, server.payload);
            let track = server.route(self.kind, stepped)?;
            let handle = track
                .deferred_key
                .as_deref()
                .ok_or(Failure::InvalidResponse)?;
            let field = format!("omnira.playback.provider.{}", server.provider);
            if self.handles.contains(handle)
                || !handles.insert(handle.to_owned())
                || metadata.contains_key(&field)
                || self.work.metadata.get(&field).is_some_and(|m| {
                    m.values.get("origin").map(String::as_str) != Some(server.origin)
                })
            {
                return Err(Failure::InvalidResponse);
            }
            metadata.insert(
                field,
                MetadataValue {
                    version: 1,
                    values: BTreeMap::from([("origin".to_owned(), server.origin.to_owned())]),
                },
            );
            tracks.push(track);
        }
        let edition = self.kind.edition();
        let segment = edition.segment("main", tracks);
        let mut part = edition.part(key, title, vec![segment]);
        part.number = episode.number().map(|n| n.to_string());
        if let Episode::Season { season: n, .. } = episode {
            let collection_key = format!("season.{n}");
            if !self
                .work
                .collections
                .iter()
                .any(|s| s.key == collection_key)
            {
                let name = if n == 0 {
                    "Specials".to_owned()
                } else {
                    format!("Season {n}")
                };
                self.work
                    .collections
                    .push(season(&collection_key, &name, Some(n)));
            }
            part.collection_key = Some(collection_key);
        }
        self.film = episode == Episode::Movie;
        self.work.metadata.extend(metadata);
        self.handles.extend(handles);
        self.work.parts.push(part);
        Ok(())
    }

    pub fn finish(self, next_cursor: Option<String>) -> Result<Page, Failure> {
        let page = Page {
            work: self.work,
            next_cursor,
        };
        let request = Request {
            work_key: page.work.key.clone(),
            ..Request::default()
        };
        validate(&request, &page)?;
        Ok(page)
    }
}

/// Common shape checks also apply to a custom episodes implementation.
/// More specialized rights, edition and provider checks remain with the host.
pub(super) fn validate(request: &Request, page: &Page) -> Result<(), Failure> {
    if page.work.key != request.work_key
        || page.work.title.trim().is_empty()
        || !matches!(page.work.kind.as_str(), "movie" | "series" | "anime")
        || page.work.parts.len() > 256
        || page.next_cursor.as_deref().is_some_and(|c| {
            c.is_empty()
                || c.len() > 256
                || c.contains("://")
                || c.contains(char::is_control)
                || Some(c) == request.cursor.as_deref()
        })
    {
        return Err(Failure::InvalidResponse);
    }
    if page.work.parts.is_empty() {
        return Err(Failure::Unavailable);
    }
    let mut parts = BTreeSet::new();
    let mut count = 0usize;
    for part in &page.work.parts {
        relative_key(&part.key)?;
        if !parts.insert(&part.key) || part.title.trim().is_empty() || part.segments.is_empty() {
            return Err(Failure::InvalidResponse);
        }
        for segment in &part.segments {
            if segment.kind != "video" || segment.tracks.is_empty() {
                return Err(Failure::InvalidResponse);
            }
            for track in &segment.tracks {
                count += 1;
                if count > 1024
                    || track.url.is_some()
                    || track
                        .deferred_key
                        .as_deref()
                        .is_none_or(|k| !k.starts_with("links.v1.") && !k.starts_with("extract/"))
                {
                    return Err(Failure::Permission);
                }
            }
        }
    }
    Ok(())
}
