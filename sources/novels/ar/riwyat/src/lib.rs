// Adapted from IReader-extensions, sources/ar/riwyat.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use omnira_template_novel_profiles::*;

#[derive(Default)]
pub struct Novel;

impl Profile for Novel {
    const LANG: &'static str = "ar";
    const ID: &'static str = "org.omnira.ar.riwyat";
    const VERSION: u32 = 4;
    const NAME: &'static str = "Riwyat(cenele)";
    const BASE: &'static str = "https://cenele.com";
    const DESCRIPTION: &'static str = "روايات عربية";
    const PAGES: &'static [Action] = BOTH;
    const FEEDS: &'static [(&'static str, &'static str)] = &[
        ("latest", "الأحدث"),
        ("views", "الأكثر مشاهدة"),
        ("rating", "الأعلى تقييماً"),
        ("promoted", "الأكثر ترويجاً"),
        ("title", "أبجديًا"),
    ];

    fn catalog(feed: &str, n: u32, query: Option<&str>, _: &[FilterValue]) -> R<BookPage> {
        if let Some(q) = query {
            if n != 1 {
                return Err(INVALID.into());
            }
            let data = Self::json(&format!(
                "/wp-admin/admin-ajax.php?action=nhv_manga_suggest&term={}",
                encode(q),
            ))?;
            let mut books = Vec::new();
            for row in array(&data["data"]["items"])? {
                let Ok(key) = Self::key(string(row, "url")) else {
                    continue;
                };
                if !is_work(&key) {
                    continue;
                }
                let Some(title) = optional(string(row, "title")) else {
                    continue;
                };
                books.push(BookItem {
                    key,
                    title,
                    author: None,
                    cover_url: Self::cover(string(row, "thumb")),
                });
            }
            return Ok(book_page(books, false));
        }
        let sort = if feed == "latest" {
            String::new()
        } else {
            format!("m_orderby={feed}&")
        };
        let html = Self::get(&format!("/cont/?{sort}paged={n}"))?.body;
        let link = ".nhv-library-card__title a";
        let mut books = cards::<Self>(
            &html,
            ".nhv-library-card",
            link,
            link,
            ".nhv-library-card__cover img",
        )?;
        books.retain(|v| is_work(&v.key));
        let more = Node::parse(&html)?
            .select_first("a.next.page-numbers")?
            .is_some();
        Ok(book_page(books, more))
    }

    fn book_html(key: &str, html: &str) -> R<BookDetails> {
        details::<Self>(
            key,
            html,
            Info {
                title: "h1.nhv-novel-title, h1.entry-title",
                cover: ".nhv-novel-cover img",
                summary: ".nhv-novel-synopsis p",
                author: ".nhv-novel-meta a[href*='/cont-author/']",
                genres: ".nhv-novel-genres a",
                state: ".nhv-novel-status",
            },
        )
    }

    fn chapters(key: &str, page: u32) -> R<ChapterPage> {
        if page != 1 || !is_work(key) {
            return Err(INVALID.into());
        }
        let page = Self::get(key)?;
        if page.final_url.trim_end_matches('/') != key.trim_end_matches('/') {
            return Err(INVALID.into());
        }
        let doc = Node::parse(&page.body)?;
        if let Some((post, nonce)) = chapter_form(&doc)? {
            return public_index(key, &post, &nonce);
        }
        Self::index_html(key, &page.body)
    }

    fn index_html(key: &str, html: &str) -> R<ChapterPage> {
        if !is_work(key) {
            return Err(INVALID.into());
        }
        if Node::parse(html)?
            .select_first("[data-has-more='true'], [data-has-more='1']")?
            .is_some()
        {
            return Err(OFFLINE.into());
        }
        let mut rows = chapter_rows(key, html)?;
        ordered(&mut rows);
        chapter_page(rows, false)
    }

    fn read(key: &str) -> R<Vec<Part>> {
        path(key, Self::BASE, "/cont/")?
            .split_once('/')
            .ok_or(INVALID)?;
        body::<Self>(
            key,
            &Self::get(key)?.body,
            &[
                &visible_section(".reading-content.current"),
                &visible_section(".reading-content-wrap.chapter-type-text"),
            ],
            "h3.chapter-name",
            concat!(
                "nav, .hidden, [hidden], .ad, .adsbygoogle, .comments-area, ",
                ".nhv-reading-chapter-head, .nhv-reading-meta-strip, ",
                ".nhv-reading-topbar, .nhv-report-slot"
            ),
        )
    }
}

fn is_work(key: &str) -> bool {
    path(key, Novel::BASE, "/cont/").and_then(segment).is_ok()
}

fn chapter_rows(key: &str, html: &str) -> R<Vec<ChapterItem>> {
    let prefix = format!("{}/", key.trim_end_matches('/'));
    // The eight recent links are a preview, even when rendered after the index.
    let mut rows = anchors::<Novel>(
        html,
        "li.wp-manga-chapter:not(.nhv-novel-recent *)",
        "a",
        "a",
    )?;
    rows.retain_mut(|row| {
        row.number = row
            .title
            .strip_prefix("الفصل")
            .and_then(|s| s.strip_prefix(char::is_whitespace))
            .map(str::trim_start)
            .filter(|s| s.starts_with(|c: char| c.is_ascii_digit()))
            .and_then(first_number);
        row.key.starts_with(&prefix)
    });
    Ok(rows)
}

// Read only the two public chapter form fields, never evaluate a script.
fn chapter_form(doc: &Node) -> R<Option<(String, String)>> {
    let mut post =
        attr(doc, "[data-post-id]", "data-post-id")?.or(attr(doc, "[data-post]", "data-post")?);
    let mut nonce = None;
    for tag in doc.select("script:not([src])")? {
        let html = tag.outer_html();
        let Some((_, body)) = html.split_once('>') else {
            continue;
        };
        if post.is_none() {
            post = field_value(body, "postId").map(str::to_owned);
        }
        if nonce.is_none() {
            nonce = field_value(body, "chaptersNonce").map(str::to_owned);
        }
    }
    let Some(nonce) = nonce else {
        return Ok(None);
    };
    let post = post.filter(|n| digits(n) && n.parse::<u32>().is_ok_and(|id| id > 0));
    if nonce.is_empty()
        || nonce.len() > 128
        || !nonce
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
    {
        return Err(INVALID.into());
    }
    Ok(Some((post.ok_or(OFFLINE)?, nonce)))
}

fn field_value<'a>(body: &'a str, name: &str) -> Option<&'a str> {
    let (before, after) = body.split_once(name)?;
    if before.ends_with(|c: char| c.is_alphanumeric() || c == '_') {
        return None;
    }
    let tail = after.trim_start_matches(['"', '\'']).trim_start();
    let value = tail.strip_prefix([':', '='])?.trim_start();
    if let Some(quote @ ('"' | '\'')) = value.chars().next() {
        return value[1..].split_once(quote).map(|(v, _)| v);
    }
    (name == "postId").then(|| value.split([',', '}', ';']).next().unwrap_or("").trim())
}

fn public_index(key: &str, post: &str, nonce: &str) -> R<ChapterPage> {
    let mut rows = Vec::new();
    let mut total = None;
    // One anonymous GET already consumed a request. Never publish a partial
    // descending page as the beginning of a book.
    for n in 1..=99 {
        let response = Novel::form(
            "/wp-admin/admin-ajax.php",
            &[
                ("action", "nhv_manga_single_chapters_page"),
                ("nonce", nonce),
                ("manga_id", post),
                ("volume", "-1"),
                ("page", &n.to_string()),
                ("per_page", "100"),
                ("order", "desc"),
            ],
        )?;
        let data = parse(&response.body)?;
        let count = if n > 1 && data.get("total").is_none() {
            total.ok_or(INVALID)?
        } else {
            page_total(&data["total"]).ok_or(INVALID)?
        };
        if count > 9900 {
            return Err(LIMIT.into());
        }
        if total.replace(count).is_some_and(|old| count != old) {
            return Err(OFFLINE.into());
        }
        let batch = chapter_rows(key, string(&data, "html"))?;
        if batch.is_empty() || batch.len() > 100 {
            return Err(OFFLINE.into());
        }
        rows.extend(batch);
        if flag(&data["has_more"]) != Some(true) {
            rows.reverse();
            ordered(&mut rows);
            let page = chapter_page(rows, false)?;
            if page.chapters.len() as u64 != count {
                return Err(OFFLINE.into());
            }
            return Ok(page);
        }
        if rows.len() as u64 >= count || rows.len() != n * 100 {
            return Err(OFFLINE.into());
        }
    }
    Err(LIMIT.into())
}

export_extended_source!(Source<Novel>, ireader_ids = [23, 3911602848528027929]);
