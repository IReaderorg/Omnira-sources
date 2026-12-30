// SPDX-License-Identifier: GPL-3.0-or-later
//! Keep the article's public identity in the index. Re-read direct links on
//! selection. A file-host reference never lends the catalog its own grant.
mod refresh;
mod routes;
mod scan;

pub(super) use refresh::refresh;

use super::{
    Profile, Resolver, Selection, Site, article, details,
    episodes::{Marker, Numbers},
    same_site,
};
use europe_video::{Fail, Result, format_from_url, get, https, language, video};
use omnira_source_sdk::{content::Track, host::html::Node, templates::playback::Links};
use std::collections::BTreeMap;
use video_listings::{Entries, ListingDetails, Offers};

const KEY: &str = "article";
pub(super) const PAGES: &str = "article-pages";
const MAX_LINKS: usize = 512;
const MAX_PER_PART: usize = 16;

pub const fn binding<S: Site>() -> Resolver {
    Resolver {
        key: KEY,
        label: S::NAME,
        origin: S::ORIGINS[0],
        exchange: None,
        supports: |item| article(item.work_key) && item.episode != (item.part_key == "film"),
        load: selected::<S>,
    }
}

/// Only exposed when a single part actually spans several public index
/// pages. Listings marks the negotiated lookup before exposing the handle.
pub const fn pages_binding<S: Site>() -> Resolver {
    Resolver {
        key: PAGES,
        supports: |item| {
            article(item.work_key)
                && item.episode != (item.part_key == "film")
                && "links.v1.builtin.article-pages.steps.s.".len()
                    + item.part_key.len()
                    + 1
                    + item.work_key.len()
                    <= 246
        },
        ..binding::<S>()
    }
}

#[derive(Default)]
struct Targets {
    pages: std::collections::BTreeSet<String>,
    reviewed: std::collections::BTreeSet<String>,
    ambiguous: std::collections::BTreeSet<String>,
    overflow: bool,
    media: Vec<Track>,
    extractors: Vec<Track>,
}

impl Targets {
    fn has_video(&self) -> bool {
        self.media.iter().any(|t| t.kind == "video")
    }

    fn append(&mut self, track: Track, reviewed: bool, page: Option<&str>) {
        let base = |t: &Track| t.key.rsplit('.').next().unwrap_or_default().to_owned();
        let key = base(&track);
        if self.ambiguous.contains(&key) {
            return;
        }
        let (list, limit) = if track.deferred_key.is_some() {
            (&mut self.extractors, MAX_PER_PART)
        } else {
            (&mut self.media, 64)
        };
        if track.kind == "video"
            && let Some(i) = list
                .iter()
                .position(|old| old.kind == "video" && base(old) == key)
        {
            let previous = &list[i];
            if previous.edition == track.edition || track.edition.is_none() {
                return;
            }
            // A repeated unlabelled anchor cannot create a second cut.
            // Two incompatible explicit claims disqualify this file only.
            let conflict = previous.edition.is_some();
            self.reviewed.remove(&previous.key);
            list.remove(i);
            if conflict {
                self.ambiguous.insert(key);
                return;
            }
        }
        if list.iter().any(|t| t.key == track.key) {
            return;
        }
        if list.len() >= limit {
            self.overflow = true;
            return;
        }
        if let Some(page) = page {
            self.pages.insert(page.to_owned());
        }
        if reviewed {
            self.reviewed.insert(track.key.clone());
        }
        list.push(track);
    }
}

type Articles = BTreeMap<String, Targets>;

pub(super) fn index<S: Site>(
    path: &str,
    routing: bool,
    captions: bool,
) -> Result<(ListingDetails, Option<Offers>, Option<details::CaptionIds>)> {
    let (listing, targets, binding) = read::<S>(path, None, routing, false, captions)?;
    let mut offers = Offers::new();
    let mixed = routing && omnira_cloud_video::factory::mixed_supported();
    let steps = omnira_cloud_video::factory::PLAYBACK_STEPS.supported();
    for (key, links) in targets {
        let row = offers.entry(key).or_default();
        let choices = if mixed { links.reviewed.len() } else { 0 };
        if !links.overflow
            && links.media.len() + choices <= 64
            && (links.has_video() || choices > 1)
        {
            if links.pages.len() <= 1 {
                row.providers.insert(KEY);
            } else if steps {
                row.providers.insert(PAGES);
            }
        }
        row.extractors = links.extractors;
    }
    Ok((listing, Some(offers), binding))
}

fn selected<S: Site>(item: Selection<'_>, links: &mut Links) -> Result<()> {
    let (_, mut targets, _) = read::<S>(item.work_key, Some(item.part_key), false, false, false)?;
    let chosen = targets.remove(item.part_key).ok_or(Fail::Stale)?;
    if !chosen.has_video() {
        return Err(Fail::Unavailable);
    }
    for track in chosen.media {
        links.add(track)?;
    }
    Ok(())
}

fn read<S: Site>(
    path: &str,
    selected: Option<&str>,
    routing: bool,
    steps: bool,
    captions: bool,
) -> Result<(ListingDetails, Articles, Option<details::CaptionIds>)> {
    if !article(path) {
        return Err(Fail::Permission);
    }
    let root = S::ORIGINS[0];
    let url = format!("{root}/{path}");
    let doc = Node::parse(&get(&url)?).map_err(|_| Fail::InvalidResponse)?;
    // Metadata enrichment is never part of an approved playback request.
    let (mut listing, binding) = details::parse::<S>(&url, &doc, selected.is_none(), captions)?;
    let targets = scan::scan::<S>(&doc, path, &mut listing.entries, selected, routing, steps)?;
    Ok((listing, targets, binding))
}

fn target(root: &str, href: &str) -> Option<String> {
    let url = if href.starts_with('/') && !href.starts_with("//") {
        format!("{root}{href}")
    } else {
        href.to_owned()
    };
    https(&url)?;
    let path = url.split('?').next()?;
    allowed(path).then_some(url)
}

fn allowed(value: &str) -> bool {
    value.len() <= 2048
        && !value
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|word| {
                matches!(
                    word.to_ascii_lowercase().as_str(),
                    "trailer"
                        | "preview"
                        | "promo"
                        | "sample"
                        | "teaser"
                        | "clip"
                        | "zip"
                        | "pack"
                        | "premium"
                        | "private"
                        | "login"
                        | "subscribe"
                        | "paid"
                        | "locked"
                        | "drm"
                )
            })
}

fn part_key(entries: &Entries, label: &str) -> Result<Option<String>> {
    let mut markers = Numbers::default();
    if label.len() > 1024 || !allowed(label) || Marker::parse(label).ambiguous {
        return Ok(None);
    }
    markers.observe(label)?;
    match entries {
        Entries::Film(key) => Ok((!markers.is_serial()).then(|| key.clone())),
        Entries::Series(episodes) => {
            let parsed = markers.entries(None)?;
            let [row] = parsed.as_slice() else {
                return Ok(None);
            };
            if row.season.is_none()
                && let Some(first) = episodes.first()
                && (first.season == Some(0) || episodes.iter().any(|e| e.season != first.season))
            {
                return Ok(None);
            }
            let mut matches = episodes.iter().filter(|e| {
                e.number == row.number && (row.season.is_none() || e.season == row.season)
            });
            let key = matches.next().map(|e| e.id.clone());
            Ok(key.filter(|_| matches.next().is_none()))
        }
    }
}

fn rendition(url: &str, label: &str, language_tag: Option<&str>, service: &str) -> Option<Track> {
    let format = format_from_url(url)?;
    let key = routes::key("public", url);
    let mut track = if matches!(format, "vtt" | "srt") {
        let mut track = Track::file(&key, "subtitle", format, url.into());
        track.format = Some(format.into());
        track
    } else {
        let height = label
            .split(|c: char| !c.is_ascii_alphanumeric())
            .find_map(|word| {
                let h = word.strip_suffix(['p', 'P'])?.parse::<u32>().ok()?;
                matches!(
                    h,
                    144 | 240 | 360 | 480 | 540 | 720 | 1080 | 1440 | 2160 | 4320
                )
                .then_some(h)
            });
        let title = height.map_or_else(|| service.to_owned(), |h| format!("{service} {h}p"));
        let mut track = video(&key, &title, url, format).ok()?;
        track.height = height;
        track
    };
    track.language = language_tag.and_then(language).map(str::to_owned);
    if track.kind == "video" {
        let mut codecs = label
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter_map(|s| match s.to_ascii_lowercase().as_str() {
                "x264" | "h264" | "avc" => Some("h264"),
                "x265" | "h265" | "hevc" => Some("h265"),
                "av1" => Some("av1"),
                _ => None,
            });
        if let Some(first) = codecs.next()
            && codecs.all(|codec| codec == first)
        {
            track.codec = Some(first.to_owned());
        }
    }
    // No query field is treated as a file ID. Distinguish the same public
    // endpoint only by explicit quality, language and codec evidence.
    if url.contains('?')
        && (track.language.is_some() || track.height.is_some() || track.codec.is_some())
    {
        let variant = europe_video::publication::variant(&track, None, None);
        track.key.push_str(&format!("-v{variant:016x}"));
    }
    Some(track)
}

#[cfg(test)]
mod tests;
