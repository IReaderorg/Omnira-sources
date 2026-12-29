use crate::{SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component as encode;

pub fn filters() -> Vec<FilterDef> {
    vec![FilterDef::Text {
        id: "genre".into(),
        label: "Thể loại".into(),
    }]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "truyen/")
}

pub fn catalog(_: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/truyen/")) {
        let slug = raw.split(['/', '?', '#']).next().ok_or(BAD)?;
        let path = format!("truyen/{slug}/");
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let genre = filter_text(filters, "genre");
    let suffix = if n > 1 {
        format!("page/{n}/")
    } else {
        String::new()
    };
    let url = if !q.is_empty() {
        format!(
            "{SITE}/{}?s={}&post_type=truyen",
            suffix.trim_end_matches('/'),
            encode(q)
        )
    } else if !genre.is_empty() {
        let doc = document(&format!("{SITE}/the-loai/"))?;
        let mut selected = None;
        for card in doc.select("a.tgt-genre-card")? {
            if field(&card, ".tgt-genre-name")?.as_deref() == Some(genre) {
                selected = Some(href(&card)?);
                break;
            }
        }
        let path = selected.ok_or(UNSUPPORTED)?;
        work_path(&path, "the-loai/")?;
        format!("{SITE}/{}/{suffix}", path.trim_end_matches('/'))
    } else {
        format!("{SITE}/truyen/{suffix}")
    };
    let doc = document(&url)?;
    let mut books = vec![];
    for card in doc.select(".tgt-card")? {
        let Some(link) = card.select_first("a.tgt-card-title")? else {
            continue;
        };
        let path = href(&link)?;
        validate(&path)?;
        let title = link.text();
        let thumbnail = attr(&card, ".tgt-card-thumb img", "src")?.or(attr(
            &card,
            ".tgt-card-thumb img",
            "data-src",
        )?);
        books.push(book(&path, &title, thumbnail.as_deref())?);
    }
    let has_next_page = doc.select_first("a.next.page-numbers")?.is_some();
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut author = None;
    let mut status = None;
    let mut genres = vec![];
    for row in doc.select(".tgt-meta-table tr")? {
        let label = field(&row, "th")?.unwrap_or_default().to_lowercase();
        if label.contains("tác giả") {
            author = field(&row, "td")?;
        }
        if label.contains("tình trạng") {
            status = field(&row, "td")?;
        }
        if label.contains("thể loại") {
            genres = row.select("td a")?.iter().map(|a| a.text()).collect();
        }
    }
    Ok(BookDetails {
        key,
        title: field(&doc, "h1.tgt-info-title")?
            .or(field(&doc, "p.tgt-sidebar-title")?)
            .ok_or(BAD)?,
        author,
        status,
        genres,
        description: field(&doc, ".tgt-desc")?,
        cover_url: cover(attr(&doc, ".tgt-info-thumb img", "src")?.as_deref()),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    crate::cards::index(path, n, "a.tgt-chapter-item", |a| {
        field(a, ".tgt-chap-name")?.ok_or_else(|| BAD.into())
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(id, ".tgt-reader-pages img.tgt-reader-page", &["src"], false)
}
