// SPDX-License-Identifier: GPL-3.0-or-later
use crate::{
    BookItem, EP, Episode, Failure, ORIGINS, SELECT, SUFFIX, TITLE, card, catalog, episode,
    episode_no, path, rows, value,
};

pub fn cards(body: &str) -> Result<Vec<BookItem>, Failure> {
    let entries = rows(
        body,
        SELECT,
        &[
            ("", "href"),
            ("", "title"),
            ("span.text-base, h2, h3, h4, figcaption p", ""),
            ("img", "alt"),
            ("img", "data-src"),
            ("img", "src"),
            ("img", "data-original"),
        ],
    )?;
    Ok(entries
        .iter()
        .filter_map(|row| {
            let p = path(row.first()?.as_deref()?)?;
            if SELECT == "a[href]" && row.get(3..)?.iter().all(Option::is_none) {
                return None;
            }
            let label = value(row, TITLE)?;
            card(p, label, value(row, &[4, 6, 5]))
        })
        .collect())
}

pub fn episodes(key: &str) -> Result<Vec<Episode>, Failure> {
    let url = format!("{}/{}{}", ORIGINS[0], key, SUFFIX);
    let doc = catalog::get(&url)?;
    let entries = rows(
        &doc,
        EP,
        &[
            ("", "href"),
            ("figcaption p, p", ""),
            ("", "title"),
            ("", ""),
        ],
    )?;
    Ok(entries
        .iter()
        .filter_map(|row| {
            let href = row.first()?.as_deref()?;
            let n = episode_no(key, path(href)?)?;
            episode(href, value(row, &[1, 2, 3]), 1, n)
        })
        .collect())
}
