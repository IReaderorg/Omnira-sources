// Adapted from IReader-extensions, sources/ar/galaxynovels.
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use omnira_template_novel_profiles::*;

#[derive(Default)]
pub struct Novel;

impl Profile for Novel {
    const LANG: &'static str = "ar";
    const ID: &'static str = "org.omnira.ar.galaxynovels";
    const VERSION: u32 = 3;
    const NAME: &'static str = "GalaxyNovels";
    const BASE: &'static str = "https://galaxynovels.com";
    const DESCRIPTION: &'static str = "مجرة الروايات";
    const PAGES: &'static [Action] = DETAILS;
    const FEEDS: &'static [(&'static str, &'static str)] = &[
        ("popular", "الأكثر شهرة"),
        ("new", "أضيف حديثا"),
        ("latest", "أحدث الفصول"),
    ];

    fn catalog(feed: &str, n: u32, query: Option<&str>, _: &[FilterValue]) -> R<BookPage> {
        let path = match (query, feed, n) {
            (Some(q), _, 1) => format!("/library/?q={}", encode(q)),
            (_, "latest", 1) => "/".to_owned(),
            (_, "new", 1) => "/recent/".to_owned(),
            (_, "new", _) => format!("/recent/?recent_page={n}"),
            (_, "popular", 1) => "/novels/?sort=popular&period=month".to_owned(),
            (_, "popular", _) => format!("/novels/page/{n}/?sort=popular&period=month"),
            _ => return Err(INVALID.into()),
        };
        let html = Self::get(&path)?.body;
        let row = match feed {
            "latest" => "article.wor-latest-item",
            "" => "article.wor-library-card, article.wor-novel-card",
            _ => "article.wor-novel-card",
        };
        let link = "h2.wor-library-card__title > a, h3 > a";
        let mut books = cards::<Self>(
            &html,
            row,
            link,
            link,
            "a.wor-library-card__cover > img, a.wor-novel-card__cover > img, img.wor-cover-img, a.wor-latest-item__cover > img, a.wor-latest-card__cover > img",
        )?;
        // Sorting belongs to the grid, not to the work identity.
        for book in &mut books {
            if let Some(end) = book.key.find('?') {
                book.key.truncate(end);
            }
        }
        books.retain(|v| slug_of(&v.key).is_ok());
        let next = matches!(feed, "new" | "popular")
            && Node::parse(&html)?
                .select_first("a.next.page-numbers")?
                .is_some();
        Ok(book_page(books, next))
    }

    fn book_html(key: &str, html: &str) -> R<BookDetails> {
        details::<Self>(
            key,
            html,
            Info {
                title: "h1",
                cover: ".wor-single-hero__cover img, img.wor-cover-img",
                author: ".wor-single-hero__meta-text span",
                summary: ".wor-single-summary__text",
                genres: "a.wor-tag-pill",
                state: ".wor-cover-status--ongoing, .wor-cover-status--completed",
            },
        )
    }

    fn chapters(key: &str, n: u32) -> R<ChapterPage> {
        if n != 1 {
            return Err(INVALID.into());
        }
        let slug = slug_of(key)?;
        let work = Self::get(key)?;
        if slug_of(&work.final_url)? != slug {
            return Err(INVALID.into());
        }
        let doc = Node::parse(&work.body)?;
        if doc
            .select_first("#challenge-form, #cf-challenge-running")?
            .is_some()
        {
            return Err("source.verification".into());
        }
        let id = match attr(&doc, "[data-novel-id]", "data-novel-id")?.filter(|s| digits(s)) {
            Some(id) => id,
            None => index_id(slug)?,
        };
        let result = Self::json(&format!("/wp-json/wor-reader/v1/offline/novels/{id}"))?;
        let rows = array(&result["chapters"])?;
        // Only the offline pack is a complete index. Do not substitute
        // the much shorter list embedded in the work's HTML.
        if let Some(count) = result.get("chapters_count")
            && page_total(count) != Some(rows.len() as u64)
        {
            return Err(INVALID.into());
        }
        let mut chapters = Vec::new();
        let mut times = Vec::new();
        for (index, row) in rows.iter().enumerate() {
            if string(row, "access") != "public" {
                continue;
            }
            let key = Self::key(string(row, "url"))?;
            if chapter_owner(&key)? != slug {
                return Err(INVALID.into());
            }
            let position = ["position", "order", "number"]
                .iter()
                .find_map(|k| number(&scalar(&row[*k])))
                .unwrap_or((index + 1) as f32);
            let name = ["label", "title"]
                .iter()
                .filter_map(|k| optional(string(row, k)))
                .collect::<Vec<_>>()
                .join(" : ");
            let title = optional(&name).unwrap_or_else(|| format!("الفصل {position}"));
            chapters.push(ChapterItem {
                key,
                title,
                number: Some(position),
                date_upload: None,
            });
            times.push(string(row, "published_at").to_owned());
        }
        if !rows.is_empty() && chapters.is_empty() {
            return Err(DENIED.into());
        }
        dates(&mut chapters, &times, None)?;
        ordered(&mut chapters);
        chapter_page(chapters, false)
    }

    fn read(key: &str) -> R<Vec<Part>> {
        chapter_owner(key)?;
        let response = Self::get(key)?;
        if response.final_url.trim_end_matches('/') != key.trim_end_matches('/') {
            return Err(INVALID.into());
        }
        let mut pages = body::<Self>(
            key,
            &response.body,
            &[
                ".wor-reader-text-surface",
                ".wor-reading-page__content",
                "[itemprop='text']",
            ],
            "",
            "nav, .hidden, [hidden], .ad",
        )?;
        pages.retain(
            |part| !matches!(part, Part::Text { text } if text.contains("يرجى تفعيل JavaScript")),
        );
        Ok(pages)
    }
}

fn slug_of(key: &str) -> R<&str> {
    segment(path(key, Novel::BASE, "/novel/")?)
}

fn chapter_owner(key: &str) -> R<&str> {
    let (owner, chapter) = path(key, Novel::BASE, "/novel/")?
        .split_once('/')
        .ok_or(INVALID)?;
    if chapter.is_empty() {
        return Err(INVALID.into());
    }
    segment(owner)
}

fn index_id(slug: &str) -> R<String> {
    let manifest = Novel::json("/wp-content/uploads/wor-reader-cache/search/manifest.json")?;
    let link = Novel::key(string(&manifest, "index"))?;
    path(
        &link,
        Novel::BASE,
        "/wp-content/uploads/wor-reader-cache/search/",
    )?;
    let index = Novel::json(&link)?;
    let mut matched = None;
    for item in array(&index["items"])? {
        let url = string(item, "u").split('?').next().unwrap_or_default();
        let Ok(url) = Novel::key(url) else {
            continue;
        };
        if slug_of(&url).ok() == Some(slug) {
            let id = scalar(&item["id"]);
            if !digits(&id) || matched.as_ref().is_some_and(|other| other != &id) {
                return Err(INVALID.into());
            }
            matched = Some(id);
        }
    }
    matched.ok_or_else(|| OFFLINE.into())
}

export_extended_source!(Source<Novel>, ireader_ids = [764266148474396018]);
