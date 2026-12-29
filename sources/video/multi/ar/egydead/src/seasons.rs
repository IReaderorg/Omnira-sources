// SPDX-License-Identifier: Apache-2.0
use super::{Registration, Shape, arabic, detail, shape};
use omnira_regional_video::web::{self, Episode, Result, Web};
use omnira_source_sdk::{
    capabilities::Failure,
    content::{Page, Request},
    templates::media::season,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    hash::{DefaultHasher, Hasher},
};

fn edition_label(title: &str) -> &'static str {
    if title.contains("مدبلج") {
        "dub"
    } else if title.contains("مترجم") {
        "sub"
    } else {
        "plain"
    }
}

fn coordinate(title: &str, path: &str) -> Result<Option<u32>> {
    let raw = web::form_value(path).ok_or(Failure::InvalidResponse)?;
    let slug = raw.split_once('/').map_or(raw.as_str(), |(_, s)| s);
    arabic::compatible(
        arabic::season(title),
        arabic::season(&slug.replace('-', " ")),
    )
}

pub(super) fn episodes(path: &str, title: &str, html: &str) -> Result<Vec<Episode>> {
    let parent = coordinate(title, path)?;
    let mut output = vec![];
    let mut seen = BTreeMap::new();
    let mut numbers = BTreeMap::new();
    for row in web::rows(
        html,
        ".EpsList li a[href], .episodes-list li a[href]",
        &[("", "href"), ("", ""), ("", "title")],
        512,
    )? {
        let Some(path) = web::field(&row, 0)
            .and_then(detail)
            .filter(|s| shape(s) == Some(Shape::Episode))
        else {
            continue;
        };
        let Some(name) = web::field(&row, 1).or_else(|| web::field(&row, 2)) else {
            continue;
        };
        if name.contains("السابق") || name.contains("التالي") || arabic::blocked(name) {
            continue;
        }
        let group = arabic::compatible(parent, coordinate(name, path)?)?;
        let raw = web::form_value(path).ok_or(Failure::InvalidResponse)?;
        let local = raw.split_once('/').map_or(raw.as_str(), |(_, s)| s);
        let special = web::ordinal(name, &["OVA", "أوفا", "اوفا"]);
        let n = if let Some(n) = special {
            Some(
                n.checked_add(1000)
                    .filter(|n| *n < 2000)
                    .ok_or(Failure::InvalidResponse)?,
            )
        } else {
            arabic::compatible(
                arabic::episode(name).or_else(|| arabic::digits(name)),
                arabic::episode(&local.replace('-', " ")),
            )?
        };
        if let Some(old) = seen.insert(path.to_owned(), (group, n)) {
            if old != (group, n) {
                return Err(Failure::Stale);
            }
            continue;
        }
        // A sub and a dub can share a coordinate but never an episode URL.
        if let Some(n) = n
            && numbers
                .insert((group, n, edition_label(name)), path.to_string())
                .is_some()
        {
            return Err(Failure::Stale);
        }
        let mut record = arabic::film(path, name)?.pop().ok_or(Failure::Stale)?;
        record.number = n;
        record.season = group.map(|s| (s, format!("الموسم {s}")));
        output.push(record);
    }
    output.sort_by_key(|r| (r.season.as_ref().map(|g| g.0), r.number.unwrap_or(u32::MAX)));
    if output.is_empty() {
        return Err(Failure::Unavailable);
    }
    Ok(output)
}

pub(super) fn collection(html: &str) -> Result<Vec<Episode>> {
    let mut films = vec![];
    let mut seen = BTreeSet::new();
    for row in web::rows(
        html,
        "li.movieItem:not(.related-posts li):not(.AlsoWatch li)",
        &[
            ("a[href]", "href"),
            (".BottomTitle,h1,h2,h3", ""),
            ("a", "title"),
        ],
        256,
    )? {
        let Some(path) = web::field(&row, 0)
            .and_then(detail)
            .filter(|s| shape(s) == Some(Shape::Film))
        else {
            continue;
        };
        let Some(name) = web::field(&row, 1).or_else(|| web::field(&row, 2)) else {
            continue;
        };
        if arabic::blocked(name) || !seen.insert(path.to_owned()) {
            continue;
        }
        let year = name
            .split(|c: char| !c.is_numeric())
            .filter_map(arabic::digits)
            .find(|n| (1880..=2199).contains(n))
            .unwrap_or(u32::MAX);
        let mut record = arabic::film(path, name)?.pop().ok_or(Failure::Stale)?;
        record.target.insert_str(0, "franchise/");
        web::route(&record.target)?;
        films.push((year, record));
    }
    films.sort_by_key(|(year, _)| *year);
    Ok(films.into_iter().map(|(_, item)| item).collect())
}

struct Group {
    url: String,
    key: String,
    name: String,
    number: Option<u32>,
}

fn groups(html: &str) -> Result<Vec<Group>> {
    let mut entries = vec![];
    let mut ids = BTreeSet::new();
    let mut seen = BTreeSet::new();
    for row in web::rows(
        html,
        ".seasons-list li.movieItem",
        &[
            ("a[href]", "href"),
            (".BottomTitle,h1,h2,h3", ""),
            ("a", "title"),
        ],
        128,
    )? {
        let path = web::field(&row, 0)
            .and_then(detail)
            .filter(|s| shape(s) == Some(Shape::Season))
            .ok_or(Failure::InvalidResponse)?;
        let url = arabic::url(path).ok_or(Failure::Permission)?;
        if !seen.insert(url.clone()) {
            continue;
        }
        let name = web::field(&row, 1)
            .or_else(|| web::field(&row, 2))
            .filter(|s| s.len() <= 256 && !s.chars().any(char::is_control))
            .ok_or(Failure::InvalidResponse)?;
        if arabic::blocked(name) {
            continue;
        }
        let mut hash = DefaultHasher::new();
        hash.write(url.as_bytes());
        hash.write(edition_label(name).as_bytes());
        let key = format!("sg{:016x}", hash.finish());
        if !ids.insert(key.clone()) {
            return Err(Failure::Stale);
        }
        entries.push(Group {
            url,
            key,
            name: name.to_owned(),
            number: coordinate(name, path)?,
        });
    }
    entries.sort_by_key(|s| s.number.unwrap_or(u32::MAX));
    Ok(entries)
}

// A cursor names a season listed by this exact series, plus the standard
// episode cursor within that season. Never issue a URL supplied in a cursor.
pub(super) fn page(req: &Request) -> Result<Page> {
    let path = Registration::catalog_path(&req.work_key)?;
    let root = format!("{}/{path}", Registration::BASE);
    let html = web::fetch::<Registration>(&root)?;
    if shape(path) != Some(Shape::Series) {
        return Registration::episode_page(req, &html);
    }
    Registration::details(path, &html)?;
    let groups = groups(&html)?;
    if groups.is_empty() {
        return Registration::episode_page(req, &html);
    }
    let (index, cursor) = match req.cursor.as_deref() {
        None => (0, None),
        Some(value) => {
            let (group, next) = value.split_once(':').ok_or(Failure::Stale)?;
            let index = groups
                .iter()
                .position(|g| g.key == group)
                .ok_or(Failure::Stale)?;
            (index, (!next.is_empty()).then(|| next.to_string()))
        }
    };
    let item = &groups[index];
    let key = web::path::<Registration>(&item.url).ok_or(Failure::Permission)?;
    let data = web::fetch::<Registration>(&item.url)?;
    let title = Registration::details(key, &data)?.title;
    let language = edition_label(&title);
    if language != "plain"
        && edition_label(&item.name) != "plain"
        && language != edition_label(&item.name)
    {
        return Err(Failure::Stale);
    }
    let n = arabic::compatible(item.number, coordinate(&title, key)?)?;
    let mut page = Registration::episode_page(
        &Request {
            work_key: key.to_string(),
            cursor,
            ..req.clone()
        },
        &data,
    )?;
    for group in &page.work.collections {
        if let Some(expected) = n
            && group.key != format!("s{expected}")
        {
            return Err(Failure::Stale);
        }
    }
    if page.work.collections.len() > 1 {
        return Err(Failure::Stale);
    }
    page.work.key = req.work_key.clone();
    page.work.collections = vec![season(&item.key, &item.name, n)];
    for item_part in &mut page.work.parts {
        item_part.collection_key = Some(item.key.clone());
    }
    page.next_cursor = match page.next_cursor {
        Some(next) => Some(format!("{}:{next}", item.key)),
        None => groups.get(index + 1).map(|next| format!("{}:", next.key)),
    };
    Ok(page)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edition_and_season_do_not_use_dom_order() {
        assert_eq!(
            coordinate("الموسم الثاني", "season/river-season-2/").expect("season"),
            Some(2)
        );
        assert!(matches!(
            coordinate("Season 3", "season/river-season-2/"),
            Err(Failure::Stale)
        ));
        assert_eq!(edition_label("النهر مدبلج"), "dub");
        assert_eq!(edition_label("النهر مترجم"), "sub");
    }
}
