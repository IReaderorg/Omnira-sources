// Adapted from IReader-extensions, sources/zh/ixdzs8.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use omnira_template_novel_profiles::*;

#[derive(Default)]
pub struct Novel;

impl Profile for Novel {
    const LANG: &'static str = "zh";
    const ID: &'static str = "org.omnira.zh.ixdzs8";
    const VERSION: u32 = 4;
    const NAME: &'static str = "爱下电子书";
    const BASE: &'static str = "https://ixdzs8.com";
    const DESCRIPTION: &'static str = "爱下电子书热门小说";
    const PAGES: &'static [Action] = DETAILS;
    const FEEDS: &'static [(&'static str, &'static str)] = &[("popular", "热门")];

    fn catalog(_: &str, n: u32, query: Option<&str>, _: &[FilterValue]) -> R<BookPage> {
        let path = if let Some(q) = query {
            if n != 1 {
                return Err(INVALID.into());
            }
            format!("/bsearch?q={}", encode(q))
        } else {
            format!("/hot/?page={n}")
        };
        let html = Self::get(&path)?.body;
        let link = ".l-info h3 a";
        let fields = [
            (link, "href"),
            (link, "title"),
            (link, ""),
            (".l-img img", "src"),
            ("", "data-url"),
            ("h3.bname a", ""),
        ];
        let mut books = Vec::new();
        for row in utilities::html_rows(&html, "ul.u-list li.burl", &fields, 512)? {
            let (href, title) = if query.is_some() {
                (field(&row, 4), optional(field(&row, 5)))
            } else {
                (
                    field(&row, 0),
                    optional(field(&row, 1)).or_else(|| optional(field(&row, 2))),
                )
            };
            let (Ok(key), Some(title)) = (Self::key(href), title) else {
                continue;
            };
            books.push(BookItem {
                key,
                title,
                author: None,
                cover_url: Self::cover(field(&row, 3)),
            });
        }
        Ok(book_page(books, query.is_none()))
    }

    fn book_html(key: &str, html: &str) -> R<BookDetails> {
        let mut info = details::<Self>(
            key,
            html,
            Info {
                title: "div.novel .n-text h1",
                cover: "div.novel .n-img img",
                author: "div.novel .n-text p a.bauthor",
                genres: "div.panel div.tags em a",
                ..Info::default()
            },
        )?;
        let doc = Node::parse(html)?;
        if let Some(intro) = doc.select_first("p#intro.pintro")? {
            let text = project::<Self>(key, &intro.outer_html(), "span.icon")?
                .into_iter()
                .filter_map(|v| {
                    if let Part::Text { text } = v {
                        Some(text)
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>()
                .join(" ");
            info.description = optional(&text);
        }
        info.status = if text(&doc, "div.novel .n-text span.end")?.is_some() {
            Some("Completed".into())
        } else if text(&doc, "div.novel .n-text span.lz")?.is_some() {
            Some("Ongoing".into())
        } else {
            None
        };
        Ok(info)
    }

    fn chapters(key: &str, n: u32) -> R<ChapterPage> {
        if n != 1 {
            return Err(INVALID.into());
        }
        let book = Self::get(key)?;
        reject_challenge(&book.body)?;
        let doc = Node::parse(&book.body)?;
        let bid = attr(&doc, "#bid", "value")?
            .filter(|s| digits(s))
            .ok_or(INVALID)?;
        // Do not attach a replacement work's index to an existing book.
        for address in [key, book.final_url.as_str()] {
            if let Ok(id) = path(address, Self::BASE, "/novel/")
                && digits(id)
                && id != bid
            {
                return Err(INVALID.into());
            }
        }
        let data = parse(&Self::form("/novel/clist/", &[("bid", &bid)])?.body)?;
        if scalar(&data["rs"]) != "200" {
            return Err(OFFLINE.into());
        }
        let mut chapters = Vec::new();
        for row in array(&data["data"])? {
            if scalar(&row["ctype"]) != "0" || row["ordernum"].is_null() {
                continue;
            }
            let Some(title) = optional(string(row, "title")) else {
                continue;
            };
            let order = scalar(&row["ordernum"]);
            if !digits(&order) {
                return Err(INVALID.into());
            }
            chapters.push(ChapterItem {
                key: Self::key(&format!("/read/{bid}/p{order}.html"))?,
                title,
                number: number(&order),
                date_upload: None,
            });
        }
        chapter_page(chapters, false)
    }

    fn read(key: &str) -> R<Vec<Part>> {
        let (book, file) = path(key, Self::BASE, "/read/")?
            .split_once('/')
            .ok_or(INVALID)?;
        let order = file
            .strip_prefix('p')
            .and_then(|s| s.strip_suffix(".html"))
            .ok_or(INVALID)?;
        if !digits(book) || !digits(order) {
            return Err(INVALID.into());
        }
        let response = Self::get(key)?;
        reject_challenge(&response.body)?;
        if response.final_url != key {
            return Err(INVALID.into());
        }
        let mut pages = body::<Self>(key, &response.body, &["article section"], "", READER_SKIP)?;
        pages.retain(|v| !matches!(v, Part::Text { text } if text.contains("推薦本書")));
        Ok(pages)
    }
}

// An HTTP 200 can be a verification page. Never follow its challenge.
fn reject_challenge(html: &str) -> R<()> {
    if html.contains("正在進行安全驗證")
        || html.contains("正在进行安全验证")
        || html.contains("?challenge=")
    {
        return Err("source.verification".into());
    }
    Ok(())
}

export_extended_source!(Source<Novel>, ireader_ids = [86, 4971005133293838533]);
