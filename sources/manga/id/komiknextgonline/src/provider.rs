use crate::{SITE, reader::*};
use omnira_source_sdk::{simple::encode_query_component as encode, templates::catalog::Select};

const CATEGORY: Select<'static> = Select {
    id: "category",
    label: "Kategori",
    options: &[
        ("Semua", ""),
        ("Pendidikan", "pendidikan"),
        ("Persahabatan", "persahabatan"),
        ("Anak Islami", "anak-islami"),
        ("Horor dan Misteri", "horor-dan-misteri"),
    ],
};

pub fn filters() -> Vec<FilterDef> {
    vec![CATEGORY.definition()]
}

pub fn validate(path: &str) -> ResultOf<()> {
    if path.starts_with("comic/") {
        work_path(path, "comic/")
    } else {
        work_path(path, "")
    }
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    let popular = mode == "popular";
    let url = if popular {
        format!("{SITE}/comic/page/{n}/")
    } else if !q.is_empty() {
        let suffix = if n > 1 {
            format!("page/{n}")
        } else {
            String::new()
        };
        format!("{SITE}/{suffix}?s={}", encode(q))
    } else {
        let category = CATEGORY.selected(filters)?.unwrap_or("");
        let suffix = if n > 1 {
            format!("?comics_paged={n}")
        } else {
            String::new()
        };
        format!("{SITE}/{category}{suffix}")
    };
    let doc = document(&url)?;
    let (selector, more) = if popular {
        ("span.comic-thumbnail-wrapper", ".nav-previous a")
    } else {
        (
            "#left-content ul#comic-list li.comic, #left-content article.comic",
            "a.next.page-numbers",
        )
    };
    let mut books = vec![];
    for row in doc.select(selector)? {
        let path = href(&row.select_first("a")?.ok_or(BAD)?)?;
        validate(&path)?;
        let title = if popular {
            let label = attr(&row, "img", "alt")?.ok_or(BAD)?;
            if label.to_ascii_lowercase().ends_with(" cover") {
                label[..label.len() - 6].trim_end().to_owned()
            } else {
                label
            }
        } else {
            let label = field(&row, ".comic-title, .entry-title")?.ok_or(BAD)?;
            label
                .strip_prefix('#')
                .and_then(|s| s.split_once('.'))
                .filter(|(n, _)| decimal(n).is_ok())
                .map_or_else(|| label.clone(), |(_, s)| s.trim().into())
        };
        books.push(book(&path, &title, attr(&row, "img", "src")?.as_deref())?);
    }
    Ok(BookPage {
        books,
        has_next_page: doc.select_first(more)?.is_some(),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let title = attr(&doc, "meta[property='og:title']", "content")?.ok_or(BAD)?;
    Ok(BookDetails {
        key,
        title: title.split(" - ").next().ok_or(BAD)?.into(),
        author: None,
        status: Some("Completed".into()),
        genres: vec![],
        cover_url: cover(attr(&doc, "meta[property='og:image']", "content")?.as_deref()),
        description: attr(&doc, "meta[property='og:description']", "content")?,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    let mut chapters = vec![];
    if n == 1 {
        let doc = document(&format!("{SITE}/{path}"))?;
        let id = local_path(&attr(&doc, "meta[property='og:url']", "content")?.ok_or(BAD)?)?;
        validate(&id)?;
        chapters.push(chapter(path, &id, "Chapter 1", Some(1.0))?);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(id, "div#spliced-comic img", &["src"], false)
}
