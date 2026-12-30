// SPDX-License-Identifier: Apache-2.0
//! The Kiraboshi registration lives in Keiyoushi src/ja/comicmeteor.
use crate::{SITE, plain, reader::*};
use omnira_source_sdk::host::utilities::join;
use omnira_source_sdk::simple::encode_query_component as encode;
use std::collections::BTreeSet;

const CATEGORIES: &[(&str, &str)] = &[
    ("label", "レーベルから選ぶ"),
    ("genre", "ジャンルから選ぶ"),
    ("category", "カテゴリから選ぶ"),
];

pub fn filters() -> Vec<FilterDef> {
    CATEGORIES
        .iter()
        .map(|(key, heading)| FilterDef::Text {
            id: (*key).into(),
            label: (*heading).into(),
        })
        .collect()
}

pub fn validate(path: &str) -> ResultOf<()> {
    if path.contains('?')
        || path.contains("/episode/")
        || path.ends_with('/')
        || !(1..=4).contains(&path.split('/').count())
        || local_path(&format!("/{path}"))? != path
    {
        return Err(DENIED.into());
    }
    Ok(())
}

fn selection(filters: &[FilterValue]) -> ResultOf<Option<String>> {
    let mut active = CATEGORIES
        .iter()
        .map(|&(id, _)| (id, filter_text(filters, id).trim()))
        .filter(|(_, v)| !v.is_empty());
    let Some((id, label)) = active.next() else {
        return Ok(None);
    };
    if active.next().is_some() {
        return Err(UNSUPPORTED.into());
    }
    // Names are public display data. Use only the matching site-provided
    // value, never a query parameter or URL supplied by a user.
    let doc = document(&format!("{SITE}/titles"))?;
    let prefix = format!("{id}=");
    let mut found = None;
    for link in doc.select("h3 + * a[href]")? {
        if link.text().trim() != label {
            continue;
        }
        let href = link.attr("href").ok_or(BAD)?;
        let Some((path, query)) = href.split_once('?') else {
            continue;
        };
        if !path.is_empty() && local_path(path)?.trim_end_matches('/') != "titles" {
            continue;
        }
        let Some(value) = query.strip_prefix(&prefix) else {
            continue;
        };
        if value.is_empty() || value.contains(['&', '#']) || found.is_some() {
            return Err(BAD.into());
        }
        found = Some(format!("{id}={}", encode(&decode_query_value(value)?)));
    }
    found.map(Some).ok_or_else(|| UNSUPPORTED.into())
}

pub fn catalog(_: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut page = BookPage {
        books: vec![],
        has_next_page: false,
    };
    if n != 1 {
        return Ok(page);
    }
    let (path, query) = if q.is_empty() {
        ("titles", selection(filters)?)
    } else {
        ("search", Some(format!("word={}", encode(q))))
    };
    let mut url = format!("{SITE}/{path}");
    if let Some(params) = &query {
        url.push('?');
        url.push_str(params);
    }
    let doc = document(&url)?;
    let mut seen = BTreeSet::new();
    let mut add = |path: String, title: &str, cover: Option<&str>| -> ResultOf<()> {
        // Keep one canonical work key, including when the fragment and
        // continuation repeat a title with different trailing slashes.
        let path = path.strip_suffix('/').unwrap_or(&path);
        validate(path)?;
        if seen.insert(path.to_owned()) {
            page.books.push(book(path, title, cover)?);
        }
        Ok(())
    };
    for row in doc.select("#titles-container a, .content-container .grid-group .w-auto a")? {
        let img = row.select_first("img")?.ok_or(BAD)?;
        add(
            href(&row)?,
            &img.attr("alt").ok_or(BAD)?,
            img.attr("src").as_deref(),
        )?;
    }
    if let Some(more) = doc.select_first("#more_titles_button")? {
        let cursor = more
            .attr("data-read-at")
            .filter(|s| !s.is_empty() && s.len() <= 256)
            .ok_or(BAD)?;
        let mut url = format!("{SITE}/api/title-list?read_at={}", encode(&cursor));
        if let Some(params) = query {
            url.push('&');
            url.push_str(&params);
        }
        let data = json(&url)?;
        for row in array(&data["data"])? {
            add(
                local_path(required(&row["url"])?)?,
                required(&row["name"])?,
                row["thumbnail"].as_str(),
            )?;
        }
    }
    Ok(page)
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let doc = document(&format!("{SITE}/{path}"))?;
    let authors = doc
        .select("a[href*='/authors/']")?
        .iter()
        .map(Node::text)
        .collect::<Vec<_>>()
        .join(", ");
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title: field(&doc, "main h2")?.ok_or(BAD)?,
        author: (!authors.is_empty()).then_some(authors),
        cover_url: None,
        description: field(&doc, "#plot + div")?,
        genres: doc
            .select("div.pt-5 a.button-gray")?
            .iter()
            .map(Node::text)
            .collect(),
        status: None,
    })
}

fn episode(
    path: &str,
    link: &Node,
    title: &str,
    routes: &mut serde_json::Map<String, Value>,
) -> ResultOf<Option<ChapterItem>> {
    let raw = link.attr("href").ok_or(BAD)?;
    let route = local_path(&join(&format!("{SITE}/{path}"), &raw)?)?;
    let parts = route.trim_end_matches('/').split('/').collect::<Vec<_>>();
    let (label, slug, code) = match parts.as_slice() {
        &[_, label, slug, code] | &[_, label, slug, code, "viewer"] => (label, slug, code),
        _ => return Err(DENIED.into()),
    };
    let work = path.trim_end_matches('/');
    if work.rsplit('/').next() != Some(slug)
        || (work.split('/').count() >= 3 && work.rsplit('/').nth(1) != Some(label))
    {
        return Err(DENIED.into());
    }
    let viewer = format!("{SITE}/pt/{label}/{slug}/{code}/viewer");
    if let Some(previous) = routes.get(code) {
        // Repeated cards can point to the same public reader. An ambiguous
        // code mapping to two different readers is still invalid.
        if previous.as_str() != Some(&viewer) {
            return Err(BAD.into());
        }
        return Ok(None);
    }
    routes.insert(code.to_owned(), Value::String(viewer));
    chapter(path, code, title, None).map(Some)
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
    let mut publication = Publication::titled(&field(&doc, "main h2")?.ok_or(BAD)?);
    let mut routes = serde_json::Map::new();
    let rows = doc.select(".episodes-container .episode-item")?;
    for row in &rows {
        if row.text().contains("未公開話") {
            continue;
        }
        if let Some(link) = row.select_first("a[href]:not([href='']):not([href^='#'])")? {
            let title = field(row, ".episode-item-left")?.ok_or(BAD)?;
            page.chapters
                .extend(episode(path, &link, &title, &mut routes)?);
        }
    }
    if rows.is_empty()
        && let Some(link) = doc.select_first(".header-side a.episode-read[href]")?
    {
        let title = field(&doc, ".latest-episode-title")?.ok_or(BAD)?;
        if !title.contains("未公開話") {
            page.chapters
                .extend(episode(path, &link, &title, &mut routes)?);
            if let Some(s) = field(&doc, ".last-update")? {
                let when = s
                    .split("更新")
                    .next()
                    .unwrap_or_default()
                    .trim()
                    .replace(['年', '月'], "-")
                    .trim_end_matches('日')
                    .to_owned();
                upload_dates(&mut page.chapters, &[when]);
            }
        }
    }
    if page.chapters.is_empty() {
        return Err(DENIED.into());
    }
    page.chapters.reverse();
    publication.current_index = Some(Value::Object(routes));
    Ok(Index { page, publication })
}

pub fn images(selection: &Selection<'_>, id: &str) -> ResultOf<Images> {
    let url = required(&selection.index()?[id])?;
    plain::pages(url, &document(url)?)
}
