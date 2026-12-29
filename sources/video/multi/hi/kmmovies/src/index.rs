// SPDX-License-Identifier: Apache-2.0
//! Join the visible episode-list button to its explicit season header and
//! each file button to its own row. Neither row position nor a pack is an episode.
use super::{
    Catalog,
    options::{Position, Route, Sheet},
    page, protected,
};
use omnira_regional_video::{
    Site,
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

fn number(word: &str) -> Option<u32> {
    word.parse().ok().filter(|n| (1..=999_999).contains(n))
}

// Accept "Season 2", "S02E03", "Ep. 3" and a numeric ep-name, never
// infer an episode from a resolution, a year or an arbitrary row index.
fn coordinates(label: &str) -> (Option<u32>, Option<u32>) {
    let mut season = None;
    let mut episode = None;
    let mut expect = None;
    for word in label.split(|c: char| !c.is_ascii_alphanumeric()).filter(|v| !v.is_empty()) {
        let w = word.to_ascii_lowercase();
        match w.as_str() {
            "season" | "s" => { expect = Some('s'); continue; }
            "episode" | "ep" | "e" => { expect = Some('e'); continue; }
            _ => {}
        }
        let (s, e) = if let Some(v) = w.strip_prefix("season") {
            (number(v), None)
        } else if let Some(v) = w.strip_prefix('s') {
            match v.split_once('e') {
                Some((s, e)) => (number(s), number(e)),
                None => (number(v), None),
            }
        } else if let Some(v) = w.strip_prefix("episode")
            .or_else(|| w.strip_prefix("ep")).or_else(|| w.strip_prefix('e'))
        {
            (None, number(v))
        } else {
            match expect {
                Some('s') => (number(&w), None),
                Some('e') => (None, number(&w)),
                _ => (None, None),
            }
        };
        expect = None;
        if s.is_some() && season.is_some() && s != season
            || e.is_some() && episode.is_some() && e != episode
        {
            return (None, None);
        }
        season = season.or(s);
        episode = episode.or(e);
    }
    (season, episode)
}

fn row_number(season: u32, raw: &str) -> Option<Position> {
    if protected(raw) || raw.contains(['+', '&', ',']) {
        return None;
    }
    let (seen, n) = coordinates(raw);
    if seen.is_some_and(|s| s != season) {
        return None;
    }
    Some(Position::Episode(season, n.or_else(|| number(raw))?))
}

fn has_series_marker(body: &str, title: &str) -> Result<bool> {
    if coordinates(title).0.is_some() || !rows(
        body, "div.download-category.tv-series,nav.breadcrumb a[href*='/tv-series']",
        &[("", "class")], 1,
    )?.is_empty() {
        return Ok(true);
    }
    Ok(rows(body, "div.about-highlight-pill", &[
        ("span.about-highlight-label", ""), ("span.about-highlight-value", ""),
    ], 24)?.iter().any(|r| {
        field(r, 0).is_some_and(|v| v.eq_ignore_ascii_case("type"))
            && field(r, 1).is_some_and(|v| v.eq_ignore_ascii_case("series"))
    }))
}

fn anchors(sheet: &mut Sheet, body: &str, selector: &str, title: &str, series: bool) -> Result<()> {
    let mut group = String::new();
    for row in rows(body, selector, &[
        ("", "href"), ("span.category-title", ""), ("span.dl-res", ""),
        ("span.dl-quality", ""), ("", ""), ("", "type"), ("", "hreflang"),
    ], 512)? {
        let Some(href) = field(&row, 0) else {
            group = field(&row, 1).unwrap_or_default().to_owned();
            continue;
        };
        let text = field(&row, 4).unwrap_or_default();
        let label = format!("{group} {} {} {text}",
            field(&row, 2).unwrap_or_default(), field(&row, 3).unwrap_or_default());
        let (s, e) = coordinates(&label);
        let pos = if series {
            let (Some(s), Some(e)) = (s.or_else(|| coordinates(title).0), e) else { continue };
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
    let block = "div.downloads-section div.season-block";
    let selector = format!(
        "{block},{block} div.type-content[data-type^=episodes-] a.dl-btn[href]{SAFE}"
    );
    let sections = rows(body, &selector, &[
        ("", "href"), ("span.season-block-title", ""), ("span.dl-res", ""),
        ("span.dl-quality", ""), ("", "type"), ("", "hreflang"), ("", "title"),
    ], 512)?;
    if !sections.is_empty() {
        let mut current = None;
        for row in sections {
            let Some(href) = field(&row, 0) else {
                current = field(&row, 1).filter(|v| !protected(v)).and_then(|v| coordinates(v).0);
                continue;
            };
            let Some(season) = current else { continue };
            let label = [2, 3, 6].into_iter().filter_map(|i| field(&row, i))
                .collect::<Vec<_>>().join(" ");
            if protected(&label) {
                continue;
            }
            if let Some(pos) = row_number(season, &label) {
                sheet.add(pos, href, &label, field(&row, 4), field(&row, 5))?;
            } else if let Some(route) = Route::directory(&sheet.route.url(), href) {
                let (seen, first) = pages.entry(route).or_insert_with(|| (season, label.clone()));
                if *seen != season {
                    return Err(Failure::Stale);
                }
                if *first != label {
                    first.clear();
                }
            }
        }
        return Ok((sheet, pages));
    }

    if has_series_marker(body, title)? {
        let selector = format!("div.downloads-section a.dl-btn[href]{SAFE}");
        anchors(&mut sheet, body, &selector, title, true)?;
    } else {
        let section = "div.downloads-section div.download-category";
        let selector = format!("{section},{section} div.download-buttons a.dl-btn[href]{SAFE}");
        anchors(&mut sheet, body, &selector, title, false)?;
        if rows(body, &format!("{section} a[href]"), &[("", "href")], 1)?.is_empty() {
            let selector = format!("div.downloads-section a[href]{SAFE},a.dl-btn[href]{SAFE}");
            anchors(&mut sheet, body, &selector, title, false)?;
        }
    }
    Ok((sheet, pages))
}

fn add_row(sheet: &mut Sheet, pos: Position, row: &Row, inherited: &str) -> Result<()> {
    let Some(href) = field(row, 0) else { return Ok(()) };
    let text = field(row, 2).unwrap_or_default();
    let (s, e) = coordinates(text);
    if let Position::Episode(season, episode) = pos
        && (s.is_some_and(|v| v != season) || e.is_some_and(|v| v != episode))
    {
        return Ok(());
    }
    sheet.add(pos, href, &format!("{inherited} {text}"), field(row, 3), field(row, 4))
}

pub fn directory(route: Route, body: &str, season: u32, label: &str) -> Result<Sheet> {
    let mut sheet = Sheet::new(route);
    if !rows(body, "form input[type=password],form[data-premium]", &[("", "type")], 1)?.is_empty() {
        return Err(Failure::Permission);
    }
    for row in rows(body, "h1,title", &[("", "")], 4)? {
        if let Some(text) = field(&row, 0) {
            if protected(text) {
                return Err(Failure::Permission);
            }
            if coordinates(text).0.is_some_and(|v| v != season) {
                return Err(Failure::Stale);
            }
        }
    }
    let cells = &[
        ("", "href"), ("span.ep-name", ""), ("", ""), ("", "type"), ("", "hreflang"),
    ];
    let items = rows(body, &format!("div.ep-row,div.ep-row a[href]{SAFE}"), cells, 512)?;
    if items.is_empty() {
        for row in rows(body, &format!("a[href]{SAFE}"), cells, 512)? {
            if let Some(pos) = field(&row, 2).and_then(|v| row_number(season, v)) {
                add_row(&mut sheet, pos, &row, label)?;
            }
        }
    } else {
        let mut current = None;
        for row in items {
            if field(&row, 0).is_none() {
                current = field(&row, 1).and_then(|v| row_number(season, v));
            } else if let Some(pos) = current {
                add_row(&mut sheet, pos, &row, label)?;
            }
        }
    }
    Ok(sheet)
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
            let mut files = source.iter().filter(|v| v.kind == "video" && v.url.is_some());
            let common = files.next().and_then(|first| {
                files.all(|v| v.language == first.language && v.edition == first.edition)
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
                    self.providers.insert(sheet.route.provider(), sheet.route.origin);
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
    cursor: Option<&str>, scope: &str, seasons: &BTreeSet<u32>,
) -> Result<(u32, Option<String>)> {
    let Some(cursor) = cursor else {
        return Ok((*seasons.first().ok_or(Failure::Unavailable)?, None));
    };
    let (s, id) = cursor.strip_prefix(&format!("{scope}."))
        .and_then(|v| v.split_once('.')).ok_or(Failure::Stale)?;
    let start = number(s).filter(|v| seasons.contains(v)).ok_or(Failure::Stale)?;
    Ok((start, (id != "start").then(|| id.to_owned())))
}

pub fn selected(req: &Request, body: &str, title: &str) -> Result<Page> {
    let key = &req.work_key;
    let (sheet, pages) = post(Route::article(key)?, body, title)?;
    let scope = identity(key, &pages, &sheet);
    let seasons: BTreeSet<_> = sheet.tracks.keys().copied().map(group)
        .chain(pages.values().map(|r| r.0)).collect();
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
    for (route, (season, label)) in pages {
        if season < start || next.is_some_and(|v| season >= v) {
            continue;
        }
        let page = page::request_page(route.origin, &route.url())
            .and_then(|body| directory(route, &body, season, &label));
        match page {
            Ok(files) => choices.include(files, start, next)?,
            Err(e @ (Failure::Removed | Failure::Unavailable)) => {
                failure.get_or_insert(e);
            }
            Err(other) => return Err(other),
        }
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
        work.metadata.insert(format!("omnira.playback.provider.{provider}"), MetadataValue {
            version: 1,
            values: BTreeMap::from([("origin".into(), origin.into())]),
        });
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
                let collection = groups.entry(s).or_insert_with(|| {
                    season(&format!("s{s}"), &format!("सीज़न {s}"), Some(s))
                });
                edition.part_in(
                    collection, &id, &format!("एपिसोड {e}"), Some(&e.to_string()), segments,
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
        for invalid in ["S01E03", "1080p", "Combined 3", "EP4 + EP5", "EP0", "Trailer E03"] {
            assert_eq!(row_number(2, invalid), None);
        }
    }

    #[test]
    fn cursor_is_bound_to_the_current_article_and_season() {
        let groups = BTreeSet::from([1, 3]);
        assert!(continuation(Some("scope.2.start"), "scope", &groups).is_err());
        assert!(continuation(Some("other.3.s3e2"), "scope", &groups).is_err());
        assert_eq!(continuation(Some("scope.3.s3e2"), "scope", &groups).unwrap(),
            (3, Some("s3e2".into())));
    }
}
