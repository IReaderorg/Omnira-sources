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
    page: Option<String>,
    url: String,
    label: String,
    scope: String,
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
    let rows = doc
        .select(selectors(S::PROFILE, inner))
        .map_err(|_| Fail::InvalidResponse)?;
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
            if [
                "onclick",
                "hidden",
                "data-drm",
                "data-license",
                "data-key",
                "data-headers",
                "data-cookie",
                "data-referer",
                "data-encrypted",
                "data-token",
                "data-trailer",
                "data-preview",
            ]
            .iter()
            .any(|name| link.attr(name).is_some())
            {
                continue;
            }
            let Some(href) = link.attr("href") else {
                continue;
            };
            let url = if S::PROFILE == Profile::Bolly
                && crate::file_button::fastdl_key(&href).is_some()
            {
                href
            } else if let Some(url) = target(S::ORIGINS[0], &href) {
                url
            } else {
                continue;
            };
            let button = link.text();
            let scope = format!("{} {inherited} {heading_text}", parent.unwrap_or_default());
            let label = format!("{scope} {button}");
            if label.len() > 1024 || !allowed(&label) || Marker::parse(&label).ambiguous {
                continue;
            }
            let language = link.attr("srclang").or_else(|| link.attr("hreflang"));
            result.push(Link {
                page: None,
                url,
                label,
                scope,
                language,
            });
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
    if !article(inner)
        || inner.trim_end_matches('/') == path.trim_end_matches('/')
        || inner.split('/').any(|segment| {
            matches!(
                segment.to_ascii_lowercase().as_str(),
                "member"
                    | "account"
                    | "user"
                    | "auth"
                    | "password"
                    | "session"
                    | "register"
                    | "logout"
                    | "token"
                    | "verify"
                    | "captcha"
                    | "unlock"
            )
        })
    {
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
    if row.ambiguous || !allowed(label) {
        return false;
    }
    if part == "film" {
        return !row.serial;
    }
    let requested = Marker::parse(part);
    if requested.ambiguous
        || requested.season == Some(0) && row.episode.is_some() && row.season != Some(0)
    {
        return false;
    }
    requested.episode.is_some()
        && (row.season.is_none() || requested.season == row.season)
        && (row.episode.is_none() || requested.episode == row.episode)
}

/// Only a specifically named cut establishes an edition. For example,
/// "English" on a caption is a language and does not make a new cut.
fn cut(label: &str) -> Result<Option<&'static str>> {
    let lower = label.to_ascii_lowercase();
    let words: Vec<_> = lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect();
    let dual = words.windows(2).any(|pair| pair == ["dual", "audio"]);
    let sub = words
        .iter()
        .any(|w| matches!(*w, "sub" | "subbed" | "hardsub"));
    let dub = words.iter().any(|w| matches!(*w, "dub" | "dubbed"));
    match (dual, sub, dub) {
        (true, false, false) => Ok(Some("dual")),
        (false, true, false) => Ok(Some("sub")),
        (false, false, true) => {
            let mut found = None;
            for (language, group) in [
                ("hindi", "dub-hi"),
                ("english", "dub-en"),
                ("tamil", "dub-ta"),
                ("telugu", "dub-te"),
                ("malayalam", "dub-ml"),
                ("kannada", "dub-kn"),
                ("bengali", "dub-bn"),
                ("japanese", "dub-ja"),
                ("korean", "dub-ko"),
            ] {
                if words.contains(&language) && found.replace(group).is_some() {
                    return Err(Fail::InvalidResponse);
                }
            }
            Ok(found.or(Some("dub")))
        }
        (false, false, false) => Ok(None),
        _ => Err(Fail::InvalidResponse),
    }
}

fn attach<S: Site>(
    row: Link,
    entries: &Entries,
    routing: bool,
    refreshed: bool,
    targets: &mut Articles,
) -> Result<()> {
    let Some(part) = part_key(entries, &row.label)? else {
        return Ok(());
    };
    let player = crate::player_routes::public_player_origin(&row.url);
    let mut track = if player {
        if !routing {
            return Ok(());
        }
        let Some(track) = routes::player(&row.url, matches!(entries, Entries::Series(_))) else {
            // A malformed or out-of-scope embed cannot become a direct file.
            return Ok(());
        };
        track
    } else if let Some(track) = rendition(&row.url, &row.label, row.language.as_deref(), S::NAME) {
        // A precise filename may disprove the nearby heading. Never use a
        // pathname alone to assign an unnumbered link to a series episode.
        let filename = row
            .url
            .split('?')
            .next()
            .unwrap_or_default()
            .rsplit('/')
            .next()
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
    // A caption's language describes the file, not the audio cut. Prefer
    // its explicit shared heading over language text on the anchor.
    let hint = if track.kind == "subtitle" && !row.scope.trim().is_empty() {
        &row.scope
    } else {
        &row.label
    };
    let Ok(cut) = cut(hint) else { return Ok(()) };
    if track.deferred_key.is_some() {
        track.language = row
            .language
            .as_deref()
            .and_then(europe_video::language)
            .map(str::to_owned);
    }
    if track.kind == "video" {
        let words = row.label.split(|c: char| !c.is_ascii_alphanumeric());
        if track.language.is_none()
            && words
                .clone()
                .any(|w| matches!(w.to_ascii_lowercase().as_str(), "dub" | "dubbed" | "audio"))
        {
            let (language, multiple) = omnira_regional_video::media::audio_hint(&row.label);
            if !multiple {
                track.language = language.map(str::to_owned);
            }
        }
        if track.deferred_key.is_some() {
            let mut heights = words.filter_map(omnira_regional_video::media::quality);
            if let Some(height) = heights.next()
                && heights.all(|other| other == height)
            {
                // A quality label alone supplies no width for a dimensions pair.
                track.label.push_str(&format!(" {height}p"));
            }
        }
    }
    // The installed player was built by the same exact codec above.
    let reviewed = track.deferred_key.is_some() && (player || routes::reviewed(&row.url, &track));
    if refreshed && track.deferred_key.is_some() && !reviewed {
        return Ok(());
    }
    if let Some(cut) = cut {
        track.edition = Some(cut.into());
        track.key = format!("{cut}.{}", track.key);
        if track.kind == "video" {
            track.label = format!("{} ({cut})", track.label);
        }
    }
    targets
        .entry(part)
        .or_default()
        .append(track, reviewed, row.page.as_deref());
    Ok(())
}

pub(super) fn scan<S: Site>(
    doc: &Node,
    path: &str,
    entries: &mut Entries,
    selected: Option<&str>,
    routing: bool,
    steps: bool,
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
    let max = if selected.is_some() && !steps { 1 } else { 3 };
    let mut scopes = Vec::new();
    if distinct.len() <= max {
        for url in distinct {
            let mut candidates = landings.iter().filter(|row| &row.url == url);
            let Some(scope) = candidates.next() else {
                continue;
            };
            if candidates.any(|other| other.label != scope.label) {
                continue;
            }
            scopes.push(scope);
            let html = match get(url) {
                Ok(html) => html,
                Err(Fail::Removed | Fail::Unavailable) => continue,
                Err(error) if files.is_empty() => return Err(error),
                Err(_) => break,
            };
            let Ok(inner) = Node::parse(&html) else {
                continue;
            };
            let mut additional = match collect::<S>(&inner, Some(&scope.label)) {
                Ok(rows) => rows,
                Err(Fail::InvalidResponse) => continue,
                Err(error) => return Err(error),
            };
            for link in &mut additional {
                link.page = Some(url.clone());
            }
            files.extend(additional);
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
        let selector = if S::PROFILE == Profile::Mod {
            r#"meta[property="og:title"]"#
        } else {
            "title"
        };
        if let Some(node) = doc
            .select_first(selector)
            .map_err(|_| Fail::InvalidResponse)?
        {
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
        attach::<S>(row, entries, routing, selected.is_some(), &mut targets)?;
    }
    if selected.is_none() {
        // Refresh must inspect the same eligible siblings, including a page
        // which currently has no clear server. Count distinct pages before
        // choosing the ordinary or negotiated multi-step provider handle.
        for (part, target) in &mut targets {
            if target.pages.len() != 1 {
                continue;
            }
            if let Some(other) = scopes
                .iter()
                .find(|link| !target.pages.contains(&link.url) && relevant(&link.label, part))
            {
                target.pages.insert(other.url.clone());
            }
        }
    }
    Ok(targets)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alternate_audio_and_subtitles_have_distinct_scopes() {
        assert_eq!(cut("S01E02 Dual Audio Hindi English"), Ok(Some("dual")));
        assert_eq!(cut("S01E02 Hindi Dub"), Ok(Some("dub-hi")));
        assert_eq!(cut("S01E02 English Dubbed"), Ok(Some("dub-en")));
        assert_eq!(cut("S01E02 English subtitles"), Ok(None));
        assert!(cut("S01E02 Sub + Dub").is_err());
        assert!(cut("Hindi / Tamil Dubbed").is_err());
    }

    #[test]
    fn reject_conflicting_episode_markers_on_refresh() {
        assert!(relevant("Season 1", "S01E02"));
        assert!(relevant("Episode 2", "S01E02"));
        assert!(!relevant("S00E02.mp4", "S01E02"));
        assert!(!relevant("Season 1 Episode 2-7", "S01E02"));
        assert!(!relevant("Special 2", "film"));
    }

    #[test]
    fn unscoped_episode_buttons_do_not_select_a_special() {
        let mut markers = Numbers::default();
        markers.observe("S00E02").unwrap();
        let entries = Entries::Series(markers.entries(None).unwrap());
        for label in ["Episode 2", "OVA", "Special 2 Trailer", "S00E00", "S01E02"] {
            assert!(part_key(&entries, label).unwrap().is_none(), "{label}");
        }
        assert_eq!(
            part_key(&entries, "OVA 2").unwrap().as_deref(),
            Some("S00E02")
        );
        assert!(!relevant("E02.mp4", "S00E02"));
        assert!(!relevant("S00E02.teaser.mp4", "S00E02"));
        assert!(relevant("S00E02.720p.mp4", "S00E02"));
        assert!(relevant("Season 0", "S00E02"));
    }

    #[test]
    fn intermediate_pages_stay_on_the_scoped_public_article_origin() {
        let root = "https://catalog.example";
        for url in [
            "https://catalog.example.test/files/a/",
            "https://catalog.example/files/a/?next=1",
            "https://catalog.example/episodes/auth/a/",
            "https://catalog.example/redirect/a/",
            "https://catalog.example/episodes/demo",
        ] {
            assert!(intermediate(root, "episodes/demo/", url).is_none());
        }
        assert_eq!(
            intermediate(root, "demo/", "https://catalog.example/quality/public/"),
            Some("quality/public/")
        );
    }
}
