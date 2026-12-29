// SPDX-License-Identifier: GPL-3.0-or-later
//! Explicit publisher lookups. A candidate site is a separate selectable
//! server, never a fallback origin to try on denial.
use super::{Fail, Result, Service, clear, https, identifier, text};
use omnira_source_sdk::{
    content::{MetadataValue, Page, Request, Track, Work},
    templates::{
        media::Edition,
        playback::{self, Links},
    },
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy)]
pub struct Server {
    pub key: &'static str,
    pub label: &'static str,
    pub origin: &'static str,
    pub supports: fn(&str, bool) -> bool,
    pub load: fn(&str, bool, &mut Links) -> Result<()>,
}

impl Server {
    fn check(&self) -> Result<()> {
        if !(1..=32).contains(&self.key.len())
            || !self
                .key
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-'))
            || text(self.label, 256) != Some(self.label)
            || self
                .origin
                .strip_prefix("https://")
                .is_none_or(|host| host.contains('/'))
            || https(&format!("{}/{}", self.origin, self.key)).is_none()
        {
            return Err(Fail::InvalidResponse);
        }
        Ok(())
    }

    fn offer(&self, work: &mut Work, id: &str, series: bool) -> Result<Option<Track>> {
        if !(self.supports)(id, series) {
            return Ok(None);
        }
        let kind = if series { "s" } else { "m" };
        let handle = format!("builtin.{}.{kind}.{id}", self.key);
        let mut track = Track::playback_server(self.key, "video", self.label, &handle)?;
        track.seekable = true;
        work.metadata
            .entry(format!("omnira.playback.provider.{}", self.key))
            .or_insert_with(|| MetadataValue {
                version: 1,
                values: BTreeMap::from([("origin".to_owned(), self.origin.to_owned())]),
            });
        Ok(Some(track))
    }
}

pub(super) struct Registry(Vec<Server>);

impl Registry {
    pub(super) fn for_service<T: Service>() -> Result<Self> {
        let first = Server {
            key: T::PROVIDER,
            label: T::NAME,
            origin: T::RESOLVER,
            supports: T::supports,
            load: T::selected,
        };
        Self::new(first, T::ADDITIONAL_SERVERS)
    }

    fn new(primary: Server, others: &[Server]) -> Result<Self> {
        if others.len() >= 16 {
            return Err(Fail::InvalidResponse);
        }
        let mut keys = BTreeSet::new();
        let mut servers = Vec::with_capacity(1 + others.len());
        for server in std::iter::once(&primary).chain(others) {
            server.check()?;
            if !keys.insert(server.key) {
                return Err(Fail::InvalidResponse);
            }
            servers.push(*server);
        }
        Ok(Self(servers))
    }

    pub(super) fn offers(&self, work: &mut Work, id: &str, series: bool) -> Result<Vec<Track>> {
        let mut tracks = Vec::new();
        for server in &self.0 {
            if let Some(track) = server.offer(work, id, series)? {
                tracks.push(track);
            }
        }
        Ok(tracks)
    }

    pub(super) fn resolve(
        &self,
        request: &Request,
        approved: Option<&str>,
        respond: fn(&Request, Server, &str, bool) -> Result<Page>,
    ) -> Result<Page> {
        let handle = request.playback_links()?.ok_or(Fail::Permission)?;
        let mut fields = handle
            .strip_prefix("builtin.")
            .ok_or(Fail::Permission)?
            .splitn(3, '.');
        let key = fields.next().ok_or(Fail::Permission)?;
        let series = match fields.next() {
            Some("m") => false,
            Some("s") => true,
            _ => return Err(Fail::Permission),
        };
        let id = fields
            .next()
            .filter(|id| identifier(id))
            .ok_or(Fail::Permission)?;
        if approved != Some(key) {
            return Err(Fail::Permission);
        }
        let server = self
            .0
            .iter()
            .find(|s| s.key == key)
            .ok_or(Fail::Permission)?;
        if !(server.supports)(id, series) {
            return Err(Fail::Permission);
        }
        if request.cursor.is_some() {
            return Err(Fail::Stale);
        }
        let mut page = respond(request, *server, id, series)?;
        let edition = if series {
            Edition::series()
        } else {
            Edition::movie()
        };
        if page.work.key != request.work_key
            || page.work.kind != edition.work_kind
            || page.work.parts.len() != 1
            || page.work.parts[0].kind != edition.part_kind
            || page.next_cursor.is_some()
        {
            return Err(Fail::Stale);
        }
        clear::retain_direct(&mut page, |url| https(url).is_some())?;
        Ok(page)
    }
}

/// Default callback for independently replaceable public server plans.
/// Use this for the ordinary branches of a custom selected response.
pub fn direct(request: &Request, server: Server, id: &str, series: bool) -> Result<Page> {
    let edition = if series {
        Edition::series()
    } else {
        Edition::movie()
    };
    playback::load_links(request, edition, server.label, |_, _, links| {
        (server.load)(id, series, links)?;
        Ok(None)
    })
}

#[cfg(test)]
#[path = "server_cases.rs"]
mod cases;
