//! Keiyoushi Masonry.kt. Mature-only registration. Exclude all video cards.
use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const ORDER: Select<'static> = Select {
    id: "order",
    label: "Order",
    options: &[
        ("Any Order", "0"),
        ("Popular", "popular"),
        ("Newest", "newest"),
    ],
};
const QUALITY: Select<'static> = Select {
    id: "quality",
    label: "Quality",
    options: &[("All Quality", "0"), ("HD", "hd")],
};
const PHOTOS: &str = ".list-gallery a[href^='https://cdn.']";

pub fn filters() -> Vec<FilterDef> {
    vec![
        ORDER.definition(),
        QUALITY.definition(),
        FilterDef::Text {
            id: "tags".into(),
            label: "Tags".into(),
        },
    ]
}

pub fn validate(path: &str) -> ResultOf<()> {
    let slug = path.strip_suffix('/').ok_or(DENIED)?;
    if slug.is_empty()
        || slug.len() > 240
        || !slug
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
    {
        return Err(DENIED.into());
    }
    Ok(())
}

fn thumbnail(el: &Node) -> ResultOf<Option<String>> {
    let Some(img) = el.select_first("img")? else {
        return Ok(None);
    };
    let src = ["srcset", "data-cfsrc", "data-src", "data-lazy-src", "src"]
        .iter()
        .find_map(|key| img.attr(key).filter(|s| !s.is_empty()));
    Ok(cover(
        src.as_deref().and_then(|s| s.split_whitespace().next()),
    ))
}

fn tags(filters: &[FilterValue]) -> ResultOf<String> {
    let Some(field) = filters
        .iter()
        .find(|f| f.id == "tags" && !f.value.trim().is_empty())
    else {
        return Ok("0".into());
    };
    let doc = document(&format!("{SITE}/sort/newest/"))?;
    let mut options = std::collections::BTreeMap::new();
    for row in doc.select("#filter-a section[data-slot=tags] label")? {
        let name = row.select_first(".txt")?.ok_or(BAD)?.text();
        let value = row
            .select_first("input")?
            .and_then(|el| el.attr("value"))
            .ok_or(BAD)?;
        options.insert(name.to_lowercase(), value);
    }
    let mut selected = vec![];
    for label in field.value.split(',') {
        let value = options
            .get(&label.trim().to_lowercase())
            .ok_or(UNSUPPORTED)?;
        if !value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
        {
            return Err(BAD.into());
        }
        selected.push(value.clone());
    }
    Ok(selected.join("+"))
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    if let Some(slug) = q.strip_prefix(&format!("{SITE}/")) {
        let path = format!("{}/", slug.trim_end_matches('/'));
        validate(&path)?;
        if n == 1 {
            let row = details(&path)?;
            books.push(BookItem {
                key: row.key,
                title: row.title,
                author: row.author,
                cover_url: row.cover_url,
            });
        }
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    let url = if !q.is_empty() {
        format!("{SITE}/search/post/{}/mpage/{n}/", encode(q))
    } else {
        let (content, sort) = match mode {
            "popular" => ("updates".into(), "trending"),
            "latest" => ("updates".into(), "newest"),
            _ => {
                let quality = QUALITY.selected(filters)?.unwrap_or("0");
                let order = ORDER.selected(filters)?.unwrap_or("0");
                let labels = tags(filters)?;
                let content = format!(
                    r#"{{"content":"pix","quality":"{quality}","label":"{labels}","ord":"{order}"}}"#
                );
                (encode(&content), "filter")
            }
        };
        format!("{SITE}/gridapi/?content={content}&sort={sort}&mpage={n}")
    };
    let doc = document(&url)?;
    let cards = doc.select(if q.is_empty() {
        "figure"
    } else {
        ".list-gallery:not(.static) figure"
    })?;
    let has_next_page = if q.is_empty() {
        cards.len() >= 20
    } else {
        doc.select_first(".pagination-a li.next")?.is_some()
    };
    for row in cards {
        if row.select_first(".icon-play")?.is_some() {
            continue;
        }
        let link = row.select_first("a")?.ok_or(BAD)?;
        let raw = link.attr("href").ok_or(BAD)?;
        let path = raw
            .strip_prefix(SITE)
            .unwrap_or(&raw)
            .strip_prefix('/')
            .ok_or(DENIED)?;
        validate(path)?;
        let mut title = link.attr("title").unwrap_or_default();
        if title.trim().is_empty() {
            title = row
                .select("a[href*='/model/']")?
                .iter()
                .map(Node::text)
                .collect::<Vec<_>>()
                .join(", ");
        }
        if !title.trim().is_empty() {
            books.push(book(path, &title, thumbnail(&row)?.as_deref())?);
        }
    }
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let first = doc.select_first(PHOTOS)?.ok_or(DENIED)?;
    Ok(BookDetails {
        key,
        title: doc.select_first("header h1")?.ok_or(BAD)?.text(),
        author: doc.select_first("p.link-btn a")?.map(|el| el.text()),
        genres: doc
            .select("p.link-btn a[href*='/tag/']")?
            .iter()
            .map(Node::text)
            .collect(),
        description: doc.select_first("#content > p")?.map(|el| el.text()),
        status: Some("Completed".into()),
        cover_url: thumbnail(&first)?,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        details(path)?;
        chapters.push(chapter(path, "gallery", "Gallery", None)?);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(path: &str, _: &str) -> ResultOf<Images> {
    let doc = document(&format!("{SITE}/{path}"))?;
    let mut urls = vec![];
    for link in doc.select(PHOTOS)? {
        let url = link.attr("href").ok_or(BAD)?;
        origin(&url)?;
        urls.push(url);
    }
    Ok(Images::Direct(urls))
}
