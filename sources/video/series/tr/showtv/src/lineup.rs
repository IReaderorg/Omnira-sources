// SPDX-License-Identifier: GPL-3.0-or-later
use crate::{
    BookItem, EP, Episode, Failure, ORIGINS, SELECT, SUFFIX, TITLE, card, catalog, episode,
    episode_no, path, rows, value,
};

pub fn cards(body: &str) -> Result<Vec<BookItem>, Failure> {
    let entries = crate::archive::card_rows(
        body,
        SELECT,
        &[
            ("", "href"),
            ("", "title"),
            ("span.text-base, h2, h3, h4, figcaption p", ""),
            ("img", "alt"),
            ("img", "src"),
            ("img", "data-src"),
            ("img", "data-original"),
        ],
    )?;
    Ok(entries
        .iter()
        .filter_map(|(row, image)| {
            let raw = row.first()?.as_deref()?;
            // Only a canonical same-origin catalogue key survives. Never
            // include any campaign query string in the subsequent request.
            let p = path(raw.split('?').next()?)?;
            if crate::REQUIRE_IMAGE && row[3..].iter().all(Option::is_none) && image.is_none() {
                return None;
            }
            let label = value(row, TITLE)?;
            card(p, label, image.clone())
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
