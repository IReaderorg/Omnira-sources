// SPDX-License-Identifier: Apache-2.0
//! Join the visible episode-list button to its explicit season header and
//! each file button to its own row. Neither row position nor a pack is an episode.
use super::{
    options::{Position, Route, Sheet},
    page, protected,
};
use omnira_regional_video::{
    episode::{self, number},
    web::{Result, Row, field, rows},
};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{MetadataValue, Page, Request, Track, Work},
    templates::media::season,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    hash::{DefaultHasher, Hasher},
};

const SAFE: &str = concat!(
    ":not([onclick]):not([hidden]):not([disabled]):not([aria-disabled=true])",
    ":not([data-drm]):not([data-key]):not([data-headers]):not([data-cookie])",
    ":not(.premium):not(.ad):not(.disabled):not(.trailer):not(.combined)"
);

type Directories = BTreeMap<Route, (u32, String)>;

fn coordinates(label: &str) -> (Option<u32>, Option<u32>) {
    episode::explicit(label).unwrap_or_default()
}

fn row_number(season: u32, raw: &str) -> Option<Position> {
    if protected(raw) || raw.contains(['+', '&', ',']) {
        return None;
    }
    let (seen, n) = episode::explicit(raw)?;
    if seen.is_some_and(|s| s != season) {
        return None;
    }
    Some(Position::Episode(season, n.or_else(|| number(raw))?))
}

fn has_series_marker(body: &str, title: &str) -> Result<bool> {
    if coordinates(title).0.is_some()
        || !rows(
            body,
            "div.download-category.tv-series,nav.breadcrumb a[href*='/tv-series']",
            &[("", "class")],
            64,
        )?
        .is_empty()
    {
        return Ok(true);
    }
    Ok(rows(
        body,
        "div.about-highlight-pill",
        &[
            ("span.about-highlight-label", ""),
            ("span.about-highlight-value", ""),
        ],
        24,
    )?
    .iter()
    .any(|r| {
        field(r, 0).is_some_and(|v| v.eq_ignore_ascii_case("type"))
            && field(r, 1).is_some_and(|v| v.eq_ignore_ascii_case("series"))
    }))
}

// A fallback selector must not re-enable a link hidden or protected by a
// parent, even if the same href also appears in an unrelated control.
fn excluded(body: &str) -> Result<BTreeSet<String>> {
    let pattern = concat!(
        "[hidden] a[href],[aria-hidden=true] a[href],[disabled] a[href],.premium a[href],",
        ".ad a[href],.combined a[href],.trailer a[href],template a[href],noscript a[href],",
        "[data-cookie] a[href],[data-headers] a[href],[data-drm] a[href],[data-key] a[href],",
        "[data-private] a[href],[data-locked] a[href],[data-premium] a[href],",
        "a[aria-hidden=true],a[data-premium],a[data-private],a[data-locked],a[data-headers],",
        "a[data-encrypted],a[data-license],a[data-token],a[data-referer]"
    );
    Ok(rows(body, pattern, &[("", "href")], 512)?
        .iter()
        .filter_map(|r| field(r, 0).map(str::to_owned))
        .collect())
}

fn anchors(
    sheet: &mut Sheet,
    body: &str,
    selector: &str,
    title: &str,
    series: bool,
    denied: &BTreeSet<String>,
) -> Result<()> {
    let mut group = String::new();
    for row in rows(
        body,
        selector,
        &[
            ("", "href"),
            ("span.category-title", ""),
            ("span.dl-res", ""),
            ("span.dl-quality", ""),
            ("", ""),
            ("", "type"),
            ("", "hreflang"),
        ],
        512,
    )? {
        let Some(href) = field(&row, 0) else {
            group = field(&row, 1).unwrap_or_default().to_owned();
            continue;
        };
        if denied.contains(href) {
            continue;
        }
        let text = field(&row, 4).unwrap_or_default();
        let label = format!(
            "{group} {} {} {text}",
            field(&row, 2).unwrap_or_default(),
            field(&row, 3).unwrap_or_default()
        );
        let Some((s, e)) = episode::explicit(&label) else {
            continue;
        };
        let pos = if series {
            let (Some(s), Some(e)) = (s.or_else(|| coordinates(title).0), e) else {
                continue;
            };
            Position::Episode(s, e)
        } else {
            if s.is_some() || e.is_some() {
                continue;
            }
            Position::Movie
        };
        sheet.add(pos, href, &label, field(&row, 5), field(&row, 6))?;
    }
    Ok(())
}

pub fn post(route: Route, body: &str, title: &str) -> Result<(Sheet, Directories)> {
    let mut sheet = Sheet::new(route);
    let mut pages = Directories::new();
    let mut denied = excluded(body)?;
    let block = "div.downloads-section div.season-block";
    let selector =
        format!("{block},{block} div.type-content[data-type^=episodes-] a.dl-btn[href]{SAFE}");
    let sections = rows(
        body,
        &selector,
        &[
            ("", "href"),
            ("span.season-block-title", ""),
            ("span.dl-res", ""),
            ("span.dl-quality", ""),
            ("", "type"),
            ("", "hreflang"),
            ("", "title"),
            ("", ""),
        ],
        512,
    )?;
    if !sections.is_empty() {
        let mut current = None;
        for row in sections {
            let Some(href) = field(&row, 0) else {
                current = field(&row, 1)
                    .filter(|v| !protected(v))
                    .and_then(|v| coordinates(v).0);
                continue;
            };
            let Some(season) = current else { continue };
            let label = [2, 3, 6, 7]
                .into_iter()
                .filter_map(|i| field(&row, i))
                .collect::<Vec<_>>()
                .join(" ");
            if denied.contains(href)
                || protected(&label)
                || label.len() > 512
                || !episode::agrees((Some(season), None), &[&label])
            {
                continue;
            }
            if let Some(pos) = row_number(season, &label) {
                sheet.add(pos, href, &label, field(&row, 4), field(&row, 5))?;
            } else if let Some(route) = Route::directory(&sheet.route.url(), href) {
                let (seen, first) = pages
                    .entry(route)
                    .or_insert_with(|| (season, label.clone()));
                if *seen != season {
                    return Err(Failure::Stale);
                }
                if *first != label {
                    first.clear();
                }
            }
        }
        return Ok((sheet.unique_items(), pages));
    }

    if has_series_marker(body, title)? {
        let selector = format!("div.downloads-section a.dl-btn[href]{SAFE}");
        anchors(&mut sheet, body, &selector, title, true, &denied)?;
    } else {
        let section = "div.downloads-section div.download-category";
        let selector = format!("{section},{section} div.download-buttons a.dl-btn[href]{SAFE}");
        anchors(&mut sheet, body, &selector, title, false, &denied)?;
        if !sheet.tracks.values().flatten().any(|t| t.kind == "video") {
            // A dead category or a lone caption is not a movie. Search for
            // separate visible controls, retaining every exclusion from the
            // original category and never attaching an orphan subtitle.
            sheet.tracks.clear();
            denied.extend(
                rows(body, &format!("{section} a[href]"), &[("", "href")], 512)?
                    .iter()
                    .filter_map(|r| field(r, 0).map(str::to_owned)),
            );
            let selector = format!("div.downloads-section a[href]{SAFE},a.dl-btn[href]{SAFE}");
            anchors(&mut sheet, body, &selector, title, false, &denied)?;
        }
    }
    Ok((sheet.unique_items(), pages))
}

fn add_row(
    sheet: &mut Sheet,
    pos: Position,
    row: &Row,
    inherited: &str,
    denied: &BTreeSet<String>,
) -> Result<()> {
    let Some(href) = field(row, 0).filter(|u| !denied.contains(*u)) else {
        return Ok(());
    };
    let text = field(row, 2).unwrap_or_default();
    sheet.add(
        pos,
        href,
        &format!("{inherited} {text}"),
        field(row, 3),
        field(row, 4),
    )
}

pub fn directory(route: Route, body: &str, season: u32, label: &str) -> Result<Sheet> {
    let mut sheet = Sheet::new(route);
    if !rows(
        body,
        "form input[type=password],form[data-premium]",
        &[("", "type")],
        1,
    )?
    .is_empty()
    {
        return Err(Failure::Permission);
    }
    for row in rows(body, "h1,title", &[("", "")], 4)? {
        if let Some(text) = field(&row, 0) {
            if protected(text) {
                return Err(Failure::Permission);
            }
            if !episode::agrees((Some(season), None), &[text]) {
                return Err(Failure::Stale);
            }
        }
    }
    let denied = excluded(body)?;
    let cells = &[
        ("", "href"),
        ("span.ep-name", ""),
        ("", ""),
        ("", "type"),
        ("", "hreflang"),
    ];
    let items = rows(
        body,
        &format!("div.ep-row,div.ep-row a[href]{SAFE}"),
        cells,
        512,
    )?;
    if items.is_empty() {
        let links = rows(body, &format!("a[href]{SAFE}"), cells, 512)?;
        let mut unlabelled = BTreeMap::new();
        for row in &links {
            let Some(href) = field(row, 0).filter(|u| !denied.contains(*u)) else {
                continue;
            };
            let text = field(row, 2).unwrap_or_default();
            if let Some((_, Some(_))) = episode::explicit(text) {
                if let Some(pos) = row_number(season, text) {
                    add_row(&mut sheet, pos, row, label, &denied)?;
                }
            } else if href.starts_with("https://")
                && !protected(text)
                && episode::explicit(text) == Some((None, None))
            {
                unlabelled.entry((href, text)).or_insert(row);
            }
        }
        if !unlabelled.is_empty() {
            // The alternate layout puts the episode on the anchor's direct
            // parent. A unique visible link and an explicit number must agree.
            // Never substitute the ordinal of a row or a season bundle.
            for parent in rows(
                body,
                "p,li,td,div",
                &[
                    (":scope > a[href]:only-of-type", "href"),
                    ("", ""),
                    (
                        "div,li,p,table,form,script,template,[hidden],[aria-hidden=true]",
                        "",
                    ),
                    (":scope > a[href]:only-of-type", ""),
                ],
                1024,
            )? {
                if parent.get(2).is_some_and(Option::is_some) {
                    continue;
                }
                let Some(href) = field(&parent, 0) else {
                    continue;
                };
                let anchor = field(&parent, 3).unwrap_or_default();
                let Some(row) = unlabelled.get(&(href, anchor)) else {
                    continue;
                };
                let Some(text) = field(&parent, 1).filter(|s| s.len() <= 512) else {
                    continue;
                };
                // DOM text projection concatenates adjacent text nodes.
                // Recover the explicit number from the parent only when
                // its single anchor really supplies the suffix.
                let heading = text
                    .strip_suffix(anchor)
                    .filter(|_| !anchor.is_empty() && !anchor.starts_with(char::is_numeric))
                    .unwrap_or(text)
                    .trim();
                if let Some((_, Some(_))) = episode::explicit(heading)
                    && let Some(pos) = row_number(season, heading)
                {
                    add_row(&mut sheet, pos, row, label, &denied)?;
                }
            }
        }
    } else {
        let mut current = None;
        for row in items {
            if field(&row, 0).is_none() {
                current = field(&row, 1).and_then(|v| row_number(season, v));
            } else if let Some(pos) = current {
                add_row(&mut sheet, pos, &row, label, &denied)?;
            }
        }
    }
    Ok(sheet.unique_items())
}

// Materialize one source choice per actual file ID and one direct server per
// reviewed page. A subtitle alone cannot make an episode playable.
#[derive(Default)]
struct Choices {
    positions: BTreeMap<Position, Vec<Track>>,
    providers: BTreeMap<&'static str, &'static str>,
}

impl Choices {
    fn include(&mut self, sheet: Sheet, from: u32, until: Option<u32>) -> Result<()> {
        for (pos, source) in sheet.tracks {
            if group(pos) < from || until.is_some_and(|v| group(pos) >= v) {
                continue;
            }
            let mut direct = false;
            let mut files = source
                .iter()
                .filter(|v| v.kind == "video" && v.url.is_some());
            let common = files.next().and_then(|first| {
                files
                    .all(|v| v.language == first.language && v.edition == first.edition)
                    .then(|| (first.language.clone(), first.edition.clone()))
            });
            for track in source {
                if track.kind != "video" {
                    continue;
                }
                let choice = if track.deferred_key.is_some() {
                    track
                } else if !direct {
                    direct = true;
                    self.providers
                        .insert(sheet.route.provider(), sheet.route.origin);
                    let mut choice = sheet.route.server(pos)?;
                    if let Some((lang, edition)) = &common {
                        choice.language.clone_from(lang);
                        choice.edition.clone_from(edition);
                    }
                    choice
                } else {
                    continue;
                };
                let list = self.positions.entry(pos).or_default();
                if list.iter().any(|t| t.key == choice.key) {
                    continue;
                }
                if list.len() == 64 {
                    return Err(Failure::InvalidResponse);
                }
                list.push(choice);
            }
        }
        Ok(())
    }
}

fn group(pos: Position) -> u32 {
    match pos {
        Position::Movie => 0,
        Position::Episode(s, _) => s,
    }
}

fn identity(path: &str, directories: &Directories, sheet: &Sheet) -> String {
    let mut hash = DefaultHasher::new();
    hash.write(path.as_bytes());
    for (route, (s, _)) in directories {
        hash.write_u32(*s);
        hash.write(route.url().as_bytes());
    }
    for &pos in sheet.tracks.keys() {
        hash.write(pos.id().as_bytes());
    }
    format!("{:016x}", hash.finish())
}

fn continuation(
    cursor: Option<&str>,
    scope: &str,
    seasons: &BTreeSet<u32>,
) -> Result<(u32, Option<String>)> {
    let Some(cursor) = cursor else {
        return Ok((*seasons.first().ok_or(Failure::Unavailable)?, None));
    };
    let (s, id) = cursor
        .strip_prefix(&format!("{scope}."))
        .and_then(|v| v.split_once('.'))
        .ok_or(Failure::Stale)?;
    let start = number(s)
        .filter(|v| seasons.contains(v))
        .ok_or(Failure::Stale)?;
    Ok((start, (id != "start").then(|| id.to_owned())))
}

pub fn selected(req: &Request, body: &str, title: &str) -> Result<Page> {
    let key = &req.work_key;
    let (sheet, pages) = post(Route::article(key)?, body, title)?;
    let scope = identity(key, &pages, &sheet);
    let seasons: BTreeSet<_> = sheet
        .tracks
        .keys()
        .copied()
        .map(group)
        .chain(pages.values().map(|r| r.0))
        .collect();
    let (start, after) = continuation(req.cursor.as_deref(), &scope, &seasons)?;

    // Never split the same episode across separate resolution windows. A
    // fourth additional page in the same season needs a larger index contract.
    let mut remaining = 3;
    let mut next = None;
    for &s in seasons.range(start..) {
        let count = pages.values().filter(|(n, _)| *n == s).count();
        if count > 3 {
            return Err(Failure::InvalidResponse);
        }
        if count > remaining {
            next = Some(s);
            break;
        }
        remaining -= count;
    }
    let mut choices = Choices::default();
    choices.include(sheet, start, next)?;
    let mut failure = None;
    let mut mismatched = BTreeSet::new();
    for (route, (season, label)) in pages {
        if season < start || next.is_some_and(|v| season >= v) {
            continue;
        }
        // A changed heading can make one directory ineligible without
        // invalidating a second directory for the same season. Keep grant,
        // host session, challenge and resource failures terminal.
        match page::request_page(route.origin, &route.url()) {
            Ok(body) => match directory(route, &body, season, &label) {
                Ok(files) => choices.include(files, start, next)?,
                Err(Failure::Stale) => {
                    mismatched.insert(season);
                }
                Err(other) => return Err(other),
            },
            Err(e @ (Failure::Removed | Failure::Unavailable)) => {
                failure.get_or_insert(e);
            }
            Err(other) => return Err(other),
        }
    }
    if mismatched
        .iter()
        .any(|s| !choices.positions.keys().any(|pos| group(*pos) == *s))
    {
        return Err(Failure::Stale);
    }
    if choices.positions.is_empty() {
        return Err(failure.unwrap_or(Failure::Unavailable));
    }
    if choices.positions.len() > 512 {
        return Err(Failure::InvalidResponse);
    }
    let mut work = Work {
        key: key.to_owned(),
        title: title.to_owned(),
        kind: "mixed".into(),
        ..Work::default()
    };
    for (provider, origin) in choices.providers {
        work.metadata.insert(
            format!("omnira.playback.provider.{provider}"),
            MetadataValue {
                version: 1,
                values: BTreeMap::from([("origin".into(), origin.into())]),
            },
        );
    }
    let mut groups = BTreeMap::new();
    let mut next_cursor = next.map(|n| format!("{scope}.{n}.start"));
    let mut waiting = after;
    for (pos, tracks) in choices.positions {
        let id = pos.id();
        if let Some(first) = &waiting {
            if &id != first || group(pos) != start {
                continue;
            }
            waiting = None;
        }
        if work.parts.len() == 128 {
            next_cursor = Some(format!("{scope}.{}.{id}", group(pos)));
            break;
        }
        let edition = pos.edition();
        let segments = vec![edition.segment("main", tracks)];
        let part = match pos {
            Position::Movie => edition.part(&id, title, segments),
            Position::Episode(s, e) => {
                let collection = groups
                    .entry(s)
                    .or_insert_with(|| season(&format!("s{s}"), &format!("सीज़न {s}"), Some(s)));
                edition.part_in(
                    collection,
                    &id,
                    &format!("एपिसोड {e}"),
                    Some(&e.to_string()),
                    segments,
                )
            }
        };
        work.parts.push(part);
    }
    if waiting.is_some() || work.parts.is_empty() {
        return Err(Failure::Stale);
    }
    work.collections = groups.into_values().collect();
    Ok(Page { work, next_cursor })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn season_and_episode_coordinates_require_explicit_nonpack_evidence() {
        assert_eq!(coordinates("Season 2 Episode 05"), (Some(2), Some(5)));
        assert_eq!(row_number(2, "S02E07"), Some(Position::Episode(2, 7)));
        assert_eq!(row_number(2, "Ep. 3"), Some(Position::Episode(2, 3)));
        for invalid in [
            "S01E03",
            "1080p",
            "Combined 3",
            "EP4 + EP5",
            "EP0",
            "Trailer E03",
            "S2E4-5",
            "Episode 04 / 05",
            "1x03",
            "S02E07E08",
        ] {
            assert_eq!(row_number(2, invalid), None);
        }
    }

    #[test]
    fn cursor_is_bound_to_the_current_article_and_season() {
        let groups = BTreeSet::from([1, 3]);
        assert!(continuation(Some("scope.2.start"), "scope", &groups).is_err());
        assert!(continuation(Some("other.3.s3e2"), "scope", &groups).is_err());
        assert_eq!(
            continuation(Some("scope.3.s3e2"), "scope", &groups).unwrap(),
            (3, Some("s3e2".into()))
        );
    }
}
