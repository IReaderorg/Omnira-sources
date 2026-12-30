// SPDX-License-Identifier: Apache-2.0
//! Keiyoushi's Japanese Manga-Park publisher, distinct from MangaPark aggregators.
use crate::{SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component as encode;
use std::collections::BTreeSet;

const VIEWS: [(&str, &str); 12] = [
    ("(ランキング) 総合", "ranking?target=all"),
    ("(ランキング) 女性", "ranking?target=woman"),
    ("(ランキング) 男性", "ranking?target=man"),
    ("(ランキング) 大人向け", "ranking?target=adult"),
    ("月曜日", "series/mon"),
    ("火曜日", "series/tue"),
    ("水曜日", "series/wed"),
    ("木曜日", "series/thu"),
    ("金曜日", "series/fri"),
    ("土曜日", "series/sat"),
    ("日曜日", "series/sun"),
    ("完", "series/end"),
];

pub fn filters() -> Vec<FilterDef> {
    vec![FilterDef::Select {
        id: "type".into(),
        label: "表示".into(),
        options: VIEWS.iter().map(|(name, _)| (*name).into()).collect(),
    }]
}

fn listing(mode: &str, query: &str, selected: &str) -> ResultOf<String> {
    if !query.is_empty() {
        return Ok(format!("{SITE}/search/freeword?key={}", encode(query)));
    }
    let path = if !selected.is_empty() {
        VIEWS
            .iter()
            .find(|(name, _)| *name == selected)
            .ok_or(UNSUPPORTED)?
            .1
    } else if mode == "latest" {
        "series"
    } else {
        VIEWS[0].1
    };
    Ok(format!("{SITE}/{path}"))
}

pub fn validate(path: &str) -> ResultOf<()> {
    if path.ends_with('/') || path.contains("/episode/") || local_path(&format!("/{path}"))? != path
    {
        return Err(DENIED.into());
    }
    Ok(())
}

pub fn catalog(mode: &str, query: &str, n: u32, options: &[FilterValue]) -> ResultOf<BookPage> {
    let mut page = BookPage {
        books: vec![],
        has_next_page: false,
    };
    if n != 1 {
        return Ok(page);
    }
    let doc = document(&listing(mode, query, filter_text(options, "type"))?)?;
    let mut seen = BTreeSet::new();
    for row in doc.select("div.list div.rankingHome ul.common-list li a, div.list div.series div.titles li a, div.list div.search-result ul.common-list li a")? {
        let link = href(&row)?;
        let path = link.trim_end_matches('/');
        validate(path)?;
        if seen.insert(path.to_owned()) {
            let title = field(&row,"div.info h3")?.ok_or(BAD)?;
            page.books.push(book(path,&title,attr(&row,"div.thumb > img","src")?.as_deref())?);
        }
    }
    Ok(page)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let info = doc
        .select_first("div.titleMain div.titleInfo")?
        .ok_or(BAD)?;
    let status = field(&info, "div.tag ul li a")?.and_then(|v| {
        if v.contains("完結") {
            Some("Completed".into())
        } else if v.contains("更新") {
            Some("Ongoing".into())
        } else if v.contains("休載中") {
            Some("On hiatus".into())
        } else {
            None
        }
    });
    Ok(BookDetails {
        key,
        title: field(&info, "h1")?.ok_or(BAD)?,
        author: field(&info, "p.author")?,
        description: field(&doc, "p.explanation")?,
        cover_url: cover(attr(&doc, "div.titleThumb img", "src")?.as_deref()),
        genres: info
            .select("div.titleCategory ul li a")?
            .iter()
            .map(Node::text)
            .collect(),
        status,
    })
}

fn episode_id(id: &str) -> ResultOf<()> {
    if id.is_empty()
        || id.len() > 100
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return Err(DENIED.into());
    }
    Ok(())
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let mut page = ChapterPage {
        chapters: vec![],
        has_next_page: false,
    };
    if n != 1 {
        return Ok(page.into());
    }
    let doc = document(&format!("{SITE}/{path}"))?;
    let publication =
        Publication::titled(&field(&doc, "div.titleMain div.titleInfo h1")?.ok_or(BAD)?);
    let mut dates = vec![];
    for row in doc.select("div.chapter ul li[data-chapter-id]")? {
        if row.select_first("div.free-badge img")?.is_none() {
            continue;
        }
        let id = row.attr("data-chapter-id").ok_or(BAD)?;
        episode_id(&id)?;
        let title = field(&row, "p.chapterTitle")?.ok_or(BAD)?;
        let number = row
            .attr("data-chapter-name")
            .and_then(|s| s.parse::<f32>().ok());
        page.chapters
            .push(chapter(path, &id, &format!("🆓 {title}"), number)?);
        dates.push(
            field(&row, "div.date span")?
                .unwrap_or_default()
                .replace('/', "-"),
        );
    }
    if page.chapters.is_empty() {
        return Err(DENIED.into());
    }
    upload_dates(&mut page.chapters, &dates);
    Ok(Index { page, publication })
}

fn public_pages(reply: &Value) -> ResultOf<Vec<String>> {
    let parts = &reply["data"]["chapter"];
    if parts.is_null() {
        return Err(DENIED.into());
    }
    let mut urls = Vec::new();
    for part in array(parts)? {
        let rows = array(&part["images"])?;
        if rows.is_empty() {
            return Err(BAD.into());
        }
        if urls.len() + rows.len() > 1024 {
            return Err(LIMIT.into());
        }
        for row in rows {
            // A free listing is not permission to transform protected images.
            // The upstream passthrough branch requires an empty field. Never
            // decode a nonempty value or discard protected leaves.
            if !row["key"].as_str().ok_or(BAD)?.is_empty() {
                return Err(UNSUPPORTED.into());
            }
            let path = row["path"].as_str().ok_or(BAD)?;
            origin(path)?;
            urls.push(path.to_owned());
        }
    }
    if urls.is_empty() {
        return Err(BAD.into());
    }
    Ok(urls)
}

pub fn images(_: &Selection<'_>, id: &str) -> ResultOf<Images> {
    // The regional reader rechecks the free badge on the selected title
    // before this request, including when the chapter was selected from cache.
    episode_id(id)?;
    public_pages(&json(&format!("{SITE}/api/chapter/{id}"))?).map(Images::Direct)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn ranking_series_and_search_use_distinct_public_routes() {
        assert_eq!(
            listing("popular", "", ""),
            Ok(format!("{SITE}/ranking?target=all"))
        );
        assert_eq!(listing("latest", "", ""), Ok(format!("{SITE}/series")));
        for (name, route) in VIEWS {
            assert_eq!(listing("search", "", name), Ok(format!("{SITE}/{route}")));
        }
        assert_eq!(
            listing("search", "a&b", "月曜日"),
            Ok(format!("{SITE}/search/freeword?key=a%26b"))
        );
    }

    #[test]
    fn protected_group_cannot_be_returned_as_a_shorter_chapter() {
        let plain = json!({"path":format!("{SITE}/file.png"), "key":""});
        for blocked in [json!("protected"), json!(null), json!(false)] {
            let mixed = json!({"data":{"chapter":[{"images":[plain]}, {"images":[{"path":format!("{SITE}/other.png"),"key":blocked}]}]}});
            assert!(public_pages(&mixed).is_err());
        }
    }

    #[test]
    fn episode_cannot_introduce_another_route() {
        for id in ["..", "/other", "1/2", "2?x=y", "%2f", "1#key", " "] {
            assert!(episode_id(id).is_err());
        }
    }
}
