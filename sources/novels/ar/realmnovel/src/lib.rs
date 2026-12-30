// Adapted from IReader-extensions, sources/ar/realmnovel.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use omnira_template_novel_profiles::*;

#[derive(Default)]
pub struct Novel;

impl Profile for Novel {
    const LANG: &'static str = "ar";
    const ID: &'static str = "org.omnira.ar.realmnovel";
    const VERSION: u32 = 3;
    const NAME: &'static str = "RealmNovel";
    const BASE: &'static str = "https://realmnovel.com";
    const DESCRIPTION: &'static str = "روايات عربية مترجمة ومؤلفة";
    const PAGES: &'static [Action] = BOTH;

    fn catalog(_: &str, n: u32, query: Option<&str>, _: &[FilterValue]) -> R<BookPage> {
        let mut fields = Vec::new();
        if let Some(q) = query {
            fields.push(format!("q={}", encode(q)));
        }
        if n > 1 {
            fields.push(format!("page={n}"));
        }
        let url = if fields.is_empty() {
            "/".into()
        } else {
            format!("/?{}", fields.join("&"))
        };
        let html = Self::get(&url)?.body;
        let mut books = cards::<Self>(&html, "a.g3card", "", ".g3title", ".g3cover img")?;
        books.retain(|b| {
            path(&b.key, Self::BASE, "/novel/")
                .and_then(segment)
                .is_ok()
        });
        let next = Node::parse(&html)?
            .select_first("nav.pager.seo-pager a[rel=next]")?
            .is_some();
        Ok(book_page(books, next))
    }

    fn book_html(key: &str, html: &str) -> R<BookDetails> {
        segment(path(key, Self::BASE, "/novel/")?)?;
        details::<Self>(
            key,
            html,
            Info {
                title: "article.novel-head h1.h1",
                cover: "article.novel-head img.cover",
                summary: "article.novel-head p.desc",
                genres: "article.novel-head a.tag",
                state: "article.novel-head .badge:first-child",
                ..Info::default()
            },
        )
    }

    fn index_html(key: &str, html: &str) -> R<ChapterPage> {
        let prefix = format!("{}/chapter/", key.trim_end_matches('/'));
        let rows = utilities::html_rows(
            html,
            "a.chapter-row[href]:not(.is-locked)",
            &[("", "href")],
            10_000,
        )?;
        let mut chapters = Vec::new();
        for row in rows {
            let Ok(url) = Self::key(field(&row, 0)) else {
                continue;
            };
            let Some(number) = url
                .strip_prefix(&prefix)
                .and_then(|s| s.split('?').next())
                .and_then(|s| s.trim_end_matches('/').parse::<u32>().ok())
            else {
                continue;
            };
            chapters.push(ChapterItem {
                key: url,
                number: Some(number as f32),
                title: format!("الفصل {number}"),
                date_upload: None,
            });
        }
        chapter_page(chapters, false)
    }

    fn read(key: &str) -> R<Vec<Part>> {
        if !key.contains("/chapter/") {
            return Err(INVALID.into());
        }
        let doc = reader_document(&Self::get(key)?.body)?;
        if doc
            .select_first(".chapter-content.is-locked, .is-locked .chapter-content")?
            .is_some()
        {
            return Err(LOCKED.into());
        }
        let root = doc
            .select_first(&reader_selector(".chapter-content"))?
            .ok_or(OFFLINE)?;
        let mut pages = project::<Self>(
            key,
            &root.outer_html(),
            "nav, .is-locked, h1.h1, [aria-busy=true]",
        )?;
        pages.retain(|p| match p {
            Part::Text { text } => ![
                "اقرأ فقط على",
                "إقرأ فقط على",
                "تابع القراءة",
                "الفصل السابق",
                "الفصل التالي",
            ]
            .iter()
            .any(|message| text.contains(*message)),
            _ => true,
        });
        with_title(pages, text(&doc, &reader_selector("h1.h1"))?)
    }
}

export_extended_source!(Source<Novel>, ireader_ids = [9155405429017944360]);
