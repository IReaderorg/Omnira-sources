use crate::{SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component as encode;

pub fn filters() -> Vec<FilterDef> {
    vec![FilterDef::Text {
        id: "genre".into(),
        label: "Thể loại".into(),
    }]
}

pub fn validate(path: &str) -> ResultOf<()> {
    if !path.ends_with(".html") {
        return Err(DENIED.into());
    }
    work_path(path, "")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(link) = q.strip_prefix(&format!("{SITE}/")) {
        let raw = local_path(link)?;
        let path = match raw.split_once('/') {
            Some((slug, rest)) if rest.starts_with("chapter-") && rest.ends_with(".html") => {
                format!("{slug}.html")
            }
            _ => raw,
        };
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let genre = filter_text(filters, "genre");
    let suffix = if n > 1 {
        format!("/page/{n}")
    } else {
        String::new()
    };
    let url = match mode {
        "popular" => format!("{SITE}/xem-nhieu-nhat{suffix}"),
        "latest" => format!("{SITE}/moi-cap-nhat{suffix}"),
        _ if q.trim().is_empty() && !genre.is_empty() => {
            work_path(genre, "")?;
            format!("{SITE}/category/{genre}{suffix}")
        }
        _ => format!("{SITE}/{}?s={}", suffix.trim_start_matches('/'), encode(q)),
    };
    let doc = document(&url)?;
    let mut books = vec![];
    for card in doc.select("div.col-6.col-md-4.col-lg-2.mb-3")? {
        let path = href(&card.select_first("a")?.ok_or(BAD)?)?;
        validate(&path)?;
        let src = attr(&card, "img", "data-src")?.or(attr(&card, "img", "src")?);
        books.push(book(
            &path,
            &field(&card, "h2")?.ok_or(BAD)?,
            src.as_deref(),
        )?);
    }
    Ok(BookPage {
        books,
        has_next_page: doc
            .select("ul.pagination li a")?
            .iter()
            .any(|a| a.text().contains('»')),
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    let mut author = None;
    let mut status = None;
    for node in doc.select(".list-group-item, div")? {
        let text = node.text();
        if let Some((label, value)) = text.split_once(':') {
            match label.trim().to_lowercase().as_str() {
                "tác giả" => author = Some(value.trim().into()),
                "trạng thái" => status = Some(value.trim().into()),
                _ => {}
            }
        }
    }
    let src = attr(&doc, "img.manga-cover", "src")?.or(attr(&doc, ".card img.img-fluid", "src")?);
    let summary = doc
        .select(".description")?
        .iter()
        .map(|el| el.text())
        .collect::<Vec<_>>()
        .join("\n");
    Ok(BookDetails {
        key,
        title: field(&doc, "h1")?.ok_or(BAD)?,
        status,
        author,
        cover_url: cover(src.as_deref()),
        genres: doc
            .select("a.badge.bg-primary")?
            .iter()
            .map(|a| a.text())
            .collect(),
        description: (!summary.is_empty()).then_some(summary),
    })
}

pub fn chapters(path: &str, _: u32) -> ResultOf<ChapterPage> {
    let doc = document(&format!("{SITE}/{path}"))?;
    let mut chapters = vec![];
    for link in doc.select("div.chapter-item a.fw-bold")? {
        chapters.push(chapter(path, &href(&link)?, &link.text(), None)?);
    }
    Ok(ChapterPage {
        chapters,
        has_next_page: false,
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(
        id,
        "div#viewer.chapter-container img",
        &["data-src", "src"],
        false,
    )
}
