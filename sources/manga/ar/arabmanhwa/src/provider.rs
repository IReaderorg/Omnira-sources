use crate::{SITE, reader::*, shared::*};
use omnira_source_sdk::simple::encode_query_component;

inputs!(at, route, public, page, shown, select, gallery);

// Match Jsoup's absUrl against the document that actually supplied the link.
// A placeholder or unreviewed image must not displace valid art on this card.
fn artwork(node: &Node, selector: &str, base: &str) -> ResultOf<Option<String>> {
    for img in node.select(selector)? {
        for field in ["data-src", "data-lazy-src", "src"] {
            if let Some(raw) = img.attr(field)
                && let Ok(url) = at(base, raw.trim())
                && let Some(url) = cover(Some(&url))
            {
                return Ok(Some(url));
            }
        }
    }
    Ok(None)
}

pub fn filters() -> Vec<FilterDef> {
    vec![]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "manga/")
}

pub fn catalog(mode: &str, q: &str, n: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    let mut books = vec![];
    if q.starts_with(&format!("{SITE}/manga/")) {
        let path = local_path(q)?;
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
    let suffix = if n > 1 {
        format!("page/{n}/")
    } else {
        String::new()
    };
    let url = match mode {
        "popular" => format!("{SITE}/manga/{suffix}?sort=popular"),
        "latest" => format!("{SITE}/manga/{suffix}"),
        _ => format!("{SITE}/{suffix}?s={}", encode_query_component(q)),
    };
    let doc = page(&url)?;
    for row in doc.select("article.card")? {
        let path = route(&url, &attr(&row, "a.card__cover", "href")?.ok_or(BAD)?)?;
        validate(&path)?;
        let title = field(&row, ".card__title")?.ok_or(BAD)?;
        let mut item = book(&path, &title, None)?;
        item.cover_url = artwork(&row, "a.card__cover img", &url)?;
        if item.cover_url.is_none() {
            item.cover_url = artwork(&row, "img", &url)?;
        }
        books.push(item);
    }
    Ok(BookPage {
        books,
        has_next_page: doc.select_first("a[rel=next]")?.is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = page(&key)?;
    let status = if doc
        .select_first(".thead__badges .badge--ongoing")?
        .is_some()
    {
        Some("Ongoing".into())
    } else if doc
        .select_first(".thead__badges .badge--completed")?
        .is_some()
    {
        Some("Completed".into())
    } else {
        None
    };
    Ok(BookDetails {
        cover_url: artwork(&doc, ".thead__cover img", &key)?,
        key,
        title: field(&doc, "h1.thead__title")?.ok_or(BAD)?,
        author: None,
        description: field(&doc, "#syn-body")?,
        genres: doc.select(".tgenres a")?.iter().map(Node::text).collect(),
        status,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let url = format!("{SITE}/{path}");
        let doc = page(&url)?;
        for row in doc.select("a.chapter-row")? {
            if !shown(&row)? || row.attr("aria-disabled").as_deref() == Some("true") {
                continue;
            }
            chapters.push(chapter(
                path,
                &route(&url, &row.attr("href").ok_or(BAD)?)?,
                &field(&row, ".chapter-row__l")?.ok_or(BAD)?,
                None,
            )?);
        }
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    let url = format!("{SITE}/{id}");
    if local_path(&url)? != id {
        return Err(DENIED.into());
    }
    let doc = page(&url)?;
    gallery(&doc, &url, ".reader img[data-src]", "data-src")
}
