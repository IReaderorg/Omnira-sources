// Adapted from IReader-extensions, sources/ar/arabnovels.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use omnira_template_novel_profiles::*;

#[derive(Default)]
pub struct Novel;

impl Profile for Novel {
    const LANG: &'static str = "ar";
    const ID: &'static str = "org.omnira.ar.arabnovels";
    const VERSION: u32 = 4;
    const NAME: &'static str = "ArabNovels";
    const BASE: &'static str = "https://arabnovels.com";
    const DESCRIPTION: &'static str = "منصة الروايات العربية";
    const PAGES: &'static [Action] = DETAILS;
    const FEEDS: &'static [(&'static str, &'static str)] =
        &[("all", "جميع الروايات"), ("popular", "الأكثر قراءة")];

    fn catalog(feed: &str, n: u32, query: Option<&str>, _: &[FilterValue]) -> R<BookPage> {
        if n > 1 {
            return Err(INVALID.into());
        }
        let href = if feed == "popular" {
            "/novels?sort=popular"
        } else {
            "/novels"
        };
        let mut books = cards::<Self>(
            &Self::get(href)?.body,
            "article.group",
            "a[href*='/novels/']",
            "h3",
            "img",
        )?;
        if let Some(q) = query {
            let term = q.to_lowercase();
            books.retain(|b| b.title.to_lowercase().contains(&term));
        }
        Ok(book_page(books, false))
    }

    fn book_html(key: &str, html: &str) -> R<BookDetails> {
        segment(path(key, Self::BASE, "/novels/")?)?;
        let mut book = details::<Self>(
            key,
            html,
            Info {
                title: "h1",
                author: "a[href^='/u/']",
                cover: "img[src*='/media/covers/']",
                ..Info::default()
            },
        )?;
        let doc = Node::parse(html)?;
        book.description = attr(&doc, "meta[property='og:description']", "content")?;
        book.status = values(&doc, "span, .status")?
            .iter()
            .find_map(|s| status(s));
        Ok(book)
    }

    fn chapters(key: &str, n: u32) -> R<ChapterPage> {
        if n > 1 {
            return Err(INVALID.into());
        }
        let slug = segment(path(key, Self::BASE, "/novels/")?)?;
        let prefix = format!("{}/read/{slug}/", Self::BASE);
        let reader = Self::get(&format!("{prefix}1/"))?;
        let data = flight(&reader.body)?;
        let mut chapters = Vec::new();
        let mut restricted = false;
        // The reader embeds the index alongside unrelated numeric fields.
        // Older pages supply just the array, without an enclosing object.
        let index = data
            .split_once("\"index\":")
            .map_or(data.as_str(), |(_, index)| index)
            .trim_start();
        if index.starts_with('[') {
            let (rows, _) = json_prefix(index)?;
            for row in array(&rows)? {
                if public_chapter(row).is_err() {
                    restricted = true;
                    continue;
                }
                let Some(num) = row["number"]
                    .as_f64()
                    .filter(|n| n.is_finite() && *n > 0.0 && *n <= 1e7)
                else {
                    continue;
                };
                // Original Flight keys interpolate a Double, including integral ".0".
                chapters.push(ChapterItem {
                    key: format!("{prefix}{num:?}/"),
                    title: format!("الفصل {num}"),
                    number: Some(num as f32),
                    date_upload: None,
                });
            }
        }
        if chapters.is_empty() && restricted {
            return Err(LOCKED.into());
        }
        if chapters.is_empty() {
            let html = Self::get(key)?.body;
            for row in utilities::html_rows(&html, "a[href*='/read/']", &[("", "href")], 10_000)? {
                let url = Self::key(field(&row, 0))?;
                let Some(num) = url
                    .strip_prefix(&prefix)
                    .and_then(|s| number(s.trim_end_matches('/')))
                else {
                    continue;
                };
                chapters.push(ChapterItem {
                    key: url,
                    title: format!("الفصل {num}"),
                    number: Some(num),
                    date_upload: None,
                });
            }
        }
        chapters.sort_by(|a, b| {
            a.number
                .partial_cmp(&b.number)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        chapter_page(chapters, false)
    }

    fn read(key: &str) -> R<Vec<Part>> {
        let (slug, part) = path(key, Self::BASE, "/read/")?
            .split_once('/')
            .ok_or(INVALID)?;
        segment(slug)?;
        number(part).ok_or(INVALID)?;
        let html = Self::get(key)?.body;
        let doc = reader_document(&html)?;
        article_gate(&doc)?;
        if let Some(container) =
            doc.select_first(&reader_selector(&visible_section("#chapter-body")))?
            && !container.text().trim().is_empty()
        {
            return project::<Self>(
                key,
                &container.outer_html(),
                "nav, button, [aria-busy=true]",
            );
        }
        let data = flight(&html)?;
        let (_, reader) = data.split_once("chapter-body").ok_or(OFFLINE)?;
        let (_, reference) = reader.split_once("\"__html\":\"$").ok_or(OFFLINE)?;
        let id = reference.split('"').next().ok_or(INVALID)?;
        if id.is_empty() || id.len() > 12 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(INVALID.into());
        }
        let tag = format!("{id}:T");
        let text = data
            .strip_prefix(&tag)
            .or_else(|| data.split_once(&format!("\n{tag}")).map(|(_, value)| value))
            .ok_or(INVALID)?;
        let (size, fragment) = text.split_once(',').ok_or(INVALID)?;
        let len = usize::from_str_radix(size, 16).map_err(|_| INVALID)?;
        project::<Self>(key, fragment.get(..len).ok_or(INVALID)?, "nav, button")
    }
}

export_extended_source!(Source<Novel>, ireader_ids = [7557029473695664746]);
