// Adapted from IReader-extensions (758284b5800d)
// sources/en/coolnovel/main/src/ireader/daonovel/CoolNovel.kt
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use omnira_template_novel_profiles::*;

#[derive(Default)]
pub struct CoolNovel;

impl Profile for CoolNovel {
    const ID: &'static str = "org.omnira.en.coolnovel";
    const VERSION: u32 = 4;
    const NAME: &'static str = "Cool Novel";
    const LANG: &'static str = "en";
    const BASE: &'static str = "https://www.novelcool.com";
    const DESCRIPTION: &'static str =
        "English novel listings and public text chapters from NovelCool.";
    const FEEDS: &'static [(&'static str, &'static str)] =
        &[("latest", "Latest"), ("popular", "Popular"), ("new", "New")];
    const PAGES: &'static [Action] = BOTH;

    fn catalog(feed: &str, page: u32, query: Option<&str>, _: &[FilterValue]) -> R<BookPage> {
        if page != 1 {
            return Err(INVALID.into());
        }
        let url = match (query, feed) {
            (Some(q), _) => format!("/search/?wd={}", encode(q)),
            (_, "latest") => "/latest.html".into(),
            (_, "popular") => "/popular.html".into(),
            (_, "new") => "/new_list.html".into(),
            _ => return Err(INVALID.into()),
        };
        let fields = [
            (".book-pic", "title"),
            (".book-pic a", "href"),
            (".book-pic img", "src"),
            (".book-pic a", "title"),
        ];
        let mut books = Vec::new();
        for row in utilities::html_rows(&Self::get(&url)?.body, ".book-item", &fields, 512)? {
            let Some(title) = optional(field(&row, 0)).or_else(|| optional(field(&row, 3))) else {
                continue;
            };
            let Ok(key) = Self::key(field(&row, 1)) else {
                continue;
            };
            books.push(BookItem {
                key,
                title,
                author: None,
                cover_url: Self::cover(field(&row, 2)),
            });
        }
        Ok(book_page(books, false))
    }

    fn book_html(key: &str, html: &str) -> R<BookDetails> {
        details::<Self>(
            key,
            html,
            Info {
                title: ".bookinfo-title, bookinfo-title",
                summary: ".bk-summary-txt",
                cover: ".bookinfo-pic img",
                ..Info::default()
            },
        )
    }

    fn index_html(_: &str, html: &str) -> R<ChapterPage> {
        let mut items = Vec::new();
        let fields = [("", "href"), ("", "title"), ("", "")];
        let row = concat!(
            ".chp-item a[href]:not(.locked, .locked *, .paid, .paid *, [hidden], [hidden] *, ",
            "[aria-disabled=true], [aria-disabled=true] *, [aria-hidden=true], [aria-hidden=true] *)"
        );
        for row in utilities::html_rows(html, row, &fields, 10_000)? {
            let href = field(&row, 0);
            if href.is_empty() || href.starts_with('#') {
                continue;
            }
            let Some(title) = optional(field(&row, 1)).or_else(|| optional(field(&row, 2))) else {
                continue;
            };
            items.push(ChapterItem {
                key: Self::key(href)?,
                title,
                number: None,
                date_upload: None,
            });
        }
        chapter_page(items, false)
    }

    fn read(key: &str) -> R<Vec<Part>> {
        let response = Self::get(key)?;
        if response.final_url.trim_end_matches('/') != key.trim_end_matches('/') {
            return Err(INVALID.into());
        }
        let doc = reader_document(&response.body)?;
        article_gate(&doc)?;
        // The upstream page selector is simply p. Check its ancestors
        // before extracting the paragraph, while the layout is still known.
        let paragraphs = reader_selector(concat!(
            "p:not(nav p):not(footer p):not(header p):not(aside p):not(form p)",
            ":not([hidden]):not([hidden] p):not([aria-hidden=true]):not([aria-hidden=true] p)"
        ));
        selected::<Self>(
            key,
            &doc,
            &paragraphs,
            "nav, script, style, [hidden], [aria-hidden=true], [aria-busy=true]",
        )
    }
}

export_extended_source!(Source<CoolNovel>, ireader_ids = [86, 6155709955353490564]);
