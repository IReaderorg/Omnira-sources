// Adapted from IReader-extensions (758284b5800d)
// sources/en/mvlempyr/main/src/ireader/mvlempyr/Mvlempyr.kt
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use omnira_template_novel_profiles::*;

#[derive(Default)]
pub struct Mvlempyr;

// The public WordPress listing uses a numeric tag derived from #novel-code.
fn novel_tag(mut code: u64) -> u64 {
    const MODULUS: u64 = 1_999_999_997;
    let mut tag = 1;
    let mut factor = 7;
    while code != 0 {
        if code & 1 == 1 {
            tag = tag * factor % MODULUS;
        }
        factor = factor * factor % MODULUS;
        code >>= 1;
    }
    tag
}

fn posts(tag: u64, page: u32) -> R<(Value, u32)> {
    let url = format!(
        "{}/wp-json/wp/v2/posts?tags={tag}&per_page=500&page={page}",
        Mvlempyr::API[0]
    );
    let response = Mvlempyr::get(&url)?;
    let data = parse(&response.body)?;
    let count = array(&data)?.len();
    let pages = match response.headers.get("x-wp-totalpages") {
        Some(total) => total.parse::<u32>().map_err(|_| INVALID)?,
        None if count < 500 && page == 1 => 1,
        None => return Err(OFFLINE.into()),
    };
    if pages > 100 || count > 500 {
        return Err(LIMIT.into());
    }
    if pages < page {
        return Err(INVALID.into());
    }
    Ok((data, pages))
}

impl Profile for Mvlempyr {
    const ID: &'static str = "org.omnira.en.mvlempyr";
    const VERSION: u32 = 4;
    const NAME: &'static str = "Mvlempyr";
    const LANG: &'static str = "en";
    const BASE: &'static str = "https://www.mvlempyr.io";
    const API: &'static [&'static str] = &["https://chap.heliosarchive.online"];
    const COVERS: &'static [&'static str] = &["https://assets.mvlempyr.app"];
    const DESCRIPTION: &'static str =
        "Find MVLEMPYR titles by review, rating, chapter count or date and read public chapters.";
    const FEEDS: &'static [(&'static str, &'static str)] = &[
        ("reviews", "Most Reviewed"),
        ("rating", "Best Rated"),
        ("chapters", "Chapter Count"),
        ("latest", "Latest Added"),
    ];
    const PAGES: &'static [Action] = BOTH;

    fn catalog(feed: &str, page: u32, query: Option<&str>, _: &[FilterValue]) -> R<BookPage> {
        let data = Self::json(&format!(
            "{}/wp-json/wp/v2/mvl-novels?per_page=10000",
            Self::API[0]
        ))?;
        let needle = query.unwrap_or_default().to_lowercase();
        let mut matches: Vec<_> = array(&data)?
            .iter()
            .filter(|item| {
                let title = string(item, "name");
                !title.is_empty()
                    && !string(item, "slug").is_empty()
                    && (needle.is_empty() || title.to_lowercase().contains(&needle))
            })
            .collect();
        if feed == "latest" {
            matches.sort_by(|a, b| string(b, "createdOn").cmp(string(a, "createdOn")));
        } else {
            let field = match feed {
                "rating" => "average-review",
                "chapters" => "total-chapters",
                _ => "total-reviews",
            };
            let rank = |item: &Value| {
                item[field]
                    .as_f64()
                    .or_else(|| string(item, field).parse::<f64>().ok())
                    .filter(|rank| rank.is_finite())
                    .unwrap_or_default()
            };
            matches.sort_by(|a, b| rank(b).total_cmp(&rank(a)));
        }
        let (range, more) = page_window(matches.len(), page, 20)?;
        let mut books = Vec::new();
        for item in &matches[range] {
            let slug = segment(string(item, "slug"))?;
            let code = scalar(&item["novel-code"]);
            let cover_url = if digits(&code) {
                Self::cover(&format!("{}/images/600/{code}.webp", Self::COVERS[0]))
            } else {
                None
            };
            books.push(BookItem {
                key: Self::key(&format!("/novel/{slug}"))?,
                title: string(item, "name").to_owned(),
                author: None,
                cover_url,
            });
        }
        Ok(book_page(books, more))
    }

    fn book_html(key: &str, html: &str) -> R<BookDetails> {
        let mut book = details::<Self>(
            key,
            html,
            Info {
                title: "h1.novel-title",
                author: "",
                summary: "div.synopsis.w-richtext",
                cover: "img.novel-image",
                state: ".novelstatustextlarge",
                genres: ".genre-tags",
            },
        )?;
        for row in Node::parse(html)?.select("div.additionalinfo.tm10 > div.textwrapper")? {
            if text(&row, "div:first-child")?.is_some_and(|s| s.contains("Author:")) {
                book.author = text(&row, "div:nth-child(2)")?;
                break;
            }
        }
        Ok(book)
    }

    fn index_html(_: &str, html: &str) -> R<ChapterPage> {
        let code = text(&Node::parse(html)?, "#novel-code")?;
        visible_chapters(html, code.as_deref())
    }

    fn chapters(key: &str, page: u32) -> R<ChapterPage> {
        let response = Self::get(key)?;
        if response.final_url.trim_end_matches('/') != key.trim_end_matches('/') {
            return Err(INVALID.into());
        }
        let html = response.body;
        let Some(code) = text(&Node::parse(&html)?, "#novel-code")? else {
            if page != 1 {
                return Err(INVALID.into());
            }
            return visible_chapters(&html, None);
        };
        let tag = novel_tag(code.parse().map_err(|_| INVALID)?);
        // The feed is newest first. Map the requested page to reading order.
        let (first, total) = posts(tag, 1)?;
        if page > total {
            return Err(INVALID.into());
        }
        let data = if page == total {
            first
        } else {
            let (data, current_total) = posts(tag, total - page + 1)?;
            if current_total != total {
                return Err(OFFLINE.into());
            }
            data
        };
        let posts = array(&data)?;
        let mut rows = Vec::new();
        for item in posts.iter().rev() {
            let acf = &item["acf"];
            let restricted = public_chapter(item).is_err() || public_chapter(acf).is_err();
            if (!restricted || !acf["novel_code"].is_null()) && scalar(&acf["novel_code"]) != code {
                return Err(INVALID.into());
            }
            if restricted {
                continue;
            }
            let index = scalar(&acf["chapter_number"]);
            let number = number(&index).ok_or(INVALID)?;
            rows.push(ChapterItem {
                key: Self::key(&format!("/chapter/{code}-{index}"))?,
                title: optional(string(acf, "ch_name")).unwrap_or(index),
                number: Some(number),
                date_upload: None,
            });
        }
        if rows.is_empty() && !posts.is_empty() {
            if total == 1 {
                return Err(LOCKED.into());
            }
            return Ok(ChapterPage {
                chapters: rows,
                has_next_page: page < total,
            });
        }
        chapter_page(rows, page < total)
    }

    fn read(key: &str) -> R<Vec<Part>> {
        let response = Self::get(key)?;
        if response.final_url.trim_end_matches('/') != key.trim_end_matches('/') {
            return Err(INVALID.into());
        }
        let doc = reader_document(&response.body)?;
        let spans = "#chapter > span";
        // A span can hold one segment rather than the entire chapter.
        // When spans exist, keep their order and never fall back to a hidden copy.
        let root = if doc.select_first(spans)?.is_some() {
            spans
        } else {
            "#chapter"
        };
        selected::<Self>(
            key,
            &doc,
            &reader_selector(&visible_section(root)),
            "script, style, nav, button, [aria-busy=true], [hidden], [aria-hidden=true]",
        )
    }
}

// The HTML fallback carries the same novel-code/chapter-number pair as
// WordPress. Without a book code, never combine links for different works.
fn visible_chapters(html: &str, expected: Option<&str>) -> R<ChapterPage> {
    let selector = "a[href*='/chapter/']";
    let mut rows = anchors::<Mvlempyr>(html, selector, "", "")?;
    let mut code = expected.map(str::to_owned);
    for row in &mut rows {
        let suffix = path(&row.key, Mvlempyr::BASE, "/chapter/")?;
        let (id, index) = suffix.split_once('-').ok_or(INVALID)?;
        if !digits(id) || code.get_or_insert_with(|| id.to_owned()).as_str() != id {
            return Err(INVALID.into());
        }
        row.number = Some(number(index).ok_or(INVALID)?);
    }
    ordered(&mut rows);
    chapter_page(rows, false)
}

export_extended_source!(Source<Mvlempyr>, ireader_ids = [79, 1545118809145757900]);
