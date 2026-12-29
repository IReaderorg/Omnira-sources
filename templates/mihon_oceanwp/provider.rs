//! Keiyoushi OceanWP.kt, with Pix Hentai's disabled tag filter.
use crate::{SITE, TAGS, reader::*};
use omnira_source_sdk::simple::encode_query_component;

pub fn filters() -> Vec<FilterDef> {
    let mut defs = vec![FilterDef::Text {
        id: "category".into(),
        label: "Category".into(),
    }];
    if TAGS {
        defs.push(FilterDef::Text {
            id: "tag".into(),
            label: "Tag".into(),
        });
    }
    defs
}

pub fn validate(path: &str) -> ResultOf<()> {
    if path.len() > 300
        || path
            .trim_end_matches('/')
            .split('/')
            .any(|p| p.is_empty() || !p.chars().all(|c| c.is_alphanumeric() || "-_".contains(c)))
    {
        return Err(DENIED.into());
    }
    Ok(())
}

fn local(raw: &str) -> ResultOf<&str> {
    let path = raw
        .strip_prefix(SITE)
        .unwrap_or(raw)
        .strip_prefix('/')
        .ok_or(DENIED)?;
    validate(path)?;
    Ok(path)
}

fn taxonomy(filters: &[FilterValue]) -> ResultOf<String> {
    for (id, selector) in [
        (
            "category",
            "ul.sub-menu li[class*=menu-item-type-taxonomy] a",
        ),
        ("tag", "div.tagcloud a"),
    ] {
        let Some(filter) = filters
            .iter()
            .find(|f| f.id == id && !f.value.trim().is_empty())
        else {
            continue;
        };
        for link in document(&format!("{SITE}/"))?.select(selector)? {
            if link.text().trim().eq_ignore_ascii_case(filter.value.trim()) {
                let raw = link.attr("href").ok_or(BAD)?;
                return Ok(format!("{}/", local(&raw)?.trim_end_matches('/')));
            }
        }
        return Err(UNSUPPORTED.into());
    }
    Ok(String::new())
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    if q.starts_with(&format!("{SITE}/")) {
        if n == 1 {
            let row = details(local(q)?)?;
            books.push(BookItem {
                key: row.key,
                title: row.title,
                author: None,
                cover_url: row.cover_url,
            });
        }
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    let mut route = if q.is_empty() {
        taxonomy(filters)?
    } else {
        String::new()
    };
    if n > 1 {
        route.push_str(&format!("page/{n}/"));
    }
    if !q.is_empty() {
        route.push_str(&format!("?s={}", encode_query_component(q)));
    }
    let doc = document(&format!("{SITE}/{route}"))?;
    let selector = if mode == "popular" {
        "article.blog-entry"
    } else {
        "article"
    };
    for row in doc.select(selector)? {
        let a = row
            .select_first("h2.search-entry-title a, h2.blog-entry-title a")?
            .ok_or(BAD)?;
        let raw = a.attr("href").ok_or(BAD)?;
        let thumb = row
            .select_first("div.thumbnail img")?
            .and_then(|el| el.attr("src"));
        books.push(book(local(&raw)?, &a.text(), thumb.as_deref())?);
    }
    Ok(BookPage {
        books,
        has_next_page: doc.select_first("ul.page-numbers li a.next")?.is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let section = doc.select_first("div#content")?;
    let body = section.as_ref().unwrap_or(&doc);
    let src = body
        .select_first("div.thumbnail img")?
        .and_then(|el| el.attr("src"));
    Ok(BookDetails {
        key,
        title: body.select_first(".entry-title")?.ok_or(BAD)?.text(),
        author: None,
        description: body.select_first("div.entry-content")?.map(|el| el.text()),
        genres: body
            .select("li.meta-cat a, li.meta-category a")?
            .iter()
            .map(Node::text)
            .collect(),
        cover_url: cover(src.as_deref()),
        status: Some("Completed".into()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        details(path)?;
        chapters.push(chapter(path, "1", "Chapter 1", Some(1.0))?);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, _: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/{path}"))?;
    let mut urls = vec![];
    for img in doc.select("div.entry-content img")? {
        urls.push(image(SITE, &img.attr("src").ok_or(BAD)?)?);
    }
    Ok(Images::Direct(urls))
}
