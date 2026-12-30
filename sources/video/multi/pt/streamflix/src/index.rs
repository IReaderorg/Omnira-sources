// SPDX-License-Identifier: GPL-3.0-or-later
use super::{
    API, BTreeSet, BookPage, Fail, ROOT, Result, Service, StreamFlix, Value, cover, decode, get,
    number, restricted, safe, text,
};
use europe_video::get_projected;
use omnira_source_sdk::protocol::BookItem;
use std::collections::BTreeMap;

const SIZE: usize = 30;

fn categories(action: &str) -> Result<BTreeMap<u32, String>> {
    let rows: Vec<Value> = decode(&get(&format!("{API}{action}"))?)?;
    if rows.len() > 1024 {
        return Err(Fail::InvalidResponse);
    }
    let mut labels = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for row in rows {
        let Some(id) = number(&row["category_id"]) else {
            continue;
        };
        if !seen.insert(id) {
            return Err(Fail::InvalidResponse);
        }
        if safe(&row)
            && let Some(label) = row["category_name"].as_str().and_then(|s| text(s, 96))
            && !label.contains("://")
            && !restricted(label)
        {
            labels.insert(id, label.to_owned());
        }
    }
    Ok(labels)
}

fn category<'a>(
    row: &Value,
    labels: &'a BTreeMap<u32, String>,
    query: Option<&str>,
) -> Option<&'a str> {
    let ids = row["category_ids"]
        .as_array()
        .into_iter()
        .flatten()
        .chain(std::iter::once(&row["category_id"]).filter(|v| !v.is_null()));
    let mut name = None;
    for raw in ids {
        let label = labels.get(&number(raw)?)?;
        // Search every eligible category. Keep walking after a match so
        // an unknown or restricted category still excludes the item.
        if name.is_none() || query.is_some_and(|q| label.to_lowercase().contains(q)) {
            name = Some(label.as_str());
        }
    }
    name
}

pub(super) fn page(kinds: &[&str], query: Option<&str>, n: u32) -> Result<BookPage> {
    let mut skip = (n as usize - 1) * SIZE;
    let mut books = Vec::with_capacity(SIZE);
    for &kind in kinds {
        let (categories_action, action, field, poster) = match kind {
            "movie" => (
                "get_vod_categories",
                "get_vod_streams",
                "stream_id",
                "stream_icon",
            ),
            "series" => ("get_series_categories", "get_series", "series_id", "cover"),
            _ => return Err(Fail::Unsupported),
        };
        let labels = categories(categories_action)?;
        let data: Vec<Value> = decode(&get_projected(
            &format!("{API}{action}"),
            StreamFlix::HOME_FIELDS,
        )?)?;
        if data.len() > 8192 {
            return Err(Fail::InvalidResponse);
        }
        let mut seen = BTreeSet::new();
        for row in data {
            let Some(id) = number(&row[field]) else {
                continue;
            };
            let Some(label) = category(&row, &labels, query) else {
                continue;
            };
            let Some(name) = row["name"].as_str().and_then(|s| text(s, 256)) else {
                continue;
            };
            if !safe(&row)
                || name.contains("://")
                || query.is_some_and(|q| {
                    !name.to_lowercase().contains(q) && !label.to_lowercase().contains(q)
                })
                || !seen.insert(id)
            {
                continue;
            }
            if skip > 0 {
                skip -= 1;
                continue;
            }
            if books.len() == SIZE {
                return Ok(BookPage {
                    books,
                    has_next_page: true,
                });
            }
            books.push(BookItem {
                key: format!("{ROOT}/{kind}/{id}"),
                title: name.into(),
                author: None,
                cover_url: cover(&row[poster]),
            });
        }
    }
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{episodes, public_file};
    use serde_json::json;

    #[test]
    fn unlisted_categories_cannot_be_hidden_by_a_safe_one() {
        let labels = BTreeMap::from([(1, "Drama".to_string())]);
        assert_eq!(
            category(&json!({"category_id":"1"}), &labels, None),
            Some("Drama")
        );
        assert!(category(&json!({"category_ids":[1,9]}), &labels, None).is_none());
        assert!(restricted("🔞"));
        assert!(restricted("Erótico"));
    }

    #[test]
    fn episodes_remain_bound_to_season_and_episode() {
        let data = json!({"episodes":{"1":[{"id":"5","episode_num":1}],
            "2":[{"id":"6","episode_num":1}]}});
        let list = episodes(&data, 33).expect("first episode of each season for the same series");
        assert_eq!(list[0].id, "33-1-1-5");
        assert_eq!(list[1].id, "33-2-1-6");
    }

    #[test]
    fn never_expose_login_paths_or_query_values() {
        for address in [
            "https://media.example.org/series/a/b/v.mp4",
            "https://media.example.org/movie/a/b/v.mp4",
            "https://media.example.org/v.mp4?key=x",
            "http://media.example.org/v.mp4",
            "https://a@media.example.org/v.mp4",
        ] {
            assert!(public_file(&json!({"stream_url":address})).is_err());
        }
    }
}
