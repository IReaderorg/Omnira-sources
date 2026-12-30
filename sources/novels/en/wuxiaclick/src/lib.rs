// Adapted from IReader-extensions (758284b5800d)
// sources/en/wuxiaclick/main/src/ireader/wuxiaclick/WuxiaClick.kt
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use omnira_template_novel_profiles::*;

#[derive(Default)]
pub struct WuxiaClick;

fn properties(html: &str) -> R<Value> {
    let data = Node::parse(html)?
        .select_first("script#__NEXT_DATA__")?
        .ok_or(INVALID)?;
    parse(&data.text())?
        .pointer_mut("/props/pageProps")
        .filter(|p| p.is_object())
        .map(Value::take)
        .ok_or_else(|| INVALID.into())
}

fn book(row: &Value) -> R<BookItem> {
    let slug = segment(string(row, "slug"))?;
    let cover_url = match string(row, "coverKey") {
        "" => WuxiaClick::cover(string(row, "coverOriginal")),
        key => WuxiaClick::cover(&format!("{}/{key}-480.webp", WuxiaClick::COVERS[0])),
    };
    Ok(BookItem {
        key: WuxiaClick::key(&format!("/novel/{slug}"))?,
        title: required(string(row, "title"))?,
        author: optional(string(&row["author"], "name"))
            .or_else(|| optional(string(row, "authorName"))),
        cover_url,
    })
}

fn page_number(v: &Value) -> Option<u32> {
    scalar(v).parse().ok().filter(|n| *n > 0)
}

fn novel_page(url: &str, slug: &str) -> R<Value> {
    let response = WuxiaClick::get(url)?;
    if response.final_url.trim_end_matches('/') != url.trim_end_matches('/') {
        return Err(INVALID.into());
    }
    let props = properties(&response.body)?;
    let found = string(&props["novel"], "slug");
    if !found.is_empty() && found != slug {
        return Err(INVALID.into());
    }
    Ok(props)
}

fn ranges(toc: &Value) -> R<(u32, BTreeSet<u32>)> {
    let current = match toc["range"].get("page") {
        Some(value) => page_number(value).ok_or(INVALID)?,
        None => 1,
    };
    let mut pages = BTreeSet::from([current]);
    if !toc["ranges"].is_null() {
        for range in array(&toc["ranges"])? {
            pages.insert(page_number(&range["page"]).ok_or(INVALID)?);
            if pages.len() > 100 {
                return Err(LIMIT.into());
            }
        }
    }
    Ok((current, pages))
}

fn entries(slug: &str, toc: &Value, page: u32, more: bool) -> R<ChapterPage> {
    let mut chapters = Vec::new();
    let mut times = Vec::new();
    let items = array(&toc["items"])?;
    let mut restricted = 0;
    for row in items {
        if public_chapter(row).is_err() {
            restricted += 1;
            continue;
        }
        let Ok(n) = scalar(&row["number"]).parse::<u32>() else {
            continue;
        };
        chapters.push(ChapterItem {
            key: format!("{}/chapter/{slug}-{n}", WuxiaClick::BASE),
            title: optional(string(row, "title")).unwrap_or_else(|| format!("Chapter {n}")),
            number: Some(n as f32),
            date_upload: None,
        });
        times.push(string(row, "createdAt").to_owned());
    }
    if restricted > 0 && restricted == items.len() {
        if page == 1 && !more {
            return Err(LOCKED.into());
        }
        return Ok(ChapterPage {
            chapters,
            has_next_page: more,
        });
    }
    dates(&mut chapters, &times, None)?;
    ordered(&mut chapters);
    chapter_page(chapters, more)
}

impl Profile for WuxiaClick {
    const ID: &'static str = "org.omnira.en.wuxiaclick";
    const VERSION: u32 = 4;
    const NAME: &'static str = "WuxiaClick";
    const LANG: &'static str = "en";
    const BASE: &'static str = "https://wuxia.click";
    const COVERS: &'static [&'static str] = &["https://cdn.wuxiaworld.eu"];
    const DESCRIPTION: &'static str =
        "English novel listings and public chapter text from WuxiaClick.";
    const FEEDS: &'static [(&'static str, &'static str)] = &[
        ("popular", "Popular"),
        ("latest", "Latest"),
        ("rating", "Rating"),
    ];
    const ROWS: bool = false;
    const PAGES: &'static [Action] = BOTH;

    fn catalog(feed: &str, page: u32, query: Option<&str>, _: &[FilterValue]) -> R<BookPage> {
        let (url, name) = match query {
            Some(q) => (
                format!("/search/{}?page={page}", encode(segment(q)?)),
                "result",
            ),
            None => (format!("/browse?order_by={feed}&page={page}"), "listing"),
        };
        let props = properties(&Self::get(&url)?.body)?;
        let listing = &props[name];
        let items = array(&listing["items"])?
            .iter()
            .filter_map(|row| book(row).ok())
            .collect();
        if page_number(&listing["page"]).is_some_and(|n| n != page) {
            return Err(INVALID.into());
        }
        Ok(catalog_page(
            items,
            page < 100 && page_number(&listing["totalPages"]).is_some_and(|n| n > page),
        ))
    }

    fn book_html(key: &str, html: &str) -> R<BookDetails> {
        let props = properties(html)?;
        let data = &props["novel"];
        let item = book(data)?;
        if item.key != key {
            return Err(INVALID.into());
        }
        Ok(BookDetails {
            key: item.key,
            title: item.title,
            author: item.author,
            cover_url: item.cover_url,
            description: optional(string(data, "description")),
            status: status(string(data, "status")),
            genres: labels(&data["genres"], "name")?,
        })
    }

    fn chapters(key: &str, page: u32) -> R<ChapterPage> {
        let slug = segment(path(key, Self::BASE, "/novel/")?)?;
        let mut props = novel_page(key, slug)?;
        // Ranges can repeat. Select only the requested range in numeric order.
        let (current, pages) = ranges(&props["toc"])?;
        let selected = *pages.iter().nth((page - 1) as usize).ok_or(INVALID)?;
        if selected != current {
            props = novel_page(&format!("{key}?page={selected}"), slug)?;
            if let Some(index) = props["toc"]["range"].get("page")
                && page_number(index) != Some(selected)
            {
                return Err(INVALID.into());
            }
        }
        entries(slug, &props["toc"], page, (page as usize) < pages.len())
    }

    fn index_html(key: &str, html: &str) -> R<ChapterPage> {
        let slug = segment(path(key, Self::BASE, "/novel/")?)?;
        let props = properties(html)?;
        if string(&props["novel"], "slug") != slug {
            return Err(INVALID.into());
        }
        // Chapter.Fetch has no network access. Never treat one captured
        // range as the full index or request the others on the user's behalf.
        let toc = &props["toc"];
        let (current, pages) = ranges(toc)?;
        if current != 1 || pages.len() != 1 || !toc["ranges"].is_array() {
            return Err(OFFLINE.into());
        }
        entries(slug, toc, 1, false)
    }

    fn read(key: &str) -> R<Vec<Part>> {
        let chapter = segment(path(key, Self::BASE, "/chapter/")?)?;
        let (slug, n) = chapter.rsplit_once('-').ok_or(INVALID)?;
        if slug.is_empty() || !digits(n) {
            return Err(INVALID.into());
        }
        let props = novel_page(key, slug)?;
        let data = &props["data"]["chapter"];
        public_chapter(data)?;
        if let Some(number) = data.get("number")
            && scalar(number) != n
        {
            return Err(INVALID.into());
        }
        Ok(array(&data["paragraphs"])?
            .iter()
            .filter_map(Value::as_str)
            .filter_map(optional)
            .map(|text| Part::Text { text })
            .collect())
    }
}

export_extended_source!(Source<WuxiaClick>, ireader_ids = [92, 8205328871368913707]);
