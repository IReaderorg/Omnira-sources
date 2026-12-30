// Adapted from IReader-extensions (758284b5800d)
// sources/en/novelfire/main/src/ireader/novelfire/Novelfire.kt
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use omnira_template_novel_profiles::*;

#[derive(Default)]
pub struct NovelFire;

// Stop at a challenge. Never substitute a browser identity or retry it.
fn reject_challenge(html: &str) -> R<()> {
    let lower = html.to_ascii_lowercase();
    if [
        "cf-challenge",
        "challenges.cloudflare.com",
        "_cf_chl_opt",
        "<title>just a moment",
        "<title>attention required",
    ]
    .iter()
    .any(|marker| lower.contains(*marker))
    {
        return Err("source.verification".into());
    }
    Ok(())
}

fn has_next(doc: &Node, page: u32) -> R<bool> {
    for link in doc.select(".pagination a[href]:not(.disabled):not(.disabled a):not([aria-disabled=true]):not([hidden])")? {
        let Some(href) = link.attr("href") else { continue };
        let target = href.split('#').next().unwrap_or_default();
        if target.split(['?', '&']).any(|param| {
            param.strip_prefix("page=").and_then(|s| s.parse::<u32>().ok()).is_some_and(|n| n > page)
        }) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn chapter_list(book: &str, html: &str, requested: Option<u32>) -> R<ChapterPage> {
    reject_challenge(html)?;
    let doc = Node::parse(html)?;
    if doc.select_first(".chapter-list[aria-busy=true], [aria-busy=true] .chapter-list, .chapter-list [aria-busy=true]")?.is_some() {
        return Err(OFFLINE.into());
    }
    let active = text(&doc, ".pagination .active, .pagination [aria-current=page]")?
        .and_then(|s| s.parse::<u32>().ok());
    if matches!((requested, active), (Some(a), Some(b)) if a != b) {
        return Err(INVALID.into());
    }
    let page = requested.or(active).unwrap_or(1);
    if !(1..=100).contains(&page) {
        return Err(LIMIT.into());
    }
    let total = attr(&doc, "#gotochapno", "max")?.and_then(|v| v.parse::<u32>().ok());
    let more = total.is_some_and(|n| n > page * 100) || has_next(&doc, page)?;
    // A supplied capture cannot fetch earlier or later pages. Never replace
    // a complete chapter index with only the portion visible in that capture.
    if requested.is_none()
        && (page != 1 || more || doc.select_first(".pagination a[rel=prev]")?.is_some())
    {
        return Err(OFFLINE.into());
    }
    if more && page == 100 {
        return Err(LIMIT.into());
    }
    let prefix = format!(
        "{}/",
        book.split('?').next().ok_or(INVALID)?.trim_end_matches('/')
    );
    let anchor = "a:not(.locked, .paid, .disabled, [hidden], [aria-disabled=true])";
    let fields = [(anchor, "href"), (anchor, "title"), (anchor, "")];
    let mut chapters = Vec::new();
    let rows = ".chapter-list li:not(.locked, .paid, .disabled, [hidden], [hidden] *, [aria-disabled=true])";
    for row in utilities::html_rows(html, rows, &fields, 10_000)? {
        let href = field(&row, 0);
        if href.is_empty() || href.starts_with('#') {
            continue;
        }
        let key = NovelFire::key(href)?;
        let chapter = key.strip_prefix(&prefix).ok_or(INVALID)?;
        if chapter.is_empty() || chapter.split('?').next() == Some("chapters") {
            return Err(INVALID.into());
        }
        chapters.push(ChapterItem {
            key,
            title: optional(field(&row, 1))
                .or_else(|| optional(field(&row, 2)))
                .ok_or(INVALID)?,
            number: None,
            date_upload: None,
        });
    }
    if chapters.is_empty()
        && doc.select_first(".chapter-list li.locked, .chapter-list li.paid, .chapter-list a.locked, .chapter-list a.paid")?.is_some()
    {
        if page == 1 && !more {
            return Err(LOCKED.into());
        }
        return Ok(ChapterPage { chapters, has_next_page: more });
    }
    chapter_page(chapters, more)
}

impl Profile for NovelFire {
    const ID: &'static str = "org.omnira.en.novelfire";
    const VERSION: u32 = 4;
    const NAME: &'static str = "Novelfire";
    const LANG: &'static str = "en";
    const BASE: &'static str = "https://novelfire.net";
    const DESCRIPTION: &'static str =
        "Read open NovelFire chapters and browse latest or popular titles.";
    const FEEDS: &'static [(&'static str, &'static str)] =
        &[("latest", "Latest"), ("popular", "Popular")];
    const PAGES: &'static [Action] = BOTH;

    fn catalog(feed: &str, page: u32, query: Option<&str>, _: &[FilterValue]) -> R<BookPage> {
        let url = if let Some(q) = query {
            format!("/search?keyword={}&page={page}", encode(q))
        } else {
            let sort = if feed == "popular" {
                "rank-top"
            } else {
                "date&tagcon=and"
            };
            format!(
                "/search-adv?ctgcon=and&totalchapter=0&ratcon=min&rating=0&status=-1&sort={sort}&page={page}"
            )
        };
        let html = Self::get(&url)?.body;
        reject_challenge(&html)?;
        let doc = Node::parse(&html)?;
        let rows = if query.is_some() {
            ".novel-list.chapters .novel-item"
        } else {
            ".novel-item"
        };
        let books = cards::<Self>(&html, rows, "a", "h4.novel-title", ".novel-cover img")?;
        Ok(catalog_page(books, page < 100 && has_next(&doc, page)?))
    }

    fn book_html(key: &str, html: &str) -> R<BookDetails> {
        reject_challenge(html)?;
        details::<Self>(
            key,
            html,
            Info {
                title: ".novel-title",
                author: ".author .property-item > span",
                summary: ".summary .content",
                genres: ".categories .property-item",
                cover: ".cover > img",
                state: ".header-stats .ongoing, .header-stats .completed, .header-stats .hiatus, .header-stats span:last-child strong",
            },
        )
    }

    fn chapters(key: &str, page: u32) -> R<ChapterPage> {
        let book = key.split('?').next().ok_or(INVALID)?.trim_end_matches('/');
        let response = Self::get(&format!("{book}/chapters?page={page}"))?;
        chapter_list(book, &response.body, Some(page))
    }

    fn index_html(key: &str, html: &str) -> R<ChapterPage> {
        chapter_list(key, html, None)
    }

    fn read(key: &str) -> R<Vec<Part>> {
        let response = Self::get(key)?;
        reject_challenge(&response.body)?;
        if response.final_url.trim_end_matches('/') != key.trim_end_matches('/') {
            return Err(INVALID.into());
        }
        let doc = reader_document(&response.body)?;
        selected::<Self>(
            key,
            &doc,
            &reader_selector(
                "#content p:not(nav p):not(.ads p):not(.ads):not([hidden]):not([hidden] p)",
            ),
            "script, style, nav, .ads, [aria-busy=true]",
        )
    }
}

export_extended_source!(Source<NovelFire>, ireader_ids = [7165539527173321330]);
