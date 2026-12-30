// Adapted from IReader-extensions (758284b5800d)
// sources/en/storyseedling/main/src/ireader/storyseedling/StorySeedling.kt
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use omnira_template_novel_profiles::*;

#[derive(Default)]
pub struct StorySeedling;

// Only public page fields can seed a catalog form. Do not run x-data or
// follow an authentication redirect, and never send the chapter body POST.
fn page_html(key: &str) -> R<String> {
    let response = StorySeedling::get(key)?;
    if response.final_url.trim_end_matches('/') != StorySeedling::key(key)?.trim_end_matches('/') {
        return Err(DENIED.into());
    }
    Ok(response.body)
}

fn public_page(key: &str) -> R<(String, Node)> {
    let html = page_html(key)?;
    let doc = public_document(&html)?;
    Ok((html, doc))
}

fn public_document(html: &str) -> R<Node> {
    check_verification(reader_document(html)?)
}

fn check_verification(doc: Node) -> R<Node> {
    if doc
        .select_first(".g-recaptcha, .h-captcha, .cf-turnstile, [data-sitekey]")?
        .is_some()
    {
        return Err("source.verification".into());
    }
    Ok(doc)
}

fn form_value(value: &str) -> R<&str> {
    if value.is_empty()
        || value.len() > 128
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return Err(INVALID.into());
    }
    Ok(value)
}

fn catalog_form(fields: &[(&str, &str)]) -> R<Value> {
    let result = parse(&StorySeedling::form("/ajax", fields)?.body)?;
    if flag(&result["captcha"]) == Some(true) {
        return Err("source.verification".into());
    }
    if flag(&result["success"]) == Some(false) {
        return Err(OFFLINE.into());
    }
    Ok(result)
}

fn visible(row: &Value) -> bool {
    public_chapter(row).is_ok()
        && ["private", "paid"]
            .iter()
            .all(|key| row.get(*key).is_none_or(|v| flag(v) == Some(false)))
}

impl Profile for StorySeedling {
    const ID: &'static str = "org.omnira.en.storyseedling";
    const VERSION: u32 = 4;
    const NAME: &'static str = "StorySeedling";
    const LANG: &'static str = "en";
    const BASE: &'static str = "https://storyseedling.com";
    const DESCRIPTION: &'static str = "Browse and search titles shown on the public StorySeedling browse page and read visible chapters only.";
    const FEEDS: &'static [(&'static str, &'static str)] = &[("browse", "Browse")];
    const PAGES: &'static [Action] = BOTH;

    fn filters() -> Vec<FilterDef> {
        vec![select("order", "Order By", &["Recent", "Popular", "A-Z"])]
    }

    fn catalog(_: &str, page: u32, query: Option<&str>, fields: &[FilterValue]) -> R<BookPage> {
        let (html, doc) = public_page("/browse")?;
        let order = match choice(fields, "order") {
            Some("Popular") => "popular",
            Some("A-Z") => "alphabetical",
            _ => "recent",
        };
        if let Some(args) = attr(&doc, "div[ax-load][x-data^='browse(']", "x-data")? {
            let post = args
                .strip_prefix("browse('")
                .and_then(|s| s.strip_suffix("')"))
                .ok_or(INVALID)?;
            let response = catalog_form(&[
                ("search", query.unwrap_or_default()),
                ("orderBy", order),
                ("curpage", &page.to_string()),
                ("post", form_value(post)?),
                ("action", "fetch_browse"),
            ])?;
            let rows = array(&response["data"]["posts"])?;
            if rows.len() > 100 {
                return Err(LIMIT.into());
            }
            let mut books = Vec::new();
            for row in rows.iter().filter(|row| visible(row)) {
                books.push(BookItem {
                    key: Self::key(string(row, "permalink"))?,
                    title: required(string(row, "title"))?,
                    author: None,
                    cover_url: Self::cover(string(row, "thumbnail")),
                });
            }
            // fetch_browse paginates before the public-only projection.
            let more = page < 100 && rows.len() >= 20;
            if more && books.is_empty() {
                return Ok(BookPage {
                    books,
                    has_next_page: true,
                });
            }
            if books.is_empty() && !rows.is_empty() {
                return Err(LOCKED.into());
            }
            return Ok(book_page(books, more));
        }
        // The declarative HTML grid has no remote ordering control.
        if order != "recent" {
            return Err(OFFLINE.into());
        }
        let mut books = cards::<Self>(
            &html,
            "div.grid.grid-cols-2.gap-4 > div",
            "a.block",
            "h3",
            "img",
        )?;
        if books.is_empty() {
            return Err(OFFLINE.into());
        }
        if let Some(q) = query {
            let needle = q.to_lowercase();
            books.retain(|b| b.title.to_lowercase().contains(&needle));
        }
        let (range, more) = page_window(books.len(), page, 20)?;
        Ok(book_page(books.drain(range).collect(), more))
    }

    fn book_html(key: &str, html: &str) -> R<BookDetails> {
        let mut info = details::<Self>(
            key,
            html,
            Info {
                title: "h1",
                author: "div.mb-1 a",
                summary: "",
                genres: "section[x-data*='tab'].relative > div > div > div.flex.flex-wrap > a",
                cover: "img[x-ref='art'].w-full.rounded.shadow-md",
                state: "div.gap-2 span.text-sm",
            },
        )?;
        // The nearby action panel shares the summary's layout classes.
        let doc = Node::parse(html)?;
        if let Some(summary) =
            doc.select_first("div.mb-4.order-2:not([class~='lg:grid-in-buttons'])")?
        {
            let paragraphs = values(&summary, "p")?;
            info.description =
                optional(&paragraphs.join("\n\n")).or_else(|| optional(&summary.text()));
        }
        Ok(info)
    }

    fn chapters(key: &str, page: u32) -> R<ChapterPage> {
        if page != 1 {
            return Err(INVALID.into());
        }
        let html = page_html(key)?;
        let doc = check_verification(Node::parse(&html)?)?;
        // A lock on a single public index link applies only to that entry.
        // Never issue a TOC form request for a page with a lock marker.
        if doc
            .select_first(concat!(
                ".paywall, .chapter-paywall, .post-password-form, .chapter-protected, ",
                ".chapter-locked:not(div.grid.grid-cols-1.gap-4 a[href]), ",
                ".locked-chapter:not(div.grid.grid-cols-1.gap-4 a[href])"
            ))?
            .is_some()
        {
            return Err(LOCKED.into());
        }
        if doc
            .select_first(".chapter-locked, .locked-chapter")?
            .is_some()
        {
            return visible_index(&html);
        }
        let Some(args) = attr(&doc, ".bg-accent div[ax-load][x-data^='toc(']", "x-data")? else {
            return visible_index(&html);
        };
        let (id, post) = args
            .strip_prefix("toc('")
            .and_then(|s| s.strip_suffix("')"))
            .and_then(|s| s.split_once("',"))
            .ok_or(INVALID)?;
        if !digits(id) || id.len() > 20 {
            return Err(INVALID.into());
        }
        let post = form_value(post.trim_start().strip_prefix('\'').ok_or(INVALID)?)?;
        let result = catalog_form(&[("post", post), ("id", id), ("action", "series_toc")])?;
        let entries = array(&result["data"])?;
        let mut chapters = Vec::new();
        for row in entries.iter().filter(|row| visible(row)) {
            chapters.push(ChapterItem {
                key: Self::key(string(row, "url"))?,
                title: required(string(row, "title"))?,
                number: number(&scalar(&row["slug"])),
                date_upload: None,
            });
        }
        if chapters.is_empty() && !entries.is_empty() {
            return Err(LOCKED.into());
        }
        chapter_page(chapters, false)
    }

    fn index_html(_: &str, html: &str) -> R<ChapterPage> {
        // A supplied page is data only. Never use its form fields for a lookup.
        public_document(html)?;
        visible_index(html)
    }

    fn read(key: &str) -> R<Vec<Part>> {
        // Only the existing Content.Fetch public HTML path. No nonce or protected content POST.
        let (_, doc) = public_page(key)?;
        let root = doc
            .select_first(&reader_selector(concat!(
                "div.justify-center > div.mb-4:not([hidden]):not([hidden] *)",
                ":not([aria-hidden=true]):not([aria-hidden=true] *)"
            )))?
            .ok_or(OFFLINE)?;
        selected::<Self>(
            key,
            &root,
            &reader_selector(
                "p:not([hidden]):not([hidden] *):not([aria-hidden=true]):not([aria-hidden=true] *):not(nav *)",
            ),
            "script, style, nav, [hidden], [aria-hidden=true], [aria-busy=true]",
        )
    }
}

fn visible_index(html: &str) -> R<ChapterPage> {
    let links = "div.grid.grid-cols-1.gap-4 a[href]";
    let chapters = anchors::<StorySeedling>(html, links, "", ".truncate")?;
    chapter_page(chapters, false)
}

export_extended_source!(
    Source<StorySeedling>,
    ireader_ids = [500, 1923878708529299131]
);
