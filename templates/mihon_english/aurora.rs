// SPDX-License-Identifier: Apache-2.0
// Single-author webcomics in the Keiyoushi English registry.
use super::*;
include!("../mihon_mangathemesia/html.rs");

fn responsive(img: &Node, base: &str) -> Reply<String> {
    let mut best = None;
    for attr in ["data-srcset", "srcset"] {
        let Some(set) = img.attr(attr) else {
            continue;
        };
        for value in set.split(',') {
            let mut fields = value.split_whitespace();
            let (Some(src), Some(size)) = (fields.next(), fields.next()) else {
                continue;
            };
            let Some(width) = size.strip_suffix('w').and_then(|s| s.parse::<u32>().ok()) else {
                continue;
            };
            if width > 0
                && fields.next().is_none()
                && best.as_ref().is_none_or(|(w, _)| width > *w)
                && let Ok(url) = link(base, src)
            {
                best = Some((width, url));
            }
        }
    }
    if let Some((_, url)) = best {
        return Ok(url);
    }
    for key in ["data-original", "data-src", "src"] {
        if let Some(src) = img.attr(key)
            && !src.trim().is_empty()
            && !src.starts_with("data:")
        {
            return link(base, &src);
        }
    }
    Err(INVALID.into())
}
pub const RELATED: Option<Related> = None;
pub fn direct() -> Option<LinkHandler> {
    Some(details)
}
pub fn filters() -> Vec<FilterDef> {
    vec![]
}

// Published chapter covers may have no text or alt label. The official
// storyline slug still identifies the arc and chapter without a second fetch.
fn archive_label(key: &str) -> Option<String> {
    let route = path(key)
        .ok()?
        .trim_end_matches('/')
        .strip_prefix("aurora-storyline/arc-")?;
    let (arc, slug) = route.split_once('/')?;
    let chapter = if let Some(raw) = slug.strip_prefix("chapter-") {
        if let Some((n, edition)) = raw.split_once("-arc-") {
            (edition == arc).then_some(n)?
        } else {
            raw
        }
    } else {
        let (edition, n) = slug.strip_prefix("chap-")?.split_once('-')?;
        (edition == arc).then_some(n)?
    };
    let arc = arc.parse::<u32>().ok()?;
    let chapter = chapter.parse::<u32>().ok()?;
    Some(format!("Arc {arc}, Chapter {chapter}"))
}

fn archive() -> Reply<Vec<BookItem>> {
    let url = format!("{BASE}/archive/");
    let mut books = vec![];
    for block in document(&url)?.select(".wp-block-image:has(a)")? {
        let anchor = first(&block, "a")?;
        let key = link(&url, &anchor.attr("href").ok_or(INVALID)?)?;
        let label = anchor.text();
        let title = if label.trim().is_empty() {
            let Some(title) = archive_label(&key) else {
                continue;
            };
            title
        } else {
            label.trim().to_owned()
        };
        books.push(BookItem {
            key,
            title: format!("{NAME} - {title}"),
            author: Some("OSP-Red".into()),
            cover_url: cover(
                &url,
                block
                    .select_first("img")?
                    .and_then(|i| responsive(&i, &url).ok()),
            ),
        });
    }
    Ok(books)
}

pub fn browse(_: &str, query: &str, n: u32, _: &[FilterValue]) -> Reply<BookPage> {
    let needle = query.to_lowercase();
    let books = if n == 1 {
        archive()?
            .into_iter()
            .filter(|b| b.title.to_lowercase().contains(&needle))
            .collect()
    } else {
        vec![]
    };
    Ok(BookPage {
        books,
        has_next_page: false,
    })
}

pub fn details(key: &str) -> Reply<BookDetails> {
    let list = archive()?;
    let completed = list.last().is_some_and(|b| b.key != key);
    let book = list.into_iter().find(|b| b.key == key).ok_or(DENIED)?;
    Ok(BookDetails {
        key: book.key,
        title: book.title,
        author: book.author,
        cover_url: book.cover_url,
        description: Some(
            "A fantasy webcomic written and illustrated by Red of Overly Sarcastic Productions."
                .into(),
        ),
        status: completed.then(|| "Completed".into()),
        genres: vec!["fantasy".into()],
    })
}

fn entries(doc: &Node, base: &str, rows: &mut Vec<ChapterRow>) -> Reply<()> {
    for post in doc.select(".post-content")? {
        let url = link(
            base,
            &first(&post, "a.webcomic-link")?
                .attr("href")
                .ok_or(INVALID)?,
        )?;
        let mut item = chapter(url, first(&post, ".post-title a")?.text())?;
        item.number = item
            .title
            .split_once('.')
            .and_then(|(_, s)| s.split('-').next()?.parse().ok());
        item.date_upload = post
            .select_first(".post-date")?
            .and_then(|n| utilities::date(&n.text()).ok());
        rows.push(item);
    }
    Ok(())
}

pub fn chapters(key: &str) -> Reply<Vec<ChapterRow>> {
    // The negotiated resolver has four requests including the strip. As in
    // the upstream chapter list, read the volume directly. Only its actual
    // webcomic posts can supply selectable keys.
    let prefix = format!("{}/page/", key.trim_end_matches('/'));
    let mut urls = vec![key.to_owned()];
    let mut rows = vec![];
    let mut current = 0;
    while current < urls.len() {
        let url = urls[current].clone();
        let doc = document(&url)?;
        entries(&doc, &url, &mut rows)?;
        if rows.is_empty() {
            return Err(DENIED.into());
        }
        for a in doc.select("#paginav a[title][href]")? {
            let next = link(&url, &a.attr("href").ok_or(INVALID)?)?;
            if next.trim_end_matches('/') == key.trim_end_matches('/') {
                continue;
            }
            let n = next
                .trim_end_matches('/')
                .strip_prefix(&prefix)
                .and_then(|s| s.parse::<u32>().ok())
                .ok_or(DENIED)?;
            if n <= 1 || urls.contains(&next) {
                continue;
            }
            if urls.len() >= 9 {
                return Err(LIMIT.into());
            }
            urls.push(next);
        }
        current += 1;
    }
    Ok(rows)
}

pub fn pages(key: &str) -> Reply<Vec<String>> {
    document(key)?
        .select(".webcomic-media .webcomic-link .attachment-full")?
        .iter()
        .map(|img| responsive(img, key))
        .collect()
}
