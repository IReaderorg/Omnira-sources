// Adapted from IReader-extensions (758284b5800d)
// sources/en/readfrom/main/src/ireader/readfrom/ReadFrom.kt
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use omnira_template_novel_profiles::*;

#[derive(Default)]
pub struct ReadFrom;

fn search(title: &str) -> R<String> {
    Ok(ReadFrom::get(&format!("/build_in_search/?q={}", encode(title)))?.body)
}

// The book itself is page one. A redirect to another page must never
// silently replace either its chapter index or its stored text.
fn reader_page(key: &str) -> R<String> {
    let response = ReadFrom::get(key)?;
    if response.final_url.trim_end_matches('/') != key.trim_end_matches('/') {
        return Err(INVALID.into());
    }
    Ok(response.body)
}

impl Profile for ReadFrom {
    const ID: &'static str = "org.omnira.en.readfrom";
    const VERSION: u32 = 2;
    const NAME: &'static str = "Read From Net";
    const LANG: &'static str = "en";
    const BASE: &'static str = "https://readfrom.net";
    const DESCRIPTION: &'static str =
        "Browse English books and read their numbered public pages on Read From Net.";
    const FEEDS: &'static [(&'static str, &'static str)] = &[("all", "All Books")];
    const PAGES: &'static [Action] = BOTH;

    fn catalog(_: &str, page: u32, query: Option<&str>, _: &[FilterValue]) -> R<BookPage> {
        let (html, rows) = match query {
            Some(_) if page != 1 => return Ok(book_page(Vec::new(), false)),
            Some(q) => (search(q)?, "div.text > article.box"),
            None => (
                Self::get(&format!("/allbooks/page/{page}/"))?.body,
                "#dle-content > article.box",
            ),
        };
        let books = cards::<Self>(&html, rows, "h2.title > a", "h2.title", "img")?;
        Ok(book_page(books, query.is_none() && page < 100))
    }

    fn book_html(key: &str, html: &str) -> R<BookDetails> {
        details::<Self>(
            key,
            html,
            Info {
                title: "center > h2.title",
                cover: "article.box > div > center > div > a > img",
                ..Info::default()
            },
        )
    }

    fn details(key: &str) -> R<BookDetails> {
        let mut book = Self::book_html(key, &reader_page(key)?)?;
        // The catalog holds the byline and synopsis. Accept only an exact work link.
        let doc = Node::parse(&search(&book.title)?)?;
        for card in doc.select("div.text > article.box")? {
            let Some(href) = attr(&card, "h2.title > a", "href")? else {
                continue;
            };
            if Self::key(&href).as_deref() != Ok(key) {
                continue;
            }
            book.author = text(&card, "h5.title > a[title^='Book author - ']")?;
            book.genres = values(&card, "h5.title > a[title^='Genre - ']")?;
            book.description = text(&card, "div.text5")?;
            break;
        }
        Ok(book)
    }

    fn chapters(key: &str, page: u32) -> R<ChapterPage> {
        if page != 1 {
            return Err(INVALID.into());
        }
        Self::index_html(key, &reader_page(key)?)
    }

    fn index_html(key: &str, html: &str) -> R<ChapterPage> {
        let doc = reader_document(html)?;
        if doc
            .select_first(&reader_selector(
                "#textToRead:not([hidden]):not([hidden] *)",
            ))?
            .is_none()
            || doc
                .select_first("div.pages[aria-busy=true], [aria-busy=true] div.pages")?
                .is_some()
        {
            return Err(OFFLINE.into());
        }
        let mut pages = vec![ChapterItem {
            key: key.into(),
            title: "1".into(),
            number: Some(1.0),
            date_upload: None,
        }];
        // Only the first pager belongs to the reader. A link may have a
        // printed title rather than a page number (ReadFrom.getChapterList).
        let Some(pager) = doc.select_first("div.pages:not([hidden]):not([hidden] *)")? else {
            return chapter_page(pages, false);
        };
        let mut seen = BTreeSet::from([key.to_owned()]);
        for link in pager.select("div.pages > a[href]:not(.locked, .paid, .disabled, [hidden], [aria-disabled=true], [aria-busy=true])")? {
            let Some(href) = link.attr("href").and_then(|v| optional(&v)) else { continue };
            let Some(title) = optional(&link.text()) else { continue };
            if href.starts_with('#') || matches!(title.to_ascii_lowercase().as_str(),
                "next" | "previous" | "prev" | "…" | "..." | "«" | "»" | "‹" | "›" | "→" | "←")
            {
                continue;
            }
            let url = Self::key(&href)?;
            if seen.contains(&url) {
                continue;
            }
            let n = number(&title).unwrap_or((pages.len() + 1) as f32);
            if n > 1.0 {
                if pages.len() == 10_000 {
                    return Err(LIMIT.into());
                }
                seen.insert(url.clone());
                pages.push(ChapterItem {
                    key: url,
                    title,
                    number: Some(n),
                    date_upload: None,
                });
            }
        }
        ordered(&mut pages);
        chapter_page(pages, false)
    }

    fn read(key: &str) -> R<Vec<Part>> {
        body::<Self>(
            key,
            &reader_page(key)?,
            &["#textToRead:not([hidden]):not([hidden] *)"],
            "",
            "center, span:empty, div.pages",
        )
    }
}

export_extended_source!(Source<ReadFrom>, ireader_ids = [94, 6553279975040906178]);
