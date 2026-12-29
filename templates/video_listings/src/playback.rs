// SPDX-License-Identifier: GPL-3.0-or-later
use europe_video::{Fail, Result, https, identifier, text};
use omnira_source_sdk::{
    content::{MetadataValue, Page, Request, Track, Work},
    templates::{
        media::Edition,
        playback::{Links, load_links},
    },
};
use std::collections::{BTreeMap, BTreeSet, btree_map::Entry};

pub type Offers = BTreeMap<String, PartOffers>;

#[derive(Default)]
pub struct PartOffers {
    pub providers: BTreeSet<&'static str>,
    pub extractors: Vec<Track>,
}

/// Stable public catalog keys, independent of titles, list position and quality.
#[derive(Clone, Copy)]
pub struct Selection<'a> {
    pub work_key: &'a str,
    pub part_key: &'a str,
    pub episode: bool,
}

/// Static relative paths for one host-controlled public exchange. Neither the
/// catalog nor the resolver receives the value at the declared field.
#[derive(Clone, Copy)]
pub struct Exchange {
    pub bootstrap: &'static str,
    pub field: &'static str,
    pub submit: &'static str,
}

/// Only register a site with a permitted direct lookup. The eligibility
/// predicate is local and must recognize the exact work, part and media kind.
#[derive(Clone, Copy)]
pub struct Resolver {
    pub key: &'static str,
    pub label: &'static str,
    pub origin: &'static str,
    pub exchange: Option<Exchange>,
    pub supports: fn(Selection<'_>) -> bool,
    pub load: fn(Selection<'_>, &mut Links) -> Result<()>,
}

pub(super) struct Routes<'a> {
    pub sites: &'a [Resolver],
    pub exchange: bool,
    pub stepped: &'a [&'a str],
    pub steps: bool,
}

impl Routes<'_> {
    fn binding(&self, key: &str) -> Option<(&Resolver, bool)> {
        let resolver = site(self.sites, key, self.exchange)?;
        let stepped = self.stepped.contains(&key);
        // A public stepped lookup and a host exchange have different budgets.
        // Never downgrade a stepped-only resolver to an ordinary request.
        if stepped && (!self.steps || resolver.exchange.is_some()) {
            return None;
        }
        Some((resolver, stepped))
    }
}

// The host caps a page at 4096 tracks. Never truncate a list of sites and
// silently bind a repeated name to the first one.
fn site<'a>(sites: &'a [Resolver], key: &str, exchange: bool) -> Option<&'a Resolver> {
    if sites.len() > 16
        || !(1..=32).contains(&key.len())
        || !key
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'-' | b'_'))
    {
        return None;
    }
    let mut matches = sites.iter().filter(|s| s.key == key);
    let item = matches.next()?;
    let host = item.origin.strip_prefix("https://")?;
    // The existing HTTPS validator requires a nonempty path. Use the key
    // only for that local check. No URL is fetched or passed to a resolver.
    (matches.next().is_none()
        && (exchange || item.exchange.is_none())
        && text(item.label, 256) == Some(item.label)
        && !host.contains('/')
        && https(&format!("{}/{key}", item.origin)).is_some())
    .then_some(item)
}

impl Selection<'_> {
    fn edition(self) -> Edition<'static> {
        if self.episode {
            Edition::series()
        } else {
            Edition::movie()
        }
    }

    pub fn direct(self, request: &Request, resolver: &Resolver) -> Result<Page> {
        load_links(request, self.edition(), resolver.label, |_, _, links| {
            (resolver.load)(self, links)?;
            Ok(None)
        })
    }

    fn handle(self, resolver: &Resolver, stepped: bool) -> Option<String> {
        // Article paths use slash-separated slugs, never literal dots. Keep
        // the trailing slash significant and skip unrepresentable identities.
        if !identifier(self.part_key)
            || self.part_key.contains('.')
            || self.work_key.contains('.')
            || !self
                .work_key
                .strip_suffix('/')
                .unwrap_or(self.work_key)
                .split('/')
                .all(identifier)
            || !(resolver.supports)(self)
        {
            return None;
        }
        let kind = if self.episode { "s" } else { "m" };
        let path = self.work_key.replace('/', ".");
        let prefix = if stepped { "steps." } else { "" };
        let handle = format!("builtin.{}.{prefix}{kind}.{}.{path}", resolver.key, self.part_key);
        ("links.v1.".len() + handle.len() <= 246).then_some(handle)
    }
}

pub(super) fn choices(
    work: &mut Work,
    routes: Routes<'_>,
    mut offers: Option<Offers>,
) -> Result<()> {
    let eligible: Vec<_> = routes.sites
        .iter()
        .filter_map(|r| routes.binding(r.key))
        .collect();
    for part in &mut work.parts {
        let mut available = match &mut offers {
            Some(by_part) => match by_part.remove(&part.key) {
                Some(options) => Some(options),
                None => continue,
            },
            None => None,
        };
        let item = Selection {
            work_key: &work.key,
            part_key: &part.key,
            episode: part.kind == "episode",
        };
        let mut tracks = Vec::new();
        for &(resolver, stepped) in &eligible {
            if available
                .as_ref()
                .is_some_and(|o| !o.providers.contains(resolver.key))
            {
                continue;
            }
            let Some(handle) = item.handle(resolver, stepped) else {
                continue;
            };
            let mut track = Track::playback_server(
                &format!("server-{}", resolver.key),
                "video",
                resolver.label,
                &handle,
            )?;
            track.seekable = true;
            tracks.push(track);
            let provider = work
                .metadata
                .entry(format!("omnira.playback.provider.{}", resolver.key));
            if let Entry::Vacant(entry) = provider {
                entry.insert(MetadataValue {
                    version: 1,
                    values: BTreeMap::from([("origin".into(), resolver.origin.into())]),
                });
                if let Some(exchange) = resolver.exchange {
                    work.metadata.insert(
                        format!("omnira.playback.exchange.{}", resolver.key),
                        MetadataValue {
                            version: 1,
                            values: BTreeMap::from([
                                ("bootstrap".into(), exchange.bootstrap.into()),
                                ("field".into(), exchange.field.into()),
                                ("submit".into(), exchange.submit.into()),
                            ]),
                        },
                    );
                }
            }
        }
        if let Some(options) = &mut available {
            tracks.append(&mut options.extractors);
        }
        if !tracks.is_empty() {
            part.segments.push(item.edition().segment("video", tracks));
        }
    }
    Ok(())
}

pub(super) fn selected(
    request: &Request,
    handle: &str,
    routes: Routes<'_>,
    approved: Option<&str>,
    validate: fn(&str) -> Result<()>,
    resolve: fn(&Request, &Resolver, Selection<'_>) -> Result<Page>,
) -> Result<Page> {
    let (key, rest) = handle
        .strip_prefix("builtin.")
        .and_then(|v| v.split_once('.'))
        .ok_or(Fail::Permission)?;
    if request.cursor.is_some() || approved != Some(key) {
        return Err(Fail::Permission);
    }
    let (resolver, stepped) = routes.binding(key).ok_or(Fail::Permission)?;
    let rest = if stepped {
        rest.strip_prefix("steps.").ok_or(Fail::Permission)?
    } else {
        rest
    };
    let (kind, rest) = rest.split_once('.').ok_or(Fail::Permission)?;
    let (part_key, path) = rest.split_once('.').ok_or(Fail::Permission)?;
    let work = path.replace('.', "/");
    validate(&work)?;
    let item = Selection {
        work_key: &work,
        part_key,
        episode: kind == "s",
    };
    if item.handle(resolver, stepped).as_deref() != Some(handle) {
        return Err(Fail::Permission);
    }
    resolve(request, resolver, item)
}

#[cfg(test)]
mod tests;
