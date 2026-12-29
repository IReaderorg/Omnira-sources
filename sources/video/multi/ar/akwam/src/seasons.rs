// SPDX-License-Identifier: Apache-2.0
//! Akwam lists linked seasons in a separate widget with the current
//! season in the heading. Only reciprocal same-site links can advance it.
use super::{Registration, arabic, window::Group};
use omnira_regional_video::web::{self, Result, Web};
use omnira_source_sdk::capabilities::Failure;
use std::collections::{BTreeMap, BTreeSet};

fn season(path: &str, text: &str) -> Result<Option<u32>> {
    if arabic::blocked(path) || arabic::blocked(text) {
        return Err(Failure::Permission);
    }
    let value = arabic::season(text)
        .or_else(|| arabic::digits(text))
        .or_else(|| arabic::season(&format!("الموسم {text}")));
    arabic::compatible(arabic::season(path), value)
}

pub(super) fn current(path: &str, body: &str) -> Result<Option<u32>> {
    let rows = web::rows(body, "h1.entry-title", &[("", "")], 2)?;
    if rows.len() > 1 { return Err(Failure::Stale); }
    season(path, rows.first().and_then(|top| web::field(top, 0)).unwrap_or_default())
}

pub(super) fn listed(path: &str, body: &str) -> Result<Group> {
    let rows = web::rows(
        body, "div.widget-body > a.btn[href*='/series/']",
        &[("", "href"), ("", "")], 64,
    )?;
    if rows.is_empty() { return Ok(vec![]); }
    let mut seasons = BTreeMap::new();
    seasons.insert(path.to_owned(), current(path, body)?);
    for row in rows {
        let target = web::field(&row, 0).and_then(web::path::<Registration>)
            .filter(|p| Registration::kind(p) == Ok("series")).ok_or(Failure::Permission)?;
        let value = season(target, web::field(&row, 1).unwrap_or_default())?;
        let entry = seasons.entry(target.to_owned()).or_default();
        *entry = arabic::compatible(*entry, value)?;
    }
    if seasons.len() == 1 { return Ok(Vec::new()); }
    let mut numbers = BTreeSet::new();
    let mut group = Vec::new();
    for (path, number) in seasons {
        let number = number.ok_or(Failure::Unavailable)?;
        if !numbers.insert(number) { return Err(Failure::Stale); }
        group.push((number, path));
    }
    group.sort_by_key(|(number, _)| *number);
    Ok(group)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_slug_numbers_cannot_reassign_a_season() {
        assert_eq!(season("series/river-s2", "الثاني"), Ok(Some(2)));
        assert_eq!(season("series/river", "الموسم ٣"), Ok(Some(3)));
        assert_eq!(season("series/river-s2", "الموسم الأول"), Err(Failure::Stale));
        assert_eq!(season("series/river", "River"), Ok(None));
    }
}
