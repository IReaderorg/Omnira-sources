// SPDX-License-Identifier: GPL-3.0-or-later
use crate::{BASE, Bindings, Part, Title, catalog, mirrors, number, public, public_text};
use europe_video::{Fail, Result, get};
use omnira_cloud_video::embedded;
use omnira_regional_video::{episode, routing};
use omnira_source_sdk::{
    content::{Page, Request},
    simple::encode_query_component,
};
use serde_json::Value;
use std::collections::BTreeSet;
use video_listings::{Episode, MAX_EPISODES, Resolver, Selection};

fn imdb(value: &str) -> bool {
    value
        .strip_prefix("tt")
        .is_some_and(|v| (7..=12).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_digit()))
}

// PHP tables can serialize numeric coordinates as decimal strings.
fn integer(n: &Value) -> Option<u64> {
    n.as_u64()
        .or_else(|| n.as_str().filter(|s| number(s))?.parse().ok())
}

fn ordinal(n: &Value) -> Option<u32> {
    let v = u32::try_from(integer(n)?).ok()?;
    (1..=999_999).contains(&v).then_some(v)
}

pub fn entries(id: &str, imdb_id: &str, tmdb: &str, episodes: &Value) -> Result<Vec<Episode>> {
    if !imdb(imdb_id) || !number(tmdb) {
        return Err(Fail::InvalidResponse);
    }
    let rows = episodes
        .as_array()
        .filter(|v| v.len() <= MAX_EPISODES)
        .ok_or(Fail::InvalidResponse)?;
    let mut slots = BTreeSet::new();
    let mut keys = BTreeSet::new();
    let mut out = Vec::new();
    for row in rows {
        if !public(row) || integer(&row["link_count"]).is_none_or(|n| n == 0) {
            continue;
        }
        if integer(&row["series_id"]).is_none_or(|n| n.to_string() != id)
            || !row["tmdb_series_id"].is_null()
                && integer(&row["tmdb_series_id"]).is_none_or(|n| n.to_string() != tmdb)
        {
            return Err(Fail::Stale);
        }
        let (Some(season), Some(ep)) = (
            ordinal(&row["season_number"]),
            ordinal(&row["episode_number"]),
        ) else {
            continue;
        };
        let key = match &row["id"] {
            Value::String(s) => s.clone(),
            Value::Number(n) => n.to_string(),
            _ => continue,
        };
        let Some(name) = row["name"].as_str().and_then(public_text) else {
            continue;
        };
        if !number(&key) || !episode::agrees((Some(season), Some(ep)), &[name]) {
            continue;
        }
        if !slots.insert((season, ep)) || !keys.insert(key.clone()) {
            return Err(Fail::Stale);
        }
        out.push(Episode {
            id: format!("s{season}-e{ep}-{key}-{imdb_id}-{tmdb}"),
            name: name.to_owned(),
            season: Some(season),
            number: Some(ep),
        });
    }
    if out.is_empty() {
        return Err(Fail::Unavailable);
    }
    out.sort_by_key(|entry| (entry.season, entry.number));
    Ok(out)
}

impl Bindings {
    pub fn episodes(&self, id: &str) -> Result<Vec<Episode>> {
        entries(
            id,
            self.imdb.as_deref().ok_or(Fail::Unavailable)?,
            self.tmdb.as_deref().ok_or(Fail::Unavailable)?,
            self.episodes.as_ref().ok_or(Fail::Unavailable)?,
        )
    }
}

fn coordinates(raw: &str) -> Option<Part> {
    fn position(s: &str) -> Option<u32> {
        if s.len() > 6 || !number(s) {
            return None;
        }
        s.parse().ok()
    }
    let mut parts = raw.split('-');
    let season = position(parts.next()?.strip_prefix('s')?)?;
    let episode = position(parts.next()?.strip_prefix('e')?)?;
    (number(parts.next()?)
        && imdb(parts.next()?)
        && number(parts.next()?)
        && parts.next().is_none())
    .then_some(Part::Episode(season, episode))
}

pub const fn provider(key: &'static str, label: &'static str) -> Resolver {
    Resolver {
        key,
        label,
        origin: BASE,
        exchange: None,
        supports: |s| {
            s.episode && s.work_key.starts_with("series/") && coordinates(s.part_key).is_some()
        },
        // Every LinkGroup is an extractor referral. A direct-only host cannot
        // consume that response as a media file.
        load: |_, _| Err(Fail::Unsupported),
    }
}

pub fn selected(request: &Request, provider: &Resolver, selection: Selection<'_>) -> Result<Page> {
    selection.require_selection(request, provider, false)?;
    if !routing::ROUTING.supported() {
        return Err(Fail::Unsupported);
    }
    let title = Title::parse(selection.work_key)?;
    let Some(part @ Part::Episode(s, e)) = coordinates(selection.part_key) else {
        return Err(Fail::Permission);
    };
    if !selection.episode || title.kind != "series" || provider.origin != BASE {
        return Err(Fail::Permission);
    }
    // The first GET revalidates the exact episode. Never use a stale
    // video_links field, a forged title, or a sibling server as a fallback.
    let (details, html) = catalog::load(title)?;
    let bindings = Bindings::from_page(&html)?;
    if !bindings
        .episodes(title.id)?
        .iter()
        .any(|entry| entry.id == selection.part_key)
    {
        return Err(Fail::Stale);
    }
    let imdb = bindings.imdb.ok_or(Fail::Unavailable)?;
    let tmdb = bindings.tmdb.ok_or(Fail::Unavailable)?;
    let name = encode_query_component(&details.title);
    let source = provider.key;
    let url = format!(
        "{BASE}/series.php?imdb={imdb}&tmdb={tmdb}&title={name}&s={s}&e={e}&ajax_{source}_links=1"
    );
    let groups = embedded::json(&get(&url)?)?;
    let mut tracks = Vec::new();
    mirrors(part, &groups, &mut tracks)?;
    routing::selected(request, part.edition(), provider.label, tracks)
}
