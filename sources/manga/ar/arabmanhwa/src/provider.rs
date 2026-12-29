use crate::{SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component;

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
    let page = if n > 1 {
        format!("page/{n}/")
    } else {
        String::new()
    };
    let url = match mode {
        "popular" => format!("{SITE}/manga/{page}?sort=popular"),
        "latest" => format!("{SITE}/manga/{page}"),
        _ => format!("{SITE}/{page}?s={}", encode_query_component(q)),
    };
    let doc = document(&url)?;
    for row in doc.select("article.card")? {
        let path = href(&row.select_first("a.card__cover")?.ok_or(BAD)?)?;
        validate(&path)?;
        let title = field(&row, ".card__title")?.ok_or(BAD)?;
        books.push(book(&path, &title, attr(&row, "img", "src")?.as_deref())?);
    }
    Ok(BookPage {
        books,
        has_next_page: doc.select_first("a[rel=next]")?.is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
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
        key,
        title: field(&doc, "h1.thead__title")?.ok_or(BAD)?,
        author: None,
        cover_url: cover(attr(&doc, ".thead__cover img", "src")?.as_deref()),
        description: field(&doc, "#syn-body")?,
        genres: doc.select(".tgenres a")?.iter().map(Node::text).collect(),
        status,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/{path}"))?;
        for row in doc.select("a.chapter-row")? {
            chapters.push(chapter(
                path,
                &href(&row)?,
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
    linked_images(id, ".reader img[data-src]", &["data-src"], false)
}
