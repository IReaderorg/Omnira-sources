use crate::{SITE, reader::*};
use omnira_source_sdk::simple::encode_query_component as encode;

pub fn filters() -> Vec<FilterDef> {
    vec![]
}

pub fn validate(path: &str) -> ResultOf<()> {
    work_path(path, "truyen/")
}

pub fn catalog(mode: &str, q: &str, n: u32, _: &[FilterValue]) -> ResultOf<BookPage> {
    if let Some(raw) = q.strip_prefix(&format!("{SITE}/truyen/")) {
        let path = format!(
            "truyen/{}",
            raw.split(['/', '?', '#']).next().ok_or(DENIED)?
        );
        validate(&path)?;
        return Ok(one_book(details(&path)?));
    }
    let mut books = vec![];
    if mode != "popular" {
        if !q.is_empty() && n == 1 {
            let data = xhr_json(&format!("{SITE}/api/search-story?keyword={}", encode(q)))?;
            for row in array(&data)? {
                let path = format!("truyen/{}", required(&row["slug"])?);
                validate(&path)?;
                books.push(book(
                    &path,
                    required(&row["title"])?,
                    row["cover"].as_str(),
                )?);
            }
        }
        return Ok(BookPage {
            books,
            has_next_page: false,
        });
    }
    let doc = document(&format!("{SITE}/danh-sach-truyen/truyen-tranh?page={n}"))?;
    for card in doc.select(".comic-item")? {
        let Some(a) = card.select_first("a[href*='/truyen/']")? else {
            continue;
        };
        let Some(title) = field(&card, ".comic-title")? else {
            continue;
        };
        let path = href(&a)?;
        validate(&path)?;
        books.push(book(
            &path,
            &title,
            attr(&card, ".comic-cover img", "src")?.as_deref(),
        )?);
    }
    let next = format!("page={}", n.saturating_add(1));
    let has_next_page = doc.select(".pagination a, nav a")?.iter().any(|a| {
        a.attr("href")
            .is_some_and(|v| v.split(['?', '&', '#']).any(|s| s == next))
    });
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
    for row in doc.select(".info-row")? {
        match field(&row, ".info-label")?.as_deref() {
            Some("Tác giả") => author = field(&row, ".info-value")?,
            Some("Tình trạng") => status = field(&row, ".info-value")?,
            _ => {}
        }
    }
    let mut genres = vec![];
    for tag in doc.select(".tags a[href*='/the-loai/']")? {
        let name = tag.text().trim_start_matches('#').trim().to_string();
        if !name.is_empty() && !genres.contains(&name) {
            genres.push(name);
        }
    }
    Ok(BookDetails {
        key,
        title: field(&doc, ".info-title h2")?.ok_or(BAD)?,
        author,
        status,
        genres,
        cover_url: cover(attr(&doc, ".info-cover img", "src")?.as_deref()),
        description: field(&doc, ".pop-description, .description, .story-description")?,
    })
}

pub fn chapters(path: &str, n: u32) -> ResultOf<ChapterPage> {
    crate::cards::index(
        path,
        n,
        ".episode-title a[href*='/truyen/'][href*='/chap-']",
        |a| field(a, "h3")?.ok_or_else(|| BAD.into()),
    )
}

pub fn images(_: &str, id: &str) -> ResultOf<Images> {
    linked_images(id, "img.manga-img", &["src"], false)
}
