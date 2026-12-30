// Adapted from IReader-extensions (758284b5800d)
// sources/en/lightnovels/main/src/ireader/lightnovels/LightNovel.kt
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use omnira_template_novel_profiles::*;

#[derive(Default)]
pub struct LightNovel;

fn next_data(html: &str) -> R<Value> {
    let doc = Node::parse(html)?;
    let data = doc.select_first("script#__NEXT_DATA__")?.ok_or(INVALID)?;
    parse(&data.text())
}

fn props(html: &str) -> R<Value> {
    next_data(html)?
        .pointer_mut("/props/pageProps")
        .filter(|v| v.is_object())
        .map(Value::take)
        .ok_or_else(|| INVALID.into())
}

fn book_key(row: &Value) -> R<String> {
    let slug = segment(string(row, "novel_slug").trim_start_matches('/'))?;
    LightNovel::key(&format!("/novel/{slug}"))
}

fn novel<'a>(data: &'a Value, key: &str) -> R<&'a Value> {
    let row = &data["novelInfo"];
    if book_key(row)? != key.trim_end_matches('/') {
        return Err(INVALID.into());
    }
    Ok(row)
}

impl Profile for LightNovel {
    const ID: &'static str = "org.omnira.en.lightnovels";
    const VERSION: u32 = 4;
    const NAME: &'static str = "LightNovel.me";
    const LANG: &'static str = "en";
    const BASE: &'static str = "https://lightnovels.me";
    const DESCRIPTION: &'static str =
        "English releases, completed novels and public chapters on LightNovel.me.";
    const FEEDS: &'static [(&'static str, &'static str)] = &[
        ("latest", "Latest Release"),
        ("hot", "Hot Novel"),
        ("completed", "Complete Novel"),
    ];
    const ROWS: bool = false;
    const PAGES: &'static [Action] = DETAILS;

    fn catalog(feed: &str, page: u32, query: Option<&str>, _: &[FilterValue]) -> R<BookPage> {
        let limit = if query.is_some() { 200 } else { 20 };
        let offset = u64::from(page - 1) * limit;
        let url = match query {
            Some(q) => format!(
                "/api/search?keyword={}&index={offset}&limit={limit}",
                encode(q)
            ),
            None => {
                let route = match feed {
                    "hot" => "hot-novel",
                    "completed" => "completed-novels",
                    "latest" => "latest-release-novel",
                    _ => return Err(INVALID.into()),
                };
                format!("/api/novel/{route}?index={offset}&limit={limit}")
            }
        };
        let result = Self::json(&url)?;
        let rows = array(&result["results"])?;
        if (page > 1 || !result["index"].is_null()) && result["index"].as_u64() != Some(offset) {
            return Err(INVALID.into());
        }
        if rows.len() as u64 > limit || result["limit"].as_u64().is_some_and(|n| n != limit) {
            return Err(INVALID.into());
        }
        let mut books = Vec::new();
        for row in rows {
            let Some(title) = optional(string(row, "novel_name")) else {
                continue;
            };
            let Ok(key) = book_key(row) else { continue };
            books.push(BookItem {
                key,
                title,
                author: None,
                cover_url: Self::cover(string(row, "novel_image")),
            });
        }
        let more = page < 100 && result["total"].as_u64().is_some_and(|n| n > offset + limit);
        Ok(catalog_page(books, more))
    }

    fn book_html(key: &str, html: &str) -> R<BookDetails> {
        let data = props(html)?;
        let row = novel(&data, key)?;
        Ok(BookDetails {
            key: key.into(),
            title: required(string(row, "novel_name"))?,
            author: optional(string(&data["authors"][0], "name")),
            description: optional(string(row, "novel_description")),
            cover_url: Self::cover(string(row, "novel_image")),
            status: status(string(row, "novel_status")),
            genres: labels(&data["genres"], "name")?,
        })
    }

    fn chapters(key: &str, page: u32) -> R<ChapterPage> {
        const LIMIT_ROWS: u64 = 5000;
        let offset = u64::from(page - 1) * LIMIT_ROWS;
        let data = props(&Self::get(key)?.body)?;
        let id = novel(&data, key)?["novel_id"].as_u64().ok_or(INVALID)?;
        let index = Self::json(&format!(
            "/api/chapters?id={id}&index={offset}&limit={LIMIT_ROWS}"
        ))?;
        let rows = array(&index["results"])?;
        let start = index["start"].as_u64();
        if (page > 1 || !index["start"].is_null()) && start != Some(offset) {
            return Err(INVALID.into());
        }
        let count = rows.len() as u64;
        let total = index["total"].as_u64();
        if total.is_some_and(|n| n < offset + count)
            || index
                .get("size")
                .is_some_and(|v| page_total(v) != Some(count))
        {
            return Err(INVALID.into());
        }
        // Only advance a full, acknowledged ChapterDTO window. Never skip a
        // gap when a short response claims additional chapters.
        let more = total.is_some_and(|n| n > offset + count);
        if count > LIMIT_ROWS
            || ((more || page > 1)
                && (index["limit"].as_u64() != Some(LIMIT_ROWS)
                    || start.is_none()
                    || total.is_none()))
            || (more && (count != LIMIT_ROWS || page == 100))
        {
            return Err(LIMIT.into());
        }
        let mut items = Vec::new();
        let mut times = Vec::new();
        for row in rows {
            if public_chapter(row).is_err() {
                continue;
            }
            if let Some(owner) = row.get("novel_id")
                && scalar(owner) != id.to_string()
            {
                return Err(INVALID.into());
            }
            items.push(ChapterItem {
                key: Self::key(string(row, "slug"))?,
                title: required(string(row, "chapter_name"))?,
                number: number(&scalar(&row["chapter_index"])),
                date_upload: None,
            });
            times.push(string(row, "updated_at").into());
        }
        if items.is_empty() && !rows.is_empty() {
            if page == 1 && !more {
                return Err(LOCKED.into());
            }
            return Ok(ChapterPage {
                chapters: items,
                has_next_page: more,
            });
        }
        dates(&mut items, &times, None)?;
        ordered(&mut items);
        chapter_page(items, more)
    }

    fn read(key: &str) -> R<Vec<Part>> {
        let response = Self::get(key)?;
        if response.final_url.trim_end_matches('/') != key.trim_end_matches('/') {
            return Err(INVALID.into());
        }
        let data = next_data(&response.body)?;
        let chapter = &data["props"]["pageProps"]["cachedChapterInfo"];
        public_chapter(chapter)?;
        // ContentDTO identifies both the routed chapter and the cached
        // result. Reject stale data even when the HTTP URL is unchanged.
        let query = &data["query"];
        let work = &chapter["novel"];
        let route = string(query, "chapterSlug");
        if !route.is_empty() && key.trim_end_matches('/').rsplit('/').next() != Some(route) {
            return Err(INVALID.into());
        }
        for (route, cached) in [
            ("novelSlug", string(work, "novel_slug")),
            ("chapterSlug", string(chapter, "chapter_slug")),
        ] {
            let expected = string(query, route);
            if !expected.is_empty()
                && !cached.is_empty()
                && cached.trim_end_matches('/').rsplit('/').next() != Some(expected)
            {
                return Err(INVALID.into());
            }
        }
        if let (Some(book), Some(parent)) = (chapter.get("novel_id"), work.get("novel_id"))
            && scalar(book) != scalar(parent)
        {
            return Err(INVALID.into());
        }
        let raw = required(string(chapter, "content"))?;
        let html = raw.replace("\\u003c", "<").replace("\\u003e", ">");
        if html.contains('<') {
            article_gate(&reader_document(&html)?)?;
        }
        with_title(
            prose::<Self>(key, &html)?,
            optional(string(chapter, "chapter_name")),
        )
    }
}

export_extended_source!(Source<LightNovel>, ireader_ids = [6, 6348192593570527696]);
