// SPDX-License-Identifier: Apache-2.0
//! Source-local adapters for the two Raghav registrations. Index metadata
//! proposes a destination. Only the host's scoped selection can call it.
#[path = "../../anikage/src/selection.rs"]
mod selection;

use omnira_regional_video::{
    Site, media, players,
    raghav::{self, Catalog, Raghav, Result, positive},
    web::steps,
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{MetadataValue, Page, Request, Track},
    host::{settings, utilities},
    protocol::{BookDetails, BookPage, HostHttpRequest},
};
use selection::{Choice, Renditions};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    marker::PhantomData,
};

pub struct Aggregate<C>(PhantomData<C>);
const KYREN: &str = "https://kyren.moe";
const SERVERS: [&str; 3] = ["megaplay", "megaplay-direct", "tryembed"];

impl<C: Catalog> Site for Aggregate<C> {
    const ID: &'static str = C::ID;
    const NAME: &'static str = C::NAME;
    const LANG: &'static str = Raghav::<C>::LANG;
    const BASE: &'static str = C::BASE;
    const INFO: &'static str = C::INFO;
    const LISTS: &'static [(&'static str, &'static str)] = Raghav::<C>::LISTS;
    const SUBTITLE_IDS: omnira_regional_video::subtitles::Ids = Raghav::<C>::SUBTITLE_IDS;
    const EXTRACTOR_ROUTING: bool = true;
    const EXTRACTOR_CHOICES: bool = true;
    const PLAYBACK_STEPS: bool = true;

    fn origins() -> Vec<String> {
        Raghav::<C>::origins()
    }
    fn list(section: &str, page: u32) -> Result<BookPage> {
        Raghav::<C>::list(section, page)
    }
    fn search(query: &str, page: u32) -> Result<BookPage> {
        Raghav::<C>::search(query, page)
    }
    fn kind(path: &str) -> Result<&'static str> {
        Raghav::<C>::kind(path)
    }
    fn details(path: &str) -> Result<BookDetails> {
        Raghav::<C>::details(path)
    }
    fn episodes(request: &Request) -> Result<Page> {
        let mut page = Raghav::<C>::episodes(request)?;
        add_providers(&mut page, steps::FEATURE.supported())?;
        Ok(page)
    }
    fn links(req: &Request, handle: &str, provider: &str) -> Result<Page> {
        match provider {
            "aninami" => Raghav::<C>::links(req, handle, provider),
            "anikage" | "kyren" => {
                let title = settings::get("playback.title")
                    .filter(|s| public_title(s))
                    .ok_or(Failure::Permission)?;
                if provider == "anikage" {
                    anikage(req, handle, &title)
                } else {
                    kyren(req, handle, &title)
                }
            }
            _ => Err(Failure::Permission),
        }
    }
}

fn public_title(title: &str) -> bool {
    let lower = title.to_ascii_lowercase();
    !title.is_empty()
        && title.len() <= 256
        && title.trim() == title
        && !title.chars().any(char::is_control)
        && !["//", "\\", "http:", "https:", "www."]
            .iter()
            .any(|s| lower.contains(s))
}

// The regional index has already validated the AniList ID, including Kitsu's
// explicit relationship. Do not substitute the Kitsu catalog key for that ID.
fn coordinates(track: &Track, number: u32) -> Option<u32> {
    let mut fields = track
        .deferred_key
        .as_deref()?
        .strip_prefix("links.v1.builtin.aninami.")?
        .split('.');
    let id = positive(fields.next()?)?;
    if positive(fields.next()?)? != number {
        return None;
    }
    fields.next()?;
    (positive(fields.next()?)? == id).then_some(id)
}

fn add_providers(page: &mut Page, extended: bool) -> Result<()> {
    let title = &page.work.title;
    if !public_title(title) {
        return Ok(());
    }
    let mut providers = BTreeMap::new();
    for part in &mut page.work.parts {
        let Some(n) = part.number.as_deref().and_then(positive) else {
            continue;
        };
        let Some(segment) = part.segments.first_mut() else {
            continue;
        };
        let Some(id) = segment.tracks.first().and_then(|t| coordinates(t, n)) else {
            continue;
        };
        if segment.tracks.iter().any(|t| coordinates(t, n) != Some(id)) {
            return Err(Failure::Stale);
        }
        let mut append = |key: &str, name: &str, handle: String| -> Result<()> {
            if segment.tracks.len() < 64 {
                let mut t = Track::playback_server(key, "video", name, &handle)?;
                t.seekable = true;
                segment.tracks.push(t);
            }
            Ok(())
        };
        for (audio, mode) in [("sub", "Sub"), ("dub", "Dub")] {
            if extended {
                append(
                    &format!("anikage.{audio}"),
                    &format!("AniKage {mode}"),
                    format!("builtin.anikage.steps.{id}.{n}.{audio}"),
                )?;
                providers.insert("anikage", selection::ORIGIN);
            }
            for server in SERVERS {
                append(
                    &format!("kyren.{audio}.{server}"),
                    &format!("Kyren {mode} {server}"),
                    format!("builtin.kyren.{id}.{n}.{audio}.{server}"),
                )?;
            }
            providers.insert("kyren", KYREN);
        }
    }
    for (key, origin) in providers {
        page.work.metadata.insert(
            format!("omnira.playback.provider.{key}"),
            MetadataValue {
                version: 1,
                values: BTreeMap::from([
                    ("origin".into(), origin.into()),
                    ("title".into(), title.clone()),
                ]),
            },
        );
    }
    Ok(())
}

fn target(raw: &str) -> Result<(u32, u32, &str)> {
    let mut fields = raw.split('.');
    let id = fields
        .next()
        .and_then(positive)
        .ok_or(Failure::Permission)?;
    let n = fields
        .next()
        .and_then(positive)
        .filter(|n| *n <= 999999)
        .ok_or(Failure::Permission)?;
    match (fields.next(), fields.next()) {
        (Some(audio @ ("sub" | "dub")), None) => Ok((id, n, audio)),
        _ => Err(Failure::Permission),
    }
}

fn search_slug(title: &str, id: u32) -> Result<String> {
    let endpoint = format!("{}/api/media/anime/browse", selection::ORIGIN);
    let query = utilities::query(&endpoint, "q", title).map_err(|_| Failure::InvalidResponse)?;
    let body = raghav::json(HostHttpRequest::get(format!(
        "{query}&sort=popularity&page=1&limit=25&adult=false"
    )))?;
    if !selection::public(&body) {
        return Err(Failure::Unavailable);
    }
    let mut matches = BTreeSet::new();
    for row in body["data"].as_array().ok_or(Failure::InvalidResponse)? {
        if row["anilistId"] == id
            && selection::public(row)
            && let Some(slug) = row["slug"].as_str().filter(|s| selection::component(s, 90))
        {
            matches.insert(slug);
        }
    }
    if matches.len() != 1 {
        return Err(Failure::Stale);
    }
    Ok(matches.pop_first().ok_or(Failure::Stale)?.to_owned())
}

fn anikage(req: &Request, handle: &str, title: &str) -> Result<Page> {
    if !steps::FEATURE.supported() {
        return Err(Failure::Permission);
    }
    let raw = handle
        .strip_prefix("builtin.anikage.steps.")
        .ok_or(Failure::Permission)?;
    let (id, number, audio) = target(raw)?;
    let slug = search_slug(title, id)?;
    let servers = selection::servers(&slug, number)?;
    let eligible: Vec<_> = servers
        .iter()
        .filter(|((_, voice), _)| voice == audio)
        .take(2)
        .collect();
    // Two of the four different GETs are reserved for identity and voice.
    let mut rows = Renditions::default();
    for ((server, _), provider) in &eligible {
        let choice = Choice {
            slug: &slug,
            number,
            audio,
            server,
            provider,
        };
        match choice.load(2 - eligible.len()) {
            Ok(next) => rows.merge(next),
            Err(e) if steps::missing(&e) || e == Failure::Stale => continue,
            Err(e) => return Err(e),
        }
    }
    rows.selected(req, "AniKage")
}

fn kyren(req: &Request, handle: &str, title: &str) -> Result<Page> {
    let (raw, server) = handle
        .strip_prefix("builtin.kyren.")
        .and_then(|v| v.rsplit_once('.'))
        .filter(|(_, s)| SERVERS.contains(s))
        .ok_or(Failure::Permission)?;
    let (id, n, audio) = target(raw)?;
    let url = utilities::query(
        &format!("{KYREN}/api/stream/{id}/{n}?lang={audio}"),
        "title",
        title,
    )
    .map_err(|_| Failure::InvalidResponse)?;
    let body = raghav::json(HostHttpRequest::get(format!("{url}&server={server}")))?;
    if body["ok"] != true || !selection::public(&body) {
        return Err(Failure::Unavailable);
    }
    let bound = |v: &Value| {
        (v["anilistId"].is_null() || v["anilistId"] == id)
            && ["episode", "episodeNumber"]
                .iter()
                .all(|key| v[*key].is_null() || v[*key] == n)
            && (v["stale"].is_null() || v["stale"] == false)
    };
    if !bound(&body)
        || !selection::matches_audio(&body, audio)
        || (!body["server"].is_null() && body["server"] != server)
    {
        return Err(Failure::Stale);
    }
    let mut rows = Renditions::default();
    for row in body["sources"].as_array().into_iter().flatten() {
        if !selection::public(row) || !bound(row) || !selection::matches_audio(row, audio) {
            continue;
        }
        let Some(url) = row["url"].as_str() else {
            continue;
        };
        if row["type"] == "hls" {
            let provider = row["provider"]
                .as_str()
                .and_then(media::label)
                .unwrap_or(server);
            if let Some(mut t) = media::video(
                url,
                Some("hls"),
                provider,
                selection::height(row),
                None,
                selection::spoken(row),
                "",
            ) {
                t.edition = Some(if audio == "dub" { "Dub" } else { "Sub" }.into());
                t.seekable = true;
                rows.push(t);
            }
        } else if let Some(player) = players::registered(url)
            && let Ok(t) = player.proposed(url)
        {
            rows.push(t);
        }
    }
    for sub in body["subtitles"].as_array().into_iter().flatten() {
        if bound(sub)
            && let Some(cc) = selection::sidecar(sub, "url")
        {
            rows.caption(cc)
        }
    }
    rows.selected(req, "Kyren")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn provider_scope_requires_exact_coordinates_and_public_title() {
        assert_eq!(target("831.1.sub"), Ok((831, 1, "sub")));
        for raw in [
            "0.1.sub",
            "831.01.dub",
            "831.1.en",
            "831.1.sub.2",
            "831.1000000.sub",
        ] {
            assert_eq!(target(raw), Err(Failure::Permission));
        }
        for raw in [
            "",
            " title",
            "www.example.test",
            "https://example.test",
            "A\\B",
            "A\nB",
        ] {
            assert!(!public_title(raw));
        }
    }
}
