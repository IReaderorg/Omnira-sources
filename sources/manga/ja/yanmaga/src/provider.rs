// SPDX-License-Identifier: Apache-2.0
//! Keiyoushi src/ja/yanmaga (manga registration only). See NOTICE.
use crate::{SITE, plain, reader::*};
use omnira_source_sdk::{host::http, simple::encode_query_component as encode};
use std::collections::BTreeSet;

pub fn filters() -> Vec<FilterDef> {
    vec![]
}

pub fn validate(path: &str) -> ResultOf<()> {
    if path == "comics/" || path.ends_with('/') {
        return Err(DENIED.into());
    }
    work_path(path, "comics/")
}

// Extract the publisher's JSON string arguments without running script. A
// second, malformed insertion must never be mistaken for a complete index.
fn fragments(text: &str) -> ResultOf<String> {
    let mut html = String::new();
    let mut rest = text;
    let mut count = 0;
    while let Some((_, args)) = rest.split_once("insertAdjacentHTML(") {
        count += 1;
        if count > 256 {
            return Err(LIMIT.into());
        }
        let (position, value) = args.split_once(',').ok_or(BAD)?;
        let position = position.trim();
        if ![
            "'beforeend'",
            "'afterbegin'",
            "'beforebegin'",
            "'afterend'",
            "\"beforeend\"",
            "\"afterbegin\"",
            "\"beforebegin\"",
            "\"afterend\"",
        ]
        .contains(&position)
        {
            return Err(BAD.into());
        }
        let value = value.trim_start();
        let mut parts = serde_json::Deserializer::from_str(value).into_iter::<String>();
        let chunk = parts.next().ok_or(BAD)?.map_err(|_| BAD)?;
        rest = value[parts.byte_offset()..]
            .trim_start()
            .strip_prefix(')')
            .ok_or(BAD)?;
        html.push_str(&chunk);
    }
    if count == 0 {
        return Err(BAD.into());
    }
    Ok(html)
}

fn additions(path: &str, offset: usize) -> ResultOf<Node> {
    let mut req = HostHttpRequest::get(format!("{SITE}/{path}?offset={offset}"));
    req.use_cookies = false;
    req.allow_redirects = false;
    req.headers
        .insert("X-Requested-With".into(), "XMLHttpRequest".into());
    let response = http::request(&req)?;
    if response.final_url != req.url {
        return Err(DENIED.into());
    }
    match response.status {
        200 if response.body.len() <= 2 * 1024 * 1024 => Node::parse(&fragments(&response.body)?),
        200 => Err(LIMIT.into()),
        401 | 403 => Err(DENIED.into()),
        404 => Err("source.removed".into()),
        429 => Err("source.rate_limited".into()),
        _ => Err("source.unavailable".into()),
    }
}

pub fn catalog(mode: &str, q: &str, n: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    let mut page = BookPage {
        books: vec![],
        has_next_page: false,
    };
    let (doc, row, title, cover_tag, key) = match mode {
        "popular" => {
            if n > 1 {
                return Ok(page);
            }
            let doc = document(&format!("{SITE}/ranking?ranking-index=0"))?
                .select_first("[data-tab-name]")?
                .ok_or(BAD)?;
            (
                doc,
                "a.mod-ranking-v2-link",
                ".mod-ranking-v2-title",
                "img",
                "data-src",
            )
        }
        "latest" => (
            additions("comics/series/newer/more", (n as usize - 1) * 12)?,
            "a.banner-link",
            ".text-wrapper h2",
            ".img-bg-wrapper",
            "data-bg",
        ),
        _ => {
            let mut url = format!("{SITE}/search?q={}", encode(q));
            if n > 1 {
                url.push_str(&format!("&page={n}"));
            }
            let doc = match document(&url) {
                Err(code) if code == "source.removed" => return Ok(page),
                other => other?,
            };
            page.has_next_page = doc.select_first("main a[rel=next]")?.is_some();
            (doc, "main a[href^='/comics/']", "p", "img", "src")
        }
    };
    let mut seen = BTreeSet::new();
    let rows = doc.select(row)?;
    if mode == "latest" {
        page.has_next_page = rows.len() == 12;
    }
    for card in rows {
        if mode == "search" && card.select_first("img")?.is_none() {
            continue;
        }
        let path = href(&card)?.trim_end_matches('/').to_owned();
        validate(&path)?;
        if !seen.insert(path.clone()) {
            continue;
        }
        let source = attr(&card, cover_tag, key)?;
        page.books.push(book(
            &path,
            &field(&card, title)?.ok_or(BAD)?,
            source.as_deref(),
        )?);
    }
    Ok(page)
}

fn load(path: &str) -> ResultOf<(Node, String)> {
    let doc = document(&format!("{SITE}/{path}"))?;
    let title = field(&doc, ".detailv2-outline-title")?.ok_or(BAD)?;
    Ok((doc, title))
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let (doc, title) = load(path)?;
    let authors = doc
        .select(".detailv2-outline-author-item a")?
        .iter()
        .map(Node::text)
        .collect::<Vec<_>>()
        .join(", ");
    let ongoing = doc.select_first(".detailv2-link-note")?.is_some();
    Ok(BookDetails {
        key: format!("{SITE}/{path}"),
        title,
        author: (!authors.is_empty()).then_some(authors),
        description: field(&doc, ".detailv2-description")?,
        genres: doc
            .select(".detailv2-tag .ga-tag")?
            .iter()
            .map(Node::text)
            .collect(),
        cover_url: cover(attr(&doc, ".detailv2-thumbnail-image img", "src")?.as_deref()),
        status: Some(if ongoing { "Ongoing" } else { "Completed" }.into()),
    })
}

fn free(row: &Node) -> ResultOf<bool> {
    if row
        .attr("class")
        .is_some_and(|s| s.split_ascii_whitespace().any(|c| c == "js-modal"))
        || row.select_first(".js-modal")?.is_some()
    {
        return Ok(false);
    }
    for price in row.select(".mod-episode-price")? {
        if price.select_first(".mod-episode-point--free")?.is_none() {
            return Ok(false);
        }
    }
    Ok(true)
}

pub fn chapters(path: &str, n: u32) -> ResultOf<Index> {
    let mut page = ChapterPage {
        chapters: vec![],
        has_next_page: false,
    };
    if n != 1 {
        return Ok(page.into());
    }
    let (_, title) = load(path)?;
    let mut dates = vec![];
    let mut offset = 0;
    let prefix = format!("{path}/");
    let route = format!("{path}/episodes");
    loop {
        if offset >= 8 * 150 {
            return Err(LIMIT.into());
        }
        let doc = additions(&route, offset)?;
        let rows = doc.select("li.mod-episode-item")?;
        if rows.len() > 150 {
            return Err(BAD.into());
        }
        for row in &rows {
            let Some(link) = row.select_first("a.mod-episode-link")? else {
                continue;
            };
            if !free(row)? {
                continue;
            }
            let url = href(&link)?;
            let id = url
                .trim_end_matches('/')
                .strip_prefix(&prefix)
                .filter(|s| !s.contains('/'))
                .ok_or(DENIED)?;
            let name = field(row, ".mod-episode-title")?.ok_or(BAD)?;
            page.chapters.push(chapter(path, id, &name, None)?);
            dates.push(
                field(row, ".mod-episode-date")?
                    .unwrap_or_default()
                    .replace('/', "-"),
            );
        }
        // The offset counts all rows including unavailable ones.
        if rows.len() < 150 {
            break;
        }
        offset += rows.len();
    }
    if page.chapters.is_empty() {
        return Err(DENIED.into());
    }
    upload_dates(&mut page.chapters, &dates);
    page.chapters.reverse();
    Ok(Index {
        page,
        publication: Publication::titled(&title),
    })
}

pub fn images(selection: &Selection<'_>, id: &str) -> ResultOf<Images> {
    let viewer = format!("{SITE}/{}/{id}", &**selection);
    let doc = document(&viewer)?;
    if doc
        .select_first(".ga-rental-modal-sign-up, .ga-modal-open")?
        .is_some()
    {
        return Err(DENIED.into());
    }
    plain::pages(&viewer, &doc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insertion_sequence_is_all_or_nothing() -> ResultOf<()> {
        let script = r#"x.insertAdjacentHTML('beforeend',"<i>a</i>");
                        x.insertAdjacentHTML("beforeend","<i>b</i>");"#;
        assert_eq!(fragments(script)?, "<i>a</i><i>b</i>");
        assert!(
            fragments(&format!(
                "{script}x.insertAdjacentHTML('beforeend', read())"
            ))
            .is_err()
        );
        assert!(fragments("x.insertAdjacentHTML('beforeend',\"a\" + b)").is_err());
        Ok(())
    }
}
