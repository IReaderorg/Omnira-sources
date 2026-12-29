// SPDX-License-Identifier: Apache-2.0
use crate::{Registration, arabic};
use omnira_regional_video::web::{self, Episode, Result};
use omnira_source_sdk::capabilities::Failure;
use std::collections::BTreeSet;

pub(super) fn has_groups(html: &str) -> Result<bool> {
    Ok(!web::rows(
        html,
        ".SeasonsEpisodes, select.episodeoption",
        &[("", "id")],
        64,
    )?
    .is_empty())
}

fn selector_number(id: &str) -> Option<u32> {
    if !(1..=80).contains(&id.len())
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return None;
    }
    let mut parts = id
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty());
    let n = arabic::digits(parts.next()?)?;
    parts.next().is_none().then_some(n)
}

fn number(text: &str) -> Option<u32> {
    if text.contains(['+', '/', '–', '٫'])
        || ['.', '-'].iter().any(|sep| {
            text.split_once(*sep).is_some_and(|(a, b)| {
                a.trim_end().ends_with(char::is_numeric)
                    && b.trim_start().starts_with(char::is_numeric)
            })
        })
    {
        return None;
    }
    arabic::digits(text).or_else(|| arabic::episode(text))
}

fn groups(html: &str) -> Result<Vec<(u32, String, bool)>> {
    let rows = web::rows(html, ".SeasonsEpisodes", &[("", "data-serie")], 12)?;
    let mut seen = BTreeSet::new();
    let mut out = vec![];
    if !rows.is_empty() {
        for row in rows {
            let raw = web::field(&row, 0).ok_or(Failure::InvalidResponse)?;
            let season = arabic::digits(raw).ok_or(Failure::InvalidResponse)?;
            if !seen.insert(season) {
                return Err(Failure::Stale);
            }
            out.push((
                season,
                format!(".SeasonsEpisodes[data-serie='{raw}'] a[href]"),
                false,
            ));
        }
    } else {
        for row in web::rows(html, "select.episodeoption", &[("", "id")], 12)? {
            let id = web::field(&row, 0).ok_or(Failure::InvalidResponse)?;
            let season = selector_number(id).ok_or(Failure::InvalidResponse)?;
            if !seen.insert(season) {
                return Err(Failure::Stale);
            }
            out.push((
                season,
                format!("select.episodeoption[id='{id}'] option[value]"),
                true,
            ));
        }
    }
    Ok(out)
}

pub(super) fn list(html: &str) -> Result<Vec<Episode>> {
    let mut entries = arabic::Episodes::default();
    let mut count = 0;
    for (season, selector, option) in groups(html)? {
        let fields = if option {
            [("", "value"), ("", ""), ("", "title")]
        } else {
            [("", "href"), ("em", ""), ("", "title")]
        };
        let rows = web::rows(html, &selector, &fields, 512)?;
        let before = count;
        for row in rows {
            let Some(link) = web::field(&row, 0).filter(|s| *s != "select-ep") else {
                continue;
            };
            let url = arabic::url(link).ok_or(Failure::Permission)?;
            let path = web::path::<Registration>(&url).ok_or(Failure::Permission)?;
            let hint = web::field(&row, 1).unwrap_or_default();
            let label = web::field(&row, 2).unwrap_or(hint);
            if arabic::blocked(label) || arabic::blocked(hint) {
                continue;
            }
            let n =
                arabic::compatible(number(hint), number(label))?.ok_or(Failure::InvalidResponse)?;
            arabic::compatible(Some(season), arabic::season(label))?;
            let decoded = web::form_value(path)
                .ok_or(Failure::Permission)?
                .replace('-', " ");
            arabic::compatible(Some(season), arabic::season(&decoded))?;
            arabic::compatible(Some(n), arabic::episode(&decoded))?;
            entries.add(&url, label, Some(season), n)?;
            count += 1;
            if count > 512 {
                return Err(Failure::InvalidResponse);
            }
        }
        if count == before {
            return Err(Failure::Unavailable);
        }
    }
    let mut list = entries.finish();
    if list.is_empty() {
        return Err(Failure::Unavailable);
    }
    for item in &mut list {
        let n = item.number.ok_or(Failure::InvalidResponse)?;
        let season = item.season.as_ref().ok_or(Failure::InvalidResponse)?.0;
        item.target = format!("e{season}-{n}/{}", item.target);
        web::route(&item.target)?;
    }
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn season_identity_is_explicit_and_never_selector_syntax() {
        assert_eq!(selector_number("episode-2"), Some(2));
        for id in ["episodes", "season3part2", "#3", "s0", "'2']"] {
            assert_eq!(selector_number(id), None);
        }
        assert_eq!(number("الحلقة ٢٣"), Some(23));
        assert_eq!(number("Episode 21.5"), None);
        assert_eq!(number("الحلقة ٢-٣"), None);
    }
}
