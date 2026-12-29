// SPDX-License-Identifier: GPL-3.0-or-later
//! Keep the article's public identity in the index. Re-read direct links on
//! selection. A file-host reference never lends the catalog its own grant.
mod refresh;
mod routes;

pub(super) use refresh::refresh;

use super::{Profile, Resolver, Selection, Site, article, details, episodes::Numbers, same_site};
use europe_video::{Fail, Result, format_from_url, get, https, language, video};
use omnira_source_sdk::{
    content::Track,
    host::html::Node,
    templates::playback::Links,
};
use std::collections::{BTreeMap, BTreeSet};
use video_listings::{Entries, ListingDetails, Offers};

const KEY: &str = "article";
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

#[derive(Default)]
struct Targets {
    media: Vec<Track>,
    extractors: Vec<Track>,
}

impl Targets {
    fn has_video(&self) -> bool {
        self.media.iter().any(|t| t.kind == "video")
    }

    fn append(&mut self, track: Track) {
        let (list, limit) = if track.deferred_key.is_some() {
            (&mut self.extractors, MAX_PER_PART)
        } else {
            (&mut self.media, 64)
        };
        if list.len() < limit && !list.iter().any(|t| t.key == track.key) {
            list.push(track);
        }
    }
}

type Articles = BTreeMap<String, Targets>;

pub(super) fn index<S: Site>(
    path: &str,
    routing: bool,
) -> Result<(ListingDetails, Option<Offers>)> {
    let (listing, targets) = read::<S>(path, true, routing)?;
    let mut offers = Offers::new();
    let mixed = routing && omnira_cloud_video::factory::mixed_supported();
    for (key, links) in targets {
        let row = offers.entry(key).or_default();
        if links.has_video() || (mixed && links.extractors.len() > 1) {
            row.providers.insert(KEY);
        }
        row.extractors = links.extractors;
    }
    Ok((listing, Some(offers)))
}

fn selected<S: Site>(item: Selection<'_>, links: &mut Links) -> Result<()> {
    let (_, mut targets) = read::<S>(item.work_key, false, false)?;
    let chosen = targets.remove(item.part_key).ok_or(Fail::Stale)?;
    if !chosen.has_video() {
        return Err(Fail::Unavailable);
    }
    for track in chosen.media {
        links.add(track)?;
    }
    Ok(())
}

fn read<S: Site>(path: &str, enrich: bool, routing: bool) -> Result<(ListingDetails, Articles)> {
    if !article(path) {
        return Err(Fail::Permission);
    }
    let root = S::ORIGINS[0];
    let url = format!("{root}/{path}");
    let doc = Node::parse(&get(&url)?).map_err(|_| Fail::InvalidResponse)?;
    // Metadata enrichment is never part of an approved playback request.
    let listing = details::parse::<S>(&url, &doc, enrich)?;
    let mut targets = Articles::new();
    let mut landing = BTreeSet::new();
    let css = match S::PROFILE {
        Profile::Bolly => "h3, h4, h5, a.maxbutton-download-links, a.dl, a.btnn",
        Profile::Drive => "h3, h4, h5",
        Profile::Mod => concat!(
            "div.thecontent h3, div.thecontent h4, div.thecontent h5, ",
            "a.maxbutton-episode-links, a.maxbutton-g-drive, a.maxbutton-af-download, ",
            "a.maxbutton-download-links, a.maxbutton-1, a.maxbutton-5"
        ),
        Profile::Vega => "main > h3, main > h5, main > h3 + p, main > h5 + p, a:has(button.dwd-button)",
    };
    let rows = doc.select(css).map_err(|_| Fail::InvalidResponse)?;
    if rows.len() > MAX_LINKS {
        return Ok((listing, targets));
    }
    let mut previous = None;
    let mut total = 0;
    for row in rows {
        let markup = row.outer_html();
        let kind = markup.get(..2);
        let heading = match kind {
            Some("<h") => {
                let text = row.text();
                previous = Some(text.clone());
                text
            }
            Some("<p") if S::PROFILE == Profile::Vega => previous.take().unwrap_or_default(),
            _ => String::new(),
        };
        let anchors = if kind == Some("<a") {
            vec![row]
        } else {
            row.select("a[href]").map_err(|_| Fail::InvalidResponse)?
        };
        for anchor in anchors {
            total += 1;
            if total > MAX_LINKS {
                return Ok((listing, targets));
            }
            let Some(link) = anchor.attr("href") else {
                continue;
            };
            let label = format!("{heading} {}", anchor.text());
            if !allowed(&label) {
                continue;
            }
            let Some(url) = target(root, &link) else {
                continue;
            };
            if let Some(part) = part_key(&listing.entries, &label)? {
                let lang = anchor.attr("srclang").or_else(|| anchor.attr("hreflang"));
                if let Some(track) = rendition(&url, &label, lang.as_deref(), S::NAME) {
                    targets.entry(part).or_default().append(track);
                    continue;
                }
                if routing && let Some(track) = routes::extractor(S::PROFILE, &url) {
                    targets.entry(part).or_default().append(track);
                    continue;
                }
            }
            // An article may use one same-site public listing between the
            // work and the individual files. Never visit a generic redirect,
            // form, external link, WordPress action, or a signed URL here.
            if let Some(inner) = same_site(root, &url)
                && inner.trim_end_matches('/') != path.trim_end_matches('/')
                && article(inner)
                && matches!(inner.split('/').next(), Some("episode" | "episodes" | "files" | "quality"))
            {
                landing.insert(url);
            }
        }
    }
    if landing.len() == 1
        && !targets.values().any(Targets::has_video)
        && let Some(next) = landing.first()
        && let Ok(html) = get(next)
        && let Ok(inner) = Node::parse(&html)
    {
        append_listing::<S>(&inner, &listing.entries, routing, &mut targets)?;
    }
    Ok((listing, targets))
}

fn append_listing<S: Site>(
    doc: &Node,
    entries: &Entries,
    routing: bool,
    targets: &mut Articles,
) -> Result<()> {
    let css = match S::PROFILE {
        Profile::Mod => "a.maxbutton-1, a.maxbutton-5, h3 > a, h4 > a",
        Profile::Vega => "p > a, main a[href]",
        Profile::Drive => "h5 > a, main a[href], a[href*=hubcloud], a[href*=gdflix], a[href*=gdlink]",
        Profile::Bolly => "h3 > a",
    };
    let anchors = doc.select(css).map_err(|_| Fail::InvalidResponse)?;
    if anchors.len() > MAX_LINKS {
        return Ok(());
    }
    for anchor in anchors {
        let label = anchor.text();
        if allowed(&label)
            && let Some(part) = part_key(entries, &label)?
            && let Some(href) = anchor.attr("href")
            && let Some(url) = target(S::ORIGINS[0], &href)
        {
            if let Some(track) = rendition(&url, &label, anchor.attr("srclang").as_deref(), S::NAME) {
                targets.entry(part).or_default().append(track);
            } else if routing && let Some(track) = routes::extractor(S::PROFILE, &url) {
                targets.entry(part).or_default().append(track);
            }
        }
    }
    Ok(())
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
        && !value.split(|c: char| !c.is_ascii_alphanumeric()).any(|word| {
            matches!(
                word.to_ascii_lowercase().as_str(),
                "trailer" | "preview" | "promo" | "sample" | "zip" | "pack" | "premium"
                    | "private" | "login" | "subscribe" | "paid" | "locked" | "drm"
            )
        })
}

fn part_key(entries: &Entries, label: &str) -> Result<Option<String>> {
    let mut markers = Numbers::default();
    if label.len() > 1024 {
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
                && episodes.iter().any(|e| e.season != first.season)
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
        let height = label.split(|c: char| !c.is_ascii_alphanumeric()).find_map(|word| {
            let h = word.strip_suffix(['p', 'P'])?.parse::<u32>().ok()?;
            matches!(h, 144 | 240 | 360 | 480 | 540 | 720 | 1080 | 1440 | 2160 | 4320).then_some(h)
        });
        let title = height.map_or_else(|| service.to_owned(), |h| format!("{service} {h}p"));
        let mut track = video(&key, &title, url, format).ok()?;
        track.height = height;
        track
    };
    track.language = language_tag.and_then(language).map(str::to_owned);
    Some(track)
}

#[cfg(test)]
mod tests;
