use crate::{SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component as encode;

pub fn filters() -> Vec<FilterDef> {
    vec![FilterDef::Text {
        id: "genre".into(),
        label: "Thể loại".into(),
    }]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "truyen-hentai/")
}

pub fn catalog(mode: &str, q: &str, n: u32, filters: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/truyen-hentai/")) {
        let slug = raw.split(['/', '?', '#']).next().ok_or(BAD)?;
        let path = format!("truyen-hentai/{slug}");
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let genre = filter_text(filters, "genre");
    let mut url = if !q.is_empty() {
        format!("{SITE}/?s={}", encode(q))
    } else if !genre.is_empty() {
        let doc = document(&format!("{SITE}/the-loai"))?;
        let a = doc
            .select(".tag-cloud a.badge")?
            .into_iter()
            .find(|a| {
                let text = a.text();
                text.split('(').next().unwrap_or_default().trim() == genre
            })
            .ok_or(UNSUPPORTED)?;
        let path = href(&a)?;
        work_path(&path, "the-loai/")?;
        format!("{SITE}/{path}")
    } else if mode == "popular" {
        format!("{SITE}/truyen-hentai?sort=popular")
    } else {
        format!("{SITE}/truyen-hentai")
    };
    if n > 1 {
        url.push(if url.contains('?') { '&' } else { '?' });
        url.push_str(&format!("page={n}"));
    }
    let doc = document(&url)?;
    let mut books = vec![];
    for card in doc.select("article.manga-card")? {
        let Some(link) = card.select_first("a.manga-card-link")? else {
            continue;
        };
        let path = href(&link)?;
        validate(&path)?;
        let title = link
            .attr("title")
            .filter(|s| !s.is_empty())
            .or(field(&link, ".title")?)
            .ok_or(BAD)?;
        let thumbnail = attr(&card, "img", "src")?;
        books.push(book(&path, &title, thumbnail.as_deref())?);
    }
    let has_next_page = doc
        .select_first(".pagination a[rel=next], .pagination a[title=Sau]")?
        .is_some();
    Ok(BookPage {
        books,
        has_next_page,
    })
}

pub fn details(path: &str) -> ResultOf<BookDetails> {
    let key = format!("{SITE}/{path}");
    let doc = document(&key)?;
    Ok(BookDetails {
        key,
        title: field(&doc, ".manga-hero-info h1")?.ok_or(BAD)?,
        author: None,
        status: None,
        description: field(&doc, ".manga-hero-desc")?,
        cover_url: cover(attr(&doc, ".manga-hero-cover img", "src")?.as_deref()),
        genres: doc
            .select(".manga-hero-tags a")?
            .iter()
            .map(|a| a.text())
            .collect(),
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    crate::cards::index(path, n, "#chapterList .chapter-list-item[href]", |a| {
        let label = field(a, ".chapter-list-title")?.ok_or(BAD)?;
        Ok(if label == "Đọc ngay" {
            "Oneshot".into()
        } else {
            label
        })
    })
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(id, "#reader img", &["src"], false)
}
