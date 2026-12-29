// SPDX-License-Identifier: GPL-3.0-or-later
//! CSX 13903aa1 article buttons and their public, same-origin listings.
//! Do not follow encoded links, generic redirects, forms or external pages.
use super::{
    Articles, MAX_LINKS, Profile, Site, allowed, article, part_key, rendition, routes, same_site,
    target,
};
use crate::episodes::{Marker, Numbers};
use europe_video::{Fail, Result, get};
use omnira_source_sdk::host::html::Node;
use std::collections::BTreeSet;
use video_listings::Entries;

struct Link {
    url: String,
    label: String,
    language: Option<String>,
}

fn selectors(profile: Profile, inner: bool) -> &'static str {
    match (profile, inner) {
        (Profile::Bolly, false) => "h3, h4, h5, a.maxbutton-download-links, a.dl, a.btnn",
        (Profile::Drive, false) => "h3, h4, h5",
        (Profile::Mod, false) => concat!(
            "div.thecontent h3, div.thecontent h4, div.thecontent h5, ",
            "a.maxbutton-episode-links, a.maxbutton-g-drive, a.maxbutton-af-download, ",
            "a.maxbutton-download-links, a.maxbutton-1, a.maxbutton-5"
        ),
        (Profile::Vega, false) => {
            "main > h3, main > h5, main > h3 + p, main > h5 + p, a:has(button.dwd-button)"
        }
        (Profile::Bolly, true) => "h3",
        (Profile::Drive, true) => "h3, h4, h5, span, a[href]",
        (Profile::Mod, true) => "h3, h4, a.maxbutton-1, a.maxbutton-5",
        (Profile::Vega, true) => "h3, h5, p:has(a), a:has(button.dwd-button)",
    }
}

fn collect<S: Site>(doc: &Node, parent: Option<&str>) -> Result<Vec<Link>> {
    let inner = parent.is_some();
    let rows = doc.select(selectors(S::PROFILE, inner)).map_err(|_| Fail::InvalidResponse)?;
    if rows.len() > MAX_LINKS {
        return Err(Fail::InvalidResponse);
    }
    let mut previous = String::new();
    let mut result = Vec::new();
    let mut count = 0;
    for row in rows {
        let markup = row.outer_html();
        let anchor = markup.starts_with("<a ");
        let heading = markup.starts_with("<h") || markup.starts_with("<span");
        let mut text = row.text();
        if text.len() > 1024 && !anchor {
            previous.clear();
            continue;
        }
        let anchors = if anchor {
            vec![row]
        } else {
            row.select("a[href]").map_err(|_| Fail::InvalidResponse)?
        };
        count += anchors.len();
        if count > MAX_LINKS {
            return Err(Fail::InvalidResponse);
        }
        // Sibling buttons frequently name different cuts or episodes.
        // Remove their labels before reading the common heading.
        for link in &anchors {
            let title = link.text();
            if !title.trim().is_empty() {
                text = text.replacen(&title, " ", 1);
            }
        }
        let heading_text = text.trim();
        if heading && anchors.is_empty() {
            previous = heading_text.to_owned();
            continue;
        }
        if anchors.is_empty() {
            previous.clear();
            continue;
        }
        let marker = Marker::parse(heading_text);
        let inherited = if marker.serial { "" } else { &previous };
        for link in anchors {
            let Some(href) = link.attr("href") else { continue };
            let Some(url) = target(S::ORIGINS[0], &href) else { continue };
            let button = link.text();
            let label = format!(
                "{} {inherited} {heading_text} {button}",
                parent.unwrap_or_default(),
            );
            if label.len() > 1024 || !allowed(&label) || Marker::parse(&label).ambiguous {
                continue;
            }
            let language = link.attr("srclang").or_else(|| link.attr("hreflang"));
            result.push(Link { url, label, language });
        }
        // MoviesDrive's numbered span is followed by multiple host links.
        if !(inner && S::PROFILE == Profile::Drive && anchor) {
            previous.clear();
        }
    }
    Ok(result)
}

fn intermediate<'a>(root: &str, path: &str, url: &'a str) -> Option<&'a str> {
    let inner = same_site(root, url)?;
    if !article(inner) || inner.trim_end_matches('/') == path.trim_end_matches('/') {
        return None;
    }
    let (section, rest) = inner.split_once('/')?;
    if !matches!(section, "episode" | "episodes" | "files" | "quality") || rest.is_empty() {
        return None;
    }
    Some(inner)
}

fn relevant(label: &str, part: &str) -> bool {
    let row = Marker::parse(label);
    if row.ambiguous {
        return false;
    }
    if part == "film" {
        return !row.serial;
    }
    let requested = Marker::parse(part);
    requested.episode.is_some()
        && (row.season.is_none() || requested.season == row.season)
        && (row.episode.is_none() || requested.episode == row.episode)
}

/// Only a specifically named cut establishes an edition. For example,
/// "English" on a caption is a language and does not make a new cut.
fn cut(label: &str) -> Result<Option<&'static str>> {
    let lower = label.to_ascii_lowercase();
    let words: Vec<_> = lower.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty()).collect();
    let dual = words.windows(2).any(|pair| pair == ["dual", "audio"]);
    let sub = words.iter().any(|w| matches!(*w, "sub" | "subbed" | "hardsub"));
    let dub = words.iter().any(|w| matches!(*w, "dub" | "dubbed"));
    match (dual, sub, dub) {
        (true, false, false) => Ok(Some("dual")),
        (false, true, false) => Ok(Some("sub")),
        (false, false, true) => Ok(Some("dub")),
        (false, false, false) => Ok(None),
        _ => Err(Fail::InvalidResponse),
    }
}

fn attach<S: Site>(
    row: Link,
    entries: &Entries,
    routing: bool,
    targets: &mut Articles,
) -> Result<()> {
    let Some(part) = part_key(entries, &row.label)? else { return Ok(()) };
    let Ok(cut) = cut(&row.label) else { return Ok(()) };
    let mut track = if let Some(track) = rendition(
        &row.url, &row.label, row.language.as_deref(), S::NAME,
    ) {
        // A precise filename may disprove the nearby heading. Never use a
        // pathname alone to assign an unnumbered link to a series episode.
        let filename = row.url.split('?').next().unwrap_or_default().rsplit('/').next()
            .unwrap_or_default();
        if !relevant(filename, &part) {
            return Ok(());
        }
        track
    } else if routing && let Some(track) = routes::extractor(S::PROFILE, &row.url) {
        track
    } else {
        return Ok(());
    };
    if let Some(cut) = cut {
        track.edition = Some(cut.into());
        track.key = format!("{cut}.{}", track.key);
        if track.kind == "video" {
            track.label = format!("{} ({cut})", track.label);
        }
    }
    targets.entry(part).or_default().append(track);
    Ok(())
}

pub(super) fn scan<S: Site>(
    doc: &Node,
    path: &str,
    entries: &mut Entries,
    selected: Option<&str>,
    routing: bool,
) -> Result<Articles> {
    let root = S::ORIGINS[0];
    let mut files = Vec::new();
    let mut landings = Vec::new();
    for row in collect::<S>(doc, None)? {
        if intermediate(root, path, &row.url).is_some() {
            if selected.is_none_or(|part| relevant(&row.label, part)) {
                landings.push(row);
            }
        } else {
            files.push(row);
        }
    }
    let distinct: BTreeSet<_> = landings.iter().map(|row| &row.url).collect();
    // Ordinary selection has only one GET left. Ambiguous page identities
    // never collapse to the first listed quality. Indexing can inspect
    // separate season pages, but only within a small bounded request set.
    let max = if selected.is_some() { 1 } else { 3 };
    if distinct.len() <= max {
        for url in distinct {
            let mut candidates = landings.iter().filter(|row| &row.url == url);
            let Some(scope) = candidates.next() else { continue };
            if candidates.any(|other| other.label != scope.label) {
                continue;
            }
            let html = match get(url) {
                Ok(html) => html,
                Err(Fail::Removed | Fail::Unavailable) => continue,
                Err(error) if files.is_empty() => return Err(error),
                Err(_) => break,
            };
            let inner = Node::parse(&html).map_err(|_| Fail::InvalidResponse)?;
            files.extend(collect::<S>(&inner, Some(&scope.label))?);
            if files.len() > MAX_LINKS {
                return Err(Fail::InvalidResponse);
            }
        }
    }

    // Newly visible numbered rows on a public season page supplement
    // article coordinates. Never renumber existing historical parts.
    if let Entries::Series(rows) = entries {
        let mut numbers = Numbers::default();
        numbers.include(rows)?;
        let selector = if S::PROFILE == Profile::Mod { r#"meta[property="og:title"]"# } else { "title" };
        if let Some(node) = doc.select_first(selector).map_err(|_| Fail::InvalidResponse)? {
            numbers.observe(&node.attr("content").unwrap_or_else(|| node.text()))?;
        }
        for row in &files {
            numbers.observe(&row.label)?;
        }
        let mut known: BTreeSet<_> = rows.iter().map(|row| row.id.clone()).collect();
        for candidate in numbers.entries(None)? {
            if known.insert(candidate.id.clone()) {
                rows.push(candidate);
            }
        }
        rows.sort_by_key(|row| (row.season, row.number));
    }
    let mut targets = Articles::new();
    for row in files {
        attach::<S>(row, entries, routing, &mut targets)?;
    }
    Ok(targets)
}
