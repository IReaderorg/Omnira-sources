// Adapted from IReader-extensions (758284b5800d)
// sources/en/lightnovelpub/main/src/ireader/lightnovelpub/LightNovelPub.kt
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use omnira_template_novel_profiles::*;

#[derive(Default)]
pub struct LightNovelPub;

impl Profile for LightNovelPub {
    const ID: &'static str = "org.omnira.en.lightnovelpub";
    const VERSION: u32 = 4;
    const NAME: &'static str = "LightNovelPub";
    const LANG: &'static str = "en";
    const BASE: &'static str = "https://www.webnovelpub.me";
    const API: &'static [&'static str] = &["https://www.lightnovelpub.com"];
    const DESCRIPTION: &'static str = "Browse English translations by genre and status and read open chapters from LightNovelPub.";
    const FEEDS: &'static [(&'static str, &'static str)] = &[
        ("popular", "Popular"),
        ("new", "New"),
        ("latest", "Updated"),
    ];
    const PAGES: &'static [Action] = DETAILS;

    fn filters() -> Vec<FilterDef> {
        vec![
            select("status", "Status", &["All", "Completed", "Ongoing"]),
            select(
                "genre",
                "Genre",
                &[
                    "All",
                    "Action",
                    "Adventure",
                    "Drama",
                    "Fantasy",
                    "Harem",
                    "Martial Arts",
                    "Romance",
                    "Tragedy",
                    "Xuanhuan",
                    "Comedy",
                    "Slice of Life",
                    "Mystery",
                    "Supernatural",
                    "Psychological",
                    "Sci-Fi",
                    "Xianxia",
                    "School Life",
                    "Josei",
                    "Wuxia",
                    "Shounen",
                    "Horror",
                    "Mecha",
                    "Historical",
                    "Shoujo",
                    "Seinen",
                    "Sports",
                    "Gender Bender",
                    "Shounen Ai",
                    "Video Games",
                    "Eastern Fantasy",
                    "Contemporary Romance",
                    "Fantasy Romance",
                    "Shoujo Ai",
                    "Yuri",
                ],
            ),
        ]
    }

    fn catalog(feed: &str, page: u32, query: Option<&str>, fields: &[FilterValue]) -> R<BookPage> {
        if let Some(q) = query {
            if page != 1 {
                return Ok(book_page(Vec::new(), false));
            }
            let reply = Self::form(
                &format!("{}/lnsearchlive", Self::API[0]),
                &[("inputContent", q)],
            )?;
            let data = parse(&reply.body)?;
            let html = data["resultview"].as_str().ok_or(INVALID)?;
            return Ok(book_page(
                cards::<Self>(html, ".novel-item", "a", "h4.novel-title", "img")?,
                false,
            ));
        }
        let genre = choice(fields, "genre")
            .unwrap_or("All")
            .to_ascii_lowercase()
            .replace(' ', "-");
        let state = choice(fields, "status")
            .unwrap_or("All")
            .to_ascii_lowercase();
        let order = if feed == "latest" { "updated" } else { feed };
        let html = Self::get(&format!("/browse/{genre}/{order}/{state}/{page}"))?.body;
        let books = cards::<Self>(
            &html,
            ".novel-item",
            ".novel-title > a",
            ".novel-title",
            "img",
        )?;
        let more = page < 100
            && Node::parse(&html)?
                .select_first(
                    ".pagination li.PagedList-skipToNext:not(.disabled, [aria-disabled=true])",
                )?
                .is_some();
        Ok(catalog_page(books, more))
    }

    fn book_html(key: &str, html: &str) -> R<BookDetails> {
        details::<Self>(
            key,
            html,
            Info {
                title: "h1.novel-title",
                author: ".author > a > span",
                summary: ".summary > .content",
                genres: "div.categories > ul > li",
                cover: "figure.cover img",
                state: "div.header-stats > span:last-child",
            },
        )
    }

    fn chapters(key: &str, page: u32) -> R<ChapterPage> {
        let total = {
            let book = Self::get(key)?;
            if book.final_url.trim_end_matches('/') != key.trim_end_matches('/') {
                return Err(INVALID.into());
            }
            let doc = Node::parse(&book.body)?;
            text(&doc, ".header-stats > span:first-child > strong")?
                .and_then(|s| s.replace(',', "").parse::<u32>().ok())
        };
        let url = format!("{}/chapters/page-{page}", key.trim_end_matches('/'));
        let reply = Self::get(&url)?;
        if reply.final_url.trim_end_matches('/') != url {
            return Err(INVALID.into());
        }
        let html = reply.body;
        let listing = Node::parse(&html)?;
        if listing.select_first(".chapter-list[aria-busy=true], [aria-busy=true] .chapter-list, .chapter-list [aria-busy=true]")?.is_some() {
            return Err(OFFLINE.into());
        }
        let prefix = format!("{}/", key.trim_end_matches('/'));
        let fields = [
            (
                "a:not(.locked, .paid, [hidden], [aria-disabled=true])",
                "href",
            ),
            (".chapter-title", ""),
            (".chapter-no", ""),
            (".chapter-update", ""),
        ];
        let mut rows = Vec::new();
        let mut times = Vec::new();
        let selector = ".chapter-list li:not(.locked, .paid, [hidden], [aria-disabled=true])";
        for row in utilities::html_rows(&html, selector, &fields, 100)? {
            let href = field(&row, 0);
            if href.is_empty() || href.starts_with('#') {
                continue;
            }
            let key = Self::key(href)?;
            if !key.starts_with(&prefix) {
                return Err(INVALID.into());
            }
            rows.push(ChapterItem {
                key,
                title: required(field(&row, 1))?,
                number: first_number(field(&row, 2)),
                date_upload: None,
            });
            times.push(field(&row, 3).to_owned());
        }
        dates(&mut rows, &times, None)?;
        let more = total.is_some_and(|n| page * 100 < n)
            || listing.select_first(
                ".pagination li.PagedList-skipToNext:not(.disabled, [aria-disabled=true]) a[href]",
            )?.is_some();
        if page == 100 && more {
            return Err(LIMIT.into());
        }
        if rows.is_empty()
            && listing.select_first(".chapter-list li.locked, .chapter-list li.paid, .chapter-list a.locked, .chapter-list a.paid")?.is_some()
        {
            if page == 1 && !more {
                return Err(LOCKED.into());
            }
            return Ok(ChapterPage { chapters: rows, has_next_page: more });
        }
        chapter_page(rows, more)
    }

    fn read(key: &str) -> R<Vec<Part>> {
        let response = Self::get(key)?;
        if response.final_url.trim_end_matches('/') != key.trim_end_matches('/') {
            return Err(INVALID.into());
        }
        let doc = reader_document(&response.body)?;
        let pages = selected::<Self>(
            key,
            &doc,
            &reader_selector(concat!(
                "#chapter-container p:not(nav p):not(.ads p):not(.ads)",
                ":not([hidden]):not([hidden] p):not([aria-hidden=true]):not([aria-hidden=true] p)"
            )),
            "script, style, nav, .ads, [hidden], [aria-hidden=true], [aria-busy=true]",
        )?;
        with_title(
            pages,
            text(&doc, "#chapter-article .titles h1 .chapter-title")?,
        )
    }
}

export_extended_source!(
    Source<LightNovelPub>,
    ireader_ids = [24, 1730623472997427810]
);
