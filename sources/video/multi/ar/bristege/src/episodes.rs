// SPDX-License-Identifier: Apache-2.0
use crate::arabic;
use omnira_regional_video::web::{self, Episode, Result};
use omnira_source_sdk::capabilities::Failure;

pub(super) fn groups(html: &str) -> Result<bool> {
    Ok(!web::rows(
        html,
        "section.pds-season,div.pwr-season-panel",
        &[("", "class")],
        1,
    )?
    .is_empty())
}

fn number(title: &str) -> Option<u32> {
    if title.contains(['+', '/', '–', '٫'])
        || ['.', '-'].into_iter().any(|mark| {
            title.split_once(mark).is_some_and(|(a, b)| {
                a.trim_end().ends_with(char::is_numeric)
                    && b.trim_start().starts_with(char::is_numeric)
            })
        })
    {
        return None;
    }
    arabic::episode(title).or_else(|| arabic::digits(title))
}

fn order(text: &str) -> Option<u32> {
    if text == "0" {
        Some(1)
    } else {
        arabic::digits(text)?
            .checked_add(1)
            .filter(|&n| n <= 999_999)
    }
}

pub(super) fn list(path: &str, html: &str, title: &str) -> Result<Vec<Episode>> {
    // Select the group headers and their rows together in DOM order. This
    // retains the season on watch panels which have no stable CSS id.
    let rows = web::rows(
        html,
        concat!(
            "section.pds-season,section.pds-season .pds-episodes article.pds-episode,",
            "div.pwr-season-panel,div.pwr-season-panel ul.pwr-episode-grid li a"
        ),
        &[
            ("", "class"),
            ("", "id"),
            (".pds-season-heading h3,h3.pwr-season-fallback", ""),
            ("h4 a", "href"),
            ("a.pds-thumb", "href"),
            ("h4 a", "title"),
            ("h4 a", ""),
            ("", "href"),
            ("", "title"),
            ("strong", ""),
            ("", "data-order"),
        ],
        512,
    )?;
    if rows.len() >= 512 {
        return Err(Failure::InvalidResponse);
    }
    let mut episodes = arabic::Episodes::default();
    if rows.is_empty() {
        let episode = number(title).ok_or(Failure::Unavailable)?;
        episodes.add(
            path,
            title,
            Some(arabic::season(title).unwrap_or(1)),
            episode,
        )?;
    }
    let mut group = None;
    let mut empty_group = false;
    for row in rows {
        if web::field(&row, 0).is_some_and(|s| {
            s.split_whitespace()
                .any(|v| matches!(v, "pds-season" | "pwr-season-panel"))
        }) {
            if empty_group {
                return Err(Failure::Unavailable);
            }
            let from_id = web::field(&row, 1)
                .and_then(|s| s.strip_prefix("pds-season-"))
                .and_then(arabic::digits);
            let from_label =
                web::field(&row, 2).and_then(|s| arabic::season(s).or_else(|| arabic::digits(s)));
            group = arabic::compatible(from_id, from_label)?;
            empty_group = true;
            continue;
        }
        let href = [3, 4, 7]
            .into_iter()
            .find_map(|i| web::field(&row, i))
            .ok_or(Failure::InvalidResponse)?;
        let label = [5, 6, 8, 9]
            .into_iter()
            .find_map(|i| web::field(&row, i))
            .unwrap_or_default();
        if arabic::blocked(label) {
            continue;
        }
        let url = arabic::url(href).ok_or(Failure::Permission)?;
        let name = web::form_value(href)
            .ok_or(Failure::Permission)?
            .replace(['-', '_'], " ");
        let hinted = arabic::compatible(arabic::season(label), arabic::season(&name))?;
        let season = arabic::compatible(group, hinted)?.unwrap_or(1);
        let explicit =
            arabic::compatible(number(label), web::field(&row, 9).and_then(arabic::digits))?;
        let number = arabic::compatible(explicit, arabic::episode(&name))?
            .or_else(|| web::field(&row, 10).and_then(order))
            .ok_or(Failure::InvalidResponse)?;
        episodes.add(&url, label, Some(season), number)?;
        empty_group = false;
    }
    let mut episodes = episodes.finish();
    if empty_group || episodes.is_empty() {
        return Err(Failure::Unavailable);
    }
    for row in &mut episodes {
        let s = row.season.as_ref().ok_or(Failure::InvalidResponse)?.0;
        let n = row.number.ok_or(Failure::InvalidResponse)?;
        row.target = format!("e{s}-{n}/{}", row.target);
        web::route(&row.target)?;
    }
    Ok(episodes)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_based_episode_order_is_only_a_fallback() {
        assert_eq!(order("0"), Some(1));
        assert_eq!(order("4"), Some(5));
        assert_eq!(order("-1"), None);
        assert_eq!(number("الحلقة ٣"), Some(3));
        assert_eq!(number("Episode 3.5"), None);
    }
}
