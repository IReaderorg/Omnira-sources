// Adapted from IReader-extensions, sources/ar/novelarab.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use omnira_template_novel_profiles::*;

#[derive(Default)]
pub struct Novel;

impl Profile for Novel {
    const LANG: &'static str = "ar";
    const ID: &'static str = "org.omnira.ar.novelarab";
    const VERSION: u32 = 2;
    const NAME: &'static str = "NovelArab";
    const BASE: &'static str = "https://novelarab.com";
    const DESCRIPTION: &'static str = "روايات عربية مترجمة";
    const PAGES: &'static [Action] = BOTH;
    const FEEDS: &'static [(&'static str, &'static str)] =
        &[("latest", "الأحدث"), ("popular", "الأكثر شعبية")];

    fn filters() -> Vec<FilterDef> {
        vec![select("sort", "الترتيب", &["Latest", "Popular"])]
    }

    fn catalog(feed: &str, n: u32, query: Option<&str>, fields: &[FilterValue]) -> R<BookPage> {
        let url = if let Some(q) = query {
            if n != 1 {
                return Err(INVALID.into());
            }
            format!("/?s={}&post_type=wp-manga", encode(q))
        } else {
            let popular = choice(fields, "sort").map_or(feed == "popular", |s| s == "Popular");
            let route = if popular { "ranking" } else { "new" };
            format!("/{route}/page/{n}")
        };
        let html = Self::get(&url)?.body;
        let mut books = cards::<Self>(
            &html,
            ".page-item-detail",
            ".post-title a",
            ".post-title a",
            ".item-thumb img",
        )?;
        if books.is_empty() {
            // The thumbnail is often a separate, empty link. Take both
            // the title and the key from the same nonblank search anchor.
            let items = Node::parse(&html)?.select(".c-tabs-item__content")?;
            if items.len() > 512 {
                return Err(LIMIT.into());
            }
            for item in items {
                for link in item.select("a[href*='/manga/']")? {
                    let Some(title) = optional(&link.text()) else {
                        continue;
                    };
                    let Ok(key) = Self::key(&link.attr("href").unwrap_or_default()) else {
                        continue;
                    };
                    if path(&key, Self::BASE, "/manga/").and_then(segment).is_err() {
                        continue;
                    }
                    books.push(BookItem {
                        key,
                        title,
                        author: None,
                        cover_url: artwork::<Self>(&item, "img")?,
                    });
                    break;
                }
            }
        }
        books.retain(|b| {
            path(&b.key, Self::BASE, "/manga/")
                .and_then(segment)
                .is_ok()
        });
        Ok(book_page(books, query.is_none() && n < 100))
    }

    fn book_html(key: &str, html: &str) -> R<BookDetails> {
        segment(path(key, Self::BASE, "/manga/")?)?;
        details::<Self>(
            key,
            html,
            Info {
                title: ".manga-title h2, .post-title h1",
                author: ".manga-author",
                summary: ".excerpt-content p",
                cover: ".summary_image img",
                genres: ".genres-content a",
                ..Info::default()
            },
        )
    }

    fn index_html(key: &str, html: &str) -> R<ChapterPage> {
        let prefix = format!("{}/", key.trim_end_matches('/'));
        let mut chapters = Vec::new();
        for row in utilities::html_rows(
            html,
            "a[href*='/manga/']",
            &[("", "href"), ("", "")],
            10_000,
        )? {
            let title = field(&row, 1);
            if !title.contains("الفصل") && !title.to_ascii_lowercase().contains("chapter") {
                continue;
            }
            let url = Self::key(field(&row, 0))?;
            if !url.starts_with(&prefix) || url == prefix {
                continue;
            }
            chapters.push(ChapterItem {
                key: url,
                title: title.into(),
                number: None,
                date_upload: None,
            });
        }
        chapter_page(chapters, false)
    }

    fn read(key: &str) -> R<Vec<Part>> {
        if !path(key, Self::BASE, "/manga/")?.contains('/') {
            return Err(INVALID.into());
        }
        let doc = reader_document(&Self::get(key)?.body)?;
        let root = doc
            .select_first(&reader_selector(".reading-content"))?
            .ok_or(OFFLINE)?;
        let images = reader_selector("img.wp-manga-chapter-img, img.wp-manga-reading-image");
        let count = root.select(&images)?.len();
        if count > 0 {
            // A marked page strip takes priority over surrounding captions.
            // Project through the same origin policy as a prose chapter.
            let pages = selected::<Self>(key, &root, &images, "")?;
            if pages.len() != count {
                return Err(OFFLINE.into());
            }
            return Ok(pages);
        }
        project::<Self>(
            key,
            &root.outer_html(),
            "nav, .ads, button, [aria-busy=true]",
        )
    }
}

export_extended_source!(Source<Novel>, ireader_ids = [3940288497625517554]);
