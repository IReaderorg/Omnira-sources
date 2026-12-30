// Adapted from IReader-extensions (758284b5800d)
// sources/en/wuxiaworld/main/src/ireader/wuxiaworld/Wuxiaworld.kt
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use omnira_template_novel_profiles::*;

#[derive(Default)]
pub struct Wuxiaworld;

// Match the English ChapterInfo number forms. A volume number or a year
// elsewhere in the title is not the chapter ordinal.
fn chapter_number(title: &str) -> Option<f32> {
    let lower = title.to_ascii_lowercase();
    for prefix in ["chapter", "episode", "ch.", "ep.", "ch", "ep"] {
        if let Some((before, after)) = lower.split_once(prefix)
            && !before.ends_with(char::is_alphabetic)
            && after.trim_start().starts_with(|c: char| c.is_ascii_digit())
        {
            return first_number(after);
        }
    }
    let (number_text, _) = title.split_once([' ', '-', ':'])?;
    number(number_text)
}

impl Profile for Wuxiaworld {
    const ID: &'static str = "org.omnira.en.wuxiaworld";
    const VERSION: u32 = 4;
    const NAME: &'static str = "Wuxiaworld";
    const LANG: &'static str = "en";
    const BASE: &'static str = "https://www.wuxiaworld.com";
    const DESCRIPTION: &'static str =
        "Find English Wuxiaworld titles and read chapters shown on public book pages.";
    const FEEDS: &'static [(&'static str, &'static str)] = &[("popular", "Popular")];
    const PAGES: &'static [Action] = BOTH;

    fn catalog(_: &str, page: u32, query: Option<&str>, _: &[FilterValue]) -> R<BookPage> {
        let data = match query {
            Some(q) => Self::json(&format!("/api/novels/search?query={}", encode(q)))?,
            None => Self::json("/api/novels")?,
        };
        // This endpoint returns the entire directory. A repeated slug or
        // malformed card must not displace a public book onto another page.
        let mut seen = BTreeSet::new();
        let entries: Vec<_> = array(&data["items"])?
            .iter()
            .filter(|row| {
                row["active"].as_bool() == Some(true)
                    && row["visible"].as_bool() == Some(true)
                    && row["isFree"].as_bool() == Some(true)
                    && public_chapter(row).is_ok()
            })
            .filter_map(|row| {
                let slug = segment(string(row, "slug").trim_end_matches('/')).ok()?;
                let title = string(row, "name").trim();
                if title.is_empty() || !seen.insert(slug) {
                    return None;
                }
                Some((slug, title, row))
            })
            .collect();
        let (range, more) = page_window(entries.len(), page, 100)?;
        let mut books = Vec::new();
        for &(slug, title, row) in &entries[range] {
            books.push(BookItem {
                key: Self::key(&format!("/novel/{slug}"))?,
                title: title.into(),
                author: optional(string(row, "authorName")),
                cover_url: Self::cover(string(row, "coverUrl")),
            });
        }
        Ok(book_page(books, more))
    }

    fn book_html(key: &str, html: &str) -> R<BookDetails> {
        details::<Self>(
            key,
            html,
            Info {
                title: "h1.MuiTypography-root",
                author: "div.mx-auto.text-center.my-0:nth-child(2)",
                summary: ".fr-view.prose p:first-child",
                genres: ".flex-wrap.justify-center a",
                cover: ".MuiGrid-container .MuiGrid-root img",
                state: "#full-width-tabpanel-0 div p:nth-child(2)",
            },
        )
    }

    fn index_html(key: &str, html: &str) -> R<ChapterPage> {
        // Keep Chapter.Fetch's visible order across expanded groups. Only
        // accept chapter links beneath the exact work being inspected.
        segment(path(key, Self::BASE, "/novel/")?)?;
        let prefix = format!("{}/", key.trim_end_matches('/'));
        let selector = concat!(
            "div.MuiCollapse-root.MuiCollapse-vertical.MuiCollapse-entered.ww-c4sutr",
            ":not([hidden]):not([aria-hidden='true'])",
            " > div > div > div > div > div > div > a[href]",
            ":not([hidden]):not([aria-hidden='true']):not([aria-disabled='true'])",
            ":not([hidden] *):not([aria-hidden=true] *):not([aria-disabled=true] *)",
            ":not([aria-busy=true]):not([aria-busy=true] *)",
            ":not(.chapter-locked):not(.locked-chapter):not(.paywall):not(.chapter-paywall)",
            ":not(.chapter-locked *):not(.locked-chapter *):not(.paywall *):not(.chapter-paywall *)"
        );
        let fields = [("", "href"), ("span span", ""), ("", "title")];
        let mut rows = Vec::new();
        for row in utilities::html_rows(html, selector, &fields, 10_000)? {
            let Ok(link) = Self::key(field(&row, 0)) else {
                continue;
            };
            if !link
                .strip_prefix(&prefix)
                .is_some_and(|tail| !tail.is_empty() && !tail.starts_with('?'))
            {
                continue;
            }
            let Some(title) = optional(field(&row, 1)).or_else(|| optional(field(&row, 2))) else {
                continue;
            };
            rows.push(ChapterItem {
                key: link,
                number: chapter_number(&title),
                title,
                date_upload: None,
            });
        }
        chapter_page(rows, false)
    }

    fn read(key: &str) -> R<Vec<Part>> {
        let response = Self::get(key)?;
        if response.final_url.trim_end_matches('/') != key.trim_end_matches('/') {
            return Err(DENIED.into());
        }
        let doc = reader_document(&response.body)?;
        // Exclude the previous tab before detaching each paragraph from its parents.
        let visible = |selector: &str| {
            reader_selector(&format!(
                "{selector}:not([hidden]):not([hidden] *):not([aria-hidden=true]):not([aria-hidden=true] *)"
            ))
        };
        let heading = visible("h4.MuiTypography-root.MuiTypography-h4 > span:first-child");
        let title = text(&doc, &heading)?.ok_or(OFFLINE)?;
        let pages = selected::<Self>(
            key,
            &doc,
            &visible(".max-w-none p:not(nav *)"),
            "script, style, nav, [hidden], [aria-hidden=true], [aria-busy=true]",
        )?;
        with_title(pages, Some(title))
    }
}

export_extended_source!(Source<Wuxiaworld>, ireader_ids = [26, 6540843430852844328]);
